//! 应用设置（壳的设置弹窗里那一页，D-144）。
//!
//! 页面状态是 [`view::SettingsPage`]，视图按 Kit 的分法拆成几个渲染函数：工作台骨架与
//! 检索在 `view`，共享控件在 `view/controls`，各分区一个文件（`view/preferences` 的通用 /
//! 网络、`view/mirrors`、`view/doctor`、`view/translation`、`view/agents`、`view/storage`、
//! `view/about`）；动作在 `actions`，域桥在 `bridge`。状态与检索这些不碰界面框架的
//! 文件原样从 Kit 搬来。页面交给壳的那一面（[`crate::shell::PageHost`]）在 `host`。

pub(crate) mod about_state;
pub(crate) mod actions;
pub(crate) mod agent_connections_state;
pub(crate) mod bridge;
pub(crate) mod gh_mirror_state;
pub(crate) mod host;
pub(crate) mod managed_skills_state;
pub(crate) mod network_doctor_state;
pub(crate) mod parts;
pub(crate) mod real_data;
pub(crate) mod sections;
pub(crate) mod settings_search;
pub(crate) mod settings_state;
pub(crate) mod settings_strings;
pub(crate) mod skill_updates_state;
pub(crate) mod storage_state;
pub(crate) mod translation_state;
pub(crate) mod view;

#[cfg(test)]
mod fake_bridge;
#[cfg(test)]
pub(crate) mod tests;
