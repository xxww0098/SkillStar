//! Local skills actions. Update checks and installations use a worker so the UI thread
//! can keep rendering the current library while a repository is being fetched.
mod links;
pub use links::LinkSaves;
mod recovery;
pub(crate) mod update_jobs;
use super::detail_drawer_actions::DrawerExtrasDto;
pub use recovery::RecoveryAction;

use std::rc::Rc;


use crate::i18n::{t, tf};
use crate::pages::my_skills::detail_drawer_actions::ToggleOutcome;
use crate::pages::my_skills::detail_facts::{
    AgentLinkReport, batch_link_notice, master_switch_agent_ids, master_switch_enable,
    profile_is_linked, toggle_skip_message,
};
use crate::pages::my_skills::filters::SkillRecord;
use crate::pages::my_skills::updates::{
    IdentityChange, NamedEntry, NoticeTone, UpdateFailure, UpdateReport, UpdateResult,
    report_notification,
};
use crate::pages::my_skills::view::{MySkillsPage, PageCx};

/// `batch_link_skills_to_agent_with_report` 的 skipped 项（页面侧形状）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchLinkSkipped {
    pub skill: String,
    pub code: String,
    pub path: String,
}

/// 选择条「链接到 agent」的回包。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchLinkReport {
    pub linked: u32,
    pub skipped: Vec<BatchLinkSkipped>,
}

pub trait MySkillsActions {
    fn worker(&self) -> Option<Box<dyn MySkillsActions + Send>> {
        None
    }
    fn inspect_drawer(&self, skill: &str) -> DrawerExtrasDto;
    fn recover_deployment(
        &self,
        skill: &str,
        agent: &str,
        action: RecoveryAction,
    ) -> Result<Option<String>, String>;
    /// 抽屉卸载：`ss_skills::skill_install::uninstall_skill`。
    fn uninstall_skill(&self, name: &str) -> Result<(), String>;

    /// 批量卸载：逐名 `uninstall_skill`，失败行 `name: err` 汇总。
    fn uninstall_skills(&self, names: &[String]) -> Result<(), String>;

    /// 抽屉单 agent 开关：`ss_skills::deployment::toggle_skill_for_agent`。
    fn toggle_skill_agent(
        &self,
        skill_name: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<ToggleOutcome, String>;

    /// 抽屉 master 开关：一表一事务的 `toggle_listed_agents` 形态，
    /// 返回 total / failed / skipped / canonical 四计数。
    fn set_skill_agent_links(
        &self,
        skill_name: &str,
        agent_ids: &[String],
        enable: bool,
    ) -> Result<AgentLinkReport, String>;

    /// 打开发起技能的目录：`ss_skills::content::open_skill_folder`。
    fn open_skill_folder(&self, name: &str) -> Result<(), String>;

    /// 顶部刷新并检查更新：`GitSkillFacade::refresh_skill_updates` → 可更新数。
    fn check_updates(&self) -> Result<usize, String>;

    /// 更新（单个/批量/全部）：`update_skills_notifying` → 页面 UpdateReport。
    fn update_skills(
        &self,
        names: &[String],
        settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<UpdateReport, String>;

    /// 选择条「链接到 agent」：`batch_link_skills_to_agent_with_report`。
    fn batch_link_to_agent(
        &self,
        names: &[String],
        agent_id: &str,
    ) -> Result<BatchLinkReport, String>;

    /// 选择条「取消全部链接」：逐名 `remove_skill_from_all_agents` → 移除数。
    fn unlink_from_all_agents(&self, names: &[String]) -> Result<usize, String>;

    /// 动作完成后重读已安装技能（页面的 refresh 位）。
    fn load_skills(&self) -> Result<Vec<SkillRecord>, String>;
}

/// 真实实现：直接调 ss-skills 的域接口。
pub struct RealMySkillsActions;

impl MySkillsActions for RealMySkillsActions {
    fn inspect_drawer(&self, skill: &str) -> DrawerExtrasDto {
        recovery::inspect(skill)
    }
    fn recover_deployment(
        &self,
        skill: &str,
        agent: &str,
        action: RecoveryAction,
    ) -> Result<Option<String>, String> {
        recovery::recover(skill, agent, action)
    }
    fn worker(&self) -> Option<Box<dyn MySkillsActions + Send>> {
        Some(Box::new(Self))
    }
    fn uninstall_skill(&self, name: &str) -> Result<(), String> {
        ss_skills::skill_install::uninstall_skill(name)
    }

    fn uninstall_skills(&self, names: &[String]) -> Result<(), String> {
        let mut failed: Vec<String> = Vec::new();
        for name in names {
            if let Err(error) = ss_skills::skill_install::uninstall_skill(name) {
                failed.push(format!("{name}: {error}"));
            }
        }
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed.join("\n"))
        }
    }

    fn toggle_skill_agent(
        &self,
        skill_name: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<ToggleOutcome, String> {
        let _guard =
            ss_skills::skill_update::try_acquire_update_transaction_lock(std::time::Duration::ZERO)
                .map_err(|e| format!("{e:#}"))?;
        match ss_skills::deployment::toggle_skill_for_agent(skill_name, agent_id, enable) {
            Ok(ss_skills::deployment::ToggleSkillOutcome::Applied) => Ok(ToggleOutcome::Applied),
            Ok(ss_skills::deployment::ToggleSkillOutcome::Skipped { code, path, reason }) => {
                Ok(ToggleOutcome::Skipped { code, path, reason })
            }
            Err(error) => Err(format!("{error:#}")),
        }
    }

    fn set_skill_agent_links(
        &self,
        skill_name: &str,
        agent_ids: &[String],
        enable: bool,
    ) -> Result<AgentLinkReport, String> {
        let _guard =
            ss_skills::skill_update::try_acquire_update_transaction_lock(std::time::Duration::ZERO)
                .map_err(|error| format!("{error:#}"))?;
        let total = agent_ids.len();
        let mut failed = 0usize;
        let mut skipped = 0usize;
        let mut canonical = 0usize;
        for agent_id in agent_ids {
            match ss_skills::deployment::toggle_skill_for_agent(skill_name, agent_id, enable) {
                Ok(ss_skills::deployment::ToggleSkillOutcome::Applied) => {}
                Ok(ss_skills::deployment::ToggleSkillOutcome::Skipped { code, .. })
                    if code == ss_skills::deployment::SKIP_CANONICAL_ROOT_AGENT =>
                {
                    canonical += 1;
                }
                Ok(ss_skills::deployment::ToggleSkillOutcome::Skipped { .. }) => skipped += 1,
                Err(_) => failed += 1,
            }
        }
        Ok(AgentLinkReport {
            total,
            failed,
            skipped,
            canonical,
        })
    }

    fn open_skill_folder(&self, name: &str) -> Result<(), String> {
        ss_skills::content::open_skill_folder(name).map_err(|error| format!("{error:#}"))
    }

    fn check_updates(&self) -> Result<usize, String> {
        let states = futures::executor::block_on(
            ss_skills::git_skill::GitSkillFacade::from_file_store().refresh_skill_updates(),
        )
        .map_err(|error| format!("{error:#}"))?;
        Ok(states.iter().filter(|state| state.update_available).count())
    }

    fn update_skills(
        &self,
        names: &[String],
        settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<UpdateReport, String> {
        let report = ss_skills::git_skill::GitSkillFacade::from_file_store()
            .update_skills_notifying(names, settled);
        Ok(map_update_report(&report))
    }

    fn batch_link_to_agent(
        &self,
        names: &[String],
        agent_id: &str,
    ) -> Result<BatchLinkReport, String> {
        let outcome =
            ss_skills::deployment::batch_link_skills_to_agent_with_report(names, agent_id)
                .map_err(|error| format!("{error:#}"))?;
        Ok(BatchLinkReport {
            linked: outcome.linked,
            skipped: outcome
                .skipped
                .into_iter()
                .map(|item| BatchLinkSkipped {
                    skill: item.skill_name,
                    code: item.code,
                    path: item.path,
                })
                .collect(),
        })
    }

    fn unlink_from_all_agents(&self, names: &[String]) -> Result<usize, String> {
        let mut failures: Vec<String> = Vec::new();
        let mut removed = 0usize;
        for name in names {
            match ss_skills::deployment::remove_skill_from_all_agents(name) {
                Ok(agents) => removed += agents.len(),
                Err(error) => failures.push(format!("{name}: {error:#}")),
            }
        }
        if failures.is_empty() {
            Ok(removed)
        } else {
            Err(failures.join("\n"))
        }
    }

    fn load_skills(&self) -> Result<Vec<SkillRecord>, String> {
        let state = crate::pages::my_skills::real_data::load_my_skills_state();
        match state.error {
            Some(error) => Err(error),
            None => Ok(state.skills),
        }
    }
}

/// 真实动作桥实例（产品入口用）。
pub fn real_actions() -> Rc<dyn MySkillsActions> {
    Rc::new(RealMySkillsActions)
}

/// `ShellView::new_bootstrapped` 的一行接线：给页面挂上真实动作桥。
pub fn wire_real_actions(page: &mut MySkillsPage) {
    page.set_actions(real_actions());
    page.set_residual_actions(crate::pages::my_skills::residual_actions::real_residual_actions());
    crate::pages::my_skills::channels_wiring::wire_channels(page);
    page.set_github_sign_in_bridge(
        crate::pages::my_skills::github_sign_in_view::real_github_sign_in_bridge(),
    );
    // 侧栏 GitHub 入口的桥（摘要 / 刷新 / 退出）；挂上的同时读一次摘要（Kit 的壳在
    // `new_bootstrapped` 里读）。
    page.set_github_bridge(Rc::new(
        crate::pages::my_skills::sidebar_github::RealSidebarGitHubBridge,
    ));
}

fn map_update_report(report: &ss_skills::skill_update::SkillUpdateReport) -> UpdateReport {
    UpdateReport {
        updated: report
            .updated
            .iter()
            .map(|result| UpdateResult {
                name: result.skill.name.clone(),
                agent_link_failures: result.agent_link_failures.clone(),
                projects_updated: result.projects_updated.clone(),
            })
            .collect(),
        failed: report
            .failed
            .iter()
            .map(|failure| UpdateFailure {
                name: failure.name.clone(),
                error: failure.error.clone(),
            })
            .collect(),
        skipped: report.skipped.clone(),
        channel_managed: report
            .channel_managed
            .iter()
            .map(|entry| NamedEntry {
                name: entry.name.clone(),
            })
            .collect(),
        identity_changed: report
            .identity_changed
            .iter()
            .map(|change| IdentityChange {
                name: change.name.clone(),
                upstream_name: change.upstream_name.clone(),
            })
            .collect(),
        not_updatable: report.not_updatable.clone(),
        projects_updated: report.projects_updated.clone(),
        project_failures: report.project_failures.clone(),
    }
}

fn notice_toast_tone(tone: NoticeTone) -> crate::events::ToastTone {
    match tone {
        NoticeTone::Success => crate::events::ToastTone::Success,
        NoticeTone::Warning => crate::events::ToastTone::Warning,
        NoticeTone::Error => crate::events::ToastTone::Error,
    }
}

impl MySkillsPage {
    /// 注入动作桥（测试用假桥；产品入口走 [`wire_real_actions`]）。
    pub fn set_actions(&mut self, actions: Rc<dyn MySkillsActions>) {
        self.actions = Some(actions);
    }

    fn dispatch_action<T: Send + 'static>(
        &mut self,
        cx: &PageCx,
        work: impl FnOnce(&dyn MySkillsActions) -> Result<T, String> + Send + 'static,
        apply: impl FnOnce(&mut Self, Result<T, String>, &PageCx) + 'static,
    ) {
        cx.notify();
        let Some(actions) = self.actions.clone() else {
            return;
        };
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), apply);
        } else {
            apply(self, work(actions.as_ref()), cx);
        }
    }

    pub(crate) fn reload_after_import(&mut self, cx: &PageCx) {
        self.library_epoch = self.library_epoch.wrapping_add(1);
        let epoch = self.library_epoch;
        // 仍有开关正在写入时，最后一个完成的操作会重新读快照。
        if !self.links.pending.is_empty() {
            return;
        }
        let finish = move |page: &mut Self,
                           result: Result<Vec<SkillRecord>, String>,
                           cx: &PageCx| {
            if page.library_epoch != epoch || !page.links.pending.is_empty() {
                return;
            }
            match result {
                Ok(skills) => {
                    page.state.retain_existing(&skills);
                    page.state.skills = skills;
                    page.state.error = None;
                    if std::mem::take(&mut page.check_after_reload) {
                        page.maybe_check_updates(cx);
                    }
                }
                Err(error) => crate::events::toast(error, crate::events::ToastTone::Error),
            }
            page.inspect_drawer(cx);
            cx.notify();
        };
        self.dispatch_action(cx, |actions| actions.load_skills(), finish);
    }

    pub fn run_uninstall_skill(&mut self, name: &str, cx: &PageCx) {
        if self.state.busy.is_some() || self.links.busy(name) {
            return;
        }
        self.state.busy = Some(format!("uninstall:{name}"));
        let target = name.to_owned();
        let skill = target.clone();
        self.dispatch_action(
            cx,
            move |actions| actions.uninstall_skill(&target),
            move |page, result, cx| {
                page.state.busy = None;
                match result {
                    Ok(()) => {
                        page.state.skills.retain(|row| row.name != skill);
                        page.state.selected_batch.remove(&skill);
                        if page.state.selected_skill.as_deref() == Some(skill.as_str()) {
                            page.state.selected_skill = None;
                            page.inspect_drawer(cx);
                        }
                        page.notify_library_change(cx);
                    }
                    Err(error) => crate::events::toast(
                        tf(
                            page.locale,
                            "mySkills.uninstallFailedReason",
                            &[("err", &error)],
                        ),
                        crate::events::ToastTone::Error,
                    ),
                }
            },
        );
    }

    pub(crate) fn notify_library_change(&mut self, cx: &PageCx) {
        // Kit 经壳的事件总线发 `SkillsChanged`，壳再回来补读；nsh 的壳只认页面，
        // 这条订阅由页面自己装（`view::subscribe_shell_events`，host 与测试同款）。
        cx.emit(crate::events::ShellEvent::SkillsChanged);
    }

    /// 抽屉打开目录按钮：调系统文件管理器打开技能目录。
    pub fn run_open_skill_folder(&mut self, name: &str, cx: &PageCx) {
        self.opened_folder = Some(name.to_string());
        if let Some(actions) = self.actions.clone()
            && let Err(error) = actions.open_skill_folder(name)
        {
            crate::events::toast(
                format!("{}: {error}", t(self.locale, "common.failed")),
                crate::events::ToastTone::Error,
            );
        }
        cx.notify();
    }

    pub fn run_update_all(&mut self, cx: &PageCx) {
        let names: Vec<String> = self
            .state
            .skills
            .iter()
            .filter(|skill| skill.update_available)
            .map(|skill| skill.name.clone())
            .collect();
        self.run_update_skills(names, "update_all".to_string(), cx);
    }

    /// 选择条「更新所选项」：选中的 update_available，token `batch_update`。
    pub fn run_batch_update_selected(&mut self, cx: &PageCx) {
        let names: Vec<String> = self
            .state
            .skills
            .iter()
            .filter(|skill| {
                self.state.selected_batch.contains(&skill.name) && skill.update_available
            })
            .map(|skill| skill.name.clone())
            .collect();
        self.run_update_skills(names, "batch_update".to_string(), cx);
    }

    pub fn run_batch_uninstall_selected(&mut self, cx: &PageCx) {
        let Some(names) = self.start_selection_job("batch_uninstall") else {
            return;
        };
        self.dispatch_action(
            cx,
            move |actions| actions.uninstall_skills(&names),
            |page, result, cx| {
                page.state.busy = None;
                if let Err(error) = result {
                    crate::events::toast(error, crate::events::ToastTone::Error);
                }
                // 即使部分卸载失败，也要用落盘结果更新仍被选中的技能。
                page.notify_library_change(cx);
            },
        );
    }

    fn start_selection_job(&mut self, token: &str) -> Option<Vec<String>> {
        if self.state.busy.is_some()
            || self.state.selected_batch.is_empty()
            || self
                .state
                .selected_batch
                .iter()
                .any(|name| self.links.busy(name))
        {
            return None;
        }
        self.state.link_menu_open = false;
        self.state.busy = Some(token.to_owned());
        Some(self.state.selected_batch.iter().cloned().collect())
    }

    pub fn run_batch_link_to_agent(&mut self, agent_id: &str, cx: &PageCx) {
        let Some(names) = self.start_selection_job("batch_link") else {
            return;
        };
        let id = agent_id.to_owned();
        let targets = names.clone();
        self.dispatch_action(
            cx,
            move |actions| actions.batch_link_to_agent(&targets, &id),
            move |page, result, cx| {
                if let Ok(report) = &result
                    && let Some((message, tone)) = batch_link_warning(page.locale, &names, report)
                {
                    crate::events::toast(message, tone);
                }
                page.finish_selection_links(&names, result.map(|_| ()), cx);
            },
        );
    }

    pub fn run_unlink_all(&mut self, cx: &PageCx) {
        let Some(names) = self.start_selection_job("batch_unlink") else {
            return;
        };
        let targets = names.clone();
        self.dispatch_action(
            cx,
            move |actions| actions.unlink_from_all_agents(&targets),
            move |page, result, cx| {
                page.finish_selection_links(&names, result.map(|_| ()), cx);
            },
        );
    }

    fn finish_selection_links(
        &mut self,
        names: &[String],
        result: Result<(), String>,
        cx: &PageCx,
    ) {
        self.state.busy = None;
        match result {
            Ok(()) => {
                for name in names {
                    self.state.selected_batch.remove(name);
                }
            }
            Err(error) => crate::events::toast(error, crate::events::ToastTone::Error),
        }
        self.reload_after_import(cx);
    }
}

fn batch_link_warning(
    locale: crate::i18n::Locale,
    names: &[String],
    report: &BatchLinkReport,
) -> Option<(String, crate::events::ToastTone)> {
    let conflicts: Vec<&BatchLinkSkipped> = report
        .skipped
        .iter()
        .filter(|item| item.code != "canonical_root_agent")
        .collect();
    if conflicts.len() == 1 {
        let item = conflicts[0];
        return Some((
            toggle_skip_message(locale, &item.skill, &item.code, &item.path),
            crate::events::ToastTone::Warning,
        ));
    }
    if conflicts.len() > 1 {
        return Some((
            tf(
                locale,
                "skillCards.batchTogglePartialSkipped",
                &[
                    ("skipped", &conflicts.len().to_string()),
                    ("total", &names.len().to_string()),
                ],
            ),
            crate::events::ToastTone::Warning,
        ));
    }
    if !names.is_empty() && report.skipped.len() == names.len() && report.linked == 0 {
        return Some((
            t(locale, "skillToggle.servedByCanonicalRoot").to_string(),
            crate::events::ToastTone::Warning,
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_update_report_maps_to_the_page_default_and_has_no_notice() {
        let report = map_update_report(&ss_skills::skill_update::SkillUpdateReport::default());
        assert_eq!(report, UpdateReport::default());
        assert!(report_notification(&report, crate::i18n::Locale::En).is_none());
    }

    #[test]
    fn batch_link_warning_prefers_a_single_conflict_message() {
        let names = vec!["alpha".to_string()];
        let report = BatchLinkReport {
            linked: 0,
            skipped: vec![BatchLinkSkipped {
                skill: "alpha".into(),
                code: "foreign_link".into(),
                path: "/x".into(),
            }],
        };
        let (message, _) = batch_link_warning(crate::i18n::Locale::En, &names, &report).unwrap();
        assert!(message.contains("alpha"));
    }
}
