//! GPUI Kit 工作区、侧栏和跨页事件。

mod backdrop;
mod menu;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod progress;
mod quit;
mod sidebar;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tray_glue;
mod update;
mod workspace;
use crate::icons::brand_icon_image;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::events::{ShellEvent, ShellEventBus, ToastRequest, subscribe_notify};
use crate::i18n::{self, Locale};
use crate::layout::{NAV_GAP, NAV_ROW_H, RAIL_COLLAPSED_W, RAIL_W, SHELL_GAP};
use crate::nav::{PageId, RailMode, SKILLS_NAV, ShellState};
use crate::notice_band_view::NoticeBandView;
use crate::pages::accounts::rail::{AccountsRailView, accounts_rail_element};
use crate::pages::accounts::view::AccountsPage;
use crate::pages::marketplace::publisher::view::PublisherPage;
use crate::pages::marketplace::view::MarketplacePage;
use crate::pages::mcp::view::McpPage;
use crate::pages::my_skills::view::MySkillsPage;
use crate::pages::projects::view::ProjectsPage;
use crate::pages::settings::view::SettingsPage;
use crate::pages::skill_cards::view::SkillCardsPage;
use crate::sidebar_github::{self, GitHubAuthSummary, SidebarGitHubBridge};
use crate::theme::{ThemeMode, Token};
use crate::theme_wiring;

/// `sidebar-theme` 的写入：和设置页「外观」写同一个 `gui_prefs.json` 的
/// `background_style` 字段（current / paper），重启后仍生效。
fn persist_theme_mode(mode: ThemeMode) {
    let mut prefs = crate::pages::settings::bridge::load_gui_prefs();
    prefs.background_style = if mode.is_light() {
        "paper".to_string()
    } else {
        "current".to_string()
    };
    if let Err(error) = crate::pages::settings::bridge::real_bridge().save_prefs(&prefs) {
        crate::events::toast(
            format!("保存主题失败：{error}"),
            crate::events::ToastTone::Error,
        );
    }
}

/// 壳的顶层视图：左边 rail（Skills 导航），右边主面板。
#[derive(Default)]
pub struct ShellView {
    state: ShellState,
    account_glide: crate::motion::Glide,
    nav_glide: crate::motion::Glide,
    mode_glide: crate::motion::Glide,
    menu: menu::ApplicationMenu,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    progress: progress::Indicator,
    quit_prompt: Option<gpui_kit::component::dialog::DialogId>,
    /// 「安装并重启」已经在暂存更新：重复的点击不再起一轮。
    updating: bool,
    sky: Option<Entity<backdrop::Sky>>,
    workspace_drawn: bool,
    accounts_visible: bool,
    modal_backdrop: Option<Arc<RenderImage>>,
    overlay_shown: bool,
    overlay_focus: Vec<crate::chrome::focus::Scope>,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    tray: Option<crate::tray::Tray>,
    locale: Locale,
    mode: ThemeMode,
    bus: Option<Entity<ShellEventBus>>,
    _bus_subscription: Option<Subscription>,
    /// my_skills 页的 keep-alive 实体。
    my_skills_page: Option<Entity<MySkillsPage>>,
    /// marketplace 页的 keep-alive 实体。
    marketplace_page: Option<Entity<MarketplacePage>>,
    document_visible: bool,
    market_document: Option<(String, String)>,
    bar_heights: std::collections::HashMap<PageId, Pixels>,
    market_jobs: Option<Entity<crate::pages::marketplace::progress::Jobs>>,
    /// 发布者详情页的 keep-alive 实体。
    publisher_page: Option<Entity<PublisherPage>>,
    /// Projects 页的 keep-alive 实体。
    projects_page: Option<Entity<ProjectsPage>>,
    /// skill_cards 页的 keep-alive 实体。
    skill_cards_page: Option<Entity<SkillCardsPage>>,
    /// mcp 页的 keep-alive 实体。
    mcp_page: Option<Entity<McpPage>>,
    /// 设置页的 keep-alive 实体。
    settings_page: Option<Entity<SettingsPage>>,
    /// accounts 页的 keep-alive 实体。
    accounts_page: Option<Entity<AccountsPage>>,
    /// Notice band（全局 toast）。
    notice_band: Option<Entity<NoticeBandView>>,
    /// 通知通道订阅写入的待处理队列（render 时转给 NoticeBandView）。
    notice_queue: Rc<RefCell<Vec<ToastRequest>>>,
    notice_subscription: Option<usize>,
    /// Sidebar GitHub 登录入口的摘要状态。
    github_auth: GitHubAuthSummary,
    github_refresh_busy: bool,
    /// Sidebar GitHub 动作桥（产品入口装真桥；测试可注入假桥）。
    github_auth_bridge: Option<Rc<dyn SidebarGitHubBridge>>,
    /// `sidebar-theme` 的 gui_prefs 落盘只在产品入口开启（`ShellView::new` 的测试不写盘）。
    persist_theme: bool,
    subscriptions: Vec<Subscription>,
}

impl ShellView {
    /// 产品入口（`ss_gui_kit::run`）用：在 `new` 之后把真实 my_skills 快照装进页面。
    pub fn new_bootstrapped(cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(cx);
        this.persist_theme = true;
        menu::install(cx);
        this.github_auth = sidebar_github::RealSidebarGitHubBridge.summary();
        this.github_auth_bridge = Some(Rc::new(sidebar_github::RealSidebarGitHubBridge));
        if let Some(page) = this.my_skills_page.as_ref() {
            let state = crate::pages::my_skills::real_data::load_my_skills_state();
            page.update(cx, |page, cx| {
                crate::pages::my_skills::actions::wire_real_actions(page);
                page.github_hosted = true;
                page.channels_connected =
                    sidebar_github::sidebar_github_is_connected(&this.github_auth);
                page.channels_auth_expired = this.github_auth.state == "expired";
                page.state = state;
                page.maybe_check_updates(cx);
                cx.notify();
            });
        }
        if let Some(page) = this.marketplace_page.as_ref() {
            page.update(cx, |page, cx| {
                page.set_bridge(crate::pages::marketplace::bridge::real_bridge());
                page.load_initial(cx);
            });
        }
        if let Some(page) = this.skill_cards_page.as_ref() {
            page.update(cx, |page, _| {
                crate::pages::skill_cards::real_bridge::install_skill_cards_bridges(page);
                page.defer_snapshots();
            });
        }
        if let Some(page) = this.projects_page.as_ref() {
            page.update(cx, |page, _| {
                crate::pages::projects::real_bridge::install_projects_bridge(page);
            });
        }
        if let Some(page) = this.mcp_page.as_ref() {
            let state = crate::pages::mcp::real_data::load_mcp_state();
            page.update(cx, |page, cx| {
                crate::pages::mcp::bridge::attach_mcp_bridge(page);
                page.state = state;
                cx.notify();
            });
        }
        if let Some(page) = this.accounts_page.as_ref() {
            let state = crate::pages::accounts::real_data::initial_state();
            page.update(cx, |page, cx| {
                crate::pages::accounts::bridge::attach_accounts_bridge(page);
                cx.on_app_quit(|page, cx| {
                    page.close_add_dialog(cx);
                    async {}
                })
                .detach();
                cx.on_release(|page, _| {
                    if let (Some(login), Some(bridge)) = (&page.add.login, &page.bridge) {
                        bridge.cancel_login(&login.login_id);
                    }
                })
                .detach();
                page.state = state;
                cx.notify();
            });
        }
        if let Some(page) = this.settings_page.as_ref() {
            let state = crate::pages::settings::real_data::load_settings_state();
            this.locale = i18n::normalize_locale(&state.prefs.language);
            let paper = state.prefs.background_style == "paper";
            page.update(cx, |page, cx| {
                crate::pages::settings::bridge::attach_settings_bridge(page);
                page.state = state;
                cx.notify();
            });
            if paper {
                this.mode = ThemeMode::Paper;
                theme_wiring::apply(cx, ThemeMode::Paper);
            }
        }
        this.sync_pages(cx);
        this.follow_update(cx);
        if let Some(page) = &this.accounts_page {
            let warmup = this.tray_quota_enabled(cx) || this.state.current_page == PageId::Accounts;
            page.update(cx, |page, cx| page.load_initial(warmup, cx));
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            this.tray = Some(crate::tray::Tray::listen(cx));
            this.sync_tray(cx);
        }
        // 调试/截屏专用：SKILLSTAR_UI_PAGE=publisher_detail 时给一个真实发布者
        // （默认 nvidia，可用 SKILLSTAR_UI_PUBLISHER 覆盖）。正常入口由官方 tab
        // 的 PublisherRef 事件走 SelectPublisher。
        if this.state.current_page == PageId::PublisherDetail
            && let Some(page) = this.publisher_page.as_ref()
        {
            let name =
                std::env::var("SKILLSTAR_UI_PUBLISHER").unwrap_or_else(|_| "nvidia".to_string());
            page.update(cx, |page, cx| page.open_publisher(&name, true, cx));
        }
        this
    }

    /// 建视图并接上跨页事件总线（`cx.subscribe(&bus, ...)`）。
    pub fn new(cx: &mut Context<Self>) -> Self {
        let bus = cx.new(|_| ShellEventBus);
        let subscription = cx.subscribe(&bus, |this, _bus, event: &ShellEvent, cx| match event {
            ShellEvent::SelectPage(page) => {
                this.state.set_current_page(*page);
                cx.notify();
            }
            ShellEvent::DismissNotice(key) => {
                this.notice_queue
                    .borrow_mut()
                    .retain(|n| n.replace_key.as_deref() != Some(*key));
                if let Some(band) = &this.notice_band {
                    band.update(cx, |band, cx| band.dismiss_key(key, cx));
                }
            }
            ShellEvent::RequestThemeMode(mode) => {
                this.switch_theme(*mode, cx);
                cx.notify();
            }
            ShellEvent::SelectPublisher(publisher) => {
                this.state.set_current_page(PageId::PublisherDetail);
                if let Some(page) = this.publisher_page.as_ref() {
                    page.update(cx, |page, cx| {
                        page.open_publisher(&publisher.name, this.persist_theme, cx)
                    });
                }
                cx.notify();
            }
            ShellEvent::GitHubRefresh => this.github_refresh_clicked(cx),
            ShellEvent::GitHubLogout => this.github_logout_clicked(cx),
            ShellEvent::GitHubExpired => {
                this.github_auth.state = "expired".into();
                if let Some(page) = &this.my_skills_page {
                    page.update(cx, |p, cx| {
                        p.channels_connected = false;
                        p.channels_auth_expired = true;
                        if let Some(gh) = p.state.github.as_mut() {
                            gh.state = "expired".into();
                        }
                        cx.notify();
                    });
                }
                cx.notify();
            }
            ShellEvent::GitHubFlowChanged => {
                if let Some(page) = &this.my_skills_page {
                    let page = page.read(cx);
                    this.github_auth.polling =
                        matches!(page.github_sign_in_phase.as_str(), "starting" | "waiting");
                    this.github_auth.user_code = this
                        .github_auth
                        .polling
                        .then(|| page.github_sign_in_code.clone());
                    if page.github_sign_in_phase == "connected" {
                        this.github_auth.state = "connected".into();
                        this.github_auth.login =
                            page.state.github.as_ref().and_then(|gh| gh.login.clone());
                    }
                }
                cx.notify();
            }
            ShellEvent::GroupsChanged => {
                if let Some(page) = &this.my_skills_page {
                    page.update(cx, |page, cx| page.reload_after_import(cx));
                }
            }
            ShellEvent::SkillsChanged => {
                if let Some(page) = &this.my_skills_page {
                    page.update(cx, |page, cx| {
                        page.check_after_reload = true;
                        page.reload_after_import(cx);
                        cx.notify();
                    });
                }
                if this.persist_theme {
                    if let Some(page) = &this.skill_cards_page {
                        page.update(cx, |page, cx| page.reload_snapshot(cx));
                    }
                    if let Some(page) = &this.marketplace_page {
                        page.update(cx, |page, cx| {
                            page.state_mut().page_cache.clear();
                            page.reload_from_local(cx);
                        });
                    }
                    if let Some(page) = &this.projects_page {
                        page.update(cx, |page, cx| page.refresh_candidates(cx));
                    }
                    if let Some(page) = &this.publisher_page {
                        page.update(cx, |page, cx| page.refresh_installed(cx));
                    }
                }
            }
            ShellEvent::ReadMarketDocument { title, markdown } => {
                this.market_document = Some((title.clone(), markdown.clone()));
                cx.notify();
            }
            ShellEvent::RequestChannelsScope => this.open_channels(cx),
            ShellEvent::RestartForUpdate => this.request_update_restart(cx),
            ShellEvent::RequestCreateGroup(request) => {
                if let Some(page) = &this.skill_cards_page {
                    page.update(cx, |page, cx| {
                        page.open_with_members(&request.initial_members, cx);
                        cx.notify();
                    });
                }
                cx.notify();
            }
            ShellEvent::RequestImportSource(request) => {
                this.state.set_current_page(PageId::MySkills);
                if let Some(page) = &this.my_skills_page {
                    page.update(cx, |page, cx| {
                        page.open_import(Some(&request.input), request.auto_scan, cx);
                        cx.notify();
                    });
                }
                cx.notify();
            }
            _ => {}
        });
        let notice_queue: Rc<RefCell<Vec<ToastRequest>>> = Rc::new(RefCell::new(Vec::new()));
        let queue = notice_queue.clone();
        let (wake, mut messages) = futures::channel::mpsc::unbounded::<()>();
        cx.spawn(async move |shell, cx| {
            use futures::StreamExt;
            while messages.next().await.is_some() {
                if shell.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        let notice_subscription = subscribe_notify(Rc::new(move |request: &ToastRequest| {
            queue.borrow_mut().push(request.clone());
            // A closed receiver means its window has already gone away.
            wake.unbounded_send(()).ok();
        }));
        let mut this = Self {
            bus: Some(bus.clone()),
            _bus_subscription: Some(subscription),
            notice_queue,
            notice_subscription: Some(notice_subscription),
            my_skills_page: Some(cx.new(|_| MySkillsPage {
                dialogs_hosted: true,
                bus: Some(bus.clone()),
                ..Default::default()
            })),
            marketplace_page: Some(cx.new(|_| MarketplacePage::default())),
            publisher_page: Some(cx.new(|_| PublisherPage::default())),
            projects_page: Some(cx.new(|_| ProjectsPage::in_shell())),
            skill_cards_page: Some(cx.new(|_| SkillCardsPage::in_shell(bus.clone()))),
            mcp_page: Some(cx.new(|_| McpPage::in_shell())),
            settings_page: Some(cx.new(|_| SettingsPage::default())),
            accounts_page: Some(cx.new(|_| AccountsPage {
                bus: Some(bus.clone()),
                ..Default::default()
            })),
            notice_band: Some(cx.new(|_| NoticeBandView::default())),
            ..Self::default()
        };
        this.subscriptions.push(
            cx.on_release(move |_, _| crate::events::unsubscribe_notify(notice_subscription)),
        );
        this.observe_toolbars(cx);
        this.subscriptions.push(Self::shortcuts(cx));
        if let Some(skills) = this.my_skills_page.as_ref() {
            let mut was_open = false;
            this.subscriptions
                .push(cx.observe(skills, move |_, page, cx| {
                    let open = page.read(cx).reinstall_slow
                        || page.read(cx).reader_open.is_some()
                        || page.read(cx).publish_open
                        || page.read(cx).import_modal.is_some()
                        || page.read(cx).channels.modal.is_some();
                    if was_open || open {
                        cx.notify();
                    }
                    was_open = open;
                }));
        }
        let jobs = cx.new(|_| crate::pages::marketplace::progress::Jobs::default());
        this.subscriptions.push(cx.observe(&jobs, |shell, _, cx| {
            if let Some(page) = &shell.marketplace_page {
                page.update(cx, |_, cx| cx.notify());
            }
            if let Some(page) = &shell.publisher_page {
                page.update(cx, |_, cx| cx.notify());
            }
            cx.notify();
        }));
        if let Some(page) = &this.marketplace_page {
            page.update(cx, |page, _| {
                page.set_bus(bus.clone());
                page.jobs = Some(jobs.clone());
            });
        }
        if let Some(page) = &this.publisher_page {
            page.update(cx, |page, _| {
                page.set_bus(bus);
                page.jobs = Some(jobs.clone());
            });
        }
        this.market_jobs = Some(jobs);
        if let (Some(settings), Some(bus)) = (&this.settings_page, &this.bus) {
            settings.update(cx, |page, _| page.set_bus(bus.clone()));
        }
        if let Some(settings) = this.settings_page.as_ref() {
            let mut revision = settings.read(cx).translation_revision;
            let mut agent_revision = settings.read(cx).agent_revision;
            this.subscriptions
                .push(cx.observe(settings, move |this, settings, cx| {
                    if agent_revision != settings.read(cx).agent_revision {
                        agent_revision = settings.read(cx).agent_revision;
                        this.agents_changed(cx);
                    }
                    let prefs = &settings.read(cx).state.prefs;
                    let locale = i18n::normalize_locale(&prefs.language);
                    let mode = if prefs.background_style == "paper" {
                        ThemeMode::Paper
                    } else {
                        ThemeMode::Current
                    };
                    let next_revision = settings.read(cx).translation_revision;
                    if this.locale != locale || revision != next_revision {
                        revision = next_revision;
                        if let Some(page) = &this.my_skills_page {
                            page.update(cx, |page, cx| page.prepare_reader(cx));
                        }
                        if let Some(page) = &this.marketplace_page {
                            page.update(cx, |page, cx| page.reset_translations(cx));
                        }
                        if let Some(page) = &this.publisher_page {
                            page.update(cx, |page, cx| page.reset_translations(cx));
                        }
                    }
                    if (this.locale, this.mode) != (locale, mode) {
                        this.locale = locale;
                        this.mode = mode;
                        this.sync_pages(cx);
                        cx.notify();
                    }
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    this.sync_tray(cx);
                }));
        }
        if let Some(mcp) = &this.mcp_page {
            let mut was_open = false;
            this.subscriptions.push(cx.observe(mcp, move |_, page, cx| {
                let open = page.read(cx).state.modal.is_some();
                if was_open || open {
                    cx.notify();
                }
                was_open = open;
            }));
        }
        if let Some(projects) = &this.projects_page {
            this.subscriptions
                .push(cx.observe(projects, |_, _, cx| cx.notify()));
        }
        if let Some(decks) = &this.skill_cards_page {
            this.subscriptions
                .push(cx.observe(decks, |_, _, cx| cx.notify()));
        }
        if let Some(accounts) = this.accounts_page.as_ref() {
            this.subscriptions
                .push(cx.observe(accounts, |_shell, _page, cx| {
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    if !_page.read(cx).native_quota
                        && let Some(tray) = &mut _shell.tray
                    {
                        tray.dismiss(cx);
                    }
                    #[cfg(any(target_os = "macos", target_os = "windows"))]
                    _shell.sync_tray(cx);
                    cx.notify();
                }));
        }
        this
    }

    pub fn bus(&self) -> Option<&Entity<ShellEventBus>> {
        self.bus.as_ref()
    }

    pub fn state(&self) -> &ShellState {
        &self.state
    }

    pub fn mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn accounts_page(&self) -> Option<&Entity<AccountsPage>> {
        self.accounts_page.as_ref()
    }

    pub fn notice_band(&self) -> Option<&Entity<NoticeBandView>> {
        self.notice_band.as_ref()
    }

    pub fn notice_subscription(&self) -> Option<usize> {
        self.notice_subscription
    }
}

impl Render for ShellView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_quit_prompt(window, cx);
        let document = self.document_layer(window.viewport_size(), cx);
        if document.is_some() && !self.document_visible {
            window.blur(cx);
        }
        self.document_visible = document.is_some();
        if self.persist_theme {
            self.sync_menu(cx);
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            self.sync_window_progress(window, cx);
            let accounts = self.state.current_page == PageId::Accounts;
            if accounts
                && !self.accounts_visible
                && let Some(page) = self.accounts_page.clone()
            {
                window
                    .on_next_frame(move |_, cx| page.update(cx, |page, cx| page.resume_usage(cx)));
            }
            self.accounts_visible = accounts;
            let decks_visible =
                self.state.current_page == PageId::SkillCards && !self.state.settings_open;
            if let Some(decks) = &self.skill_cards_page
                && decks.read(cx).is_active() != decks_visible
            {
                decks.update(cx, |page, cx| page.set_active(decks_visible, cx));
            }
            let market_active = self.state.current_page == PageId::Marketplace;
            if let Some(page) = &self.marketplace_page
                && page.read(cx).is_active() != market_active
            {
                page.update(cx, |page, cx| page.set_active(market_active, cx));
            }
            let publisher_active = self.state.current_page == PageId::PublisherDetail;
            if let Some(page) = &self.publisher_page
                && page.read(cx).active != publisher_active
            {
                page.update(cx, |page, cx| page.set_active(publisher_active, cx));
            }
            if !self.state.settings_open
                && let Some(settings) = &self.settings_page
                && (settings.read(cx).storage_preview.is_some()
                    || settings.read(cx).agent_panel_active())
            {
                settings.update(cx, |page, cx| {
                    page.cancel_storage_preview();
                    page.sync_agent_panel(false, cx);
                });
            }
            let projects_visible =
                self.state.current_page == PageId::Projects && !self.state.settings_open;
            if let Some(projects) = &self.projects_page
                && projects.read(cx).page_active != projects_visible
            {
                projects.update(cx, |page, cx| page.set_page_active(projects_visible, cx));
            }
            let mcp_visible = self.state.current_page == PageId::Mcp && !self.state.settings_open;
            if let Some(mcp) = &self.mcp_page
                && mcp.read(cx).page_active != mcp_visible
            {
                mcp.update(cx, |page, cx| page.set_page_active(mcp_visible, cx));
            }
        }
        let pending: Vec<ToastRequest> = self.notice_queue.borrow_mut().drain(..).collect();
        if let Some(band) = self.notice_band.clone() {
            if !self.state.settings_open && self.inline_dialog(cx) {
                band.update(cx, |band, cx| band.hidden(cx));
            }
            for request in pending {
                band.update(cx, |band, cx| band.display(&request, cx));
            }
        }
        let mut layers: Vec<AnyElement> = document.into_iter().collect();
        if self.state.current_page == PageId::Mcp
            && let Some(page) = &self.mcp_page
            && page.read(cx).state.modal.is_some()
        {
            layers.push(page.update(cx, |p, cx| p.modal_host(cx)));
        }
        if self.state.current_page == PageId::Projects
            && let Some(page) = &self.projects_page
            && page.read(cx).dialog_open()
        {
            layers.extend(page.update(cx, |p, cx| p.dialog_layer(cx)));
        }
        let mut pane_dialog = false;
        if let Some(page) = &self.skill_cards_page
            && page
                .read(cx)
                .dialog_open(self.state.current_page == PageId::SkillCards)
            && let Some(layer) = page.update(cx, |p, cx| p.dialog_layer(cx))
        {
            pane_dialog = page.read(cx).workspace_dialog_open();
            if pane_dialog {
                layers.push(self.dialog_pane().child(layer).into_any_element());
            } else {
                layers.push(layer);
            }
        }
        if self.state.current_page == PageId::Accounts
            && let Some(page) = &self.accounts_page
            && (page.read(cx).add.is_open() || page.read(cx).reset_confirm_account.is_some())
        {
            layers.extend(page.update(cx, |page, cx| {
                if page.add.is_open() {
                    Some(
                        crate::pages::accounts::add_dialog_view::add_dialog(page, cx)
                            .into_any_element(),
                    )
                } else {
                    page.reset_layer(cx)
                }
            }));
        }
        let mut quota_layer = false;
        if self.state.current_page != PageId::Accounts
            && let Some(page) = &self.accounts_page
            && page.read(cx).quota_popover_open
            && !page.read(cx).native_quota
        {
            quota_layer = true;
            layers.push(page.update(cx, |page, cx| {
                page.quota_popover_layer(cx).into_any_element()
            }));
        }
        if self.state.settings_open {
            layers.push(self.settings_overlay(cx));
        }
        if let Some(page) = &self.my_skills_page
            && page.read(cx).import_modal.is_some()
            && !page.read(cx).import_flow.parked
        {
            layers.push(page.update(cx, |page, cx| {
                crate::pages::my_skills::import_modal_sections::import_modal_host(page, cx)
                    .into_any_element()
            }));
        }
        if self.state.current_page == PageId::MySkills
            && let Some(page) = &self.my_skills_page
            && page.read(cx).channels.modal.is_some()
        {
            layers.push(page.update(cx, |page, cx| {
                crate::pages::my_skills::channels_workspace_view::channels_modal_host(page, cx)
                    .into_any_element()
            }));
        }
        if let Some(page) = &self.my_skills_page
            && page.read(cx).github_hosted
            && page.read(cx).github_sign_in_open
        {
            layers.push(page.update(cx, |page, cx| {
                crate::pages::my_skills::github_sign_in_view::github_sign_in_host(page, cx)
                    .into_any_element()
            }));
        }
        // GPUI Kit 的确认框挂在窗口根节点，也需要保留工作区的模糊背景。
        use gpui_kit::component::WindowExt as _;
        let native_dialog = self.persist_theme && window.has_active_dialog(cx);
        let modal = layers.len() > usize::from(quota_layer) || native_dialog;
        let area = if !modal {
            backdrop::ModalArea::None
        } else if pane_dialog && layers.len() == 1 && !native_dialog {
            backdrop::ModalArea::Pane
        } else {
            backdrop::ModalArea::Window
        };
        if self.mode.is_light()
            || (area == backdrop::ModalArea::Window && self.modal_backdrop.is_some())
        {
            self.sky = None;
        } else if self.sky.is_none() && self.persist_theme {
            self.sky = Some(cx.new(|cx| {
                cx.observe_window_activation(window, |_, _, cx| cx.notify())
                    .detach();
                backdrop::Sky
            }));
        }
        let caption_right = crate::caption::right(window, cx);
        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .bg(Token::Bg.color(self.mode))
            .text_color(Token::Fg.color(self.mode))
            .children(self.sky.clone())
            .child(self.sidebar(caption_right, cx))
            .child(self.main_panel(cx));
        if !modal && !quota_layer {
            let rail_width = if self.state.collapsed {
                RAIL_COLLAPSED_W
            } else {
                RAIL_W
            };
            root = root.child(crate::caption::shell_gutters(rail_width, caption_right));
        }
        root = self.mount_overlays(root, layers, area, window, cx);
        if let Some(controls) = crate::caption::controls(window, cx, self.mode, self.locale) {
            root = root.child(controls);
        }
        root
    }
}

#[cfg(test)]
mod tests;
