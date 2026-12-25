//! 「我的技能」页（my_skills）—— D-144 迁移的最大一页：技能卡看板、筛选与多选、
//! 详情抽屉与阅读器、导入（本地 / 仓库 / 分享码 / 从别的工具）、发布到 GitHub、
//! GitHub 登录、共享频道工作区和残留页。
//!
//! 不碰界面框架的文件（状态、桥接、类型、纯函数和它们的单测）从 Kit 原样搬来；
//! 视图按 nsh 页面模型重写（手册 §2），页面交给壳的那一面（[`crate::shell::PageHost`]）
//! 在 `host`。

pub(crate) mod actions;
pub(crate) mod canvas;
pub(crate) mod canvas_card;
pub(crate) mod card_translate;
pub(crate) mod channels_state;
pub(crate) mod channels_strings;
pub(crate) mod channels_types;
pub(crate) mod channels_view;
pub(crate) mod channels_wiring;
pub(crate) mod channels_wiring_actions;
pub(crate) mod channels_modals;
pub(crate) mod channels_workspace_view;
pub(crate) mod detail_drawer_actions;
pub(crate) mod detail_drawer_slot;
pub(crate) mod detail_track_view;
pub(crate) mod empty_states;
pub(crate) mod dialog_view;
pub(crate) mod host;
pub(crate) mod detail_facts;
pub(crate) mod drawer_translate;
pub(crate) mod extras_strings;
pub(crate) mod github_entry_actions;
pub(crate) mod github_sign_in_view;
pub(crate) mod filters;
pub(crate) mod import_flow;
pub(crate) mod import_job;
pub(crate) mod import_modal_state;
pub(crate) mod import_modal_sections;
pub(crate) mod import_modal_view;
pub(crate) mod publish_modal_view;
pub(crate) mod publish_strings;
pub(crate) mod reader_blocks;
pub(crate) mod reader_strings;
pub(crate) mod reader_style;
pub(crate) mod reader_style_menu;
pub(crate) mod reader_translation;
pub(crate) mod reader_host_view;
pub(crate) mod real_data;
pub(crate) mod residual_actions;
pub(crate) mod residual_page;
pub(crate) mod sidebar_github;
pub(crate) mod sidebar_github_view;
pub(crate) mod skill_card_logic;
pub(crate) mod skill_reader_state;
pub(crate) mod state;
pub(crate) mod toolbar_layout;
pub(crate) mod toolbar_view;
pub(crate) mod update_icon;
pub(crate) mod origin_menu;
pub(crate) mod origin_panel_view;
pub(crate) mod selection;
pub(crate) mod selection_bar;
pub(crate) mod updates;
pub(crate) mod view;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use view::MySkillsPage;
