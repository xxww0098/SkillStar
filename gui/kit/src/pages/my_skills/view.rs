//! 我的技能工作区、详情与模态窗口。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::i18n::{self, Locale};
use crate::pages::my_skills::channels_state::ChannelsState;
use crate::pages::my_skills::channels_workspace_view;
use crate::pages::my_skills::detail_track_view;
use crate::pages::my_skills::empty_states::{
    connection_failed_text, empty_search_desc_key, is_empty_library, is_empty_search,
};
use crate::pages::my_skills::extras_strings::etf;
use crate::pages::my_skills::filters::{MySkillsScope, SORT_OPTIONS, SkillType, SortOption};
use crate::pages::my_skills::import_modal_sections;
use crate::pages::my_skills::import_modal_state::{Phase as ImportModalPhase, ScanView, ShareView};
use crate::pages::my_skills::origin_menu::origin_count;
use crate::pages::my_skills::origin_panel_view;
use crate::pages::my_skills::reader_host_view;
use crate::pages::my_skills::reader_style_menu::ReaderStyleMenuState;
use crate::pages::my_skills::skill_card_logic::{
    SkillSource, SkillStatusPill, card_rail_slots, description_text, skill_source,
    skill_status_pill, upstream_problem_label_key,
};
use crate::pages::my_skills::skill_reader_state::ReaderPhase;
use crate::pages::my_skills::state::MySkillsState;
use crate::pages::my_skills::update_icon;

#[derive(Default)]
pub struct MySkillsPage {
    pub board_scroll: crate::scroll_top::BoardScroll,
    pub board_width: crate::card_shell::BoardWidth,
    pub bus: Option<Entity<crate::events::ShellEventBus>>,
    pub state: MySkillsState,
    pub locale: Locale,
    pub mode: crate::theme::ThemeMode,
    pub channels: ChannelsState,
    pub channels_connected: bool,
    pub channels_auth_expired: bool,
    pub origin_menu_open: bool,
    pub reinstall_slow: bool,
    pub reinstall_timer: Option<Task<()>>,
    pub sort_menu_open: bool,
    pub reader_open: Option<String>,
    pub opened_folder: Option<String>,
    pub reader_phase: ReaderPhase,
    pub reader_revealed: bool,
    pub reader_show_translation: bool,
    pub reader_epoch: u64,
    pub reader_notice: Option<String>,
    pub reader_lookup: BTreeMap<String, String>,
    pub reader_failed: BTreeSet<String>,
    pub reader_inflight: BTreeSet<String>,
    pub reader_needs: Vec<bool>,
    pub reader_blocked: bool,
    pub reader_rejection: bool,
    pub reader_config_error: bool,
    pub reader_style: ReaderStyleMenuState,
    pub import_flow: super::import_job::ImportFlow,
    pub dialogs_hosted: bool,
    pub import_modal: Option<ImportModalPhase>,
    pub import_scan: Option<ScanView>,
    pub import_selected: BTreeSet<String>,
    pub import_filter: String,
    pub import_url: String,
    pub import_share_detected: bool,
    pub import_history: Vec<String>,
    pub import_progress_label: String,
    pub import_error: Option<String>,
    pub import_installed_count: usize,
    pub import_share: Option<ShareView>,
    pub import_pack_name: String,
    pub import_audits: Vec<crate::pages::my_skills::import_modal_state::AuditRow>,
    pub drawer_translate: crate::pages::my_skills::drawer_translate::DrawerTranslateState,
    pub drawer_show_translation: bool,
    pub batch_translating: bool,
    pub drawer_lookup: BTreeMap<String, String>,
    pub drawer_epoch: u64,
    pub links: super::actions::LinkSaves,
    pub library_epoch: u64,
    pub check_after_reload: bool,
    pub drawer_extras: crate::pages::my_skills::detail_drawer_actions::DrawerExtrasDto,
    pub github_sign_in_open: bool,
    pub github_hosted: bool,
    pub github_generation: u64,
    pub github_poll_busy: bool,
    pub github_expires_at: i64,
    pub github_next_poll: u64,
    pub github_copied: bool,
    pub github_sign_in_phase: String,
    pub github_sign_in_code: String,
    pub github_sign_in_error: String,
    /// 设备授权验证地址（`DeviceAuthorization.verification_uri`）。
    pub github_sign_in_uri: String,
    /// GitHub 登录弹层的设备授权桥（产品入口挂真桥；测试可注入假桥）。
    pub github_sign_in_bridge:
        Option<Rc<dyn crate::pages::my_skills::github_sign_in_view::GitHubSignInBridge>>,
    pub publish_open: bool,
    pub publish_epoch: u64,
    pub publish_copied: bool,
    pub publish_phase: String,
    pub publish_repo_input: String,
    pub publish_repo_error: String,
    pub publish_private: bool,
    pub publish_desc: String,
    pub publish_done_url: String,
    pub publish_source_folder: String,
    pub publish_install_instructions: Vec<(String, String)>,
    pub publish_submit_failed: bool,
    pub publish_error: String,
    pub publish_ready_user: String,
    /// 真实动作桥（产品入口由 ShellView::new_bootstrapped 挂上；测试可注入假桥）。
    pub actions: Option<Rc<dyn crate::pages::my_skills::actions::MySkillsActions>>,
    /// 余项动作桥（task-13：导入链 / 发布 / 阅读器）。
    pub residual_actions:
        Option<Rc<dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions>>,
    /// channels 工作区真实桥（产品入口由 actions::wire_real_actions 挂上；测试可注入假桥）。
    pub channels_bridge: Option<Rc<dyn crate::pages::my_skills::channels_wiring::ChannelsBridge>>,
    /// Quick Pack 的成员（install 成功时记下，pack create 用）。
    pub import_pack_members: Vec<String>,
    /// 发布目标技能名（预检 / 提交共用）。
    pub publish_skill_name: String,
    /// `not_installed` 相的 Git 下载地址。
    pub publish_git_download_url: String,
}

mod canvas;
mod selection;
mod toolbar;

impl MySkillsPage {
    pub fn new(state: MySkillsState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }
}

impl EventEmitter<crate::toolbar::BarHeight> for MySkillsPage {}

impl Render for MySkillsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        let body = if self.state.scope == MySkillsScope::Channels {
            channels_workspace_view::channels_workspace(self, cx).into_any_element()
        } else {
            self.canvas(window.viewport_size(), cx).into_any_element()
        };
        crate::toolbar::page_root(cx)
            .id("my-skills-page")
            .flex()
            .flex_col()
            .size_full()
            .child(crate::caption::band(self.toolbar(window, cx), caption))
            .child(crate::chrome::workspace_pane(self.mode).child(body).when(
                self.state.scope == MySkillsScope::Local && self.state.selected_skill.is_some(),
                |this| this.child(detail_track_view::detail_track(self, cx)),
            ))
            .when(!self.dialogs_hosted, |el| {
                el.child(reader_host_view::reader_host(
                    self,
                    window.viewport_size(),
                    cx,
                ))
            })
            .when(!self.dialogs_hosted, |el| {
                el.child(import_modal_sections::import_modal_host(self, cx))
            })
            .when(
                !self.dialogs_hosted && self.channels.modal.is_some(),
                |el| el.child(channels_workspace_view::channels_modal_host(self, cx)),
            )
            .when(!self.github_hosted, |root| {
                root.child(super::github_sign_in_view::github_sign_in_host(self, cx))
            })
            .when(!self.dialogs_hosted, |el| {
                el.child(crate::pages::my_skills::publish_modal_view::publish_modal_host(self, cx))
            })
            .test_support()
    }
}

fn sort_option_label_key(option: SortOption) -> &'static str {
    match option {
        SortOption::Smart => "toolbar.sortSmart",
        SortOption::Updated => "toolbar.updated",
        SortOption::Name => "toolbar.sortName",
    }
}
