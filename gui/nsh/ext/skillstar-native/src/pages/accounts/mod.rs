//! 账号管理与额度展示。
//!
//! 页面状态是 [`view::AccountsPage`]；域数据、页面状态和各流程的状态机（`bridge` /
//! `real_bridge` / `types` / `state` / `logic` / `equality` / `filter` / `order` /
//! `display` / `money` / `prefs` / `check_in` / `window_pace` / `auto_refresh` /
//! `add_flow` / `quota_popover` / `real_data` / `reset_card`，以及 `actions` 与两个
//! actions 模块）不碰界面框架，原样从 Kit 搬来。统一额度窗口（条 → 线 → 牌）在
//! [`crate::chrome::usage_meter`]，账号卡、额度列表与托盘速览窗共用。托盘额度速览窗
//! 的视图在 `quota_popover_view`，挂载与展示状态机在 `quota_popover_mount`。页面交给
//! 壳的那一面（[`crate::shell::PageHost`]）在 `host`。

pub(crate) mod account_context_menu;
pub(crate) mod account_context_menu_view;
pub(crate) mod actions;

pub(crate) mod add_dialog_view;
pub(crate) mod add_flow;
pub(crate) mod auto_refresh;
pub(crate) mod auto_refresh_scheduler;
pub(crate) mod bridge;
pub(crate) mod card;
pub(crate) mod check_in;
pub(crate) mod checkin_view;
pub(crate) mod content;
pub(crate) mod corner_view;
pub(crate) mod list_view;
pub(crate) mod dialog_views;

pub(crate) mod display;
pub(crate) mod empty;
pub(crate) mod equality;
pub(crate) mod filter;
pub(crate) mod host;
pub(crate) mod logic;
pub(crate) mod money;
pub(crate) mod order;
pub(crate) mod plan_badge;
pub(crate) mod prefs;
pub(crate) mod quota_popover;
pub(crate) mod quota_popover_rows;
pub(crate) mod quota_popover_view;
pub(crate) mod rail;
pub(crate) mod real_bridge;
pub(crate) mod real_data;
pub(crate) mod reset_card;
pub(crate) mod reset_card_actions;
pub(crate) mod state;
pub(crate) mod toolbar;
pub(crate) mod types;
pub(crate) mod usage_backdrop;
pub(crate) mod usage_section_view;
pub(crate) mod view;

pub(crate) mod window_pace;

#[cfg(test)]
mod fake_bridge;
#[cfg(test)]
pub(crate) mod tests;
