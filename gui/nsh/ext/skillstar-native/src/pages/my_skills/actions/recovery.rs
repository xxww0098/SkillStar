//! Read-only diagnostics run independently of writes. A write always rechecks
//! ownership inside ss-skills under the update transaction lock.
use super::*;
use crate::events::{ToastTone, toast};
use crate::pages::my_skills::{
    detail_drawer_actions::{
        DrawerExtrasDto, DrawerSiblingSkill, ModifiedAgentCopyDto, UnmanagedAgentEntryDto,
    },
    extras_strings::{et, etf},
    view::PageCx,
};
use ss_skills::deployment;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
    TakeOver,
    AdoptDirectory,
    AdoptCopy,
    OverwriteCopy,
}

impl RecoveryAction {
    fn success(self, backup: bool) -> &'static str {
        match self {
            Self::TakeOver if backup => "mySkills.takeOverDoneWithBackup",
            Self::TakeOver => "mySkills.takeOverDone",
            Self::AdoptDirectory => "mySkills.adoptUnmanagedDone",
            Self::AdoptCopy => "mySkills.adoptCopyDone",
            Self::OverwriteCopy => "mySkills.overwriteCopyDone",
        }
    }
    fn failure(self) -> &'static str {
        match self {
            Self::TakeOver => "mySkills.takeOverFailed",
            Self::AdoptDirectory => "mySkills.adoptUnmanagedFailed",
            Self::AdoptCopy => "mySkills.adoptCopyFailed",
            Self::OverwriteCopy => "mySkills.overwriteCopyFailed",
        }
    }
}

pub(super) fn inspect(skill: &str) -> DrawerExtrasDto {
    DrawerExtrasDto {
        called: ss_skills::library::called_name(skill),
        beside_skills: ss_skills::update_state::beside_skills(skill)
            .into_iter()
            .map(|s| DrawerSiblingSkill {
                name: s.name,
                source: s.source,
                folder_path: s.folder_path,
            })
            .collect(),
        modified_copies: deployment::inspect_modified_agent_copies(Some(skill))
            .into_iter()
            .map(|c| ModifiedAgentCopyDto {
                skill_name: c.skill_name,
                agent_id: c.agent_id,
                agent_display_name: c.agent_name,
                target_dir: c.path,
            })
            .collect(),
        unmanaged_entries: deployment::inspect_unmanaged_agent_entries(Some(skill))
            .into_iter()
            .map(|c| UnmanagedAgentEntryDto {
                skill_name: c.skill_name,
                agent_id: c.agent_id,
                agent_display_name: c.agent_name,
                target_dir: c.path,
                is_symlink: c.is_symlink,
                can_adopt_to_hub: c.can_adopt_to_hub,
            })
            .collect(),
    }
}

pub(super) fn recover(
    skill: &str,
    agent: &str,
    action: RecoveryAction,
) -> Result<Option<String>, String> {
    let _guard =
        ss_skills::skill_update::try_acquire_update_transaction_lock(std::time::Duration::ZERO)
            .map_err(|err| format!("{err:#}"))?;
    match action {
        RecoveryAction::TakeOver => deployment::take_over_unmanaged_agent_entry(skill, agent)
            .map(|entry| entry.map(|b| b.id)),
        RecoveryAction::AdoptDirectory => {
            deployment::adopt_unmanaged_agent_entry(skill, agent).map(|()| None)
        }
        RecoveryAction::AdoptCopy => deployment::take_agent_copy_edits(skill, agent).map(|()| None),
        RecoveryAction::OverwriteCopy => {
            deployment::overwrite_agent_copy_with_backup(skill, agent).map(|entry| Some(entry.id))
        }
    }
    .map_err(|err| format!("{err:#}"))
}

impl MySkillsPage {
    pub(crate) fn inspect_drawer(&mut self, cx: &PageCx) {
        self.drawer_epoch = self.drawer_epoch.wrapping_add(1);
        let Some(name) = self.state.selected_skill.clone() else {
            self.drawer_extras = DrawerExtrasDto::default();
            self.drawer_extras_skill = None;
            return;
        };
        if self.drawer_extras_skill.as_deref() != Some(name.as_str()) {
            self.drawer_extras = DrawerExtrasDto::default();
            self.drawer_extras_skill = None;
        }
        let Some(actions) = self.actions.clone() else {
            return;
        };
        let epoch = self.drawer_epoch;
        let target = name.clone();
        let finish = move |page: &mut Self,
                           result: Result<DrawerExtrasDto, String>,
                           cx: &PageCx| {
            if page.drawer_epoch != epoch
                || page.state.selected_skill.as_deref() != Some(target.as_str())
            {
                return;
            }
            match result {
                Ok(extras) => {
                    let changed = page.drawer_extras != extras;
                    page.drawer_extras = extras;
                    page.drawer_extras_skill = Some(target);
                    if changed {
                        cx.notify();
                    }
                }
                Err(error) => {
                    toast(error, ToastTone::Error);
                    cx.notify();
                }
            }
        };
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(cx, move || Ok(worker.inspect_drawer(&name)), finish);
        } else {
            finish(self, Ok(actions.inspect_drawer(&name)), cx);
        }
    }

    pub(crate) fn recover_deployment(
        &mut self,
        skill: &str,
        agent: &str,
        display: &str,
        action: RecoveryAction,
        cx: &PageCx,
    ) {
        if self.state.busy.is_some()
            || self.links.busy(skill)
            || self.state.selected_skill.as_deref() != Some(skill)
        {
            return;
        }
        let Some(actions) = self.actions.clone() else {
            return;
        };
        self.state.busy = Some(format!("recover:{skill}:{agent}"));
        let save_id = super::super::detail_drawer_actions::save_id(skill, agent);
        let label = if display.is_empty() { agent } else { display }.to_owned();
        let finish = move |page: &mut Self,
                           result: Result<Option<String>, String>,
                           cx: &PageCx| {
            page.state.busy = None;
            match result {
                Ok(backup) => {
                    if page.links.marks.has_retry(&save_id) {
                        page.mark_link_saved(save_id, cx);
                    }
                    let key = action.success(backup.is_some());
                    toast(
                        etf(
                            page.locale,
                            key,
                            &[
                                ("agent", &label),
                                ("id", backup.as_deref().unwrap_or_default()),
                            ],
                        ),
                        ToastTone::Success,
                    );
                    page.notify_library_change(cx);
                }
                Err(error) => {
                    toast(
                        format!("{}: {error}", et(page.locale, action.failure())),
                        ToastTone::Error,
                    );
                    page.inspect_drawer(cx);
                }
            }
            cx.notify();
        };
        if let Some(worker) = actions.worker() {
            let (name, id) = (skill.to_owned(), agent.to_owned());
            crate::domain_task::run(
                cx,
                move || worker.recover_deployment(&name, &id, action),
                finish,
            );
        } else {
            finish(self, actions.recover_deployment(skill, agent, action), cx);
        }
    }
}
