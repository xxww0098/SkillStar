//! 市场页读侧状态机。
//!
//! 这里覆盖：常量、scope / cache key、apply_sort、选择回落、busy 集、openSkill 的
//! toggle 语义、noteInstalled，以及 `ReadSideState` 的同步字段迁移。

use std::collections::{BTreeMap, BTreeSet};

use crate::pages::marketplace::types::{
    MarketSkill, MarketTabId, PublisherRecord, SnapshotErrorInfo, SnapshotStatusTag,
    leaderboard_category,
};

/// mod.rs SEARCH_DEBOUNCE。
pub const SEARCH_DEBOUNCE_MS: u64 = 200;
/// 一次同步 8 秒后后台回填重读。
pub const SYNC_BACKFILL_RELOAD_MS: u64 = 8_000;
/// 每个 scope 在 stale 下的最大静默自动重试额度。
pub const MAX_AUTO_REFRESH_RETRIES: u32 = 3;
/// stale 后台重试失败后的退避间隔。
pub const STALE_RETRY_DELAY_MS: u64 = 5_000;

/// 工具栏排序（mod.rs MarketSort）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarketSort {
    #[default]
    Stars,
    Updated,
}

impl MarketSort {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stars => "stars",
            Self::Updated => "updated",
        }
    }
}

/// 状态机发给 UI 层的结构化通知。
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调；TS 桥时代的契约，原样搬来保持与 Kit 一致）")]
pub enum MarketNotice {
    Installed { name: String },
    Uninstalled { name: String },
    InstallFailed { name: String, error: String },
    UninstallFailed { name: String, error: String },
}

/// 从搜索输入识别到的直接来源。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirectSourceMatch {
    pub source: String,
    pub raw: String,
    pub skills: Vec<String>,
    pub was_command: bool,
}

/// 打开中的市场技能标识（detail_drawer MarketSkillId）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketSkillId {
    pub source: Option<String>,
    pub name: String,
}

/// 页内一屏缓存（键是 `${tab}|${query.trim()}`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageCacheEntry {
    pub kind: String,
    pub skills: Vec<MarketSkill>,
    pub publishers: Vec<PublisherRecord>,
    pub snapshot_status: SnapshotStatusTag,
    pub snapshot_updated_at: Option<String>,
    pub snapshot_error: Option<SnapshotErrorInfo>,
}

/// `scopeFor`：搜索走 search_seed:<lower>；否则 official_publishers / leaderboard_<cat>。
pub fn scope_for(tab: MarketTabId, query: &str) -> String {
    let trimmed = query.trim();
    if !trimmed.is_empty() {
        return format!("search_seed:{}", trimmed.to_lowercase());
    }
    if tab == MarketTabId::Official {
        "official_publishers".to_string()
    } else {
        format!("leaderboard_{}", leaderboard_category(tab))
    }
}

/// `cacheKey`。
pub fn cache_key(tab: MarketTabId, query: &str) -> String {
    format!("{}|{}", tab.as_str(), query.trim())
}

fn cmp_stars(a: &MarketSkill, b: &MarketSkill) -> std::cmp::Ordering {
    b.stars
        .partial_cmp(&a.stars)
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// `applySort`：Updated 倒序；Stars 搜索中按星标重排并重编名次，非搜索保持榜序。
pub fn apply_sort(loaded: &[MarketSkill], sort: MarketSort, query: &str) -> Vec<MarketSkill> {
    let searching = !query.trim().is_empty();
    let mut rows: Vec<MarketSkill> = loaded.to_vec();
    if sort == MarketSort::Updated {
        rows.sort_by(|a, b| {
            b.last_updated
                .cmp(&a.last_updated)
                .then_with(|| a.name.cmp(&b.name))
        });
    } else if searching {
        rows.sort_by(|a, b| cmp_stars(a, b).then_with(|| a.name.cmp(&b.name)));
    }
    if sort == MarketSort::Stars {
        for (index, row) in rows.iter_mut().enumerate() {
            row.rank = Some(if searching {
                (index + 1) as f64
            } else {
                row.rank.unwrap_or((index + 1) as f64)
            });
        }
    }
    rows
}

/// `retainSelection`：详情选择只在技能还在列表里时保留。
pub fn retain_selection(
    selected: Option<MarketSkillId>,
    skills: &[MarketSkill],
) -> Option<MarketSkillId> {
    let current = selected?;
    if skills.iter().any(|skill| skill.name == current.name) {
        Some(current)
    } else {
        None
    }
}

/// `openSkill` 的 toggle 语义：再点同一张卡收起。
pub fn open_skill_toggle(
    current: Option<MarketSkillId>,
    skill: &MarketSkill,
) -> Option<MarketSkillId> {
    let identity = MarketSkillId {
        source: skill
            .source
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        name: skill.name.clone(),
    };
    if let Some(current) = &current
        && current.name == identity.name
        && current.source == identity.source
    {
        return None;
    }
    Some(identity)
}

/// `setBusy`：按技能名各记一笔，空时回空集。
pub fn set_busy(current: &BTreeSet<String>, name: &str, on: bool) -> BTreeSet<String> {
    let mut next = current.clone();
    if on {
        next.insert(name.to_string());
    } else {
        next.remove(name);
    }
    next
}

/// `noteInstalled`：把行按名字翻 installed。
pub fn note_installed(skills: &mut [MarketSkill], name: &str, installed: bool) {
    for row in skills.iter_mut() {
        if row.name == name {
            row.installed = installed;
        }
    }
}

/// 并存改名时：被操作行与落盘名那行都要翻（name 相同去重）。
pub fn install_affected_names(row_name: &str, returned_name: &str) -> Vec<String> {
    if returned_name == row_name {
        vec![row_name.to_string()]
    } else {
        vec![row_name.to_string(), returned_name.to_string()]
    }
}

/// `errInfo`：LocalFirst 的 error 无 scope 时补当前 scope。
pub fn with_scope_error(
    error: Option<SnapshotErrorInfo>,
    scope: &str,
) -> Option<SnapshotErrorInfo> {
    error.map(|mut info| {
        if info.scope.is_empty() {
            info.scope = scope.to_string();
        }
        info
    })
}

/// `ReadSide` 的同步状态字段（signal 对应字段）。
#[derive(Clone, Debug, PartialEq)]
pub struct ReadSideState {
    pub tab: MarketTabId,
    pub query: String,
    pub loaded_skills: Vec<MarketSkill>,
    pub skills: Vec<MarketSkill>,
    pub publishers: Vec<PublisherRecord>,
    pub sort: MarketSort,
    pub view_list: bool,
    pub loading: bool,
    pub refreshing: bool,
    pub busy: BTreeSet<String>,
    pub snapshot_status: SnapshotStatusTag,
    pub snapshot_updated_at: Option<String>,
    pub snapshot_error: Option<SnapshotErrorInfo>,
    pub snapshot_banner_detail_open: bool,
    pub synced_flash: bool,
    pub selected: Option<MarketSkillId>,
    pub direct_source: Option<DirectSourceMatch>,
    pub load_epoch: u64,
    pub started: bool,
    pub page_cache: BTreeMap<String, PageCacheEntry>,
}

impl Default for ReadSideState {
    fn default() -> Self {
        Self {
            tab: MarketTabId::default(),
            query: String::new(),
            loaded_skills: Vec::new(),
            skills: Vec::new(),
            publishers: Vec::new(),
            sort: MarketSort::default(),
            view_list: false,
            loading: true,
            refreshing: false,
            busy: BTreeSet::new(),
            snapshot_status: SnapshotStatusTag::default(),
            snapshot_updated_at: None,
            snapshot_error: None,
            snapshot_banner_detail_open: false,
            synced_flash: false,
            selected: None,
            direct_source: None,
            load_epoch: 0,
            started: false,
            page_cache: BTreeMap::new(),
        }
    }
}

impl ReadSideState {
    /// 重算 skills（applySort 的写入部分）并保留/清掉选择。
    pub fn apply_sort(&mut self) {
        self.skills = apply_sort(&self.loaded_skills, self.sort, &self.query);
        self.selected = retain_selection(self.selected.clone(), &self.skills);
    }

    /// `selectTab` 的同步部分：清 query/直接来源/错误，进出 official 清对应列表，
    /// 然后 bump loadEpoch（调用方按它发 fetch）。返回是否真的切了。
    pub fn select_tab(&mut self, next: MarketTabId) -> bool {
        if self.tab == next {
            return false;
        }
        self.tab = next;
        self.query.clear();
        self.direct_source = None;
        self.snapshot_error = None;
        self.snapshot_banner_detail_open = false;
        if next == MarketTabId::Official {
            self.selected = None;
            self.loaded_skills.clear();
            self.skills.clear();
        } else {
            self.publishers.clear();
        }
        self.load_epoch += 1;
        true
    }

    /// `onSearchInput` 的同步部分：变了才 bump loadEpoch（返回新 epoch）。
    pub fn on_search_input(&mut self, text: &str) -> Option<u64> {
        if text == self.query {
            return None;
        }
        self.snapshot_error = None;
        self.snapshot_banner_detail_open = false;
        self.query = text.to_string();
        self.direct_source = if ss_skills::source_resolver::looks_like_direct_source(text) {
            ss_skills::source_resolver::parse_install_input(text)
                .ok()
                .map(|parsed| DirectSourceMatch {
                    source: parsed.source,
                    raw: text.to_string(),
                    skills: parsed.skills,
                    was_command: parsed.was_command,
                })
        } else {
            None
        };
        self.load_epoch += 1;
        Some(self.load_epoch)
    }

    /// `setSort`：变了才 applySort。
    pub fn set_sort(&mut self, next: MarketSort) -> bool {
        if self.sort == next {
            return false;
        }
        self.sort = next;
        self.apply_sort();
        true
    }

    /// `openSkill`：再点同一张卡收起。
    pub fn toggle_selected(&mut self, skill: &MarketSkill) {
        self.selected = open_skill_toggle(self.selected.take(), skill);
    }

    /// `noteInstalled`：loadedSkills 与 skills 两份都翻。
    pub fn note_installed(&mut self, name: &str, installed: bool) {
        note_installed(&mut self.loaded_skills, name, installed);
        note_installed(&mut self.skills, name, installed);
    }

    /// `setBusy` 的状态版。
    pub fn set_busy(&mut self, name: &str, on: bool) {
        self.busy = set_busy(&self.busy, name, on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, stars: f64, updated: &str, rank: Option<f64>) -> MarketSkill {
        MarketSkill {
            name: name.to_string(),
            stars,
            last_updated: updated.to_string(),
            rank,
            ..Default::default()
        }
    }

    #[test]
    fn scope_and_cache_key_follow_the_tab_and_query() {
        assert_eq!(scope_for(MarketTabId::All, "  Hello "), "search_seed:hello");
        assert_eq!(scope_for(MarketTabId::Official, ""), "official_publishers");
        assert_eq!(scope_for(MarketTabId::Trending, ""), "leaderboard_trending");
        assert_eq!(cache_key(MarketTabId::Hot, " q "), "hot|q");
    }

    #[test]
    fn apply_sort_reorders_and_reassigns_ranks() {
        let loaded = vec![
            skill("b", 2.0, "2025-01-01", Some(1.0)),
            skill("a", 2.0, "2025-02-01", Some(2.0)),
        ];
        let rows = apply_sort(&loaded, MarketSort::Stars, "q");
        assert_eq!(rows[0].name, "a");
        assert_eq!(rows[0].rank, Some(1.0));
        assert_eq!(rows[1].rank, Some(2.0));

        let rows = apply_sort(&loaded, MarketSort::Updated, "");
        assert_eq!(rows[0].name, "a");
        assert_eq!(rows[0].rank, Some(2.0));

        let rows = apply_sort(&loaded, MarketSort::Stars, "");
        assert_eq!(rows[0].name, "b");
        assert_eq!(rows[0].rank, Some(1.0));
    }

    #[test]
    fn selection_retains_only_while_the_skill_exists() {
        let selected = Some(MarketSkillId {
            source: None,
            name: "a".into(),
        });
        let skills = vec![skill("a", 1.0, "", None)];
        assert!(retain_selection(selected.clone(), &skills).is_some());
        assert!(retain_selection(selected, &[]).is_none());
    }

    #[test]
    fn open_skill_toggle_collapses_on_the_same_card() {
        let mut a = skill("a", 1.0, "", None);
        a.source = Some(" src ".into());
        let selected = open_skill_toggle(None, &a).unwrap();
        assert_eq!(selected.source.as_deref(), Some("src"));
        assert!(open_skill_toggle(Some(selected.clone()), &a).is_none());
        let mut b = a.clone();
        b.name = "b".into();
        assert!(open_skill_toggle(Some(selected), &b).is_some());
    }

    #[test]
    fn busy_and_note_installed_helpers_work() {
        let mut busy = set_busy(&BTreeSet::new(), "a", true);
        assert!(busy.contains("a"));
        busy = set_busy(&busy, "a", false);
        assert!(busy.is_empty());

        let mut rows = vec![skill("a", 1.0, "", None), skill("b", 1.0, "", None)];
        note_installed(&mut rows, "a", true);
        assert!(rows[0].installed);
        assert!(!rows[1].installed);
        assert_eq!(install_affected_names("a", "a"), vec!["a".to_string()]);
        assert_eq!(install_affected_names("a", "a-owner").len(), 2);
    }

    #[test]
    fn read_side_state_select_tab_and_search_bump_epoch() {
        let mut state = ReadSideState::default();
        assert!(state.select_tab(MarketTabId::Official));
        assert_eq!(state.load_epoch, 1);
        assert!(!state.select_tab(MarketTabId::Official));
        state.query = "x".into();
        assert_eq!(state.on_search_input("x"), None);
        assert_eq!(state.on_search_input("y"), Some(2));

        state.selected = Some(MarketSkillId {
            source: None,
            name: "a".into(),
        });
        state.loaded_skills = vec![skill("a", 1.0, "", None)];
        state.apply_sort();
        assert!(state.selected.is_some());
        state.loaded_skills = vec![skill("b", 1.0, "", None)];
        state.apply_sort();
        assert!(state.selected.is_none());
    }
}
