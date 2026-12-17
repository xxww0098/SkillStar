//! Map the same-directory journal and deployment reports to settings actions.
use crate::pages::settings::agent_connections_state::*;
use ss_skills::{agents, deployment, workflows::agent_managed_skills as managed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkCommand {
    Inspect,
    Toggle,
    Unlink(String),
    UnlinkAll,
}

#[derive(Default)]
pub struct LinkResult {
    pub snapshot: ManagedStateDto,
    pub report: Option<ManagedReportDto>,
    pub removed: Option<u32>,
}

fn snapshot(state: managed::AgentManagedSkillsState) -> ManagedStateDto {
    ManagedStateDto {
        active_skill_names: state.active_skill_names,
        suspended_skill_names: state.suspended_skill_names,
    }
}

pub(super) fn links(id: &str, global: bool, command: LinkCommand) -> anyhow::Result<LinkResult> {
    let mut removed = None;
    match command {
        LinkCommand::Inspect => {}
        LinkCommand::Unlink(name) => deployment::unlink_skill_from_agent(&name, id)?,
        LinkCommand::UnlinkAll => removed = Some(deployment::unlink_all_skills_from_agent(id)?),
        LinkCommand::Toggle => {
            let report = managed::toggle_agent_managed_skills(id)?;
            let state = snapshot(report.state);
            return Ok(LinkResult {
                snapshot: state.clone(),
                removed,
                report: Some(ManagedReportDto {
                    action: match report.action {
                        managed::AgentManagedSkillsAction::Paused => ManagedAction::Paused,
                        managed::AgentManagedSkillsAction::Restored => ManagedAction::Restored,
                    },
                    state,
                    succeeded: report.succeeded,
                    skipped: report
                        .skipped
                        .into_iter()
                        .map(|item| ManagedSkipDto {
                            skill_name: item.skill_name,
                            code: item.code,
                            path: item.path,
                            reason: item.reason,
                        })
                        .collect(),
                    failed: report
                        .failed
                        .into_iter()
                        .map(|item| ManagedFailureDto {
                            skill_name: item.skill_name,
                            error: item.error,
                        })
                        .collect(),
                }),
            });
        }
    }
    let state = if global {
        snapshot(managed::get_agent_managed_skills_state(id)?)
    } else {
        ManagedStateDto {
            active_skill_names: deployment::list_linked_skills(id)?,
            ..Default::default()
        }
    };
    Ok(LinkResult {
        snapshot: state,
        removed,
        report: None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeChange {
    Default(DeployMode),
    Override(String, Option<DeployMode>),
}

pub(super) fn deploy(change: &ModeChange) -> anyhow::Result<deployment::ReconcileModeReport> {
    let convert = |mode| match mode {
        DeployMode::Copy => agents::AgentDeployMode::Copy,
        DeployMode::Symlink => agents::AgentDeployMode::Symlink,
    };
    let _guard =
        ss_skills::skill_update::try_acquire_update_transaction_lock(std::time::Duration::ZERO)?;
    let id = match change {
        ModeChange::Default(mode) => {
            agents::set_default_deploy_mode(convert(*mode))?;
            None
        }
        ModeChange::Override(id, mode) => {
            agents::set_agent_deploy_mode_override(id, mode.map(convert))?;
            Some(id.as_str())
        }
    };
    // The preference has already been saved. Report a reconcile failure as a
    // deployment failure without reverting the displayed preference.
    Ok(
        match deployment::reconcile_deployments_for_mode_change(id) {
            Ok(report) => report,
            Err(error) => deployment::ReconcileModeReport {
                failures: vec![format!("{error:#}")],
                ..Default::default()
            },
        },
    )
}
