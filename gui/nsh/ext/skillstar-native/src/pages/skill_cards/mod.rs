//! 卡组管理、分享和导入。
//!
//! 页面状态是 [`view::SkillCardsPage`]，视图照 Kit 的分法拆成几个渲染函数：顶栏和看板在
//! `view`（`view/board`），详情抽屉在 `detail_drawer`，卡片在 `deck_card`，弹窗在
//! `dialog_view`（`create_group_view` / `share_sheet_view` / `deck_import_view` 各画一张），
//! 后台任务在 `view/jobs`；域数据、页面状态和各弹窗的状态机（`bridge` / `real_bridge` /
//! `deck_query` / `deck_strings` / `state` / `create_group_*` / `share_sheet_state` /
//! `deck_import_state` / `detail_drawer_actions`）不碰界面框架，原样从 Kit 搬来。页面交给
//! 壳的那一面（[`crate::shell::PageHost`]）在 `host`。

pub(crate) mod bridge;
pub(crate) mod create_group_logic;
pub(crate) mod create_group_state;
pub(crate) mod create_group_view;
pub(crate) mod deck_card;
pub(crate) mod deck_import_state;
pub(crate) mod deck_import_view;
pub(crate) mod deck_query;
pub(crate) mod deck_strings;
pub(crate) mod detail_drawer;
pub(crate) mod detail_drawer_actions;
pub(crate) mod dialog_view;
pub(crate) mod host;
pub(crate) mod real_bridge;
pub(crate) mod real_data;
pub(crate) mod share_sheet_state;
pub(crate) mod share_sheet_view;
pub(crate) mod state;
pub(crate) mod view;

pub(crate) use view::SkillCardsPage;

#[cfg(test)]
mod fake_bridge;
#[cfg(test)]
pub(crate) mod tests;
