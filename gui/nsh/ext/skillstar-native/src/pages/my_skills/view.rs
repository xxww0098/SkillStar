//! 「我的技能」页的页面状态：Kit 的 `MySkillsPage` 字段原样搬来，按 nsh 页面模型
//! 收敛三处——壳代管弹窗的开关（`dialogs_hosted` / `github_hosted`）与事件总线
//! （`bus`）、页面自持的主题模式（`mode`）没有对应物：弹窗一律画在页面自己的
//! `layer_view`（壳经 [`crate::shell::PageHost`] 接），跨页事件走
//! [`crate::events`]，主题读全局信号 [`crate::theme::mode`]。
//!
//! 视图按批搬：主看板在 `view/`（canvas / toolbar / selection），详情抽屉与阅读器在
//! `detail_track_view` / `reader_host_view`，导入、发布、GitHub 登录与共享频道工作区
//! 各在自己的文件，弹窗都挂在 [`crate::shell::workspace::pane_layer`] /
//! [`crate::chrome::modal`] 的层里（`dialog_view`）。

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::i18n::Locale;
use crate::page::Cx;
use crate::pages::my_skills::channels_state::ChannelsState;
use crate::pages::my_skills::detail_drawer_actions::DrawerExtrasDto;
use crate::pages::my_skills::filters::MySkillsScope;
use crate::pages::my_skills::import_job::ImportFlow;
use crate::pages::my_skills::import_modal_state::{AuditRow, Phase as ImportModalPhase, ScanView, ShareView};
use crate::pages::my_skills::reader_style_menu::ReaderStyleMenuState;
use crate::pages::my_skills::skill_reader_state::ReaderPhase;
use crate::pages::my_skills::state::MySkillsState;

/// 技能页的句柄。
pub(crate) type PageCx = Cx<MySkillsPage>;

/// 我的技能页。
#[derive(Default)]
pub(crate) struct MySkillsPage {
    pub(crate) board_scroll: crate::scroll_top::BoardScroll,
    /// 等译文时那枚图标的扫光（阅读器和详情抽屉共用一把）。
    pub(crate) translation_sweep: crate::icons::Sweep,
    pub(crate) board_width: crate::card_shell::BoardWidth,
    pub(crate) state: MySkillsState,
    pub(crate) locale: Locale,
    pub(crate) channels: ChannelsState,
    pub(crate) channels_connected: bool,
    pub(crate) channels_auth_expired: bool,
    /// 侧栏 GitHub 入口的连接摘要（Kit 存在壳上；nsh 的入口归这一页）。
    pub(crate) github_auth: super::sidebar_github::GitHubAuthSummary,
    /// 「刷新」在后台跑着：刷新和退出都不接第二次。
    pub(crate) github_refresh_busy: bool,
    /// 侧栏 GitHub 入口的域桥（摘要 / 刷新 / 退出；产品入口挂真桥，测试可注入假桥）。
    pub(crate) github_bridge: Option<Rc<dyn super::sidebar_github::SidebarGitHubBridge>>,
    pub(crate) origin_menu_open: bool,
    pub(crate) reinstall_slow: bool,
    pub(crate) reinstall_timer: Option<Spawned<()>>,
    pub(crate) sort_menu_open: bool,
    pub(crate) reader_open: Option<String>,
    pub(crate) opened_folder: Option<String>,
    pub(crate) reader_phase: ReaderPhase,
    pub(crate) reader_revealed: bool,
    pub(crate) reader_show_translation: bool,
    pub(crate) reader_display_mode: ss_core::translation::ReaderDisplayMode,
    pub(crate) reader_epoch: u64,
    pub(crate) reader_notice: Option<String>,
    pub(crate) reader_lookup: BTreeMap<String, String>,
    pub(crate) reader_failed: BTreeSet<String>,
    pub(crate) reader_inflight: BTreeSet<String>,
    pub(crate) reader_needs: Vec<bool>,
    pub(crate) reader_blocked: bool,
    pub(crate) reader_rejection: bool,
    pub(crate) reader_config_error: bool,
    pub(crate) reader_style: ReaderStyleMenuState,
    pub(crate) import_flow: ImportFlow,
    pub(crate) import_modal: Option<ImportModalPhase>,
    pub(crate) import_scan: Option<ScanView>,
    pub(crate) import_selected: BTreeSet<String>,
    pub(crate) import_filter: String,
    pub(crate) import_url: String,
    pub(crate) import_share_detected: bool,
    pub(crate) import_history: Vec<String>,
    pub(crate) import_progress_label: String,
    pub(crate) import_error: Option<String>,
    pub(crate) import_installed_count: usize,
    pub(crate) import_share: Option<ShareView>,
    pub(crate) import_pack_name: String,
    pub(crate) import_audits: Vec<AuditRow>,
    pub(crate) drawer_translate: crate::pages::my_skills::drawer_translate::DrawerTranslateState,
    pub(crate) drawer_show_translation: bool,
    pub(crate) batch_translating: bool,
    pub(crate) drawer_lookup: BTreeMap<String, String>,
    pub(crate) drawer_epoch: u64,
    pub(crate) links: crate::pages::my_skills::actions::LinkSaves,
    pub(crate) library_epoch: u64,
    pub(crate) check_after_reload: bool,
    pub(crate) drawer_extras: DrawerExtrasDto,
    /// `drawer_extras` 当前归属的技能名：刷新同一技能时保留旧内容直到新结果到达，
    /// 避免异步重查期间同源未安装技能与恢复卡短暂消失引发详情栏闪动和滚动条被夹回顶部。
    pub(crate) drawer_extras_skill: Option<String>,
    pub(crate) github_sign_in_open: bool,
    pub(crate) github_generation: u64,
    pub(crate) github_poll_busy: bool,
    pub(crate) github_expires_at: i64,
    pub(crate) github_next_poll: u64,
    pub(crate) github_copied: bool,
    pub(crate) github_sign_in_phase: String,
    pub(crate) github_sign_in_code: String,
    pub(crate) github_sign_in_error: String,
    /// 设备授权验证地址（`DeviceAuthorization.verification_uri`）。
    pub(crate) github_sign_in_uri: String,
    /// GitHub 登录弹层的设备授权桥（产品入口挂真桥；测试可注入假桥）。
    pub(crate) github_sign_in_bridge:
        Option<Rc<dyn crate::pages::my_skills::github_sign_in_view::GitHubSignInBridge>>,
    pub(crate) publish_open: bool,
    pub(crate) publish_epoch: u64,
    pub(crate) publish_copied: bool,
    pub(crate) publish_phase: String,
    pub(crate) publish_repo_input: String,
    pub(crate) publish_repo_error: String,
    pub(crate) publish_private: bool,
    pub(crate) publish_desc: String,
    pub(crate) publish_done_url: String,
    pub(crate) publish_source_folder: String,
    pub(crate) publish_install_instructions: Vec<(String, String)>,
    pub(crate) publish_submit_failed: bool,
    pub(crate) publish_error: String,
    pub(crate) publish_ready_user: String,
    /// 真实动作桥（产品入口由 [`crate::pages::my_skills::actions::wire_real_actions`]
    /// 挂上；测试可注入假桥）。
    pub(crate) actions: Option<Rc<dyn crate::pages::my_skills::actions::MySkillsActions>>,
    /// 余项动作桥（导入链 / 发布 / 阅读器）。
    pub(crate) residual_actions:
        Option<Rc<dyn crate::pages::my_skills::residual_actions::MySkillsResidualActions>>,
    /// channels 工作区真实桥（产品入口由 `actions::wire_real_actions` 挂上；测试可注入假桥）。
    pub(crate) channels_bridge: Option<Rc<dyn crate::pages::my_skills::channels_wiring::ChannelsBridge>>,
    /// Quick Pack 的成员（install 成功时记下，pack create 用）。
    pub(crate) import_pack_members: Vec<String>,
    /// 发布目标技能名（预检 / 提交共用）。
    pub(crate) publish_skill_name: String,
    /// `not_installed` 相的 Git 下载地址。
    pub(crate) publish_git_download_url: String,
    /// 顶栏量到的高度（[`crate::toolbar::page_bar`] 写）：壳给浮层让位的依据。
    pub(crate) bar_height: f32,
    /// ⌘F 交下来的那一次：下一轮重画把焦点放进搜索框，只管一轮。
    pub(crate) focus_search: bool,
    /// 这一页在不在前（壳经 `set_active` 同步）：页面级的层只在前时报 `Modal`。
    /// 默认在前——壳的缺省当前页就是技能页，挂载时的同步会再对一遍。
    pub(crate) page_active: bool,
}

impl MySkillsPage {
    /// Kit 的 `MySkillsPage::new(state)`：装一份初始状态。
#[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn new(state: MySkillsState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    /// 页面在壳里（[`crate::pages::my_skills::host::MySkillsHost::new`]）建好之后的
    /// 接线：真实动作桥 + 跨页订阅。
    #[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/view.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
    pub(crate) fn wire_for_shell(&mut self) {
        // 快照初始为空、不在前台不读：等第一次激活（Kit 的 ShellView::new_bootstrapped
        // 只在启动时装一次快照；nsh 的常驻页面改为激活时读，行为见 host）。
    }

    /// 这一页在不在前。
    pub(crate) fn is_page_active(&self) -> bool {
        self.page_active
    }

    /// 此刻有没有这一页的弹窗开着（壳派 Esc 看的口，Kit 壳 `menu_key`）。GitHub 登录和
    /// 没停到后台的导入是整窗层：别的页在前也归这一页收；共享频道弹窗、发布和阅读器
    /// 只在这一页在前时收。
    pub(crate) fn dialog_open(&self) -> bool {
        self.github_sign_in_open
            || (self.import_modal.is_some() && !self.import_flow.parked)
            || (self.is_page_active()
                && (self.publish_open
                    || self.reader_open.is_some()
                    || self.channels.modal.is_some()))
    }

    /// Esc 收最上面那层，次序照 Kit 壳的 `menu_key`：GitHub 登录 → 共享频道弹窗 → 导入
    /// 弹窗 → 发布 → 阅读器的样式菜单 → 阅读器。
    pub(crate) fn dismiss_top_dialog(&mut self, cx: &PageCx) {
        if self.github_sign_in_open {
            self.dismiss_github_sign_in(cx);
            return;
        }
        if self.is_page_active() && self.channels.modal.is_some() {
            self.close_channels_modal(cx);
            return;
        }
        if self.import_modal.is_some() && !self.import_flow.parked {
            self.close_import(cx);
            return;
        }
        if !self.is_page_active() {
            return;
        }
        if self.publish_open {
            self.dismiss_publish(cx);
            return;
        }
        if self.reader_style.open {
            self.reader_style.close();
            cx.notify();
            return;
        }
        if self.reader_open.is_some() {
            self.close_reader(cx);
        }
    }

    /// 技能页的视图：顶栏，工作区面板（本地看板 / 共享频道工作区，开着详情时右侧带
    /// 详情列）。
    ///
    /// `focus_search`：这一轮重画把焦点交给搜索框（⌘F）。批次骨架：详情列、弹窗层
    /// 与共享频道工作区按批往里填。
    pub(crate) fn root(page: &MySkillsPage, cx: &PageCx, focus_search: bool) -> AnyElement {
        let theme = crate::theme::mode().get();
        let body = if page.state.scope == MySkillsScope::Channels {
            super::channels_workspace_view::channels_workspace(page, cx)
        } else {
            super::canvas::canvas(page, cx)
        };
        let pane = crate::chrome::workspace_pane(theme).child(body);
        // 选中技能时右侧的详情列（Kit 的 workspace_pane .when(detail)）。
        let pane = if page.state.scope == MySkillsScope::Local
            && page.state.selected_skill.is_some()
        {
            pane.child(super::detail_track_view::detail_track(page, cx))
        } else {
            pane
        };
        crate::toolbar::page_root()
            .child(super::toolbar_view::toolbar(page, cx, focus_search))
            .child(pane)
            .into_element()
    }
}
