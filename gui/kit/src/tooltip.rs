//! Tooltip 的固定样式常量。
//!
//! tip 是模式无关地（两种主题都是黑底白字），所以这些是常量而不是调色板查询。

pub const TIP_FG: &str = "#ffffff";
pub const TIP_BG: &str = "#000000";
pub const TIP_BORDER: &str = "rgba(255,255,255,0.16)";
pub const TIP_TEXT_SIZE: f32 = 11.0;
pub const TIP_PAD_X: f32 = 8.0;
pub const TIP_PAD_Y: f32 = 4.0;
pub const TIP_RADIUS: f32 = 6.0;
pub const TIP_LINES_GAP: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_is_mode_invariant_and_small() {
        assert_eq!(TIP_FG, "#ffffff");
        assert_eq!(TIP_BG, "#000000");
        assert_eq!(TIP_TEXT_SIZE, 11.0);
        assert_eq!(TIP_LINES_GAP, 2.0);
    }
}
