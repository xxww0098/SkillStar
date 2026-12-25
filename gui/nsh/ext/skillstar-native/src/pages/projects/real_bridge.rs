//! Projects 页的真实域桥：把 [ProjectsBridge] 接到 ss-skills 的项目域 API。
//!
//! 注册表 / 名册 /
//! Hub 技能名走 `ss_skills::projects` 与 `ss_skills::agents` / `installer`，
//! 可选的项目技能 MCP 计划走 `ss_app::project_skill_approval`。错误文本沿用
//! anyhow 的 `{err:#}` 链（与旧 facade 一致）。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use ss_skills::projects as domain;

use crate::pages::projects::bridge::{ProjectsBridge, SaveAndSyncResult, SkillsListSnapshot};
use crate::pages::projects::model::{
    AgentProfileRecord, CopyRecord, CopyStateTag, CopyStatusSnapshot, DeployMode,
    PendingPlanOperation, PendingProjectSkillPlan, PlanAction, PlanApprovalSource, ProjectEntry,
    ProjectPlanApprovalRecord, RegistrySnapshot,
};
use crate::pages::projects::view::ProjectsPage;

/// 真实桥：直接调 ss-skills 的项目域。
pub struct RealProjectsBridge;

/// 给 `ShellView::new_bootstrapped` 的 projects 页装上的真实桥。
pub fn real_bridge() -> Rc<dyn ProjectsBridge> {
    Rc::new(RealProjectsBridge)
}

/// 给一个 `ProjectsPage` 装上真实项目域桥。
///
/// `ShellView::new_bootstrapped` 在 `page.update(cx, |page, cx| { ... })` 里调：
/// `crate::pages::projects::real_bridge::install_projects_bridge(page);`
pub fn install_projects_bridge(page: &mut ProjectsPage) {
    page.set_bridge(real_bridge());
}

/// 注册表快照（list_projects + list_profile_specs + installed_names）。
/// [RealProjectsBridge::registry] 在后台加载项目、智能体与已安装技能。
pub fn registry_snapshot() -> RegistrySnapshot {
    let projects = domain::list_projects().iter().map(project_entry).collect();
    let profiles = profile_records();
    let mut hub_skills = ss_skills::installer::installed_names();
    hub_skills.sort();
    RegistrySnapshot {
        projects,
        profiles,
        hub_skills,
    }
}

/// `ss_skills::agents::list_profile_specs()` 的项目页投影。
pub fn profile_records() -> Vec<AgentProfileRecord> {
    ss_skills::agents::list_profile_specs()
        .iter()
        .map(agent_profile_record)
        .collect()
}

fn project_entry(entry: &domain::ProjectEntry) -> ProjectEntry {
    ProjectEntry {
        name: entry.name.clone(),
        path: entry.path.clone(),
        created_at: entry.created_at.clone(),
    }
}

fn agent_profile_record(profile: &ss_skills::agents::AgentProfile) -> AgentProfileRecord {
    AgentProfileRecord {
        id: profile.id.clone(),
        display_name: profile.display_name.clone(),
        icon: Some(profile.icon.clone()),
        project_skills_rel: profile.project_skills_rel.clone(),
        has_project_skills: profile.has_project_skills(),
        enabled: profile.enabled,
    }
}

/// `ProjectCopyState` → 页面 snake_case 标签。
fn copy_state_tag(state: domain::ProjectCopyState) -> CopyStateTag {
    match state {
        domain::ProjectCopyState::Current => CopyStateTag::Current,
        domain::ProjectCopyState::Stale => CopyStateTag::Stale,
        domain::ProjectCopyState::ProjectMissing => CopyStateTag::ProjectMissing,
        domain::ProjectCopyState::Missing => CopyStateTag::Missing,
        domain::ProjectCopyState::Modified => CopyStateTag::Modified,
        domain::ProjectCopyState::Unmanaged => CopyStateTag::Unmanaged,
        domain::ProjectCopyState::SourceMissing => CopyStateTag::SourceMissing,
        domain::ProjectCopyState::ReadFailed => CopyStateTag::ReadFailed,
        domain::ProjectCopyState::BrokenLink => CopyStateTag::BrokenLink,
    }
}

fn deploy_mode(mode: domain::ProjectDeployMode) -> DeployMode {
    match mode {
        domain::ProjectDeployMode::Symlink => DeployMode::Symlink,
        domain::ProjectDeployMode::Copy => DeployMode::Copy,
    }
}

fn domain_deploy_mode(mode: DeployMode) -> domain::ProjectDeployMode {
    match mode {
        DeployMode::Symlink => domain::ProjectDeployMode::Symlink,
        DeployMode::Copy => domain::ProjectDeployMode::Copy,
    }
}

fn skills_list_snapshot(list: &domain::SkillsList) -> SkillsListSnapshot {
    SkillsListSnapshot {
        agents: list
            .agents
            .iter()
            .map(|(agent, skills)| (agent.clone(), skills.clone()))
            .collect(),
        deploy_modes: list
            .deploy_modes
            .iter()
            .map(|(relative, mode)| (relative.clone(), deploy_mode(*mode)))
            .collect(),
    }
}

fn copy_record(record: &domain::ProjectCopyRecord) -> CopyRecord {
    CopyRecord {
        project_name: record.project_name().to_string(),
        relative_path: record.relative_path().to_string(),
        skill_name: record.skill_name().to_string(),
        state: copy_state_tag(record.state()),
        detail: record.detail().map(str::to_string),
    }
}

fn copy_status_snapshot(snapshot: &domain::ProjectCopySnapshot) -> CopyStatusSnapshot {
    CopyStatusSnapshot {
        project: project_entry(&snapshot.project),
        agents: snapshot
            .skills_list
            .agents
            .iter()
            .map(|(agent, skills)| (agent.clone(), skills.clone()))
            .collect(),
        deploy_modes: snapshot
            .skills_list
            .deploy_modes
            .iter()
            .map(|(relative, mode)| (relative.clone(), deploy_mode(*mode)))
            .collect(),
        copies: snapshot.copies.iter().map(copy_record).collect(),
        rules: snapshot.rules.clone(),
    }
}

fn plan_action(action: ss_app::project_skill_approval::PlanAction) -> PlanAction {
    match action {
        ss_app::project_skill_approval::PlanAction::Create => PlanAction::Create,
        ss_app::project_skill_approval::PlanAction::Already => PlanAction::Already,
    }
}

fn approval_source(source: ss_app::project_skill_approval::ApprovalSource) -> PlanApprovalSource {
    match source {
        ss_app::project_skill_approval::ApprovalSource::Skillstar => PlanApprovalSource::Skillstar,
        ss_app::project_skill_approval::ApprovalSource::Elicitation => {
            PlanApprovalSource::Elicitation
        }
    }
}

fn pending_project_skill_plan(
    plan: &ss_app::project_skill_approval::PendingProjectSkillPlan,
) -> PendingProjectSkillPlan {
    PendingProjectSkillPlan {
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        canonical_root: plan.canonical_root.clone(),
        is_registered: plan.is_registered,
        owner: plan.owner.clone(),
        affected_agents: plan.affected_agents.clone(),
        operations: plan
            .operations
            .iter()
            .map(|operation| PendingPlanOperation {
                name: operation.name.clone(),
                action: plan_action(operation.action),
                skill_path: operation.skill_path.clone(),
            })
            .collect(),
        expires_at: plan.expires_at.to_rfc3339(),
        approved: plan.approved,
        approval_source: plan.approval_source.map(approval_source),
    }
}

fn approval_record(
    record: &ss_app::project_skill_approval::ApprovalRecord,
) -> ProjectPlanApprovalRecord {
    ProjectPlanApprovalRecord {
        plan_id: record.plan_id.clone(),
        plan_hash: record.plan_hash.clone(),
        source: approval_source(record.source),
        recorded_at: record.recorded_at.to_rfc3339(),
    }
}

impl ProjectsBridge for RealProjectsBridge {
    fn worker(&self) -> Option<Box<dyn ProjectsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn registry(&self) -> Result<RegistrySnapshot, String> {
        Ok(registry_snapshot())
    }

    fn profiles(&self) -> Result<Vec<AgentProfileRecord>, String> {
        Ok(profile_records())
    }

    fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String> {
        // 缺失降级为空表（旧 facade skills_list_job 的 unwrap_or_default）。
        Ok(skills_list_snapshot(
            &domain::load_skills_list(project).unwrap_or_default(),
        ))
    }

    fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String> {
        let snapshot =
            domain::inspect_project_copy_status(project).map_err(|error| format!("{error:#}"))?;
        Ok(copy_status_snapshot(&snapshot))
    }

    fn save_and_sync(
        &self,
        path: &str,
        agents: &BTreeMap<String, Vec<String>>,
        deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String> {
        let agents: HashMap<String, Vec<String>> = agents
            .iter()
            .map(|(agent, skills)| (agent.clone(), skills.clone()))
            .collect();
        let deploy_modes: HashMap<String, domain::ProjectDeployMode> = deploy_modes
            .iter()
            .map(|(relative, mode)| (relative.clone(), domain_deploy_mode(*mode)))
            .collect();
        let (_, count) = domain::save_and_sync(path, agents, deploy_modes)
            .map_err(|error| format!("{error:#}"))?;
        Ok(SaveAndSyncResult {
            count: count as usize,
        })
    }

    fn retry_copies(&self, project: &str) -> Result<Vec<CopyRecord>, String> {
        let records =
            domain::retry_project_copies(project).map_err(|error| format!("{error:#}"))?;
        Ok(records.iter().map(copy_record).collect())
    }

    fn forget_copy(&self, project: &str, rel: &str, skill: &str) -> Result<(), String> {
        domain::forget_project_copy(project, rel, skill).map_err(|error| format!("{error:#}"))
    }

    fn register(&self, path: &str) -> Result<ProjectEntry, String> {
        domain::register_project(path)
            .map(|entry| project_entry(&entry))
            .map_err(|error| format!("{error:#}"))
    }

    fn update_path(&self, name: &str, path: &str) -> Result<(), String> {
        domain::update_project_path(name, path)
            .map(|_| ())
            .map_err(|error| format!("{error:#}"))
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        domain::remove_project(name).map_err(|error| format!("{error:#}"))
    }

    fn pending_project_skill_plan(&self, project_root: &str) -> Option<PendingProjectSkillPlan> {
        // 根目录已移动或失效时收起计划，路径修复由副本状态提示。
        ss_app::project_skill_approval::pending_project_skill_plan(Path::new(project_root))
            .ok()
            .flatten()
            .as_ref()
            .map(pending_project_skill_plan)
    }

    fn approve_project_skill_plan(
        &self,
        plan_id: &str,
        plan_hash: &str,
    ) -> Option<Result<ProjectPlanApprovalRecord, String>> {
        Some(
            ss_app::project_skill_approval::approve_project_skill_plan(plan_id, plan_hash)
                .map(|record| approval_record(&record))
                .map_err(|error| format!("{error:#}")),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_state_tags_cover_every_domain_state() {
        let states = [
            (domain::ProjectCopyState::Current, CopyStateTag::Current),
            (domain::ProjectCopyState::Stale, CopyStateTag::Stale),
            (
                domain::ProjectCopyState::ProjectMissing,
                CopyStateTag::ProjectMissing,
            ),
            (domain::ProjectCopyState::Missing, CopyStateTag::Missing),
            (domain::ProjectCopyState::Modified, CopyStateTag::Modified),
            (domain::ProjectCopyState::Unmanaged, CopyStateTag::Unmanaged),
            (
                domain::ProjectCopyState::SourceMissing,
                CopyStateTag::SourceMissing,
            ),
            (
                domain::ProjectCopyState::ReadFailed,
                CopyStateTag::ReadFailed,
            ),
            (
                domain::ProjectCopyState::BrokenLink,
                CopyStateTag::BrokenLink,
            ),
        ];
        for (domain_state, tag) in states {
            assert_eq!(copy_state_tag(domain_state), tag);
            assert_eq!(CopyStateTag::parse(tag.as_str()), Some(tag));
        }
    }

    #[test]
    fn deploy_modes_round_trip_through_the_domain_enum() {
        assert_eq!(
            deploy_mode(domain::ProjectDeployMode::Symlink),
            DeployMode::Symlink
        );
        assert_eq!(
            deploy_mode(domain::ProjectDeployMode::Copy),
            DeployMode::Copy
        );
        assert_eq!(
            domain_deploy_mode(DeployMode::Symlink),
            domain::ProjectDeployMode::Symlink
        );
        assert_eq!(
            domain_deploy_mode(DeployMode::Copy),
            domain::ProjectDeployMode::Copy
        );
    }

    #[test]
    fn skills_list_snapshot_maps_agents_and_modes() {
        let list = domain::SkillsList {
            agents: HashMap::from([("codex".to_string(), vec!["demo".to_string()])]),
            deploy_modes: HashMap::from([(
                ".agents/skills".to_string(),
                domain::ProjectDeployMode::Copy,
            )]),
            updated_at: String::new(),
        };
        let snapshot = skills_list_snapshot(&list);
        assert_eq!(
            snapshot.agents.get("codex"),
            Some(&vec!["demo".to_string()])
        );
        assert_eq!(
            snapshot.deploy_modes.get(".agents/skills"),
            Some(&DeployMode::Copy)
        );
    }

    #[test]
    fn pending_plan_maps_operations_actions_and_approval_source() {
        let expires_at = chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let plan = ss_app::project_skill_approval::PendingProjectSkillPlan {
            plan_id: "p1".into(),
            plan_hash: "h1".into(),
            canonical_root: "/w/alpha".into(),
            is_registered: true,
            owner: "codex".into(),
            affected_agents: vec!["codex".into()],
            operations: vec![ss_app::project_skill_approval::PendingPlanOperation {
                name: "demo".into(),
                action: ss_app::project_skill_approval::PlanAction::Create,
                skill_path: ".agents/skills/demo".into(),
            }],
            expires_at,
            approved: false,
            approval_source: Some(ss_app::project_skill_approval::ApprovalSource::Elicitation),
        };
        let mapped = pending_project_skill_plan(&plan);
        assert_eq!(mapped.plan_id, "p1");
        assert_eq!(mapped.expires_at, "2026-01-01T00:00:00+00:00");
        assert_eq!(mapped.operations.len(), 1);
        assert_eq!(mapped.operations[0].action, PlanAction::Create);
        assert_eq!(
            mapped.approval_source,
            Some(PlanApprovalSource::Elicitation)
        );
        assert!(mapped.is_registered);
    }

    #[test]
    fn approval_record_maps_source_and_timestamp() {
        let recorded_at = chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let record = ss_app::project_skill_approval::ApprovalRecord {
            plan_id: "p1".into(),
            plan_hash: "h1".into(),
            source: ss_app::project_skill_approval::ApprovalSource::Skillstar,
            recorded_at,
        };
        let mapped = approval_record(&record);
        assert_eq!(mapped.plan_id, "p1");
        assert_eq!(mapped.source, PlanApprovalSource::Skillstar);
        assert_eq!(mapped.recorded_at, "2026-01-01T00:00:00+00:00");
    }
}
