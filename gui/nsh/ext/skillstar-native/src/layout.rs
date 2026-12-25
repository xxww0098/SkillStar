//! 窗口、侧栏和工作区的布局尺寸。

/// 卡片行内间隙（layout.rs CARD_GAP）。
pub const CARD_GAP: f32 = 16.0;
/// 画出来的技能卡宽度（layout.rs SKILL_CARD_W）。
pub const SKILL_CARD_W: f32 = 336.0;
/// 画出来的技能卡高度（layout.rs SKILL_CARD_H）。
pub const SKILL_CARD_H: f32 = 160.0;
/// 画出来的业务卡额度卡宽度（一行三张）。
pub const QUOTA_CARD_W: f32 = 336.0;

/// 三张技能卡或三张额度卡（含间隙）。
pub const CARD_ROW_W: f32 = SKILL_CARD_W * 3.0 + CARD_GAP * 2.0;

/// 详情列在网格旁预留的宽度：一张卡 + 一个 gap。
pub const DETAIL_COLUMN_W: f32 = SKILL_CARD_W + CARD_GAP;

/// rail 与主面板周围的画布间隙（SHELL_GAP）。
pub const SHELL_GAP: f32 = 8.0;
/// 展开侧栏（RAIL_W）。
pub const RAIL_W: f32 = 180.0;
/// 收起侧栏（RAIL_COLLAPSED_W）。
pub const RAIL_COLLAPSED_W: f32 = 56.0;

/// 左间隙 + 展开 rail + 间隙 + 右间隙：主面板的 border box。
pub const SHELL_CHROME_W: f32 = SHELL_GAP * 3.0 + RAIL_W;
/// 主面板边框，左 + 右（Taffy 把 border 算在盒内）。
pub const PANEL_BORDER_X: f32 = 2.0;

/// 页面水平内边距，每侧（PAGE_PAD）。
pub const PAGE_PAD: f32 = 20.0;
/// 一条 toolbar 控件的高度，及 stack 两端的可见间隙。
pub const BAR_H: f32 = 32.0;
pub const TOOLBAR_EDGE_GAP: f32 = 10.0;
pub const WORKSPACE_PANE_GAP: f32 = 4.0;
/// 壳与 pane 已贡献了两端间隙的一部分。
pub const TOOLBAR_H: f32 = BAR_H + 2.0 * TOOLBAR_EDGE_GAP - SHELL_GAP - WORKSPACE_PANE_GAP;

/// 技能页滚动区的竖直内边距。
pub const SKILL_SCROLL_PT: f32 = 12.0;
pub const SKILL_SCROLL_PB: f32 = 10.0;

/// 默认窗口：pane 正好一行卡（WINDOW_W / WINDOW_H）。
pub const WINDOW_W: f32 = SHELL_CHROME_W + PANEL_BORDER_X + PAGE_PAD * 2.0 + CARD_ROW_W;
pub const WINDOW_H: f32 = 800.0;

/// 仍能装下两张额度卡与两张技能卡。
pub const WINDOW_MIN_W: f32 = 960.0;
pub const WINDOW_MIN_H: f32 = 600.0;

/// 顶栏底下 workspace 的圆角。
pub const PANEL_RADIUS: f32 = 12.0;

/// 导航选中框跨过的行高（32 + 2 gap）。
pub const NAV_ROW_H: f32 = 32.0;
pub const NAV_GAP: f32 = 2.0;
pub const NAV_STRIDE: f32 = NAV_ROW_H + NAV_GAP;

const DEFAULT_SKILL_GRID_HEIGHT: f32 =
    WINDOW_H - 2.0 * SHELL_GAP - TOOLBAR_H - WORKSPACE_PANE_GAP - PANEL_BORDER_X - SKILL_SCROLL_PT - SKILL_SCROLL_PB;

/// const-assertion 块（8 条自检），给 `check_layout_invariants` 用。
pub const LAYOUT_ASSERTIONS: [(&str, bool); 8] = [
    ("quota trio spans the card row", QUOTA_CARD_W * 3.0 + CARD_GAP * 2.0 == CARD_ROW_W),
    ("detail column is one card plus one gap", DETAIL_COLUMN_W == SKILL_CARD_W + CARD_GAP),
    (
        "default window: pane is the exact card row",
        WINDOW_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 == CARD_ROW_W,
    ),
    (
        "default window with detail open holds two columns",
        WINDOW_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 - DETAIL_COLUMN_W
            == SKILL_CARD_W * 2.0 + CARD_GAP,
    ),
    (
        "minimum window keeps two skill columns",
        WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 >= SKILL_CARD_W * 2.0 + CARD_GAP,
    ),
    (
        "minimum window is under the three-column row",
        WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 < CARD_ROW_W,
    ),
    (
        "minimum window keeps two quota cards",
        WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 >= QUOTA_CARD_W * 2.0 + CARD_GAP
            && WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0
                < QUOTA_CARD_W * 3.0 + CARD_GAP * 2.0,
    ),
    (
        "default window shows four card rows without scrolling",
        ((DEFAULT_SKILL_GRID_HEIGHT + CARD_GAP) / (SKILL_CARD_H + CARD_GAP)).floor() == 4.0,
    ),
];

/// 返回没通过的标签。
pub fn check_layout_invariants() -> Vec<&'static str> {
    LAYOUT_ASSERTIONS
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(label, _)| *label)
        .collect()
}

// 在编译期校验布局常量（数值违背时编译就会失败）。
const _: () = assert!(QUOTA_CARD_W * 3.0 + CARD_GAP * 2.0 == CARD_ROW_W);
const _: () = assert!(DETAIL_COLUMN_W == SKILL_CARD_W + CARD_GAP);
const _: () = assert!(WINDOW_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 == CARD_ROW_W);
const _: () = assert!(
    WINDOW_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 - DETAIL_COLUMN_W
        == SKILL_CARD_W * 2.0 + CARD_GAP
);
const _: () = assert!(
    WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 >= SKILL_CARD_W * 2.0 + CARD_GAP
);
const _: () = assert!(WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 < CARD_ROW_W);
const _: () = assert!(
    WINDOW_MIN_W - SHELL_CHROME_W - PANEL_BORDER_X - PAGE_PAD * 2.0 >= QUOTA_CARD_W * 2.0 + CARD_GAP
);
const _: () = assert!(
    ((DEFAULT_SKILL_GRID_HEIGHT + CARD_GAP) / (SKILL_CARD_H + CARD_GAP)).floor() == 4.0
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_invariants_hold() {
        assert_eq!(check_layout_invariants(), Vec::<&str>::new());
        for (label, ok) in LAYOUT_ASSERTIONS {
            assert!(ok, "{label}");
        }
    }

    #[test]
    fn window_defaults_match_the_card_row() {
        assert_eq!(WINDOW_W, 1286.0);
        assert_eq!(WINDOW_H, 800.0);
        assert_eq!(WINDOW_MIN_W, 960.0);
        assert_eq!(WINDOW_MIN_H, 600.0);
        assert_eq!(CARD_ROW_W, 1040.0);
        assert_eq!(SHELL_CHROME_W, 204.0);
        assert_eq!(TOOLBAR_H, 40.0);
    }
}
