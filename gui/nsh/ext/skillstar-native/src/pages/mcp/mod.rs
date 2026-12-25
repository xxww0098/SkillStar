//! 外部 MCP 服务管理与调用监控。
//!
//! 页面状态是 [`view::McpPage`]，视图照 Kit 的分法拆成几个渲染函数：顶栏在
//! `view/toolbar`，服务列表在 `view/catalog`（服务行在 `view/server`），详情抽屉在
//! `view/details`（智能体在 `view/agents`、工具在 `view/tools`），同步提醒与发现条、
//! 批量胶囊在 `view/discovery`，商店在 `view/store`，调用监控在 `view/calls` 与
//! `view/monitor`（路由器状态条在 `view/status`），弹窗画在 `dialog_view`
//! （编辑器 / 商店安装 / 冲突 / 备份四张，表单在 `forms/`）。动作与域桥的接线在
//! `actions`；域数据、页面状态机、筛选排序、表单校验、格式化和文案表（`bridge` /
//! `real_bridge` / `real_data` / `types` / `state_filters` / `calls_state` /
//! `calls_format` / `store_state` / `editor_validation` / `detail_helpers` /
//! `mcp_strings`）不碰界面框架，原样从 Kit 搬来。页面交给壳的那一面
//! （[`crate::shell::PageHost`]）在 `host`。

pub(crate) mod actions;
pub(crate) mod bridge;
pub(crate) mod calls_format;
pub(crate) mod calls_state;
pub(crate) mod detail_helpers;
pub(crate) mod dialog_view;
pub(crate) mod editor_validation;
pub(crate) mod forms;
pub(crate) mod mcp_strings;
pub(crate) mod real_bridge;
pub(crate) mod real_data;
pub(crate) mod state_filters;
pub(crate) mod store_state;
pub(crate) mod types;
pub(crate) mod view;
pub(crate) use view::PageCx;

#[cfg(test)]
mod fake_bridge;
pub(crate) mod host;
#[cfg(test)]
pub(crate) mod tests;
