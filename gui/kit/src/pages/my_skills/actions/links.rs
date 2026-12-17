//! 技能卡和详情共用的乐观部署操作。
use super::*;
use crate::events::{ToastAction, ToastRequest, ToastTone, publish_toast_request, toast};
use crate::pages::my_skills::detail_drawer_actions::{
    TOGGLE_SKIP_REPLACE_KEY, ToggleSkipPresentation, has_pending_for_skill, pending_key, save_id,
    toggle_skip_presentation,
};
use crate::save_status::{SAVED_MS, SaveStatusStore};
use gpui_kit::Task;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct LinkSaves {
    pub pending: BTreeSet<String>,
    pub marks: SaveStatusStore,
    pub retry_targets: BTreeMap<String, bool>,
    timers: BTreeMap<String, Task<()>>,
}

impl LinkSaves {
    pub fn busy(&self, name: &str) -> bool {
        has_pending_for_skill(&self.pending, name)
    }
}

#[derive(Clone)]
struct Change {
    skill: String,
    agent: String,
    display: String,
    original: Vec<String>,
}

impl Change {
    // 快照可能包含 ID 或显示名。仅还原当前 agent，保留同一技能上其他操作的结果。
    fn begin(skill: &mut SkillRecord, agent: &str, display: &str, enable: bool) -> Self {
        let mut original = Vec::new();
        skill.agent_links.retain(|link| {
            if link == agent || link == display {
                original.push(link.clone());
                false
            } else {
                true
            }
        });
        if enable {
            skill.agent_links.push(display.to_owned());
        }
        Self {
            skill: skill.name.clone(),
            agent: agent.to_owned(),
            display: display.to_owned(),
            original,
        }
    }

    fn rollback(&self, page: &mut MySkillsPage) {
        if let Some(row) = page.state.skills.iter_mut().find(|s| s.name == self.skill) {
            row.agent_links
                .retain(|link| link != &self.agent && link != &self.display);
            row.agent_links.extend(self.original.iter().cloned());
        }
    }

    fn warn(
        &self,
        outcome: &ToggleOutcome,
        message: String,
        page: &MySkillsPage,
        cx: &Context<MySkillsPage>,
    ) {
        let (label, take_over) = match toggle_skip_presentation(page.locale, outcome, true) {
            ToggleSkipPresentation::WarningOnly => {
                toast(message, ToastTone::Warning);
                return;
            }
            ToggleSkipPresentation::TakeOver { label } => (label, true),
            ToggleSkipPresentation::ResolveInDrawer { label } => (label, false),
        };
        let view = cx.weak_entity();
        let target = self.clone();
        let run = Rc::new(move |cx: &mut gpui_kit::App| {
            let Some(view) = view.upgrade() else {
                return;
            };
            view.update(cx, |page, cx| {
                if !page.state.skills.iter().any(|s| s.name == target.skill) {
                    return;
                }
                if page.state.selected_skill.as_deref() != Some(&target.skill) {
                    page.state.open_detail(&target.skill);
                    page.inspect_drawer(cx);
                }
                if take_over {
                    page.recover_deployment(
                        &target.skill,
                        &target.agent,
                        &target.display,
                        RecoveryAction::TakeOver,
                        cx,
                    );
                }
                cx.notify();
            });
        });
        publish_toast_request(ToastRequest {
            tone: ToastTone::Warning,
            message,
            replace_key: Some(TOGGLE_SKIP_REPLACE_KEY.into()),
            pinned: true,
            action: Some(ToastAction { label, run }),
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        });
    }
}

impl MySkillsPage {
    pub fn run_toggle_agent_link(
        &mut self,
        name: &str,
        agent: &str,
        display: &str,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        let key = pending_key(name, agent);
        if self.state.busy.is_some() || self.links.pending.contains(&key) {
            return;
        }
        let Some(skill) = self.state.skills.iter_mut().find(|s| s.name == name) else {
            return;
        };
        let change = Change::begin(skill, agent, display, enable);
        if self.actions.is_none() {
            cx.notify();
            return;
        }
        self.links.pending.insert(key.clone());
        let id = save_id(name, agent);
        self.links.timers.remove(&id);
        self.links.retry_targets.remove(&id);
        self.links.marks.begin_save(&id);
        let target = change.clone();
        self.dispatch_action(
            cx,
            move |actions| actions.toggle_skill_agent(&target.skill, &target.agent, enable),
            move |page, result, cx| {
                page.links.pending.remove(&key);
                match result {
                    Ok(ToggleOutcome::Applied) => page.mark_link_saved(id, cx),
                    Ok(
                        ref outcome @ ToggleOutcome::Skipped {
                            ref code, ref path, ..
                        },
                    ) => {
                        change.rollback(page);
                        let message = toggle_skip_message(page.locale, &change.skill, code, path);
                        page.links.marks.fail_save(&id, &message, true);
                        page.links.retry_targets.insert(id, enable);
                        change.warn(outcome, message, page, cx);
                    }
                    Err(error) => {
                        change.rollback(page);
                        let message = format!("{}: {error}", t(page.locale, "common.failed"));
                        page.links.marks.fail_save(&id, &message, true);
                        page.links.retry_targets.insert(id, enable);
                        toast(message, ToastTone::Error);
                    }
                }
                page.after_link_change(cx);
            },
        );
    }

    pub(super) fn mark_link_saved(&mut self, id: String, cx: &mut Context<Self>) {
        self.links.retry_targets.remove(&id);
        self.links.marks.finish_save(&id);
        let key = id.clone();
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(SAVED_MS))
                .await;
            // 关闭窗口后无需再清理界面标记。
            view.update(cx, |page, cx| {
                page.links.marks.expire_saved(&key);
                page.links.timers.remove(&key);
                cx.notify();
            })
            .ok();
        });
        self.links.timers.insert(id, task);
    }

    fn after_link_change(&mut self, cx: &mut Context<Self>) {
        if self
            .actions
            .as_ref()
            .is_some_and(|actions| actions.worker().is_some())
        {
            self.reload_after_import(cx);
        } else {
            self.inspect_drawer(cx);
        }
        cx.notify();
    }

    pub fn run_master_agent_toggle(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.state.busy.is_some() || self.links.busy(name) {
            return;
        }
        let profiles = self.state.targetable_profiles();
        let Some(skill) = self.state.skills.iter_mut().find(|s| s.name == name) else {
            return;
        };
        let pairs: Vec<_> = profiles
            .iter()
            .map(|agent| {
                (
                    agent.id.clone(),
                    profile_is_linked(&agent.id, &agent.display_name, &skill.agent_links),
                )
            })
            .collect();
        let Some(enable) = master_switch_enable(&pairs) else {
            return;
        };
        let ids = master_switch_agent_ids(&pairs, enable);
        let changes: Vec<_> = profiles
            .iter()
            .filter(|a| ids.contains(&a.id))
            .map(|agent| Change::begin(skill, &agent.id, &agent.display_name, enable))
            .collect();
        if self.actions.is_none() || changes.is_empty() {
            cx.notify();
            return;
        }
        for id in &ids {
            self.links.pending.insert(pending_key(name, id));
        }
        let skill = name.to_owned();
        self.dispatch_action(
            cx,
            move |actions| actions.set_skill_agent_links(&skill, &ids, enable),
            move |page, result, cx| {
                for change in &changes {
                    page.links
                        .pending
                        .remove(&pending_key(&change.skill, &change.agent));
                }
                match result {
                    Ok(report) => {
                        if let Some(message) = batch_link_notice(page.locale, &report) {
                            toast(message, ToastTone::Warning);
                        }
                        if report.failed + report.skipped + report.canonical > 0 {
                            // 汇总计数无法标出具体失败行，交给真实快照核对。
                            for change in &changes {
                                change.rollback(page);
                            }
                            page.reload_after_import(cx);
                            return;
                        }
                        for change in &changes {
                            let id = save_id(&change.skill, &change.agent);
                            if page.links.marks.has_retry(&id) {
                                page.mark_link_saved(id, cx);
                            }
                        }
                    }
                    Err(error) => {
                        for change in &changes {
                            change.rollback(page);
                        }
                        toast(
                            format!("{}: {error}", t(page.locale, "common.failed")),
                            ToastTone::Warning,
                        );
                    }
                }
                page.after_link_change(cx);
            },
        );
    }
}
