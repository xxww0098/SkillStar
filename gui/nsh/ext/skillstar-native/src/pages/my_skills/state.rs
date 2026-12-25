//! 页面实体字段 + 派生读 + 筛选/选择动作。
//!
//! keep-alive 语义由页面状态层承担，本模块只保留数据与纯动作。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::pages::my_skills::filters::{
    AgentProfileRecord, MySkillsScope, QueryState, SkillRecord, SkillType, SortOption,
    SourceFilter, UpstreamChange, filtered_skills, repo_sources, scoped_skills,
};

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn str_field(rec: &Value, key: &str) -> Option<String> {
    rec.get(key).and_then(Value::as_str).map(str::to_string)
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn trimmed_field(rec: &Value, key: &str) -> Option<String> {
    rec.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn parse_upstream_change(value: Option<&Value>) -> Option<UpstreamChange> {
    let change = value?;
    match change.get("kind").and_then(Value::as_str) {
        Some("removed") => Some(UpstreamChange::Removed),
        Some("identity_changed") => Some(UpstreamChange::IdentityChanged {
            upstream_name: change
                .get("upstreamName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }),
        _ => Some(UpstreamChange::LocalChanges {
            baseline_missing: change.get("baselineMissing").and_then(Value::as_bool),
        }),
    }
}

/// `parseSkill`：容错解析（缺字段回落默认）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_skill(value: &Value) -> SkillRecord {
    SkillRecord {
        name: str_field(value, "name").unwrap_or_default(),
        description: str_field(value, "description").unwrap_or_default(),
        localized_description: str_field(value, "localizedDescription"),
        skill_type: if value.get("skillType").and_then(Value::as_str) == Some("local") {
            SkillType::Local
        } else {
            SkillType::Hub
        },
        stars: value.get("stars").and_then(Value::as_u64).unwrap_or(0) as u32,
        installed: value
            .get("installed")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        update_available: value.get("updateAvailable").and_then(Value::as_bool) == Some(true),
        upstream_change: parse_upstream_change(value.get("upstreamChange")),
        last_updated: str_field(value, "lastUpdated").unwrap_or_default(),
        git_url: str_field(value, "gitUrl").unwrap_or_default(),
        author: str_field(value, "author"),
        agent_links: value
            .get("agentLinks")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        rank: value.get("rank").and_then(Value::as_u64).map(|n| n as u32),
        source: str_field(value, "source"),
        called: trimmed_field(value, "called"),
        local_path: trimmed_field(value, "localPath"),
    }
}

/// `parseAgents`：非数组回落空。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_agents(value: &Value) -> Vec<AgentProfileRecord> {
    let Some(rows) = value.as_array() else {
        return Vec::new();
    };
    rows.iter()
        .map(|entry| AgentProfileRecord {
            id: str_field(entry, "id").unwrap_or_default(),
            display_name: str_field(entry, "displayName").unwrap_or_default(),
            icon: str_field(entry, "icon"),
            enabled: entry.get("enabled").and_then(Value::as_bool) == Some(true),
            targetable: entry.get("targetable").and_then(Value::as_bool) == Some(true),
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitHubStatus {
    pub state: String,
    pub login: Option<String>,
}

/// 页面实体数据（同步子集）。
#[derive(Clone, Debug, PartialEq)]
pub struct MySkillsState {
    pub skills: Vec<SkillRecord>,
    pub profiles: Vec<AgentProfileRecord>,
    pub scope: MySkillsScope,
    pub sort_by: SortOption,
    pub source_filter: SourceFilter,
    pub repo_filter: Option<String>,
    pub agent_filter: Option<String>,
    pub view_list: bool,
    pub search_query: String,
    pub loading: bool,
    pub error: Option<String>,
    pub favorite_repos: BTreeSet<String>,
    pub favorites_locked: bool,
    pub reinstalling_repo: Option<String>,
    pub selected_skill: Option<String>,
    pub selected_batch: BTreeSet<String>,
    pub link_menu_open: bool,
    pub busy: Option<String>,
    pub updating_batch: BTreeSet<String>,
    pub settled_updates: BTreeMap<String, super::updates::SettledUpdateOutcome>,
    pub last_update_check: Option<i64>,
    pub checking_updates: bool,
    pub manual_checking: bool,
    pub github: Option<GitHubStatus>,
    pub description_choices: BTreeMap<String, bool>,
}

impl Default for MySkillsState {
    fn default() -> Self {
        Self {
            skills: Vec::new(),
            profiles: Vec::new(),
            scope: MySkillsScope::Local,
            sort_by: SortOption::Smart,
            source_filter: SourceFilter::All,
            repo_filter: None,
            agent_filter: None,
            view_list: false,
            search_query: String::new(),
            loading: true,
            error: None,
            favorite_repos: BTreeSet::new(),
            favorites_locked: false,
            reinstalling_repo: None,
            selected_skill: None,
            selected_batch: BTreeSet::new(),
            link_menu_open: false,
            busy: None,
            updating_batch: BTreeSet::new(),
            settled_updates: BTreeMap::new(),
            last_update_check: None,
            checking_updates: false,
            manual_checking: false,
            github: None,
            description_choices: BTreeMap::new(),
        }
    }
}

impl MySkillsState {
    pub fn query_state(&self) -> QueryState {
        QueryState {
            query: self.search_query.clone(),
            source_filter: self.source_filter,
            repo_filter: self.repo_filter.clone(),
            agent_filter_id: self.agent_filter.clone(),
            sort_by: self.sort_by,
        }
    }

    pub fn current_filtered(&self) -> Vec<SkillRecord> {
        filtered_skills(&self.skills, &self.profiles, &self.query_state())
    }

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn current_scoped(&self) -> Vec<SkillRecord> {
        scoped_skills(&self.skills, &self.profiles, &self.query_state())
    }

    pub fn pending_update_count(&self) -> usize {
        self.skills
            .iter()
            .filter(|skill| skill.update_available)
            .count()
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn local_skill_count(&self) -> usize {
        self.skills
            .iter()
            .filter(|skill| skill.skill_type == SkillType::Local)
            .count()
    }

    pub fn current_repos(&self) -> Vec<String> {
        repo_sources(&self.skills)
    }

    pub fn targetable_profiles(&self) -> Vec<AgentProfileRecord> {
        self.profiles
            .iter()
            .filter(|profile| profile.enabled && profile.targetable)
            .cloned()
            .collect()
    }

    pub fn enabled_profiles(&self) -> Vec<AgentProfileRecord> {
        self.profiles
            .iter()
            .filter(|profile| profile.enabled)
            .cloned()
            .collect()
    }

    /// `retainExisting`：名字消失的批量成员/选中项清掉。
    pub fn retain_existing(&mut self, loaded: &[SkillRecord]) {
        let names: BTreeSet<&str> = loaded.iter().map(|skill| skill.name.as_str()).collect();
        self.selected_batch
            .retain(|name| names.contains(name.as_str()));
        if self.selected_batch.is_empty() {
            self.link_menu_open = false;
        }
        if self
            .selected_skill
            .as_deref()
            .is_some_and(|selected| !names.contains(selected))
        {
            self.selected_skill = None;
        }
    }

    pub fn set_view_list(&mut self, list: bool) {
        self.view_list = list;
    }

    pub fn set_scope(&mut self, next: MySkillsScope) {
        self.scope = next;
    }

    /// 卡面主点击：开抽屉；再点同卡收起。
    pub fn open_detail(&mut self, name: &str) {
        self.selected_skill = if self.selected_skill.as_deref() == Some(name) {
            None
        } else {
            Some(name.to_string())
        };
    }

    pub fn toggle_batch_member(&mut self, name: &str) {
        if !self.selected_batch.remove(name) {
            self.selected_batch.insert(name.to_string());
        } else if self.selected_batch.is_empty() {
            self.link_menu_open = false;
        }
    }

    pub fn clear_batch(&mut self) {
        self.selected_batch.clear();
        self.link_menu_open = false;
    }

    /// `clear_filters`：清 query 与全部筛选，不动排序与视图。
    pub fn clear_filters(&mut self) {
        self.search_query.clear();
        self.source_filter = SourceFilter::All;
        self.repo_filter = None;
        self.agent_filter = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_skill_reads_full_shape_and_defaults() {
        let full = parse_skill(&json!({
            "name": "Alpha",
            "description": "d",
            "localizedDescription": "ld",
            "skillType": "local",
            "stars": 7,
            "installed": false,
            "updateAvailable": true,
            "upstreamChange": { "kind": "identity_changed", "upstreamName": "up" },
            "lastUpdated": "2026-01-01T00:00:00Z",
            "gitUrl": "u",
            "author": "a",
            "agentLinks": ["Claude", 3],
            "rank": 2,
            "source": "s",
            "called": "  call  ",
            "localPath": " /p "
        }));
        assert_eq!(full.name, "Alpha");
        assert_eq!(full.skill_type, SkillType::Local);
        assert_eq!(full.stars, 7);
        assert!(!full.installed);
        assert!(full.update_available);
        assert_eq!(full.agent_links, vec!["Claude".to_string()]);
        assert_eq!(full.called.as_deref(), Some("call"));
        assert_eq!(full.local_path.as_deref(), Some("/p"));
        assert!(matches!(
            full.upstream_change,
            Some(UpstreamChange::IdentityChanged { .. })
        ));
        let bare = parse_skill(&json!({}));
        assert!(bare.installed);
        assert_eq!(bare.skill_type, SkillType::Hub);
    }

    #[test]
    fn parse_agents_reads_array_and_tolerates_garbage() {
        let agents = parse_agents(&json!([{ "id": "a", "displayName": "A", "enabled": true }]));
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].display_name, "A");
        assert!(parse_agents(&json!(null)).is_empty());
    }

    #[test]
    fn derived_reads_mirror_state_selectors() {
        let state = MySkillsState {
            skills: vec![
                SkillRecord {
                    name: "local-a".into(),
                    skill_type: SkillType::Local,
                    update_available: true,
                    source: Some("beta".into()),
                    ..Default::default()
                },
                SkillRecord {
                    name: "hub-b".into(),
                    source: Some("alpha".into()),
                    ..Default::default()
                },
            ],
            profiles: vec![AgentProfileRecord {
                id: "a".into(),
                display_name: "A".into(),
                enabled: true,
                targetable: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(state.pending_update_count(), 1);
        assert_eq!(state.local_skill_count(), 1);
        assert_eq!(
            state.current_repos(),
            vec!["alpha".to_string(), "beta".to_string()]
        );
        assert_eq!(state.targetable_profiles().len(), 1);
        assert_eq!(state.current_scoped().len(), 2);
    }

    #[test]
    fn selection_and_filter_actions_match_state_ts() {
        let mut state = MySkillsState {
            search_query: "x".into(),
            source_filter: SourceFilter::Local,
            repo_filter: Some("r".into()),
            agent_filter: Some("a".into()),
            ..Default::default()
        };
        state.toggle_batch_member("one");
        assert!(state.selected_batch.contains("one"));
        state.open_detail("one");
        assert_eq!(state.selected_skill.as_deref(), Some("one"));
        state.open_detail("one");
        assert!(state.selected_skill.is_none());
        state.clear_filters();
        assert!(state.search_query.is_empty());
        assert_eq!(state.source_filter, SourceFilter::All);
        assert!(state.repo_filter.is_none());
        state.retain_existing(&[]);
        assert!(state.selected_batch.is_empty());
    }
}
