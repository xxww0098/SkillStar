//! 托盘额度下拉窗的打开、固定、预热和冷却状态。

/// 托盘点击在失焦关闭后多少毫秒内不得立即重开（避免失焦隐藏后又被 click 拉起）。
pub const BLUR_REOPEN_GUARD_MS: u64 = 180;
/// 托盘展开时的对账冷却。
pub const TRAY_SYNC_COOLDOWN_MS: u64 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayToggleOutcome {
    Opened,
    Closed,
    Ignored,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayPopoverState {
    pub open: bool,
    pub pinned: bool,
    pub warm: bool,
    pub took_focus: bool,
    pub last_blur_dismiss_at: Option<u64>,
    pub last_sync_at: u64,
}

impl TrayPopoverState {
    /// `closeTrayQuotaPopover(fromBlur)`：pinned 时什么都不做。
    pub fn close(&mut self, from_blur: bool, now: u64) -> bool {
        if self.pinned {
            return false;
        }
        if from_blur && self.open {
            self.last_blur_dismiss_at = Some(now);
        }
        let was_open = self.open;
        self.open = false;
        self.took_focus = false;
        was_open
    }

    /// `toggleTrayQuotaPopover(trayBounds, fromTrayClick)`。
    pub fn toggle(&mut self, from_tray_click: bool, now: u64) -> TrayToggleOutcome {
        if self.pinned {
            return TrayToggleOutcome::Ignored;
        }
        if self.open {
            self.close(false, now);
            return TrayToggleOutcome::Closed;
        }
        if from_tray_click
            && let Some(last) = self.last_blur_dismiss_at
            && now.saturating_sub(last) < BLUR_REOPEN_GUARD_MS
        {
            return TrayToggleOutcome::Ignored;
        }
        self.warm = true;
        self.open = true;
        TrayToggleOutcome::Opened
    }

    /// 展开后的对账：距上次同步够 `TRAY_SYNC_COOLDOWN_MS` 才做。
    pub fn sync_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_sync_at) >= TRAY_SYNC_COOLDOWN_MS
    }

    pub fn mark_synced(&mut self, now: u64) {
        self.last_sync_at = now;
    }
}

/// 呈现方式是否要拿键盘：macOS 后台唤起只 show，其余平台与前台唤起都 focus。
pub fn tray_popover_presentation_takes_focus(os: &str, app_has_focused_window: bool) -> bool {
    os != "macos" || app_has_focused_window
}

/// 额度入口关着时菜单栏 / 托盘图标还要不要留：Windows 一律留；macOS 此刻没有 Dock 图标时也留
/// （开关关着，或开着后台运行、主窗收在后台而图标摘掉了），否则桌面上找不到任何打开主窗
/// 或退出的入口。
pub fn tray_icon_stays_without_quotas(os: &str, dock_icon_shown: bool) -> bool {
    os == "windows" || !dock_icon_shown
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayBlurInput {
    pub focused: bool,
    pub open: bool,
    pub took_focus: bool,
    pub expand_settled: bool,
    pub press_guards_blur: bool,
}

/// 失焦要不要收起弹出窗：只有带键盘的呈现才把失焦当用户离开。
pub fn tray_popover_blur_closes(input: TrayBlurInput) -> bool {
    !input.focused
        && input.open
        && input.took_focus
        && input.expand_settled
        && !input.press_guards_blur
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainWindowCloseOutcome {
    Hidden,
    Quit,
}

/// `handleMainWindowClosePress`：开启后台运行 → 隐藏保活；否则 quit。
pub fn handle_main_window_close_press(background_run: bool) -> MainWindowCloseOutcome {
    if background_run {
        MainWindowCloseOutcome::Hidden
    } else {
        MainWindowCloseOutcome::Quit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_toggle_guard_and_pin_match_resident_window() {
        let mut state = TrayPopoverState::default();
        assert_eq!(state.toggle(false, 0), TrayToggleOutcome::Opened);
        assert!(state.open && state.warm);
        assert!(state.close(true, 20));
        assert_eq!(state.last_blur_dismiss_at, Some(20));
        assert!(!state.open);
        assert_eq!(state.toggle(true, 100), TrayToggleOutcome::Ignored);
        assert_eq!(state.toggle(true, 200), TrayToggleOutcome::Opened);
        state.pinned = true;
        assert_eq!(state.toggle(false, 300), TrayToggleOutcome::Ignored);
        assert!(!state.close(false, 400));
        assert!(state.open);
    }

    #[test]
    fn tray_sync_cooldown_is_fifteen_seconds() {
        let mut state = TrayPopoverState::default();
        state.mark_synced(1000);
        assert!(!state.sync_due(15_999));
        assert!(state.sync_due(16_000));
    }
    #[test]
    fn presentation_focus_blur_predicate_and_close_press_match_resident_window() {
        assert!(tray_popover_presentation_takes_focus("macos", true));
        assert!(!tray_popover_presentation_takes_focus("macos", false));
        assert!(tray_popover_presentation_takes_focus("windows", false));
        let base = TrayBlurInput {
            focused: false,
            open: true,
            took_focus: true,
            expand_settled: true,
            press_guards_blur: false,
        };
        assert!(tray_popover_blur_closes(base));
        assert!(!tray_popover_blur_closes(TrayBlurInput {
            took_focus: false,
            ..base
        }));
        assert!(!tray_popover_blur_closes(TrayBlurInput {
            press_guards_blur: true,
            ..base
        }));
        assert_eq!(
            handle_main_window_close_press(true),
            MainWindowCloseOutcome::Hidden
        );
        assert_eq!(
            handle_main_window_close_press(false),
            MainWindowCloseOutcome::Quit
        );
    }

    #[test]
    fn tray_icon_stays_without_quotas_only_where_it_is_the_only_way_in() {
        assert!(!tray_icon_stays_without_quotas("macos", true));
        assert!(tray_icon_stays_without_quotas("macos", false));
        assert!(tray_icon_stays_without_quotas("windows", true));
        assert!(tray_icon_stays_without_quotas("windows", false));
    }
}
