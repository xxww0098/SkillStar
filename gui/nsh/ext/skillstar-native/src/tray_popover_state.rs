//! 托盘额度速览窗的打开、固定、预热和冷却状态（纯逻辑；窗口在壳的 `shell/quota.rs`）。
//!
//! 和 Kit 的 `tray.rs` / `tray/resident.rs` 用到的那部分对应：托盘点一下开、再点一下收；
//! 失焦收起后一小会儿内不认点击（免得刚被失焦藏掉又被同一下点击拉起）；固定着的时候
//! 谁都动不了它。失焦要不要收、呈现要不要拿键盘在 nsh 里是平台的规矩
//! （`WindowKind::Popup`：失焦即收、Esc 即收），Kit 那两段判定（`tray_popover_blur_closes`、
//! `tray_popover_presentation_takes_focus`）和「展开后 15 秒对一次账」的冷却（Kit 里也没有
//! 调用方）没有搬。

/// 托盘点击在失焦关闭后多少毫秒内不得立即重开（避免失焦隐藏后又被 click 拉起）。
pub const BLUR_REOPEN_GUARD_MS: u64 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayToggleOutcome {
    Opened,
    Closed,
    Ignored,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TrayPopoverState {
    pub open: bool,
    pub pinned: bool,
    pub warm: bool,
    pub took_focus: bool,
    pub last_blur_dismiss_at: Option<u64>,
}

impl TrayPopoverState {
    /// `closeTrayQuotaPopover(fromBlur)`：pinned 时什么都不做。返回它原先开着没有。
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

}

/// 额度入口关着时菜单栏 / 托盘图标还要不要留：Windows 一律留；macOS 此刻没有 Dock 图标时也留
/// （开关关着，或开着后台运行、主窗收在后台而图标摘掉了），否则桌面上找不到任何打开主窗
/// 或退出的入口。
pub fn tray_icon_stays_without_quotas(os: &str, dock_icon_shown: bool) -> bool {
    os == "windows" || !dock_icon_shown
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
    fn tray_icon_stays_without_quotas_only_where_it_is_the_only_way_in() {
        assert!(!tray_icon_stays_without_quotas("macos", true));
        assert!(tray_icon_stays_without_quotas("macos", false));
        assert!(tray_icon_stays_without_quotas("windows", true));
        assert!(tray_icon_stays_without_quotas("windows", false));
    }
}
