
use super::channels_types::{ChannelUpdateSnapshot, SharedChannelDescriptor};
use crate::events::ShellEvent;
use crate::events::{ToastTone, toast};
use crate::pages::my_skills::channels_state::{
    apply_update_resolutions, can_submit_create, confirm_publish_title, initial_review_selection,
    selected_review_ids,
};
use crate::pages::my_skills::channels_strings::{ct, ctf};
use crate::pages::my_skills::channels_types::{ActiveModal, DivergenceChoice};
use crate::pages::my_skills::channels_wiring::ChannelsBridge;
use crate::pages::my_skills::view::{MySkillsPage, PageCx};

mod management;

#[derive(Clone, Copy)]
enum Job {
    Inbox,
    Action(&'static str),
    Preview,
    Commit,
}
use Job::*;

impl MySkillsPage {
    pub fn set_channels_bridge(&mut self, bridge: std::rc::Rc<dyn ChannelsBridge>) {
        self.channels_bridge = Some(bridge);
    }

    // Detached reads may finish after a dialog closes or the account changes.
    // Once a user has committed a mutation, wait for its outcome before closing.
    fn channel_job<T: Send + 'static>(
        &mut self,
        cx: &PageCx,
        kind: Job,
        work: impl FnOnce(&dyn ChannelsBridge) -> Result<T, String> + Send + 'static,
        apply: impl FnOnce(&mut Self, T, &PageCx) + 'static,
    ) {
        cx.notify();
        let Some(bridge) = self.channels_bridge.clone() else {
            return;
        };
        let state = &mut self.channels;
        let epoch = match kind {
            Inbox => {
                state.inbox_epoch = state.inbox_epoch.wrapping_add(1);
                state.loading = true;
                state.inbox_epoch
            }
            Action(key) => {
                if state.busy_key.is_some() {
                    return;
                }
                state.busy_key = Some(key.into());
                state.error_message = None;
                0
            }
            Preview | Commit => {
                if state.modal_busy || state.modal.is_none() {
                    return;
                }
                state.modal_busy = true;
                state.committing = matches!(kind, Commit);
                state.modal_error = None;
                state.modal_epoch
            }
        };
        let finish = move |page: &mut Self, result: Result<T, String>, cx: &PageCx| {
            let state = &mut page.channels;
            match kind {
                Inbox => {
                    if state.inbox_epoch != epoch {
                        return;
                    }
                    state.loading = false;
                }
                Action(_) => state.busy_key = None,
                Preview | Commit => {
                    if state.modal_epoch != epoch {
                        return;
                    }
                    state.modal_busy = false;
                    state.committing = false;
                }
            }
            match result {
                Ok(value) => apply(page, value, cx),
                Err(error) => {
                    let (message, expired) =
                        super::channels_state::ChannelsState::handle_error_message(&error);
                    if expired {
                        page.channels_connected = false;
                        page.channels_auth_expired = true;
                        state.inbox.clear();
                        state.inbox_epoch = state.inbox_epoch.wrapping_add(1);
                        state.loading = false;
                        page.emit_channel_event(ShellEvent::GitHubExpired, cx);
                    }
                    if matches!(kind, Preview | Commit) {
                        page.channels.modal_error = Some(message);
                    } else {
                        if matches!(kind, Action(_)) {
                            toast(message.clone(), ToastTone::Error);
                        }
                        page.channels.error_message = Some(message);
                    }
                }
            }
            cx.notify();
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), finish);
        } else {
            finish(self, work(bridge.as_ref()), cx);
        }
    }

pub(super) fn emit_channel_event(&self, event: ShellEvent, _cx: &PageCx) {
        crate::events::publish_shell_event(event);
    }

    fn reload_channels_snapshot(&mut self) {
        if let Some(bridge) = &self.channels_bridge {
            match bridge.snapshot() {
                Ok(snapshot) => self.channels.apply_local_snapshot(snapshot, self.locale),
                Err(error) => self.channels.error_message = Some(error),
            }
        }
    }

    fn skills_changed(&mut self, cx: &PageCx) {
        self.reload_channels_snapshot();
        self.emit_channel_event(ShellEvent::SkillsChanged, cx);
    }

    fn channel_success(&self, key: &str, vars: &[(&str, &str)]) {
        toast(ctf(self.locale, key, vars), ToastTone::Success);
    }

    fn cancel_channel_preview(&mut self) {
        let Some(bridge) = &self.channels_bridge else {
            return;
        };
        let pending = self.channels.preview_session.take();
        match self.channels.modal {
            Some(ActiveModal::Register) => {
                if let Some(session) = self
                    .channels
                    .register_preview
                    .take()
                    .map(|v| v.session_id)
                    .or(pending)
                {
                    bridge.cancel_registration(&session);
                }
            }
            Some(ActiveModal::Publish { .. }) => {
                if let Some(session) = self
                    .channels
                    .publish_preview_data
                    .take()
                    .map(|v| v.session_id)
                    .or(pending)
                {
                    bridge.cancel_publish(&session);
                }
            }
            _ => {}
        }
    }

    pub fn close_channels_modal(&mut self, cx: &PageCx) {
        if self.channels.committing {
            return;
        }
        self.cancel_channel_preview();
        self.channels.close_modal();
        cx.notify();
    }

    pub fn run_channels_refresh(&mut self, cx: &PageCx) {
        if self.channels.busy_key.is_some() {
            return;
        }
        self.reload_channels_snapshot();
        if self.channels_connected {
            self.channel_job(
                cx,
                Inbox,
                |bridge| bridge.list_inbox(),
                |page, inbox, _| page.channels.inbox = inbox,
            );
        } else {
            self.channels.inbox_epoch = self.channels.inbox_epoch.wrapping_add(1);
            self.channels.loading = false;
            self.channels.inbox.clear();
            cx.notify();
        }
    }

    pub fn run_channels_auto_update(&mut self, id: u64, cx: &PageCx) {
        let Some(sub) = self
            .channels
            .snapshot
            .subscriptions
            .iter_mut()
            .find(|sub| sub.view.repository_id == id && !sub.view.read_only)
        else {
            return;
        };
        let enabled = !sub.view.auto_update.enabled;
        if self.channels_bridge.is_none() {
            sub.view.auto_update.enabled = enabled;
            cx.notify();
            return;
        }
        self.channel_job(
            cx,
            Action("auto-update"),
            move |b| b.set_auto_update(id, enabled),
            move |page, state, _| {
                let label = super::channels_view::auto_update_label(page.locale, state.enabled);
                if let Some(sub) = page
                    .channels
                    .snapshot
                    .subscriptions
                    .iter_mut()
                    .find(|s| s.view.repository_id == id)
                {
                    sub.view.auto_update = state;
                }
                page.channel_success("ch.toastAutoUpdate", &[("state", &label)]);
            },
        );
    }

    fn set_channel_update(&mut self, id: u64, snapshot: ChannelUpdateSnapshot) {
        if let Some(sub) = self
            .channels
            .snapshot
            .subscriptions
            .iter_mut()
            .find(|s| s.view.repository_id == id)
        {
            sub.update_snapshot = Some(snapshot);
        }
    }

    pub fn run_channels_check_update(&mut self, id: u64, cx: &PageCx) {
        self.channel_job(
            cx,
            Action("check"),
            move |b| b.check_update(id),
            move |page, snapshot, _| {
                page.reload_channels_snapshot();
                toast(
                    ctf(
                        page.locale,
                        "ch.toastChecked",
                        &[("status", &snapshot.status)],
                    ),
                    ToastTone::Info,
                );
                page.set_channel_update(id, snapshot);
            },
        );
    }

    pub fn run_channels_apply_update(&mut self, id: u64, cx: &PageCx) {
        let Some(subscription) = self
            .channels
            .snapshot
            .subscriptions
            .iter()
            .find(|s| s.view.repository_id == id)
        else {
            toast(ct(self.locale, "ch.notSubscribedHint"), ToastTone::Info);
            return;
        };
        if subscription.view.read_only || subscription.view.remote_state.status == "revoked" {
            return;
        }
        let Some(snapshot) = subscription.update_snapshot.as_ref() else {
            return;
        };
        let inputs = match apply_update_resolutions(id, snapshot, &self.channels.resolutions) {
            Ok(inputs) => inputs,
            Err(key) => {
                self.channels.error_message = Some(ct(self.locale, key));
                cx.notify();
                return;
            }
        };
        let target = snapshot.target.clone();
        self.channel_job(
            cx,
            Action("apply"),
            move |b| b.apply_update(id, &target, &inputs),
            move |page, outcome, cx| {
                page.skills_changed(cx);
                page.set_channel_update(id, outcome.snapshot);
                page.channel_success(
                    "ch.toastApplied",
                    &[("count", &outcome.applied_skill_ids.len().to_string())],
                );
            },
        );
    }

    pub fn run_channels_open_review_modal(&mut self, repository_id: u64, cx: &PageCx) {
        self.channels.review_data = None;
        self.channels.review_selected.clear();
        self.channels.modal = Some(ActiveModal::Review { repository_id });
        self.channel_job(
            cx,
            Preview,
            move |b| b.review_channel(repository_id),
            |page, data, _| {
                page.channels.review_selected = initial_review_selection(&data);
                page.channels.review_data = Some(data);
            },
        );
    }

    pub fn run_channels_confirm_subscribe(&mut self, cx: &PageCx) {
        let Some(ActiveModal::Review { repository_id }) = self.channels.modal else {
            return;
        };
        let Some(review) = &self.channels.review_data else {
            return;
        };
        let selected = selected_review_ids(review, &self.channels.review_selected);
        let target = review.target.clone();
        self.channel_job(
            cx,
            Commit,
            move |b| b.subscribe_channel(repository_id, &target, &selected),
            |page, target, cx| {
                page.channels.close_modal();
                page.skills_changed(cx);
                page.channel_success("ch.toastSubscribed", &[("tag", &target.tag_name)]);
            },
        );
    }

    pub fn run_channels_open_rollback_modal(
        &mut self,
        repository_id: u64,
        skill_id: &str,
        cx: &PageCx,
    ) {
        self.channels.modal = Some(ActiveModal::Rollback {
            repository_id,
            skill_id: skill_id.into(),
        });
        self.channels.rollback_targets.clear();
        self.channels.rollback_revision = None;
        self.channels.rollback_divergence = "none".into();
        let skill = skill_id.to_owned();
        self.channel_job(
            cx,
            Preview,
            move |b| b.list_rollback_targets(repository_id, &skill),
            |page, targets, _| {
                page.channels.rollback_revision = targets.first().map(|t| t.target.revision);
                page.channels.rollback_targets = targets;
            },
        );
    }

    pub fn run_channels_confirm_rollback(&mut self, cx: &PageCx) {
        let Some(ActiveModal::Rollback {
            repository_id,
            skill_id,
        }) = self.channels.modal.clone()
        else {
            return;
        };
        let Some(target) = self
            .channels
            .rollback_targets
            .iter()
            .find(|t| Some(t.target.revision) == self.channels.rollback_revision)
            .map(|t| t.target.clone())
        else {
            return;
        };
        let resolution = match self.channels.rollback_divergence.as_str() {
            "discard" => Some(DivergenceChoice::Discard),
            "preserve" => Some(DivergenceChoice::Preserve {
                local_name: format!("{skill_id}.local"),
            }),
            _ => None,
        };
        self.channel_job(
            cx,
            Commit,
            move |b| b.rollback_skill(repository_id, &skill_id, &target, resolution),
            |page, result, cx| {
                page.channels.close_modal();
                page.skills_changed(cx);
                page.channel_success(
                    "ch.toastRolledBack",
                    &[
                        ("skill", &result.pin.skill_id),
                        ("tag", &result.pin.target.tag_name),
                    ],
                );
            },
        );
    }

    pub fn run_channels_install_skill(&mut self, id: u64, skill_id: &str, cx: &PageCx) {
        let skill = skill_id.to_owned();
        self.channel_job(
            cx,
            Action("install"),
            move |b| {
                b.install_channel_skill(id, &skill)
                    .map(|snapshot| (skill, snapshot))
            },
            move |page, (skill, snapshot), cx| {
                page.skills_changed(cx);
                page.set_channel_update(id, snapshot);
                page.channel_success("ch.toastInstalledSkill", &[("skill", &skill)]);
            },
        );
    }

    pub fn run_channels_resume_following_skill(
        &mut self,
        id: u64,
        skill_id: &str,
        cx: &PageCx,
    ) {
        let skill = skill_id.to_owned();
        self.channel_job(
            cx,
            Action("unpin"),
            move |b| {
                b.resume_following_skill(id, &skill)
                    .map(|snapshot| (skill, snapshot))
            },
            move |page, (skill, snapshot), cx| {
                page.skills_changed(cx);
                page.set_channel_update(id, snapshot);
                page.channel_success("ch.toastUnpinned", &[("skill", &skill)]);
            },
        );
    }

    pub fn run_channels_uninstall_removed_skill(
        &mut self,
        id: u64,
        skill_id: &str,
        revoked: bool,
        cx: &PageCx,
    ) {
        let skill = skill_id.to_owned();
        self.channel_job(
            cx,
            Action("uninstall"),
            move |b| {
                b.uninstall_removed_skill(id, &skill, revoked)
                    .map(|()| skill)
            },
            |page, skill, cx| {
                page.skills_changed(cx);
                page.channel_success("ch.toastRemovedUninstalled", &[("skill", &skill)]);
            },
        );
    }

    pub fn run_channels_confirm_convert_local(&mut self, cx: &PageCx) {
        let Some(ActiveModal::ConvertLocal {
            repository_id,
            skill_id,
            revoked,
        }) = self.channels.modal.clone()
        else {
            return;
        };
        let local = self.channels.convert_local_name.trim().to_owned();
        if local.is_empty() {
            return;
        }
        self.channel_job(
            cx,
            Commit,
            move |b| {
                b.convert_removed_skill_to_local(repository_id, &skill_id, &local, revoked)
                    .map(|name| (skill_id, name.unwrap_or(local)))
            },
            |page, (skill, name), cx| {
                page.channels.close_modal();
                page.skills_changed(cx);
                page.channel_success(
                    "ch.toastConvertedLocal",
                    &[("skill", &skill), ("local", &name)],
                );
            },
        );
    }

    pub fn run_channels_confirm_export(&mut self, cx: &PageCx) {
        let Some(ActiveModal::ExportMarketplace { repository_id }) = self.channels.modal else {
            return;
        };
        let dir = self.channels.export_out_dir.trim().to_owned();
        if dir.is_empty() {
            return;
        }
        self.channel_job(
            cx,
            Commit,
            move |b| b.export_marketplace(repository_id, &dir),
            |page, export, _| {
                page.channels.close_modal();
                page.channel_success(
                    "ch.toastExported",
                    &[
                        ("count", &export.plugin_names.len().to_string()),
                        ("root", &export.root),
                    ],
                );
            },
        );
    }
}
/// 页面自己的 preview session id。
fn new_channel_session_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::SeqCst);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("channels-{stamp:x}-{count:x}")
}

/// Kit 壳 `workspace.rs` 的 `open_channels` 的页面侧：把技能页切到共享频道范围并
/// 刷新一次（`channels_connected` / `channels_auth_expired` 由产品入口和 GitHub
/// 登录维护，Kit 的壳在这里从自己的侧栏摘要覆写一次，nsh 的入口归页面自己）。
pub(crate) fn open_channels_scope(page: &mut MySkillsPage, cx: &PageCx) {
    use crate::pages::my_skills::filters::MySkillsScope;
    page.state.set_scope(MySkillsScope::Channels);
    if page.channels_bridge.is_some() {
        page.run_channels_refresh(cx);
    }
    cx.notify();
}
