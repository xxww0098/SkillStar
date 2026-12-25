//! 部署方式与暂停/解链按目录记账。共享同一个目录的智能体看到同一份在飞状态，
//! 错误恢复也一起。结构与方法照 Kit 的 `actions/agents.rs`；页面句柄是 nsh 的
//! [`Cx`]，文件作业经 [`super::file_job`]。

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::events::{ToastAction, ToastRequest, ToastTone, publish_toast_request, toast};
use crate::i18n::{t, tf};
use crate::pages::settings::agent_connections_state::{
    AgentFilter, AgentProfileDto, ManagedStateDto, NoticeTone, has_global_skills,
    managed_target_key_of, notice_from_report, visible_agent_rows,
};
use crate::pages::settings::bridge::{LinkCommand, ModeChange};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::view::{PageCx, SettingsPage};

pub(crate) fn key(profile: &AgentProfileDto) -> String {
    if has_global_skills(profile) {
        managed_target_key_of(&profile.global_skills_dir)
    } else {
        format!("agent:{}", profile.id)
    }
}

#[derive(Default)]
pub(crate) struct AgentLoads {
    pub(crate) live: bool,
    pub(crate) loading: bool,
    active: bool,
    serial: u64,
    reads: BTreeMap<String, u64>,
    errors: BTreeMap<String, String>,
}

impl AgentLoads {
    pub(in crate::pages::settings) fn reading(&self, dir: &str) -> bool {
        self.reads.contains_key(dir)
    }
    pub(in crate::pages::settings) fn error(&self, dir: &str) -> Option<&str> {
        self.errors.get(dir).map(String::as_str)
    }
    /// 注册表的这一轮读到了没有（进分区置位、离开复位、回包仍保持）。
    /// 生产路径读 `reading()`/`error()`；这条断言谓词只有无头用例用。
    #[allow(
        dead_code,
        reason = "用例断言「重试把读带到完成」的谓词；生产路径走 reading()/error()"
    )]
    pub(in crate::pages::settings) fn loaded(&self) -> bool {
        self.active && !self.loading
    }

    fn start(&mut self, dir: &str) -> u64 {
        self.serial = self.serial.wrapping_add(1);
        self.reads.insert(dir.to_owned(), self.serial);
        self.serial
    }

    fn accept(&mut self, dir: &str, serial: u64) -> bool {
        if self.reads.get(dir) != Some(&serial) {
            return false;
        }
        self.reads.remove(dir);
        true
    }
}

fn targets(profiles: &[AgentProfileDto], expanded: Option<&str>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    profiles
        .iter()
        .filter(|profile| {
            (profile.enabled && has_global_skills(profile) || expanded == Some(&profile.id))
                && seen.insert(key(profile))
        })
        .map(|p| p.id.clone())
        .collect()
}

impl SettingsPage {
    pub(crate) fn sync_agent_panel(&mut self, visible: bool, cx: &PageCx) {
        if !self.agent_loads.live {
            return;
        }
        if !visible {
            self.agent_loads.active = false;
            self.agent_loads.reads.clear();
            return;
        }
        if self.agent_loads.active
            || self.agent_loads.loading
            || self.state.deploy_pending
            || !self.state.links_pending.is_empty()
        {
            return;
        }
        self.agent_loads.active = true;
        self.agent_loads.loading = true;
        let revision = self.agent_revision;
        super::file_job(
            self,
            cx,
            |_| Ok(super::super::real_data::load_agent_registry()),
            move |page, result, cx| {
                page.agent_loads.loading = false;
                if !page.agent_loads.active
                    || page.agent_revision != revision
                    || page.state.deploy_pending
                    || !page.state.links_pending.is_empty()
                {
                    page.agent_loads.active = false;
                    return;
                }
                let (profiles, modes) = match result {
                    Ok(value) => value,
                    Err(err) => {
                        toast(err, ToastTone::Error);
                        return;
                    }
                };
                page.state.agent_profiles = profiles;
                page.state.default_deploy_mode = modes.default_mode;
                page.state.agent_overrides = modes.overrides;
                page.state.disallow_junction = modes.disallow_junction;
                page.state.deploy_mode_available = true;
                page.state.expanded_agent = page
                    .state
                    .expanded_agent
                    .take()
                    .filter(|id| page.state.agent_profiles.iter().any(|p| &p.id == id));
                page.agent_loads.errors.clear();
                page.state.managed_states.clear();
                page.state.linked_skills.clear();
                page.agent_loads.reads.clear();
                page.preload_links(cx);
            },
        );
    }

    fn preload_links(&mut self, cx: &PageCx) {
        let ids = targets(
            &self.state.agent_profiles,
            self.state.expanded_agent.as_deref(),
        );
        for id in ids {
            self.inspect_links(&id, true, cx);
        }
    }

    fn apply_links(&mut self, dir: String, state: ManagedStateDto) {
        self.agent_loads.errors.remove(&dir);
        for profile in &mut self.state.agent_profiles {
            if key(profile) == dir {
                profile.synced_count = state.active_skill_names.len() as f64;
                self.state
                    .linked_skills
                    .insert(profile.id.clone(), state.active_skill_names.clone());
            }
        }
        self.state.managed_states.insert(dir, state);
    }

    fn inspect_links(&mut self, id: &str, preload: bool, cx: &PageCx) {
        let Some(profile) = self.state.agent_profiles.iter().find(|p| p.id == id) else {
            return;
        };
        let dir = key(profile);
        if self.bridge.is_none()
            || self.state.deploy_pending
            || self.state.links_pending.contains(&dir)
            || self.agent_loads.reading(&dir)
        {
            return;
        }
        let global = has_global_skills(profile);
        let serial = self.agent_loads.start(&dir);
        let id = id.to_owned();
        super::file_job(
            self,
            cx,
            move |b| b.links(&id, global, LinkCommand::Inspect),
            move |page, result, _cx| {
                if !page.agent_loads.accept(&dir, serial) {
                    return;
                }
                match result {
                    Ok(links) => page.apply_links(dir, links.snapshot),
                    Err(error) => {
                        page.agent_loads.errors.insert(dir.clone(), error.clone());
                        // 展开区保留故障原因与重试入口，折叠时才另发提示。
                        if page.state.expanded_agent.as_ref().is_some_and(|id| {
                            page.state
                                .agent_profiles
                                .iter()
                                .any(|p| &p.id == id && key(p) == dir)
                        }) {
                            return;
                        }
                        let tone = if preload {
                            ToastTone::Error
                        } else {
                            ToastTone::Warning
                        };
                        let message = stf(
                            page.locale,
                            "settings.agentLinksReadFailed",
                            &[("error", &error)],
                        );
                        publish_toast_request(ToastRequest {
                            tone,
                            message,
                            pinned: false,
                            replace_key: Some(format!("managed-read-{dir}")),
                            action: None,
                            ttl_ms: Some(5000),
                            kind: None,
                            pending: None,
                            undo: false,
                        });
                    }
                }
            },
        );
    }

    fn begin_agent_write(&mut self, dir: &str) -> bool {
        if self.state.deploy_pending || !self.state.links_pending.insert(dir.to_owned()) {
            return false;
        }
        self.agent_loads.reads.remove(dir);
        true
    }

    fn agent_result(&self, dir: &str, tone: ToastTone, message: String, open_path: Option<String>) {
        publish_toast_request(ToastRequest {
            tone,
            message,
            pinned: open_path.is_some(),
            replace_key: Some(format!("managed-result-{dir}")),
            action: open_path.map(|path| ToastAction {
                label: t(self.locale, "skillToggle.openOccupiedFolder").to_owned(),
                run: Rc::new(move || super::reveal_path(&path)),
            }),
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        });
    }

    fn follow_toggled_agent(&mut self, id: &str) {
        let (rows, hidden) = visible_agent_rows(
            &self.state.agent_profiles,
            &self.state.agent_query,
            self.state.agent_filter,
            self.state.show_all_agents,
        );
        if rows.iter().any(|p| p.id == id) {
            return;
        }
        if hidden > 0 && self.state.agent_filter == AgentFilter::All {
            self.state.show_all_agents = true;
        } else {
            self.focus_agent_search = true;
        }
    }

    pub(crate) fn toggle_agent_enabled(&mut self, id: &str, keyboard: bool, cx: &PageCx) {
        let Some(profile) = self.state.agent_profiles.iter_mut().find(|p| p.id == id) else {
            return;
        };
        if self.bridge.is_none() {
            profile.enabled = !profile.enabled;
            if keyboard {
                self.follow_toggled_agent(id);
            }
            self.touch_agents();
            cx.notify();
            return;
        }
        let dir = key(profile);
        let global = has_global_skills(profile);
        if !self.begin_agent_write(&dir) {
            return;
        }
        let agent = id.to_owned();
        let target = agent.clone();
        super::file_job(
            self,
            cx,
            move |b| b.toggle_profile(&target),
            move |page, result, cx| {
                page.state.links_pending.remove(&dir);
                match result {
                    Ok(enabled) => {
                        if let Some(profile) =
                            page.state.agent_profiles.iter_mut().find(|p| p.id == agent)
                        {
                            profile.enabled = enabled;
                            if keyboard {
                                page.follow_toggled_agent(&agent);
                            }
                        }
                        page.touch_agents();
                    }
                    Err(error) => page.agent_result(
                        &dir,
                        ToastTone::Error,
                        format!("{} · {error}", t(page.locale, "settings.toggleFailed")),
                        None,
                    ),
                }
                if global {
                    page.inspect_links(&agent, false, cx);
                }
            },
        );
    }

    pub(crate) fn expand_agent(&mut self, id: &str, cx: &PageCx) {
        if self.state.expanded_agent.as_deref() == Some(id) {
            self.state.expanded_agent = None;
        } else {
            self.state.expanded_agent = Some(id.into());
            self.inspect_links(id, false, cx);
        }
        cx.notify();
    }

    pub(crate) fn change_links(&mut self, id: &str, command: LinkCommand, cx: &PageCx) {
        let Some(profile) = self.state.agent_profiles.iter().find(|p| p.id == id) else {
            return;
        };
        let dir = key(profile);
        let global = has_global_skills(profile);
        if command == LinkCommand::Toggle && (!global || !profile.enabled) {
            return;
        }
        let name = profile.display_name.clone();
        let error_key = match &command {
            LinkCommand::Inspect => return self.inspect_links(id, false, cx),
            LinkCommand::Toggle => "settings.managedSkillsOperationFailed",
            LinkCommand::Unlink(_) => "settings.unlinkFailed",
            LinkCommand::UnlinkAll => "settings.unlinkAllFromAgentFailed",
        };
        if self.bridge.is_none()
            || self.agent_loads.reading(&dir)
            || self.agent_loads.error(&dir).is_some()
            || !self.begin_agent_write(&dir)
        {
            return;
        }
        let agent = id.to_owned();
        let target = agent.clone();
        super::file_job(
            self,
            cx,
            move |b| b.links(&target, global, command),
            move |page, result, cx| {
                page.state.links_pending.remove(&dir);
                let result = match result {
                    Ok(value) => value,
                    Err(error) => {
                        page.agent_result(
                            &dir,
                            ToastTone::Error,
                            format!("{} · {error}", t(page.locale, error_key)),
                            None,
                        );
                        page.inspect_links(&agent, false, cx);
                        return;
                    }
                };
                page.apply_links(dir.clone(), result.snapshot);
                page.touch_agents();
                if let Some(removed) = result.removed {
                    let msg = if removed == 0 {
                        t(page.locale, "settings.unlinkAllFromAgentNone").to_owned()
                    } else {
                        tf(
                            page.locale,
                            "settings.unlinkAllFromAgentDone",
                            &[("count", &removed.to_string()), ("name", &name)],
                        )
                    };
                    page.agent_result(&dir, ToastTone::Success, msg, None);
                }
                if let Some(report) = result.report {
                    let notice = notice_from_report(page.locale, &name, &report);
                    let tone = match notice.tone {
                        NoticeTone::Success => ToastTone::Success,
                        NoticeTone::Warning => ToastTone::Warning,
                        NoticeTone::Error => ToastTone::Error,
                    };
                    page.agent_result(&dir, tone, notice.text, notice.open_path);
                    page.inspect_links(&agent, false, cx);
                }
            },
        );
    }

    fn remember_mode(&mut self, change: ModeChange) {
        match change {
            ModeChange::Default(mode) => self.state.default_deploy_mode = mode,
            ModeChange::Override(id, Some(mode)) => {
                self.state.agent_overrides.insert(id, mode);
            }
            ModeChange::Override(id, None) => {
                self.state.agent_overrides.remove(&id);
            }
        }
    }

    pub(crate) fn change_mode(&mut self, change: ModeChange, cx: &PageCx) {
        if self.state.deploy_pending || !self.state.links_pending.is_empty() {
            return;
        }
        if self.bridge.is_none() {
            self.remember_mode(change);
            cx.notify();
            return;
        }
        self.state.deploy_pending = true;
        self.agent_loads.reads.clear();
        let selected = change.clone();
        super::file_job(
            self,
            cx,
            move |b| b.deploy(&change),
            move |page, result, cx| {
                page.state.deploy_pending = false;
                match result {
                    Ok(report) => {
                        page.remember_mode(selected);
                        page.touch_agents();
                        let skipped = report.skipped_modified.len() + report.skipped_foreign.len();
                        let key = if skipped > 0 {
                            "settings.deployModeUpdatedWithSkipped"
                        } else {
                            "settings.deployModeUpdated"
                        };
                        let mut message = stf(
                            page.locale,
                            key,
                            &[
                                ("updated", &report.updated.to_string()),
                                ("skipped", &skipped.to_string()),
                            ],
                        );
                        let tone = if !report.failures.is_empty() {
                            message.push('\n');
                            message.push_str(&report.failures.join("\n"));
                            ToastTone::Error
                        } else if skipped > 0 {
                            ToastTone::Warning
                        } else {
                            ToastTone::Success
                        };
                        toast(message, tone);
                        if page.agent_loads.live {
                            page.agent_loads.active = false;
                        } else {
                            page.preload_links(cx);
                        }
                    }
                    Err(error) => {
                        page.preload_links(cx);
                        toast(
                            format!(
                                "{} · {error}",
                                st(page.locale, "settings.deployModeSaveFailed")
                            ),
                            ToastTone::Error,
                        )
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, dir: &str, enabled: bool) -> AgentProfileDto {
        AgentProfileDto {
            id: id.into(),
            global_skills_dir: dir.into(),
            enabled,
            ..Default::default()
        }
    }

    #[test]
    fn shared_targets_read_once_and_update_disabled_peers() {
        let mut page = SettingsPage::default();
        page.state.agent_profiles = vec![
            agent("offline", "/skills/", false),
            agent("first", "/skills", true),
            agent("second", r"\skills", true),
            agent("project", "", true),
            agent("other", "/other", false),
        ];
        assert_eq!(targets(&page.state.agent_profiles, None), ["first"]);
        assert_eq!(
            targets(&page.state.agent_profiles, Some("other")),
            ["first", "other"]
        );
        page.apply_links(
            "/skills".into(),
            ManagedStateDto {
                active_skill_names: vec!["linked".into()],
                suspended_skill_names: vec!["waiting".into()],
            },
        );
        for p in &page.state.agent_profiles[..3] {
            assert_eq!(p.synced_count, 1.);
            assert_eq!(page.state.linked_skills[&p.id], ["linked"]);
        }
        assert_eq!(page.state.linked_skills.len(), 3);
    }

    #[test]
    fn early_inspection_cannot_replace_a_newer_read_or_a_write() {
        let mut page = SettingsPage::default();
        let early = page.agent_loads.start("/a");
        let other = page.agent_loads.start("/b");
        let latest = page.agent_loads.start("/a");
        assert!(!page.agent_loads.accept("/a", early));
        assert!(page.agent_loads.accept("/a", latest));
        let before_write = page.agent_loads.start("/a");
        assert!(page.begin_agent_write("/a"));
        assert!(!page.begin_agent_write("/a"));
        assert!(!page.agent_loads.accept("/a", before_write));
        assert!(page.agent_loads.accept("/b", other));
    }
}
