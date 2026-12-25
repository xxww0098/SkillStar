//! 壳：侧栏与工作区；两扇窗的声明和只在根上做一次的应用级接线（[`mount`]）在 [`windows`]。
//!
//! 壳是 `Cx<Shell>`，页面是常驻的 [`PageHost`]（[`host`]）：壳不认识具体页面，按
//! [`PageId`] 的顺序通用调度；页面之间的事走 [`crate::events`]。
//!
//! 页面发给壳的事件和提示不当场处理：先排进线程局部的收件箱，只让壳重画，壳在下一次
//! 同步（[`Shell::sync`]）再处理。那时没有页面被监听器占着，壳可以放心去读、去改任何
//! 页面——发事件的页面自己往往正被它的监听器独占着。
//!
//! 元素树只在窗口内容里建一次（[`Shell::tree`]）。nsh 的规则是一个区域每次重跑都会
//! 把它造的东西全部丢掉重来，而壳要跟着每一页的变化重画（弹窗开了没有、角落有没有
//! 任务卡），所以常驻的东西不能放在会重跑的区域里：
//!
//! - 各页的视图、各页挂上来的层、通知带、设置弹窗直接挂在树上，建一次就不动；
//! - 会变的事（哪一页在前、通知带藏不藏、侧栏多宽、语言）写成信号（[`signals`]），同步
//!   时「变了才写」，常驻的东西用自己的样式绑定读它们；
//! - 易变的小块（侧栏、拖动区、任务卡、确认卡的语言）是跟着同步跳数重画的区域
//!   （[`region`]），排在同步之后跑。
//!
//! 深色主题的星空背景（[`sky`]）是一张常驻的 canvas：走帧的信号一跳它自己重画，壳和
//! 页面都不跟着动。
//!
//! macOS 上 Dock 图标跟着主窗走（[`background`]），托盘的图标和菜单（[`tray`]）跟着它和
//! 额度入口的开关留不留。

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::{
    desktop::WindowAttributes,
    element::desktop::on_quit_request,
    geometry::{Bounds, Points, px},
    keymap::When,
    prelude::*,
};

use crate::{
    caption,
    chrome,
    dialog,
    events::{self, ShellEvent, ToastRequest},
    gui_prefs::GuiPrefs,
    i18n::{self, Locale},
    layout,
    nav::{PageId, ShellState},
    notice_band_view::NoticeBandView,
    page::Cx,
    startup,
    theme::{self, Token},
    tray_popover_state::TrayPopoverState,
};

pub mod background;
mod host;
mod menu;
mod quota;
mod quit;
mod sidebar;
pub(crate) mod signals;
pub mod sky;
mod tray;
mod update;
mod windows;
// 页面 Modal::Pane 的层经 `pane_layer` 裁进工作区面板，页面模块要能拿到。
pub(crate) mod workspace;

use background::{Dock, Policy};

pub(crate) use host::{Modal, PageHost, PageSlot, QuotaPlacement, UpdateInstaller};

// 窗口的声明、句柄和入口接线在 [`windows`]；路径留在这里，调用方照旧写 `crate::shell::…`。
pub use windows::{main_window, mount, quota_window, show_main, theme_mode};
pub(crate) use windows::{main_handle, shell, show_main_window};
#[cfg(test)]
use windows::{adopt, main_attributes, main_default_size};

thread_local! {
    /// 页面发给壳、还没处理的事件（渲染开头处理，见模块说明）。
    static INBOX: RefCell<Vec<ShellEvent>> = const { RefCell::new(Vec::new()) };
    /// 还没交给通知带的提示。
    static NOTICES: RefCell<Vec<ToastRequest>> = const { RefCell::new(Vec::new()) };
}

/// 设置弹窗的卡片：最大多大、离窗口四边至少多远（Kit 的 1024×720 与 24 内边距）、四角多圆。
const SETTINGS_SIZE: (f32, f32) = (1024.0, 720.0);
const SETTINGS_MARGIN: f32 = 24.0;
const SETTINGS_RADIUS: f32 = 22.0;

/// 窗口内容区此刻的大小（这个文件里 `window` 是建窗口元素的那个名字）。
fn content_window() -> nsh_core::geometry::Size<nsh_core::geometry::Points> {
    nsh_core::prelude::window()
}


/// 壳的状态。
pub struct Shell {
    /// 导航状态：当前页、侧栏模式、收起、设置弹窗。
    pub(crate) state: ShellState,
    pub(crate) locale: Locale,
    /// 界面偏好（启动时读盘；之后跟着设置页存盘后的 [`ShellEvent::PrefsChanged`]）。
    pub(crate) prefs: GuiPrefs,
    /// 常驻的页面，按 [`PageId::ALL`] 的顺序。
    pub(crate) pages: Vec<PageSlot>,
    /// 设置页：不走路由，在设置弹窗里。
    pub(crate) settings: Option<Rc<dyn PageHost>>,
    /// 通知带（全局 toast）。`None` 只在不进界面的单测里：通知带带着信号，要在引擎
    /// 线程上才建得出来。
    pub(crate) band: Option<Cx<NoticeBandView>>,
    /// 「安装并重启」已经在暂存更新：重复的点击不再起一轮。
    pub(crate) updating: bool,
    /// 等着回答的那张中断确认卡（退出 / 安装并重启）；卡本身在 [`crate::dialog`] 里。
    pub(crate) confirming: Option<quit::Interrupt>,
    /// 产品入口（[`mount`]）才做的事：偏好改动落盘、更新通道跟上。测试建的壳不做。
    pub(crate) product: bool,
    /// 后台运行下关窗收起主窗的那一下：测试换成记数。macOS 上藏起应用，别的系统最小化。
    stow: Rc<dyn Fn()>,
    /// Dock 图标此刻的状态（开关、收起期间摘掉了没有）；只在 macOS 上有后果。
    dock: Dock,
    /// 激活策略要换了的那一下；测试换成记数。
    policy: Rc<dyn Fn(Policy)>,
    /// 退出应用。
    exit: Rc<dyn Fn()>,
    /// 上次告诉过「你可见」的那一页：`None` 是设置弹窗开着，或者还没渲染过。
    active: Option<PageId>,
    /// 上次告诉过设置页它开没开。
    settings_active: Option<bool>,
    /// 上次同步给设置页和通知带的语言与偏好。
    synced: Option<(Locale, GuiPrefs)>,
    /// 页面们最后一次拿到的语言：变了才逐页再同步（偏好变了不惊动它们）。
    locale_synced: Option<Locale>,
    /// 上次通知带让没让位（[`Self::band_hidden`]）：换了才当它离开屏幕一次。
    band_yielding: Option<bool>,
    /// 当前页顶栏的高度：通知带落在它下面。
    bar_height: f32,
    /// 窗口进度上一次画的样子：变了才改窗口属性。
    progress: Option<crate::desktop_shell::WindowProgress>,
    /// 托盘额度速览窗的状态（开没开、上回失焦收起是几时）；见 [`quota`]。
    pub(crate) quota: TrayPopoverState,
    /// 托盘图标上回出现在屏幕上的位置（给速览窗定位用；系统说了才有）。
    pub(crate) tray_bounds: Option<Bounds<Points>>,
    /// 毫秒时间戳（失焦冷却的比较用）。测试换成记数。
    clock: Rc<dyn Fn() -> u64>,
}

impl Shell {
    /// 建一个壳。不碰引擎、不读盘、不写盘：接引擎的事在 [`Self::wire`]。
    pub(crate) fn new(
        prefs: GuiPrefs,
        pages: Vec<PageSlot>,
        settings: Option<Rc<dyn PageHost>>,
        band: Option<Cx<NoticeBandView>>,
    ) -> Self {
        Self {
            dock: Dock::new(prefs.dock_icon),
            policy: Rc::new(background::apply),
            state: ShellState::default(),
            locale: i18n::normalize_locale(&prefs.language),
            prefs,
            pages,
            settings,
            band,
            updating: false,
            confirming: None,
            product: false,
            stow: Rc::new(|| {
                // macOS 藏起整个应用（焦点还给上一个应用）；别的系统只是最小化主窗。
                #[cfg(target_os = "macos")]
                background::hide_app();
                #[cfg(not(target_os = "macos"))]
                if let Some(handle) = main_handle() {
                    handle.minimize();
                }
            }),
            exit: Rc::new(nsh_core::element::desktop::quit),
            active: None,
            settings_active: None,
            synced: None,
            locale_synced: None,
            band_yielding: None,
            bar_height: layout::TOOLBAR_H,
            progress: None,
            quota: TrayPopoverState::default(),
            tray_bounds: None,
            clock: Rc::new(quota::now_millis),
        }
    }

    /// 接上引擎（在引擎线程上、根组件的 owner 下跑一次）：跨页事件、通知、按键、退出
    /// 请求和更新通道。事件和提示只进收件箱、让壳重画（见模块说明）。
    pub(crate) fn wire(&mut self, cx: &Cx<Self>) {
        let events_cx = cx.clone();
        let _events = events::subscribe_shell_event(Rc::new(move |event: &ShellEvent| {
            INBOX.with(|inbox| inbox.borrow_mut().push(event.clone()));
            events_cx.notify();
        }));
        let notices_cx = cx.clone();
        let _notices = events::subscribe_notify(Rc::new(move |request: &ToastRequest| {
            NOTICES.with(|notices| notices.borrow_mut().push(request.clone()));
            notices_cx.notify();
        }));
        // Esc 先收页面里的菜单和浮层，最后才轮到设置弹窗。输入框聚焦时也要收（默认的
        // `When::Auto` 会把输入框里的 Esc 让给输入框）。页面上用 nsh 的 dialog / overlay
        // 开的弹窗自己带着更新的 Esc 绑定，压在上面时先轮到它，到不了壳这里。
        let escape_cx = cx.clone();
        on_key_with(
            "escape",
            KeyOptions {
                when: When::Always,
                ..KeyOptions::default()
            },
            move |_key: &str| {
                escape_cx.with(|shell, cx| shell.menu_key("escape", false, cx));
            },
        );
        // ⌘F：当前页的搜索框（视图菜单之外的那一个快捷键）。输入框聚焦时照常（和 Kit 一致：
        // 只有 ⌘B 让给输入框）；带命令键的字母不算往输入框里打字，默认的 `When::Auto` 就放行。
        let find_cx = cx.clone();
        on_key_with("mod+f", KeyOptions::default(), move |_key: &str| {
            find_cx.with(|shell, cx| shell.menu_key("f", false, cx));
        });
        // 没聚焦输入框时 `/` 把焦点放进设置弹窗的搜索框。
        let slash_cx = cx.clone();
        on_key_with(
            "/",
            KeyOptions {
                when: When::NotEditing,
                ..KeyOptions::default()
            },
            move |_key: &str| {
                slash_cx.with(|shell, _cx| {
                    if shell.state.settings_open
                        && let Some(settings) = &shell.settings
                    {
                        settings.focus_search();
                    }
                });
            },
        );
        // 应用菜单的「退出」和 ⌘Q：先问壳。
        let quit_cx = cx.clone();
        on_quit_request(move || {
            quit_cx.with(|shell, cx| shell.quit_requested(cx));
        });
        self.install_menu(cx);
        self.install_tray(cx);
        if self.product {
            self.follow_update(cx);
            self.start_sky(cx);
        }
    }

    /// 星空的走帧任务（只在产品入口起，挂在壳的生命周期下）：星空看得见的时候每
    /// 50 ms 走一帧，看不见的时候（浅色主题、主窗不在前台或不在屏上）每 400 ms 看一眼。
    fn start_sky(&self, cx: &Cx<Self>) {
        cx.spawn_with(|_cx| async move {
            loop {
                let running = sky::running();
                if running {
                    sky::advance();
                }
                timer(if running {
                    sky::frame_delay()
                } else {
                    sky::idle_delay()
                })
                .await;
            }
        });
    }

    pub(crate) fn mode(&self) -> theme::ThemeMode {
        theme::mode().get()
    }

    /// 关窗留在后台时收起主窗的那一下：测试换成记数。
    #[cfg(test)]
    pub(crate) fn on_stow(&mut self, stow: Rc<dyn Fn()>) {
        self.stow = stow;
    }

    /// 退出应用的那一下：测试换成记数。
    #[cfg(test)]
    pub(crate) fn on_exit(&mut self, exit: Rc<dyn Fn()>) {
        self.exit = exit;
    }

    /// 激活策略要换了的那一下：测试换成记数。
    #[cfg(test)]
    pub(crate) fn on_policy(&mut self, policy: Rc<dyn Fn(Policy)>) {
        self.policy = policy;
    }

    /// 时间的那一下（托盘速览窗的失焦冷却按它算）：测试换成记数。
    #[cfg(test)]
    pub(crate) fn on_clock(&mut self, clock: Rc<dyn Fn() -> u64>) {
        self.clock = clock;
    }

    /// 后台运行下关主窗：收起主窗。macOS 上藏起应用之后把 Dock 图标收走——收到了后台就
    /// 不再占 Dock 与 ⌘Tab，主窗回来时再放回（[`Self::reveal_main`]）；「Dock 图标」开关
    /// 关着时本来就没有图标。
    pub(crate) fn stow_main_window(&mut self) {
        let policy = self.dock.stow();
        (self.stow)();
        self.swap_policy(policy);
        // 额度入口关着时，菜单栏图标要顶上来当入口。
        self.sync_tray();
    }

    /// 主窗要被带回屏上（再次启动、Dock 点击、托盘菜单、退出确认卡）：收起期间摘掉的
    /// Dock 图标放回去。
    pub(crate) fn reveal_main(&mut self) {
        let policy = self.dock.unstow();
        self.swap_policy(policy);
        // Dock 图标回来了，菜单栏图标留不留重新定。
        self.sync_tray();
    }

    /// 「Dock 图标」开关换了：跟着切策略。开回来时激活一次，菜单栏才回来。
    fn sync_dock(&mut self) {
        let policy = self.dock.set_enabled(self.prefs.dock_icon);
        self.swap_policy(policy);
        if policy == Policy::Regular {
            background::activate();
        }
    }

    fn swap_policy(&self, policy: Policy) {
        if policy != Policy::Keep {
            (self.policy)(policy);
        }
    }

    pub(super) fn exit(&self) {
        // 先叫各页收掉自己手里该收的东西（账号页取消还在进行的授权登录），再退。
        for page in &self.pages {
            page.host.will_exit();
        }
        (self.exit)();
    }

    /// 处理一件页面发来的事件。
    fn shell_event(&mut self, event: &ShellEvent, cx: &Cx<Self>) {
        match event {
            ShellEvent::SelectPage(page) => self.state.set_current_page(*page),
            ShellEvent::DismissNotice(key) => {
                let key = *key;
                NOTICES.with(|notices| {
                    notices
                        .borrow_mut()
                        .retain(|notice| notice.replace_key.as_deref() != Some(key));
                });
                if let Some(band) = &self.band {
                    band.with(|band, cx| band.dismiss_key(key, cx));
                }
            }
            ShellEvent::RequestThemeMode(mode) => self.switch_theme(*mode, cx),
            ShellEvent::PrefsChanged(prefs) => self.prefs_changed(prefs.clone()),
            ShellEvent::RestartForUpdate => self.request_update_restart(cx),
            // 这两件的页面那一半（开导入弹窗、切到频道工作区）归技能页自己订阅；
            // 「换到技能页」是导航，归壳（Kit 的 `RequestImportSource` / `open_channels`）。
            ShellEvent::RequestImportSource(_) | ShellEvent::RequestChannelsScope => {
                self.state.set_current_page(PageId::MySkills)
            }
            // 页面之间的事：各页自己订阅，壳不掺和。
            _ => {}
        }
    }

    /// 换主题：全局的模式信号一跳，所有页面跟着重画，平台的外观一起换（[`theme::set_mode`]，
    /// 弹窗遮罩底下的虚化才跟得上）；偏好落盘，渲染开头再同步给设置页。
    pub(crate) fn switch_theme(&mut self, mode: theme::ThemeMode, _cx: &Cx<Self>) {
        if theme::mode().get() != mode {
            theme::set_mode(mode);
        }
        self.prefs.background_style = if mode.is_light() { "paper" } else { "current" }.to_string();
        self.save_prefs();
    }

    /// 设置页存了偏好：壳跟着换语言和主题；页面在渲染开头再同步。
    fn prefs_changed(&mut self, prefs: GuiPrefs) {
        let mode = theme_mode(&prefs);
        if theme::mode().get() != mode {
            theme::set_mode(mode);
        }
        self.prefs = prefs;
        self.locale = i18n::normalize_locale(&self.prefs.language);
    }

    /// 偏好落盘；只在产品入口做。写不了就提示，界面上的切换不拦。
    fn save_prefs(&self) {
        if !self.product {
            return;
        }
        if let Err(error) = crate::gui_prefs::save(&self.prefs) {
            events::toast(format!("保存界面偏好失败：{error}"), events::ToastTone::Error);
        }
    }

    pub(crate) fn open_settings(&mut self) {
        self.state.open_settings();
    }

    /// 设置弹窗要关（Esc、关闭按钮、点遮罩）：设置页里还开着小菜单时先收它，弹窗留着。
    pub(crate) fn close_settings(&mut self, cx: &Cx<Self>) {
        if let Some(settings) = &self.settings
            && settings.key("escape", false)
        {
            cx.notify();
            return;
        }
        self.state.settings_open = false;
        cx.notify();
    }

    /// 工作区里那一份通知带此刻不出：设置弹窗开着，或者有弹窗压住工作区。前一种和「说了
    /// 要把通知带留在上面」的页内弹窗，通知带换画在弹窗之上（[`Self::band_above`]）；别的
    /// 压窗弹窗开着时通知带整个不出（和 Kit 一致）。
    pub(crate) fn band_hidden(&self) -> bool {
        self.state.settings_open
            || self
                .pages
                .iter()
                .any(|page| page.host.modal() == host::Modal::Window)
    }

    /// 画在弹窗之上的那一份通知带（放进设置弹窗、或说了要留在上面的页内弹窗的 dialog 里）：
    /// 位置和工作区里那一份（[`workspace::feedback`]）一样——贴着顶栏下沿、横向对齐主面板。
    /// 宿主铺满整扇窗口的内容区、自己不接点击（没有面积的无头测试找不着它）；通知带在
    /// 工作区里相对主面板摆，主面板的原点在这里用 `top` / `left` 补回来。
    pub(crate) fn band_above(&self) -> AnyElement {
        let bar_height = signals::bar_height();
        let rail = signals::rail_width();
        let mut frame = view()
            .absolute()
            .top(move || px(layout::SHELL_GAP + bar_height.get().0 - layout::TOOLBAR_H))
            .left(move || px(2.0 * layout::SHELL_GAP + rail.get().0))
            .right(px(layout::SHELL_GAP))
            .pointer_events(PointerEvents::BoxNone);
        if let Some(band) = &self.band {
            frame = frame.child(band.view(crate::notice_band_view::band));
        }
        view()
            .test_id("notice-band-above-host")
            .absolute()
            .inset_0()
            .pointer_events(PointerEvents::BoxNone)
            .child(frame)
            .into_element()
    }

    pub(crate) fn current_page(&self) -> Option<&PageSlot> {
        self.pages.iter().find(|page| page.id == self.state.current_page)
    }

    /// 每次渲染开头：先处理页面发来的事件和提示，再把页面可见性、确认卡、语言和偏好、
    /// 应用菜单和窗口进度同步好（都带「变了才改」的判断，不然自己把自己再画一遍）。
    fn sync(&mut self, cx: &Cx<Self>) {
        // 系统的「减少动态效果」每一轮抄一次：全应用的动效都问它（`motion::motion_enabled`）。
        crate::motion::refresh();
        let inbox: Vec<ShellEvent> = INBOX.with(|inbox| std::mem::take(&mut *inbox.borrow_mut()));
        for event in &inbox {
            self.shell_event(event, cx);
        }
        let notices: Vec<ToastRequest> =
            NOTICES.with(|notices| std::mem::take(&mut *notices.borrow_mut()));
        if let Some(band) = &self.band {
            for notice in &notices {
                band.with(|band, cx| band.display(notice, cx));
            }
        }
        let visible: Option<PageId> = if self.state.settings_open {
            None
        } else {
            Some(self.state.current_page)
        };
        if self.active != visible {
            self.active = visible;
            for page in &self.pages {
                page.host.set_active(visible == Some(page.id));
            }
        }
        if self.settings_active != Some(self.state.settings_open) {
            self.settings_active = Some(self.state.settings_open);
            if let Some(settings) = &self.settings {
                settings.set_active(self.state.settings_open);
            }
        }
        // 语言变了才逐页同步：页面留着自己那一份语言，不跟着壳走的话停在默认的中文——
        // 侧栏换了英文、页面正文还是中文。偏好变了不惊动页面（它们之间走 `PrefsChanged`）。
        if self.locale_synced != Some(self.locale) {
            self.locale_synced = Some(self.locale);
            for page in &self.pages {
                page.host.sync_locale(self.locale);
            }
        }
        // 语言和偏好变了才同步：设置页和通知带留着副本。
        if self.synced.as_ref() != Some(&(self.locale, self.prefs.clone())) {
            self.synced = Some((self.locale, self.prefs.clone()));
            if let Some(settings) = &self.settings {
                settings.sync_locale(self.locale);
                settings.prefs_changed(&self.prefs);
            }
            if let Some(band) = &self.band {
                band.with(|band, cx| {
                    band.locale = self.locale;
                    band.mode = theme::mode().get();
                    cx.notify();
                });
            }
        }
        // 等着回答的确认卡：任务都结束了就收掉；卡被 Esc / 「取消」收掉了，壳这边的记录跟着清。
        if self.confirming.is_some() {
            if host::cancellable_jobs(&self.pages).is_empty() {
                self.confirming = None;
                dialog::close();
            } else if !dialog::is_open() {
                self.confirming = None;
            }
        }
        // 通知带换了个地方画（工作区里 ↔ 弹窗之上），或者整个被盖住了：原先留在它上面的
        // 悬停与焦点作废，剩下的时间照常走。换画到弹窗之上的那两样不算离开屏幕，别在
        // 每次同步里复位——那样用户悬停在弹窗上那条通知带上，页面一变就断了悬停。
        let yielding = self.band_hidden();
        if self.band_yielding != Some(yielding) {
            self.band_yielding = Some(yielding);
            if let Some(band) = &self.band {
                band.with(|band, cx| band.hidden(cx));
            }
        }
        if let Some(current) = self.current_page() {
            self.bar_height = current.host.bar_height();
        }
        // 额度入口关掉了：开着的速览窗收掉（它的全局快捷键也跟着注销，见 `tray`）。渲染
        // 开头不改成「变了」，所以不走会 `notify` 的 [`Self::close_quota_window`]。
        if !self.prefs.tray_quota_enabled && self.quota.open {
            self.quota.close(false, (self.clock)());
            self.stow_quota_window();
        }
        self.sync_dock();
        self.sync_menu();
        self.sync_tray();
        self.sync_window_progress();
        self.publish();
    }

    /// 把常驻的东西要知道的几样写进信号（都带「变了才写」）：哪一页在前、侧栏多宽、通知带
    /// 出不出、顶栏多高、设置弹窗开没开、语言。
    fn publish(&self) {
        signals::publish(signals::Current(Some(self.state.current_page)));
        signals::publish(signals::Rail(if self.state.collapsed {
            layout::RAIL_COLLAPSED_W
        } else {
            layout::RAIL_W
        }));
        signals::publish(signals::BandHidden(self.band_hidden()));
        signals::publish(signals::BarHeight(self.bar_height));
        signals::publish(signals::SettingsOpen(self.state.settings_open));
        signals::publish(signals::Language(self.locale));
    }

    /// 壳的元素树，只在窗口内容里建一次（见模块说明）。根的第一项是不画东西的同步区，
    /// 其余会重画的区域都读它的跳数，排在同步之后。
    pub(crate) fn tree(&self, cx: &Cx<Self>) -> AnyElement {
        let mode = theme::mode();
        let pages: Vec<AnyElement> = self
            .pages
            .iter()
            .map(|page| {
                if page.host.notice_above_dialog() {
                    page.host.layer_view_above(self.band_above())
                } else {
                    page.host.layer_view()
                }
            })
            .collect();
        let settings = self.settings.clone();
        let dialog_locale = signals::language();
        let mut root = view()
            .flex()
            .size_full()
            .relative()
            .bg(move || Token::Bg.color(mode.get()))
            .text_color(move || Token::Fg.color(mode.get()))
            .text_size(px(12.0))
            .child(Self::sync_region(cx));
        // 星空只在产品入口的壳里有（测试建的壳不铺）；浅色主题它自己什么都不画。
        if self.product {
            root = root.child(sky::element());
        }
        let mut root = root.child(region(cx, sidebar::render))
            .child(workspace::main_panel(self, cx))
            .child(region(cx, |shell, _cx| {
                // 压住整窗的页内弹窗开着时壳不铺拖动区（只盖面板的那一层留着侧栏）。
                if shell
                    .pages
                    .iter()
                    .any(|page| page.host.modal() == host::Modal::Window)
                {
                    view().into_element()
                } else {
                    caption::gutters(if shell.state.collapsed {
                        layout::RAIL_COLLAPSED_W
                    } else {
                        layout::RAIL_W
                    })
                    .into_element()
                }
            }))
            .children(pages);
        if let Some(settings) = settings {
            let settings_cx = cx.clone();
            root = root.child(when(
                move || signals::settings_open().get().0,
                move || settings_cx.read(|shell| shell.settings_overlay(&settings, &settings_cx)),
            ));
        }
        root.child(dialog::layer(move || dialog_locale.get().0))
            .into_element()
    }

    /// 不画东西的区域：壳或任何一页一变就跑一遍 [`Self::sync`]，再把结果写成信号。
    fn sync_region(cx: &Cx<Self>) -> AnyElement {
        let cx = cx.clone();
        let page_changes: Vec<Option<Signal<u32>>> =
            cx.read(|shell| shell.pages.iter().map(|page| page.host.changes()).collect());
        let settings_changes =
            cx.read(|shell| shell.settings.as_ref().and_then(|settings| settings.changes()));
        dynamic(move || {
            if let Some(dirty) = cx.dirty_signal() {
                dirty.get();
            }
            for changes in page_changes.iter().flatten() {
                changes.get();
            }
            if let Some(changes) = settings_changes {
                changes.get();
            }
            // 确认卡开合：卡被「取消」或 Esc 收掉后，壳要把「正等着回答」的那笔清掉。
            dialog::opened().get();
            theme::mode().get();
            cx.update(|shell| shell.sync(&cx));
            signals::bumped();
        })
    }

    /// 设置弹窗：压住整窗的一层（nsh 的 `dialog`：Tab 在里面绕圈，Esc 和点遮罩关掉），
    /// 卡片里是设置页。设置弹窗开着期间不重画，里面的输入框不会丢焦点；代价是这一层里按建它
    /// 那一刻的主题、语言写死的东西不会自己走，所以都改成跟着信号走的：卡片的底色和细边是
    /// 样式绑定，投影和关闭按钮是换了主题就重建的小块（它们没有要留住的状态）。2026-12-22
    /// 真机上在弹窗里切到浅色，关闭按钮和卡片四周还是深色那一套，关掉重开才对。
    fn settings_overlay(&self, settings: &Rc<dyn PageHost>, cx: &Cx<Self>) -> AnyElement {
        let theme = theme::mode();
        let close = cx.callback(|shell, cx| shell.close_settings(cx));
        let close_cx = cx.clone();
        let close_button = dynamic(move || Self::settings_close_button(&close_cx));
        // 四边各留 24、最大 1024×720（Kit 的卡片在 24 内边距的容器里 `size_full` 加这两条
        // 上限）。nsh 的 dialog 里卡片外那层包装跟着卡片的大小走，百分比落不成数（卡片
        // 缩成内容那么大），所以直接按窗口大小给，窗口变了跟着变。
        // 外面这层只定大小和位置；裁内容的那一层在里面，投影的那一层夹在两者之间。
        let card = view()
            .relative()
            .w(move || {
                px(SETTINGS_SIZE.0.min(content_window().width.0 - 2.0 * SETTINGS_MARGIN).max(0.0))
            })
            .h(move || {
                px(SETTINGS_SIZE.1.min(content_window().height.0 - 2.0 * SETTINGS_MARGIN).max(0.0))
            })
            .child(dynamic(move || {
                crate::material::Surface::Modal
                    .shadow_layer(theme.get(), SETTINGS_RADIUS)
                    .into_element()
            }))
            .child(
                crate::material::Surface::Modal
                    .follow(view().test_id("settings-dialog"), theme)
                    .size_full()
                    .rounded(px(SETTINGS_RADIUS))
                    .overflow_hidden()
                    .child(settings.view())
                    .child(close_button),
            )
            .into_element();
        // 设置弹窗开着时通知带照常出，画在弹窗之上（保存偏好、检查更新的提示都落在这儿）。
        chrome::modal_with(card, close, Some(self.band_above()))
    }

    /// 设置弹窗右上角的关闭按钮：底色、悬停色、图标、焦点环和无障碍标签都取当下这一套。
    fn settings_close_button(cx: &Cx<Self>) -> AnyElement {
        let mode = theme::mode().get();
        let locale = signals::language().get().0;
        let close_label = i18n::t(locale, "common.close").to_string();
        crate::toolbar::focus_ring(
            view()
                .test_id("settings-close")
                .role(AccessibilityRole::Button)
                .label(close_label)
                .bg(Token::Card.color(mode)),
            mode,
        )
        .absolute()
        .right(px(14.0))
        .top(px(12.0))
        .size(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .hover(move |style| style.bg(Token::PanelHover.color(mode)))
        .on_press(cx.callback(|shell, cx| shell.close_settings(cx)))
        .child(crate::icons::icon("x", 16.0, Token::FgMuted.color(mode)))
        .into_element()
    }

    /// 窗口进度（Dock 图标 / 任务栏按钮上的那条）：跟着各页的任务走，变了才改窗口属性。
    fn sync_window_progress(&mut self) {
        let next = host::window_progress(&self.pages);
        if next == self.progress {
            return;
        }
        self.progress = next;
        let Some(handle) = main_handle() else {
            return;
        };
        let mut attributes = WindowAttributes::default();
        // 这个字段是 `Option<Option<..>>`：外层「没设过」，内层「设成没有」。
        attributes.progress = Some(next.map(|progress| {
            let mut shown = nsh_core::desktop::WindowProgress::default();
            match progress {
                crate::desktop_shell::WindowProgress::Indeterminate => {
                    shown.state = nsh_core::desktop::ProgressState::Indeterminate;
                }
                crate::desktop_shell::WindowProgress::Normal { value } => {
                    shown.state = nsh_core::desktop::ProgressState::Normal;
                    shown.value = Some(nsh_core::geometry::Percentage(value as f32));
                }
            }
            shown
        }));
        handle.set(attributes);
    }
}

/// 跟着壳重画的区域：同步完（[`signals::tick`] 跳过）再按此刻的壳画一遍。里面只放
/// 没有自己状态的小块——每次重画都会把它造的东西丢掉重来。走 [`crate::page::repaint`]：
/// 这一轮的监听器活到这一轮提交，连着来的事件不丢。
pub(super) fn region(
    cx: &Cx<Shell>,
    draw: fn(&Shell, &Cx<Shell>) -> AnyElement,
) -> AnyElement {
    let cx = cx.clone();
    let paint_cx = cx.clone();
    crate::page::repaint(
        move || {
            signals::tick().get();
        },
        move || paint_cx.read(|shell| draw(shell, &cx)),
    )
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_entry;
#[cfg(test)]
mod tests_pages;
#[cfg(test)]
mod tests_quota;
