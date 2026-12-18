//! 壳与桌面托盘之间的接线：托盘菜单命令落到壳上、菜单栏图标留不留，
//! 以及主窗收起 / 带回时 Dock 图标的去留。
use super::*;

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl ShellView {
    pub(crate) fn show_from_tray(&mut self, accounts: bool, cx: &mut Context<Self>) {
        self.dismiss_quota(cx);
        if accounts {
            self.state.set_current_page(PageId::Accounts);
            cx.notify();
        }
        cx.defer(crate::single_instance::focus_main);
    }

    pub(crate) fn refresh_from_tray(&self, cx: &mut Context<Self>) {
        if self.tray_quota_enabled(cx)
            && let Some(page) = &self.accounts_page
        {
            page.update(cx, AccountsPage::refresh_all_quotas);
        }
    }

    /// 只在 macOS 有意义：别的平台既没有 Dock，也不读它。
    fn dock_icon_enabled(&self, cx: &App) -> bool {
        self.settings_page
            .as_ref()
            .is_some_and(|page| page.read(cx).state.prefs.dock_icon)
    }

    /// 此刻 Dock 里有没有图标：开关开着，且主窗不是收在后台（收起期间图标摘掉了）。
    fn dock_icon_shown(&self, cx: &App) -> bool {
        self.dock_icon_enabled(cx) && !Self::dock_icon_stowed(cx)
    }

    /// 主窗收在后台期间 Dock 图标被摘掉了（见 `crate::background`）。只有 macOS 有这回事。
    #[cfg(target_os = "macos")]
    fn dock_icon_stowed(cx: &App) -> bool {
        crate::background::dock_icon_stowed(cx)
    }

    #[cfg(not(target_os = "macos"))]
    fn dock_icon_stowed(_: &App) -> bool {
        false
    }

    pub(crate) fn sync_tray(&mut self, cx: &mut Context<Self>) {
        let enabled = self.tray_quota_enabled(cx);
        let resident = crate::pages::accounts::tray_popover_state::tray_icon_stays_without_quotas(
            std::env::consts::OS,
            self.dock_icon_shown(cx),
        );
        if let Some(tray) = &mut self.tray {
            let has_rows = self
                .accounts_page
                .as_ref()
                .is_some_and(|p| !p.read(cx).state.accounts.is_empty());
            tray.configure(enabled, resident, self.locale, has_rows, cx);
            if !enabled
                && let Some(page) = &self.accounts_page
                && page.read(cx).native_quota
            {
                page.update(cx, |page, cx| page.close_quota_popover(cx));
            }
        }
    }
    pub(crate) fn tray_requested(&mut self, click: bool, cx: &mut Context<Self>) {
        if let (Some(tray), Some(accounts)) = (&mut self.tray, &self.accounts_page) {
            tray.toggle(click, accounts, cx);
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl ShellView {
    pub(crate) fn close_tray_window(
        &mut self,
        handle: AnyWindowHandle,
        blur: bool,
        cx: &mut Context<Self>,
    ) {
        if let (Some(tray), Some(page)) = (&mut self.tray, &self.accounts_page) {
            tray.close_requested(handle, blur, page, cx);
        }
    }

    pub(crate) fn tray_opened(
        &mut self,
        opened: anyhow::Result<crate::tray::Resident>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(tray), Some(page)) = (&mut self.tray, &self.accounts_page) {
            tray.opened(opened, page, cx);
        } else if let Ok(window) = opened {
            window.dispose(cx);
        }
    }
}

#[cfg(target_os = "macos")]
impl ShellView {
    /// 后台运行下关主窗：藏起应用，把 Dock 图标收走——收到了后台就不再占 Dock 与 ⌘Tab，
    /// 主窗回来时再放回（[`Self::reveal_main`]）。「Dock 图标」开关关着时本来就没有图标。
    pub(crate) fn stow_main_window(&mut self, cx: &mut Context<Self>) {
        crate::background::hide_app(cx);
        if !self.dock_icon_enabled(cx) {
            return;
        }
        crate::background::stow_dock_icon(cx);
        // 额度入口关着时，菜单栏图标要顶上来当入口。
        self.sync_tray(cx);
    }

    /// 把主窗带回屏上的动作先过这里：收起期间摘掉的 Dock 图标放回去，托盘再定菜单栏图标
    /// 留不留。应用级的入口（再次启动）在 `background::reveal_stowed_main` 里做同样两步。
    pub(crate) fn reveal_main(&mut self, cx: &mut Context<Self>) {
        if !Self::dock_icon_stowed(cx) {
            return;
        }
        crate::background::unstow_dock_icon(cx);
        self.sync_tray(cx);
    }
}
