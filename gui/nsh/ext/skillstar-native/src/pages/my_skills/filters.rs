//! 过滤、排序与来源排序。
//!
//! 语义逐行对齐 filters.rs：needs_attention、RFC3339 严格时间、码点序名称比较、
//! smart/updated/name 三种排序、skill_in_scope 的 query/source/repo/agent 判定。

use std::cmp::Ordering;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MySkillsScope {
    #[default]
    Local,
    Channels,
}

impl MySkillsScope {
#[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Channels => "channels",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortOption {
    #[default]
    Smart,
    Updated,
    Name,
}

impl SortOption {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Smart => "smart",
            Self::Updated => "updated",
            Self::Name => "name",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceFilter {
    #[default]
    All,
    Hub,
    Local,
}

impl SourceFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Hub => "hub",
            Self::Local => "local",
        }
    }
}

pub const SORT_OPTIONS: [SortOption; 3] =
    [SortOption::Smart, SortOption::Updated, SortOption::Name];
pub const SOURCE_FILTERS: [SourceFilter; 3] =
    [SourceFilter::All, SourceFilter::Hub, SourceFilter::Local];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkillType {
    #[default]
    Hub,
    Local,
}

impl SkillType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hub => "hub",
            Self::Local => "local",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpstreamChange {
    Removed,
    IdentityChanged { upstream_name: String },
    LocalChanges { baseline_missing: Option<bool> },
}

/// 卡面记录（facade skill_json 的 TS 形状）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillRecord {
    pub name: String,
    pub description: String,
    pub localized_description: Option<String>,
    pub skill_type: SkillType,
    pub stars: u32,
    pub installed: bool,
    pub update_available: bool,
    pub upstream_change: Option<UpstreamChange>,
    pub last_updated: String,
    pub git_url: String,
    pub author: Option<String>,
    pub agent_links: Vec<String>,
    pub rank: Option<u32>,
    pub source: Option<String>,
    pub called: Option<String>,
    pub local_path: Option<String>,
}

/// 工具栏 agent 条带一枚槽位。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentProfileRecord {
    pub id: String,
    pub display_name: String,
    pub icon: Option<String>,
    pub enabled: bool,
    pub targetable: bool,
}

/// The page's one attention predicate (`filters.rs needs_attention`).
pub fn needs_attention(skill: &SkillRecord) -> bool {
    skill.update_available || skill.upstream_change.is_some()
}

/// `last_updated` as a comparable instant; None when undated or unparseable.
pub fn updated_at_ms(skill: &SkillRecord) -> Option<i64> {
    let raw = skill.last_updated.trim();
    if raw.is_empty() {
        return None;
    }
    chrono::DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|datetime| datetime.timestamp_millis())
}

/// 码点序名称比较。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn compare_names(left: &str, right: &str) -> Ordering {
    left.chars().cmp(right.chars())
}

/// 每轮排序只解析一次更新时间。Smart 先看需要处理的技能，未标日期的排最后。
fn sorted_indices<'a>(
    scoped: impl Iterator<Item = (usize, &'a SkillRecord)>,
    sort: SortOption,
) -> Vec<usize> {
    use std::cmp::Reverse;
    let mut entries: Vec<_> = scoped
        .map(|(index, skill)| {
            let attention = sort == SortOption::Smart && needs_attention(skill);
            let updated = if sort == SortOption::Name {
                None
            } else {
                updated_at_ms(skill)
            };
            let key = (Reverse(attention), Reverse(updated), skill.name.as_str());
            (index, key)
        })
        .collect();
    entries.sort_by_key(|(_, key)| *key);
    entries.into_iter().map(|(index, _)| index).collect()
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn sort_skills(skills: &[SkillRecord], sort: SortOption) -> Vec<SkillRecord> {
    sorted_indices(skills.iter().enumerate(), sort)
        .into_iter()
        .filter_map(|i| skills.get(i).cloned())
        .collect()
}

/// `skill_in_scope`：query 命中 名/描述/本地化描述/来源/作者/调用名；source、
/// repo、agent 过滤。
pub fn skill_in_scope(
    skill: &SkillRecord,
    query: &str,
    source: SourceFilter,
    repo: Option<&str>,
    agent_name: Option<&str>,
) -> bool {
    if !query.is_empty() {
        let lowered = query.to_lowercase();
        let name_match = skill.name.to_lowercase().contains(&lowered);
        let desc_match = skill.description.to_lowercase().contains(&lowered);
        let loc_match = skill
            .localized_description
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(&lowered);
        let source_match = skill
            .source
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(&lowered);
        let author_match = skill
            .author
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(&lowered);
        let called_match = skill
            .called
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(&lowered);
        if !(name_match || desc_match || loc_match || source_match || author_match || called_match)
        {
            return false;
        }
    }
    if source == SourceFilter::Hub && skill.skill_type == SkillType::Local {
        return false;
    }
    if source == SourceFilter::Local && skill.skill_type != SkillType::Local {
        return false;
    }
    if let Some(repo) = repo
        && skill.source.as_deref() != Some(repo)
    {
        return false;
    }
    if let Some(agent_name) = agent_name
        && !skill.agent_links.iter().any(|link| link == agent_name)
    {
        return false;
    }
    true
}

/// The page's query state as one input bundle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryState {
    pub query: String,
    pub source_filter: SourceFilter,
    pub repo_filter: Option<String>,
    pub agent_filter_id: Option<String>,
    pub sort_by: SortOption,
}

/// Search, agent, source, repo (`filters.rs scoped_skills`).
pub(super) fn scoped_entries<'a>(
    skills: &'a [SkillRecord],
    agents: &[AgentProfileRecord],
    state: &QueryState,
) -> impl Iterator<Item = (usize, &'a SkillRecord)> {
    let query = state.query.to_lowercase();
    let agent_name = state.agent_filter_id.as_deref().and_then(|id| {
        agents
            .iter()
            .find(|agent| agent.id == id)
            .map(|agent| agent.display_name.clone())
    });
    skills.iter().enumerate().filter(move |(_, skill)| {
        skill_in_scope(
            skill,
            &query,
            state.source_filter,
            state.repo_filter.as_deref(),
            agent_name.as_deref(),
        )
    })
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn scoped_skills(
    skills: &[SkillRecord],
    agents: &[AgentProfileRecord],
    state: &QueryState,
) -> Vec<SkillRecord> {
    scoped_entries(skills, agents, state)
        .map(|(_, skill)| skill.clone())
        .collect()
}

pub(super) fn filtered_indices(
    skills: &[SkillRecord],
    agents: &[AgentProfileRecord],
    state: &QueryState,
) -> Vec<usize> {
    sorted_indices(scoped_entries(skills, agents, state), state.sort_by)
}

/// Returns skills matching search, source, repo, agent and sort.
pub fn filtered_skills(
    skills: &[SkillRecord],
    agents: &[AgentProfileRecord],
    state: &QueryState,
) -> Vec<SkillRecord> {
    filtered_indices(skills, agents, state)
        .into_iter()
        .filter_map(|i| skills.get(i).cloned())
        .collect()
}

/// Non-empty distinct sources, sorted then deduped (`origin_menu.rs repo_sources`).
pub fn repo_sources(skills: &[SkillRecord]) -> Vec<String> {
    let sources: BTreeSet<String> = skills
        .iter()
        .filter_map(|skill| skill.source.clone())
        .filter(|source| !source.is_empty())
        .collect();
    sources.into_iter().collect()
}

/// Favorites first; each group stays in name order.
pub fn order_repos(repos: &[String], favorites: &BTreeSet<String>) -> Vec<String> {
    let mut copy = repos.to_vec();
    copy.sort_by(|left, right| {
        let lf = favorites.contains(left);
        let rf = favorites.contains(right);
        if lf != rf {
            return rf.cmp(&lf);
        }
        left.cmp(right)
    });
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, updated: &str) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            last_updated: updated.into(),
            ..Default::default()
        }
    }

    #[test]
    fn needs_attention_and_updated_at_are_strict() {
        let plain = skill("a", "2026-01-02T03:04:05Z");
        assert!(!needs_attention(&plain));
        assert!(updated_at_ms(&plain).is_some());
        assert!(updated_at_ms(&skill("a", "2026-01-01")).is_none());
        assert!(updated_at_ms(&skill("a", "")).is_none());
        let attention = SkillRecord {
            upstream_change: Some(UpstreamChange::Removed),
            ..Default::default()
        };
        assert!(needs_attention(&attention));
    }

    #[test]
    fn sort_skills_orders_attention_then_time_then_name() {
        let a = skill("a", "2026-01-01T00:00:00Z");
        let b = skill("b", "2026-02-01T00:00:00Z");
        let c = SkillRecord {
            name: "c".into(),
            update_available: true,
            ..Default::default()
        };
        let sorted = sort_skills(&[a.clone(), b.clone(), c.clone()], SortOption::Smart);
        assert_eq!(sorted[0].name, "c");
        assert_eq!(sorted[1].name, "b");
        let by_name = sort_skills(&[b.clone(), a.clone()], SortOption::Name);
        assert_eq!(by_name[0].name, "a");
        let by_updated = sort_skills(&[a.clone(), b.clone()], SortOption::Updated);
        assert_eq!(by_updated[0].name, "b");
        assert_eq!(compare_names("a", "b"), Ordering::Less);
    }

    #[test]
    fn skill_in_scope_checks_query_and_filters() {
        let record = SkillRecord {
            name: "Alpha".into(),
            description: "desc".into(),
            skill_type: SkillType::Hub,
            source: Some("repo1".into()),
            author: Some("ann".into()),
            agent_links: vec!["Claude".into()],
            ..Default::default()
        };
        assert!(skill_in_scope(
            &record,
            "alpha",
            SourceFilter::All,
            None,
            None
        ));
        assert!(skill_in_scope(
            &record,
            "ann",
            SourceFilter::All,
            None,
            None
        ));
        assert!(!skill_in_scope(
            &record,
            "nope",
            SourceFilter::All,
            None,
            None
        ));
        assert!(!skill_in_scope(
            &record,
            "",
            SourceFilter::Local,
            None,
            None
        ));
        assert!(skill_in_scope(&record, "", SourceFilter::Hub, None, None));
        assert!(skill_in_scope(
            &record,
            "",
            SourceFilter::All,
            Some("repo1"),
            None
        ));
        assert!(skill_in_scope(
            &record,
            "",
            SourceFilter::All,
            None,
            Some("Claude")
        ));
    }

    #[test]
    fn scoped_and_filtered_skills_resolve_agent_display_name() {
        let skills = vec![SkillRecord {
            name: "x".into(),
            agent_links: vec!["Claude".into()],
            ..Default::default()
        }];
        let agents = vec![AgentProfileRecord {
            id: "a1".into(),
            display_name: "Claude".into(),
            ..Default::default()
        }];
        let state = QueryState {
            agent_filter_id: Some("a1".into()),
            ..Default::default()
        };
        assert_eq!(filtered_skills(&skills, &agents, &state).len(), 1);
        let empty = QueryState {
            agent_filter_id: Some("missing".into()),
            ..Default::default()
        };
        assert_eq!(scoped_skills(&skills, &agents, &empty).len(), 1);
    }

    #[test]
    fn repo_sources_and_order_repos_sort_dedup_and_favorite_first() {
        let skills = vec![
            SkillRecord {
                source: Some("b".into()),
                ..Default::default()
            },
            SkillRecord {
                source: Some("a".into()),
                ..Default::default()
            },
            SkillRecord {
                source: Some("a".into()),
                ..Default::default()
            },
            SkillRecord {
                source: Some("".into()),
                ..Default::default()
            },
            SkillRecord::default(),
        ];
        assert_eq!(
            repo_sources(&skills),
            vec!["a".to_string(), "b".to_string()]
        );
        let fav: BTreeSet<String> = ["b".to_string()].into_iter().collect();
        assert_eq!(
            order_repos(&["a".to_string(), "b".to_string()], &fav),
            vec!["b", "a"]
        );
    }
}
