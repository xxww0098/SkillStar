//! 项目工作区、技能分配与副本管理。
//!
//! 页面状态是 [`view::ProjectsPage`]，视图照 Kit 的分法拆成几个渲染函数：顶栏和项目列表在
//! `view`，详情在 `detail`，弹窗在 `dialog_view`，后台任务在 `view/jobs`；域数据、页面状态和
//! 对话框的状态机（`bridge` / `real_bridge` / `model` / `state` / `flow` / `dialogs`）不碰界面
//! 框架，原样从 Kit 搬来。页面交给壳的那一面（[`crate::shell::PageHost`]）在 `host`。

pub(crate) mod agent_item;
pub(crate) mod bridge;
pub(crate) mod detail;
pub(crate) mod dialog_view;
pub(crate) mod dialogs;
#[cfg(test)]
mod fake_bridge;
pub(crate) mod flow;
pub(crate) mod host;
pub(crate) mod model;
pub(crate) mod pending_plan;
pub(crate) mod real_bridge;
pub(crate) mod real_data;
pub(crate) mod state;
pub(crate) mod strings;
pub(crate) mod view;

pub(crate) use view::ProjectsPage;

#[cfg(test)]
pub(crate) mod tests;
