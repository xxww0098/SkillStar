//! 发布者页读侧状态机。

use serde_json::Value;

use crate::pages::marketplace::read_side::{MarketSkillId, open_skill_toggle};
use crate::pages::marketplace::types::{
    MarketSkill, PublisherRecord, SnapshotErrorInfo, SnapshotStatusTag, parse_snapshot_error,
};

/// mod.rs 描述轮询间隔（watch_repo_descriptions 的 100ms timer）。
pub const DESCRIPTION_POLL_MS: u64 = 100;

/// 仓库行（PublisherRepo 的桥形状 + 宽容解析）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublisherRepoRow {
    pub repo: String,
    pub source: String,
    pub skill_count: f64,
    pub installs_label: String,
    pub installs: f64,
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn str_field(record: &Value, key: &str) -> String {
    record
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn num_field(record: &Value, key: &str) -> f64 {
    record.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_repo(row: &Value) -> PublisherRepoRow {
    PublisherRepoRow {
        repo: str_field(row, "repo"),
        source: str_field(row, "source"),
        skill_count: num_field(row, "skillCount"),
        installs_label: str_field(row, "installsLabel"),
        installs: num_field(row, "installs"),
    }
}

/// 仓库清单载荷的解析结果。
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct ReposPayload {
    pub data: Vec<PublisherRepoRow>,
    pub snapshot_status: SnapshotStatusTag,
    pub snapshot_error: Option<SnapshotErrorInfo>,
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_repos_payload(payload: &Value, scope: &str) -> ReposPayload {
    let rows = payload.get("data").and_then(Value::as_array);
    let status = SnapshotStatusTag::parse(payload.get("snapshotStatus").unwrap_or(&Value::Null));
    let error_value = payload.get("error").cloned().unwrap_or(Value::Null);
    ReposPayload {
        data: rows
            .map(|rows| rows.iter().map(parse_repo).collect())
            .unwrap_or_default(),
        snapshot_status: status,
        snapshot_error: parse_snapshot_error(&error_value, status, scope),
    }
}

/// `fill_empty_descriptions`：把 fresh 里非空描述按 (source, name) 填进 current
/// 仍空白的行；已有文字不覆盖，没有可填行时 None。
pub fn fill_empty_descriptions(
    current: &[MarketSkill],
    fresh: &[MarketSkill],
) -> Option<Vec<MarketSkill>> {
    let mut incoming = std::collections::BTreeMap::new();
    for row in fresh {
        let text = row.description.trim();
        if text.is_empty() {
            continue;
        }
        let Some(source) = row
            .source
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        else {
            continue;
        };
        incoming.insert(format!("{source}\u{0}/{}", row.name), text.to_string());
    }
    let mut changed = false;
    let next: Vec<MarketSkill> = current
        .iter()
        .map(|skill| {
            if !skill.description.trim().is_empty() {
                return skill.clone();
            }
            let Some(source) = skill
                .source
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
            else {
                return skill.clone();
            };
            let key = format!("{source}\u{0}/{}", skill.name);
            let Some(text) = incoming.get(&key) else {
                return skill.clone();
            };
            changed = true;
            let mut updated = skill.clone();
            updated.description = text.clone();
            updated
        })
        .collect();
    if changed { Some(next) } else { None }
}

/// hero 计数（hero.rs:16-21）：仓库非空用行内和，空表回退发布者行计数。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeroCounts {
    pub repos: f64,
    pub skills: f64,
    pub installs: f64,
}

pub fn hero_counts(publisher: Option<&PublisherRecord>, repos: &[PublisherRepoRow]) -> HeroCounts {
    if repos.is_empty() {
        return HeroCounts {
            repos: publisher.map(|p| p.repo_count).unwrap_or(0.0),
            skills: publisher.map(|p| p.skill_count).unwrap_or(0.0),
            installs: 0.0,
        };
    }
    HeroCounts {
        repos: repos.len() as f64,
        skills: repos.iter().map(|repo| repo.skill_count).sum(),
        installs: repos.iter().map(|repo| repo.installs).sum(),
    }
}

/// 仓库清单的本地过滤（board.rs render_list 的 query 分支）：repo/source 包含。
pub fn filter_repos(repos: &[PublisherRepoRow], query: &str) -> Vec<PublisherRepoRow> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return repos.to_vec();
    }
    repos
        .iter()
        .filter(|repo| {
            repo.repo.to_lowercase().contains(&needle)
                || repo.source.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// 仓库技能的本地过滤（board.rs render_skill_rows 的 query 分支）：name/description 包含。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn filter_skills(skills: &[MarketSkill], query: &str) -> Vec<MarketSkill> {
    matching_skill_indices(skills, query)
        .map(|index| skills[index].clone())
        .collect()
}

/// 过滤只决定左栏可见的行。右栏仍使用整个仓库的技能和安装状态。
pub(super) fn matching_skill_indices<'a>(
    skills: &'a [MarketSkill],
    query: &str,
) -> impl Iterator<Item = usize> + 'a {
    let needle = query.trim().to_lowercase();
    skills.iter().enumerate().filter_map(move |(index, skill)| {
        (needle.is_empty()
            || skill.name.to_lowercase().contains(&needle)
            || skill.description.to_lowercase().contains(&needle))
        .then_some(index)
    })
}

/// `activeScope`：仓库内 repo_skills:<source>，否则 publisher_repos:<name lower>。
pub fn active_scope(publisher_name: Option<&str>, active_repo: Option<&str>) -> Option<String> {
    if let Some(repo) = active_repo {
        return Some(format!("repo_skills:{repo}"));
    }
    publisher_name.map(|name| format!("publisher_repos:{}", name.to_lowercase()))
}

/// 发布者页读侧状态（signal 对应字段）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublisherState {
    pub publisher_name: Option<String>,
    pub repos: Vec<PublisherRepoRow>,
    pub skills: Vec<MarketSkill>,
    pub active_repo: Option<String>,
    pub query: String,
    pub loading_repos: bool,
    pub loading_skills: bool,
    pub refreshing: bool,
    pub busy: std::collections::BTreeSet<String>,
    pub snapshot_status: SnapshotStatusTag,
    pub snapshot_error: Option<String>,
    pub snapshot_error_info: Option<SnapshotErrorInfo>,
    pub refreshed_flash: bool,
    pub selected: Option<MarketSkillId>,
    pub load_epoch: u64,
    /// 真启动（`load_publisher_state`）后为 true；纯单测构造的默认 state 为 false。
    pub started: bool,
}

impl PublisherState {
    fn set_snapshot_error(&mut self, err: Option<SnapshotErrorInfo>) {
        self.snapshot_error = err.as_ref().map(|info| info.detail.clone());
        self.snapshot_error_info = err;
    }

    /// `open`：换发布者，清一切并 bump epoch。
    pub fn open(&mut self, publisher: Option<&str>) {
        self.load_epoch += 1;
        self.publisher_name = publisher.map(str::to_string);
        self.repos.clear();
        self.skills.clear();
        self.selected = None;
        self.active_repo = None;
        self.query.clear();
        self.set_snapshot_error(None);
        self.refreshed_flash = false;
        if publisher.is_none() {
            self.loading_repos = false;
            self.loading_skills = false;
        }
    }

    /// `openRepo`：换仓库清选择（同仓重载保留），bump epoch。返回新 epoch。
    pub fn open_repo(&mut self, source: &str) -> u64 {
        self.load_epoch += 1;
        if self.active_repo.as_deref() != Some(source) {
            self.selected = None;
        }
        self.active_repo = Some(source.to_string());
        self.query.clear();
        self.loading_skills = true;
        self.load_epoch
    }

    /// `goUp`：仓库内退回仓库清单并把选择清空；已在清单时返回 false（调用方 leaveMarket）。
    pub fn go_up(&mut self) -> bool {
        if self.active_repo.is_some() {
            self.load_epoch += 1;
            self.active_repo = None;
            self.skills.clear();
            self.selected = None;
            self.query.clear();
            self.loading_skills = false;
            return true;
        }
        false
    }

    pub fn on_search_input(&mut self, text: &str) {
        self.query = text.to_string();
    }

    /// `openSkill` 的 toggle 语义（与基座同款）。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn toggle_selected(&mut self, skill: &MarketSkill) {
        self.selected = open_skill_toggle(self.selected.take(), skill);
    }

    /// `noteInstalled`：skills 行按名翻 installed。
    pub fn note_installed(&mut self, name: &str, installed: bool) {
        for row in &mut self.skills {
            if row.name == name {
                row.installed = installed;
            }
        }
    }

    /// `retainSelection`：技能不在列表时清选择。
    pub fn retain_selection(&mut self) {
        if let Some(current) = &self.selected
            && !self.skills.iter().any(|skill| skill.name == current.name)
        {
            self.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::marketplace::types::parse_skill;
    use serde_json::json;

    #[test]
    fn parse_repos_payload_reads_rows_and_status() {
        let payload = json!({"data": [{"repo": "r", "source": "s", "skillCount": 2.0,
            "installsLabel": "1k", "installs": 1000.0}], "snapshotStatus": "stale"});
        let parsed = parse_repos_payload(&payload, "publisher_repos:me");
        assert_eq!(parsed.data[0].skill_count, 2.0);
        assert_eq!(parsed.snapshot_status, SnapshotStatusTag::Stale);
        assert!(parsed.snapshot_error.is_none());
        let empty = parse_repos_payload(&json!(null), "s");
        assert!(empty.data.is_empty());
        assert_eq!(empty.snapshot_status, SnapshotStatusTag::Unknown);
    }

    #[test]
    fn fill_empty_descriptions_only_fills_blank_rows_by_source_and_name() {
        let mut current = MarketSkill {
            name: "a".into(),
            source: Some("s".into()),
            ..Default::default()
        };
        let mut fresh = current.clone();
        fresh.description = "  hello  ".into();
        let merged = fill_empty_descriptions(&[current.clone()], &[fresh.clone()]).unwrap();
        assert_eq!(merged[0].description, "hello");

        current.description = "keep".into();
        assert!(fill_empty_descriptions(&[current], &[fresh]).is_none());
    }

    #[test]
    fn hero_counts_use_rows_when_present_and_fall_back_otherwise() {
        let publisher = PublisherRecord {
            repo_count: 3.0,
            skill_count: 7.0,
            ..Default::default()
        };
        let empty = hero_counts(Some(&publisher), &[]);
        assert_eq!(
            empty,
            HeroCounts {
                repos: 3.0,
                skills: 7.0,
                installs: 0.0
            }
        );
        let rows = vec![PublisherRepoRow {
            skill_count: 2.0,
            installs: 5.0,
            ..Default::default()
        }];
        let counts = hero_counts(Some(&publisher), &rows);
        assert_eq!(
            counts,
            HeroCounts {
                repos: 1.0,
                skills: 2.0,
                installs: 5.0
            }
        );
    }

    #[test]
    fn filters_match_case_insensitive_substrings() {
        let repos = vec![
            PublisherRepoRow {
                repo: "Alpha".into(),
                source: "Org/Alpha".into(),
                ..Default::default()
            },
            PublisherRepoRow {
                repo: "beta".into(),
                source: "Org/Beta".into(),
                ..Default::default()
            },
        ];
        assert_eq!(filter_repos(&repos, " alpha ").len(), 1);
        assert_eq!(filter_repos(&repos, "").len(), 2);
        let skills = vec![
            MarketSkill {
                name: "One".into(),
                description: "first".into(),
                ..Default::default()
            },
            MarketSkill {
                name: "Two".into(),
                description: "second".into(),
                ..Default::default()
            },
        ];
        assert_eq!(filter_skills(&skills, "FIRST").len(), 1);
        assert_eq!(filter_skills(&skills, "two").len(), 1);
    }

    #[test]
    fn active_scope_and_state_transitions_follow_the_ts_side() {
        assert_eq!(
            active_scope(Some("Me"), None).as_deref(),
            Some("publisher_repos:me")
        );
        assert_eq!(
            active_scope(Some("Me"), Some("src")).as_deref(),
            Some("repo_skills:src")
        );
        assert_eq!(active_scope(None, None), None);

        let mut state = PublisherState::default();
        state.open(Some("Me"));
        assert_eq!(state.load_epoch, 1);
        assert_eq!(state.publisher_name.as_deref(), Some("Me"));
        state.open_repo("src");
        assert_eq!(state.load_epoch, 2);
        assert_eq!(state.active_repo.as_deref(), Some("src"));
        assert!(state.go_up());
        assert_eq!(state.active_repo, None);
        assert!(!state.go_up());

        state.skills = vec![parse_skill(&json!({"name": "a", "source": "s"}))];
        state.toggle_selected(&state.skills[0].clone());
        assert!(state.selected.is_some());
        state.skills.clear();
        state.retain_selection();
        assert!(state.selected.is_none());
    }
}
