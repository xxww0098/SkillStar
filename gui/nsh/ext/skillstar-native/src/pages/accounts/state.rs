//! 核心视图字段与选择/排序/重排动作。

use std::collections::BTreeMap;

use crate::pages::accounts::filter::{
    AccountFilter, AccountSortBy, AccountViewMode, SortDirection,
};
use crate::pages::accounts::order::reorder_account_ids;
use crate::pages::accounts::types::{AccountView, AgentLive, AgentRow};

pub type AccountOrderMap = BTreeMap<String, Vec<String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchBusy {
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerState {
    pub tone: String,
    pub text: String,
    pub retry_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AccountsState {
    pub agents: Vec<AgentRow>,
    pub accounts: Vec<AccountView>,
    pub live: Vec<AgentLive>,
    pub loading: bool,
    pub selected: Option<String>,
    pub account_order: AccountOrderMap,
    pub reveal_account_id: Option<String>,
    pub error: Option<String>,
    pub status: Option<String>,
    pub banner: Option<BannerState>,
    pub busy_id: Option<String>,
    pub refreshing_ids: Vec<String>,
    pub batch_busy: Option<BatchBusy>,
    pub batch_refreshing: bool,
    pub deleting_id: Option<String>,
    pub search_query: String,
    pub view_mode: AccountViewMode,
    pub filter: AccountFilter,
    pub sort_by: AccountSortBy,
    pub sort_dir: SortDirection,
    pub privacy_mode: bool,
    pub selected_ids: Vec<String>,
    pub auto_refresh_interval: Option<i64>,
}

impl Default for AccountsState {
    fn default() -> Self {
        Self {
            agents: Vec::new(),
            accounts: Vec::new(),
            live: Vec::new(),
            loading: true,
            selected: None,
            account_order: AccountOrderMap::new(),
            reveal_account_id: None,
            error: None,
            status: None,
            banner: None,
            busy_id: None,
            refreshing_ids: Vec::new(),
            batch_busy: None,
            batch_refreshing: false,
            deleting_id: None,
            search_query: String::new(),
            view_mode: AccountViewMode::Grid,
            filter: AccountFilter::All,
            sort_by: AccountSortBy::Default,
            sort_dir: SortDirection::Desc,
            privacy_mode: false,
            selected_ids: Vec::new(),
            auto_refresh_interval: None,
        }
    }
}

impl AccountsState {
    pub(super) fn row_busy(&self, id: &str) -> bool {
        self.busy_id.as_deref() == Some(id)
            || self.batch_busy.is_some()
            || self.refreshing_ids.iter().any(|entry| entry == id)
    }

    pub(super) fn serving(&self, account: &AccountView) -> bool {
        let live = self.live.iter().find(|entry| entry.agent == account.agent);
        super::display::is_serving(account, live)
    }

    #[allow(dead_code, reason = "Kit 同形（TS 的构造函数）；Kit 和这里的用例都走 `Default`")]
    pub fn new() -> Self {
        Self::default()
    }

    /// `selectAgent(agent, reveal?)：清搜索词；换 agent 时复位筛选与多选。
    pub fn select_agent(&mut self, agent: &str, reveal: Option<&str>) {
        if !self.search_query.is_empty() {
            self.search_query.clear();
        }
        if self.selected.as_deref() != Some(agent) {
            self.selected = Some(agent.to_string());
            self.on_agent_changed();
        } else if self.filter != AccountFilter::All {
            self.filter = AccountFilter::All;
        }
        self.reveal_account_id = reveal.map(str::to_string);
    }

    pub fn on_agent_changed(&mut self) {
        if !self.selected_ids.is_empty() {
            self.selected_ids.clear();
        }
        if self.filter != AccountFilter::All {
            self.filter = AccountFilter::All;
        }
    }

    pub fn toggle_select(&mut self, id: &str) {
        if self.selected_ids.iter().any(|entry| entry == id) {
            self.selected_ids.retain(|entry| entry != id);
        } else {
            self.selected_ids.push(id.to_string());
        }
    }

    pub fn toggle_select_all(&mut self, visible_ids: &[String]) {
        if visible_ids.is_empty() {
            return;
        }
        let all_selected = visible_ids.iter().all(|id| self.selected_ids.contains(id));
        if all_selected {
            self.selected_ids
                .retain(|id| !visible_ids.iter().any(|visible| visible == id));
        } else {
            for id in visible_ids {
                if !self.selected_ids.contains(id) {
                    self.selected_ids.push(id.clone());
                }
            }
        }
    }

    pub fn toggle_sort_dir(&mut self) {
        self.sort_dir = if self.sort_dir == SortDirection::Desc {
            SortDirection::Asc
        } else {
            SortDirection::Desc
        };
    }

    pub fn toggle_privacy(&mut self) {
        self.privacy_mode = !self.privacy_mode;
    }

    pub fn dismiss_banner(&mut self) {
        self.banner = None;
        self.status = None;
    }

    pub fn dismiss_error(&mut self) {
        self.error = None;
        self.banner = None;
        self.status = None;
    }

    /// `reorderAccounts`：只重排可见项并保存，可选把排序复位回 default/desc。
    pub fn reorder_accounts(
        &mut self,
        agent_id: &str,
        full_ordered_rows: &[AccountView],
        visible_ids: &[String],
        from: usize,
        to: usize,
        reset_sort: bool,
    ) {
        let next_ids = reorder_account_ids(full_ordered_rows, visible_ids, from, to);
        self.account_order.insert(agent_id.to_string(), next_ids);
        if reset_sort {
            if self.sort_by != AccountSortBy::Default {
                self.sort_by = AccountSortBy::Default;
            }
            if self.sort_dir != SortDirection::Desc {
                self.sort_dir = SortDirection::Desc;
            }
        }
    }

    pub(super) fn move_account(
        &mut self,
        agent: &str,
        all: &[AccountView],
        visible: &[AccountView],
        from: &str,
        to: &str,
        reset_sort: bool,
    ) {
        let ids: Vec<_> = visible
            .iter()
            .filter(|row| row.agent == agent)
            .map(|row| row.id.clone())
            .collect();
        if let (Some(a), Some(b)) = (
            ids.iter().position(|id| id == from),
            ids.iter().position(|id| id == to),
        ) {
            let full: Vec<_> = all
                .iter()
                .filter(|row| row.agent == agent)
                .cloned()
                .collect();
            self.reorder_accounts(agent, &full, &ids, a, b, reset_sort);
        }
    }

    pub(crate) fn persist_order(&self, bridge: Option<&dyn super::bridge::AccountsBridge>) {
        if let Some(bridge) = bridge {
            let agents: Vec<_> = self.agents.iter().map(|agent| agent.id.clone()).collect();
            if let Err(err) = bridge.save_order(&agents, &self.account_order) {
                crate::events::toast(err, crate::events::ToastTone::Error);
            }
        }
    }

    #[allow(dead_code, reason = "Kit 同形（TS 的 `selectedCount`）；Kit 和这里都没有调用方")]
    pub fn selected_count(&self) -> usize {
        self.selected_ids.len()
    }

    /// 引入合并语义（`setAccounts` 的合并步骤）。
    #[allow(dead_code, reason = "Kit 同形（TS 的 `setAccounts`）；Kit 和这里都没有调用方")]
    pub fn set_accounts(&mut self, next: &[AccountView]) {
        self.accounts =
            crate::pages::accounts::equality::merge_account_snapshots(&self.accounts, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acct(id: &str) -> AccountView {
        AccountView {
            id: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn defaults_match_state_ts() {
        let state = AccountsState::new();
        assert!(state.loading);
        assert_eq!(state.view_mode, AccountViewMode::Grid);
        assert_eq!(state.filter, AccountFilter::All);
        assert_eq!(state.sort_by, AccountSortBy::Default);
        assert_eq!(state.sort_dir, SortDirection::Desc);
        assert!(!state.privacy_mode);
    }

    #[test]
    fn select_agent_resets_search_filter_and_selection() {
        let mut state = AccountsState::new();
        state.search_query = "q".into();
        state.filter = AccountFilter::Pro;
        state.selected_ids = vec!["a".into()];
        state.select_agent("claude", Some("a"));
        assert_eq!(state.selected.as_deref(), Some("claude"));
        assert!(state.search_query.is_empty());
        assert_eq!(state.filter, AccountFilter::All);
        assert!(state.selected_ids.is_empty());
        assert_eq!(state.reveal_account_id.as_deref(), Some("a"));
    }

    #[test]
    fn toggles_and_reorder() {
        let mut state = AccountsState::new();
        state.toggle_select("a");
        state.toggle_select("b");
        state.toggle_select("a");
        assert_eq!(state.selected_ids, vec!["b".to_string()]);
        state.toggle_select_all(&["b".into(), "c".into()]);
        assert_eq!(state.selected_ids, vec!["b".to_string(), "c".to_string()]);
        state.toggle_select_all(&["b".into(), "c".into()]);
        assert!(state.selected_ids.is_empty());
        state.toggle_sort_dir();
        assert_eq!(state.sort_dir, SortDirection::Asc);
        state.toggle_privacy();
        assert!(state.privacy_mode);
        let rows = vec![acct("a"), acct("b"), acct("c")];
        state.sort_by = AccountSortBy::Quota;
        state.sort_dir = SortDirection::Asc;
        state.reorder_accounts(
            "claude",
            &rows,
            &["a".into(), "b".into(), "c".into()],
            0,
            2,
            true,
        );
        assert_eq!(
            state.account_order.get("claude").unwrap(),
            &vec!["b".to_string(), "c".to_string(), "a".to_string()]
        );
        assert_eq!(state.sort_by, AccountSortBy::Default);
        assert_eq!(state.sort_dir, SortDirection::Desc);
    }
}
