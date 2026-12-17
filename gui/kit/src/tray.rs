//! System handles live on GPUI's main thread. Platform callbacks only send wake-ups.
use crate::i18n::{Locale, t};
use crate::{
    events::{ToastTone, toast},
    pages::accounts::{
        tray_popover_state::{TrayPopoverState, TrayToggleOutcome},
        view::AccountsPage,
    },
    shell::ShellView,
};
use futures::{StreamExt, channel::mpsc};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui_kit::*;
use tray_icon::menu::{Menu as TrayMenu, MenuEvent, MenuItem as TrayItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

mod resident;
pub(crate) use resident::Resident;
#[cfg(target_os = "macos")]
#[path = "tray/macos.rs"]
mod native;
#[cfg(target_os = "windows")]
#[path = "tray/windows.rs"]
mod native;

#[derive(Default)]
pub(crate) struct Tray {
    icon: Option<TrayIcon>,
    menu: Option<MenuState>,
    shortcut: Option<Shortcut>,
    window: Option<Resident>,
    opening: bool,
    state: TrayPopoverState,
    enabled: bool,
    /// 这次展开把隐藏中的应用带了回来（系统取消隐藏才显示得了额度窗）；收起时要再藏回去。
    unhidden: bool,
}

struct Shortcut(GlobalHotKeyManager, HotKey);
impl Shortcut {
    fn register() -> anyhow::Result<Self> {
        let manager = GlobalHotKeyManager::new()?;
        let key = crate::desktop_shell::GLOBAL_QUOTA_SHORTCUT.parse::<HotKey>()?;
        manager.register(key)?;
        Ok(Self(manager, key))
    }
}
impl Drop for Shortcut {
    fn drop(&mut self) {
        if let Err(err) = self.0.unregister(self.1) {
            eprintln!("Unregister quota shortcut: {err}");
        }
    }
}

const SHOW: &str = "skillstar.tray.show";
const ACCOUNTS: &str = "skillstar.tray.accounts";
const REFRESH: &str = "skillstar.tray.refresh";
const QUIT: &str = "skillstar.tray.quit";

#[derive(Clone, Copy, PartialEq, Eq)]
struct MenuState {
    locale: Locale,
    quotas: bool,
    has_rows: bool,
    /// 额度入口关着时图标仍要留着（`tray_icon_stays_without_quotas`）。
    resident: bool,
}

impl MenuState {
    fn build(self) -> anyhow::Result<TrayMenu> {
        let menu = TrayMenu::new();
        let append = |id: &'static str, key: &'static str, enabled| {
            menu.append(&TrayItem::with_id(id, t(self.locale, key), enabled, None))
        };
        append(SHOW, "quotaPopover.trayShowMain", true)?;
        if self.quotas {
            append(ACCOUNTS, "quotaPopover.trayOpenAccounts", true)?;
            append(REFRESH, "quotaPopover.trayRefreshAll", self.has_rows)?;
        }
        menu.append(&PredefinedMenuItem::separator())?;
        append(QUIT, "quotaPopover.trayQuit", true)?;
        Ok(menu)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Click,
    Shortcut,
    Show,
    Accounts,
    Refresh,
    Quit,
}

impl Command {
    fn dispatch(self, shell: &mut ShellView, cx: &mut Context<ShellView>) {
        match self {
            Command::Shortcut => shell.tray_requested(false, cx),
            Command::Click if !shell.tray_quota_enabled(cx) => shell.show_from_tray(false, cx),
            Command::Click => shell.tray_requested(true, cx),
            Command::Show => shell.show_from_tray(false, cx),
            Command::Accounts => shell.show_from_tray(true, cx),
            Command::Refresh => shell.refresh_from_tray(cx),
            Command::Quit => shell.request_quit(cx),
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            SHOW => Some(Self::Show),
            ACCOUNTS => Some(Self::Accounts),
            REFRESH => Some(Self::Refresh),
            QUIT => Some(Self::Quit),
            _ => None,
        }
    }
}

fn tray_icon(menu: TrayMenu) -> anyhow::Result<TrayIcon> {
    #[cfg(target_os = "macos")]
    let icon = {
        let svg = resvg::usvg::Tree::from_data(
            include_bytes!("../assets/brand/tray-icon.svg"),
            &Default::default(),
        )?;
        let mut bitmap = resvg::tiny_skia::Pixmap::new(48, 48)
            .ok_or_else(|| anyhow::anyhow!("tray icon allocation failed"))?;
        resvg::render(
            &svg,
            resvg::tiny_skia::Transform::from_scale(2., 2.),
            &mut bitmap.as_mut(),
        );
        Icon::from_rgba_with_scale(bitmap.take(), 48, 48, 2.0)?
    };
    #[cfg(target_os = "windows")]
    let icon = {
        let logo = image::load_from_memory(include_bytes!("../assets/brand/skillstar.png"))?
            .resize_exact(32, 32, image::imageops::FilterType::Lanczos3);
        Icon::from_rgba(logo.into_rgba8().into_raw(), 32, 32)?
    };
    let builder = TrayIconBuilder::new()
        .with_tooltip("SkillStar")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(true);
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(icon);
    #[cfg(target_os = "windows")]
    let builder = builder.with_icon(icon);
    Ok(builder.build()?)
}

impl Tray {
    pub(crate) fn listen(cx: &mut Context<ShellView>) -> Self {
        let (send, mut events) = mpsc::unbounded();
        let hotkey = send.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                hotkey.unbounded_send(Command::Shortcut).ok(); // The app may be shutting down.
            }
        }));
        let menu = send.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
            if let Some(command) = Command::from_id(event.id.as_ref()) {
                menu.unbounded_send(command).ok(); // The app may be shutting down.
            } else {
                crate::pages::accounts::account_context_menu_view::native::selected(event.id);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                send.unbounded_send(Command::Click).ok(); // The app may be shutting down.
            }
        }));
        cx.spawn(async move |shell, cx| {
            while let Some(command) = events.next().await {
                if shell
                    .update(cx, |shell, cx| command.dispatch(shell, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self::default()
    }

    pub(crate) fn configure(
        &mut self,
        enabled: bool,
        resident: bool,
        locale: Locale,
        has_rows: bool,
        cx: &mut Context<ShellView>,
    ) {
        let menu = MenuState {
            locale,
            quotas: enabled,
            has_rows: enabled && has_rows,
            resident,
        };
        if self.menu == Some(menu) {
            return;
        }
        self.menu = Some(menu);
        if enabled != self.enabled {
            self.enabled = enabled;
            if enabled {
                match Shortcut::register() {
                    Ok(key) => self.shortcut = Some(key),
                    // 组合键可能已由其他应用注册。托盘和应用内快捷键仍可用。
                    Err(error) => eprintln!("Register quota shortcut: {error}"),
                }
            } else {
                self.dismiss(cx);
                if let Some(window) = self.window.take() {
                    window.dispose(cx);
                }
                self.state.warm = false;
                self.shortcut = None;
            }
        }
        // 入口关着、又没有别的理由留图标：撤掉状态项。Windows 与没有 Dock 图标的 macOS
        // 留着「显示主窗 / 退出」两项。
        if !enabled && !resident {
            self.icon = None;
            return;
        }
        if let Err(error) = self.install_menu(menu) {
            toast(error.to_string(), ToastTone::Error);
        }
        if enabled {
            self.prepare(cx);
        }
    }

    fn install_menu(&mut self, menu: MenuState) -> anyhow::Result<()> {
        let menu = menu.build()?;
        if let Some(icon) = &self.icon {
            icon.set_menu(Some(Box::new(menu)));
        } else {
            self.icon = Some(tray_icon(menu)?);
        }
        Ok(())
    }

    fn prepare(&mut self, cx: &mut Context<ShellView>) {
        if self.opening || self.window.is_some() {
            return;
        }
        self.opening = true;
        Resident::prepare(cx);
    }

    pub(crate) fn dismiss(&mut self, cx: &mut App) {
        self.state.close(false, 0);
        if let Some(window) = &mut self.window {
            window.hide(cx);
        }
        native::restore_hidden(std::mem::take(&mut self.unhidden), cx);
    }

    pub(crate) fn opened(
        &mut self,
        opened: anyhow::Result<Resident>,
        page: &Entity<AccountsPage>,
        cx: &mut Context<ShellView>,
    ) {
        self.opening = false;
        match opened {
            Ok(window) if !self.enabled => window.dispose(cx),
            Ok(window) => {
                self.window = Some(window);
                self.state.warm = true;
                self.present(page, cx);
            }
            Err(error) => {
                self.state.warm = false;
                if self.state.open {
                    self.dismiss(cx);
                    page.update(cx, |page, cx| page.close_quota_popover(cx));
                    toast(error.to_string(), ToastTone::Error);
                } else {
                    eprintln!("Preload quota window: {error}");
                }
            }
        }
    }

    fn present(&mut self, page: &Entity<AccountsPage>, cx: &mut Context<ShellView>) {
        if self.state.open
            && page.read(cx).native_quota
            && let Some(window) = &mut self.window
            && let Some(panel) = page.read(cx).quota_popover.clone()
        {
            self.state.took_focus = native::takes_focus();
            // 要赶在额度窗置前之前：应用藏着时，置前会让系统取消隐藏并带回主窗。
            self.unhidden = native::prepare_presentation(cx);
            window.show(panel, page, self.icon.as_ref(), self.state.took_focus, cx);
        }
    }

    pub(crate) fn close_requested(
        &mut self,
        handle: AnyWindowHandle,
        blur: bool,
        page: &Entity<AccountsPage>,
        cx: &mut Context<ShellView>,
    ) {
        if !self.state.open || !page.read(cx).native_quota || page.read(cx).quota_share_active(cx) {
            return;
        }
        let Some(window) = self.window.as_ref().filter(|w| w.matches(handle)) else {
            return;
        };
        if blur && !window.blur_closes(self.state.took_focus, cx) {
            return;
        }
        self.state.close(true, now());
        self.dismiss(cx);
        page.update(cx, |page, cx| page.close_quota_popover(cx));
    }

    pub(crate) fn toggle(
        &mut self,
        click: bool,
        accounts: &Entity<AccountsPage>,
        cx: &mut Context<ShellView>,
    ) {
        if !self.enabled || accounts.read(cx).quota_share_active(cx) {
            return;
        }
        match self.state.toggle(click, now()) {
            TrayToggleOutcome::Ignored => return,
            TrayToggleOutcome::Closed => {
                accounts.update(cx, |page, cx| page.close_quota_popover(cx));
                self.dismiss(cx);
                return;
            }
            TrayToggleOutcome::Opened => {}
        }
        accounts.update(cx, |page, cx| {
            page.native_quota = true;
            page.open_quota_popover(cx);
        });
        self.prepare(cx);
        self.present(accounts, cx);
    }
}

fn now() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::{Command, ShellView};
    use crate::nav::PageId;
    use gpui_kit::{AppContext, TestAppContext};

    #[gpui_kit::test]
    fn tray_menu_show_preserves_page_and_accounts_closes_popover(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let shell = cx.new(ShellView::new);
        shell.update(cx, |shell, cx| {
            assert_eq!(Command::from_id("unrelated"), None);
            assert_eq!(Command::from_id("skillstar.tray.quit"), Some(Command::Quit));
            assert_eq!(
                Command::from_id("skillstar.tray.refresh"),
                Some(Command::Refresh)
            );
            let page = shell.accounts_page().expect("accounts").clone();
            page.update(cx, |page, cx| page.open_quota_popover(cx));
            let current = shell.state().current_page;
            Command::from_id("skillstar.tray.show")
                .expect("show")
                .dispatch(shell, cx);
            assert_eq!(shell.state().current_page, current);
            assert!(!page.read(cx).quota_popover_open);
            page.update(cx, |page, cx| page.open_quota_popover(cx));
            Command::from_id("skillstar.tray.accounts")
                .expect("accounts")
                .dispatch(shell, cx);
            assert_eq!(shell.state().current_page, PageId::Accounts);
            assert!(!page.read(cx).quota_popover_open);
        });
    }
}
