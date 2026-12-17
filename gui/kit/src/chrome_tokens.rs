//! 滚轮、弹窗、菜单和拖动排序共用的尺寸与交互常量。

/// 鼠标滚轮一行在 macOS 移动的点数（Chromium 的 tick 常量）。
pub const MACOS_WHEEL_LINE_PT: f32 = 40.0;

/// macOS 用 40，其它平台 0（平台自己的行高）。
pub fn wheel_line_height(is_macos: bool) -> f32 {
    if is_macos { MACOS_WHEEL_LINE_PT } else { 0.0 }
}

pub const SHEET_GAP: f32 = 12.0;
pub const BAR_MENU_W: f32 = 196.0;
pub const BAR_MENU_ROW_H: f32 = 32.0;
pub const BAR_MENU_GLYPH: f32 = 13.0;

pub const SPIN_MS: u64 = 800;
pub const SWEEP_PASS_MS: u64 = 1000;
pub const PULSE_MS: u64 = 1200;

pub const LIST_PAN_ACTIVE_OFFSET_Y: f32 = 6.0;
pub const LIST_PAN_FAIL_OFFSET_X: f32 = 16.0;
pub const LIST_LIFT: f32 = 0.90;
pub const LIST_DEFAULT_FALLBACK_HEIGHT: f32 = 48.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_tokens_match_the_tsx_constants() {
        assert_eq!(wheel_line_height(true), 40.0);
        assert_eq!(wheel_line_height(false), 0.0);
        assert_eq!(SHEET_GAP, 12.0);
        assert_eq!(BAR_MENU_W, 196.0);
        assert_eq!(BAR_MENU_ROW_H, 32.0);
        assert_eq!(BAR_MENU_GLYPH, 13.0);
        assert_eq!(SPIN_MS, 800);
        assert_eq!(PULSE_MS, 1200);
    }

    #[test]
    fn list_drag_activation_and_lift_constants() {
        assert_eq!(LIST_PAN_ACTIVE_OFFSET_Y, 6.0);
        assert_eq!(LIST_PAN_FAIL_OFFSET_X, 16.0);
        assert_eq!(LIST_LIFT, 0.90);
        assert_eq!(LIST_DEFAULT_FALLBACK_HEIGHT, 48.0);
    }
}
