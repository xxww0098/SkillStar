//! 项目名册、技能关联和项目页的展示模型。

use std::collections::BTreeMap;

/// snake_case 状态标签。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CopyStateTag {
    Current,
    Stale,
    ProjectMissing,
    Missing,
    Modified,
    Unmanaged,
    SourceMissing,
    ReadFailed,
    BrokenLink,
}

impl CopyStateTag {
    pub const ALL: [CopyStateTag; 9] = [
        CopyStateTag::Current,
        CopyStateTag::Stale,
        CopyStateTag::ProjectMissing,
        CopyStateTag::Missing,
        CopyStateTag::Modified,
        CopyStateTag::Unmanaged,
        CopyStateTag::SourceMissing,
        CopyStateTag::ReadFailed,
        CopyStateTag::BrokenLink,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            CopyStateTag::Current => "current",
            CopyStateTag::Stale => "stale",
            CopyStateTag::ProjectMissing => "project_missing",
            CopyStateTag::Missing => "missing",
            CopyStateTag::Modified => "modified",
            CopyStateTag::Unmanaged => "unmanaged",
            CopyStateTag::SourceMissing => "source_missing",
            CopyStateTag::ReadFailed => "read_failed",
            CopyStateTag::BrokenLink => "broken_link",
        }
    }

    pub fn parse(tag: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == tag)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeployMode {
    Symlink,
    Copy,
}

impl DeployMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            DeployMode::Symlink => "symlink",
            DeployMode::Copy => "copy",
        }
    }
}

/// `projects.json` 的一行（types.rs `ProjectEntry`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectEntry {
    pub name: String,
    pub path: String,
    pub created_at: String,
}

/// `agents::AgentProfile` 的项目页投影（detail.rs:190 只消费这几列）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentProfileRecord {
    pub id: String,
    pub display_name: String,
    pub icon: Option<String>,
    pub project_skills_rel: String,
    pub has_project_skills: bool,
    pub enabled: bool,
}

/// 一条持久化部署记录（types.rs `ProjectCopyRecord`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyRecord {
    pub project_name: String,
    pub relative_path: String,
    pub skill_name: String,
    /// snake_case 状态标签，映射 `projects.copyState*` 文案。
    pub state: CopyStateTag,
    pub detail: Option<String>,
}

/// 计划操作是新建还是已存在。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanAction {
    Create,
    Already,
}

/// 项目技能计划的审批来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanApprovalSource {
    Skillstar,
    Elicitation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingPlanOperation {
    pub name: String,
    pub action: PlanAction,
    pub skill_path: String,
}

/// 未过期、未应用的 MCP 计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingProjectSkillPlan {
    pub plan_id: String,
    pub plan_hash: String,
    pub canonical_root: String,
    pub is_registered: bool,
    pub owner: String,
    pub affected_agents: Vec<String>,
    pub operations: Vec<PendingPlanOperation>,
    pub expires_at: String,
    pub approved: bool,
    pub approval_source: Option<PlanApprovalSource>,
}

/// 项目技能计划的审批记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectPlanApprovalRecord {
    pub plan_id: String,
    pub plan_hash: String,
    pub source: PlanApprovalSource,
    pub recorded_at: String,
}

/// 注册表 + agent 名册 + Hub 技能名。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub projects: Vec<ProjectEntry>,
    pub profiles: Vec<AgentProfileRecord>,
    pub hub_skills: Vec<String>,
}

/// 同一项目锁下观测到的配置与部署事实。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyStatusSnapshot {
    pub project: ProjectEntry,
    pub agents: BTreeMap<String, Vec<String>>,
    pub deploy_modes: BTreeMap<String, DeployMode>,
    pub copies: Vec<CopyRecord>,
    pub rules: Vec<String>,
}

/// `upkeep.rs` 的 state_key：状态标签 → `projects.copyState*` 文案键。
pub fn copy_state_key(state: CopyStateTag) -> &'static str {
    match state {
        CopyStateTag::Current => "projects.copyStateCurrent",
        CopyStateTag::Stale => "projects.copyStateStale",
        CopyStateTag::ProjectMissing => "projects.copyStateProjectMissing",
        CopyStateTag::Missing => "projects.copyStateMissing",
        CopyStateTag::Modified => "projects.copyStateModified",
        CopyStateTag::Unmanaged => "projects.copyStateUnmanaged",
        CopyStateTag::SourceMissing => "projects.copyStateSourceMissing",
        CopyStateTag::ReadFailed => "projects.copyStateReadFailed",
        CopyStateTag::BrokenLink => "projects.copyStateBrokenLink",
    }
}

/// `{relativePath}/{skillName}` 里非 [-A-Za-z0-9_] 换
/// `-`，去掉前导 `-`。
pub fn record_slug(record: &CopyRecord) -> String {
    let raw = format!("{}/{}", record.relative_path, record.skill_name);
    let mut slug: String = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    while slug.starts_with('-') {
        slug.remove(0);
    }
    slug
}

/// 启用且支持项目技能的 agent。
pub fn visible_agents(profiles: &[AgentProfileRecord]) -> Vec<&AgentProfileRecord> {
    profiles
        .iter()
        .filter(|profile| profile.has_project_skills && profile.enabled)
        .collect()
}

/// 名字或路径包含 query（不分大小写）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn filtered_projects<'a>(projects: &'a [ProjectEntry], query: &str) -> Vec<&'a ProjectEntry> {
    matching_indices(projects, query)
        .map(|index| &projects[index])
        .collect()
}

pub(super) fn matching_indices<'a>(
    projects: &'a [ProjectEntry],
    query: &str,
) -> impl Iterator<Item = usize> + 'a {
    let query = query.trim().to_lowercase();
    projects.iter().enumerate().filter_map(move |(i, project)| {
        (query.is_empty()
            || project.name.to_lowercase().contains(&query)
            || project.path.to_lowercase().contains(&query))
        .then_some(i)
    })
}

/// 统计状态尚未同步的副本。
pub fn pending_copy_count(records: &[CopyRecord]) -> usize {
    records
        .iter()
        .filter(|record| record.state != CopyStateTag::Current)
        .count()
}

/// 只有 missing / broken_link 算部署缺口。
pub fn needs_deploy(records: &[CopyRecord]) -> bool {
    records.iter().any(|record| {
        matches!(
            record.state,
            CopyStateTag::Missing | CopyStateTag::BrokenLink
        )
    })
}

/// dirty 或部署缺口。
pub fn can_apply(dirty: bool, records: &[CopyRecord]) -> bool {
    dirty || needs_deploy(records)
}

pub fn mutation_blocked(busy: bool, dirty: bool) -> bool {
    busy || dirty
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(state: CopyStateTag) -> CopyRecord {
        CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state,
            detail: None,
        }
    }

    #[test]
    fn record_slug_sanitises_path_and_skill_name() {
        let record = CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state: CopyStateTag::Current,
            detail: None,
        };
        assert_eq!(record_slug(&record), "agents-skills-demo");
    }

    #[test]
    fn copy_state_tags_map_onto_the_copy_state_keys() {
        assert_eq!(
            copy_state_key(CopyStateTag::Current),
            "projects.copyStateCurrent"
        );
        assert_eq!(
            copy_state_key(CopyStateTag::ProjectMissing),
            "projects.copyStateProjectMissing"
        );
        assert_eq!(
            copy_state_key(CopyStateTag::BrokenLink),
            "projects.copyStateBrokenLink"
        );
        assert_eq!(
            copy_state_key(CopyStateTag::SourceMissing),
            "projects.copyStateSourceMissing"
        );
    }

    #[test]
    fn every_tag_round_trips_through_parse() {
        for tag in CopyStateTag::ALL {
            assert_eq!(CopyStateTag::parse(tag.as_str()), Some(tag));
        }
        assert_eq!(CopyStateTag::parse("nope"), None);
    }

    #[test]
    fn needs_deploy_counts_only_missing_and_broken_link_and_can_apply_adds_dirty() {
        let records: Vec<CopyRecord> = [
            CopyStateTag::Current,
            CopyStateTag::Stale,
            CopyStateTag::Modified,
        ]
        .into_iter()
        .map(record)
        .collect();
        assert!(!needs_deploy(&records));
        assert!(!can_apply(false, &records));
        assert!(can_apply(true, &records));

        let missing = vec![record(CopyStateTag::Current), record(CopyStateTag::Missing)];
        assert!(needs_deploy(&missing));
        assert!(can_apply(false, &missing));

        let broken = vec![
            record(CopyStateTag::Current),
            record(CopyStateTag::BrokenLink),
        ];
        assert!(needs_deploy(&broken));
        assert!(!can_apply(false, &[]));
    }

    #[test]
    fn pending_copy_count_skips_current() {
        let records = vec![
            record(CopyStateTag::Current),
            record(CopyStateTag::Stale),
            record(CopyStateTag::Missing),
        ];
        assert_eq!(pending_copy_count(&records), 2);
        assert_eq!(pending_copy_count(&[]), 0);
    }

    #[test]
    fn filtered_projects_matches_name_or_path_and_ignores_case() {
        let projects = vec![
            ProjectEntry {
                name: "Alpha".into(),
                path: "/work/alpha".into(),
                created_at: String::new(),
            },
            ProjectEntry {
                name: "Beta".into(),
                path: "/work/gamma".into(),
                created_at: String::new(),
            },
        ];
        assert_eq!(filtered_projects(&projects, "").len(), 2);
        assert_eq!(filtered_projects(&projects, "  ").len(), 2);
        assert_eq!(filtered_projects(&projects, "ALPHA").len(), 1);
        assert_eq!(filtered_projects(&projects, "gamma").len(), 1);
        assert_eq!(filtered_projects(&projects, "zzz").len(), 0);
    }

    #[test]
    fn visible_agents_needs_project_skills_and_enabled() {
        let profile = |id: &str, has: bool, enabled: bool| AgentProfileRecord {
            id: id.into(),
            display_name: id.into(),
            icon: None,
            project_skills_rel: ".agents/skills".into(),
            has_project_skills: has,
            enabled,
        };
        let profiles = vec![
            profile("a", true, true),
            profile("b", true, false),
            profile("c", false, true),
        ];
        let visible: Vec<&str> = visible_agents(&profiles)
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(visible, vec!["a"]);
    }

    #[test]
    fn mutation_blocked_is_busy_or_dirty() {
        assert!(!mutation_blocked(false, false));
        assert!(mutation_blocked(true, false));
        assert!(mutation_blocked(false, true));
    }
}
