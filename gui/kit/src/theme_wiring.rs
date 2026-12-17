//! 把 SkillStar 调色板灌进 gpui-component 的全局 Theme（D-137）。
//!
//! `gpui_kit::init(cx)` 装的是 gpui-component 的默认主题。这里按 SkillStar 的
//! `theme.json` 覆盖它：`apply(cx, mode)` 先在 gpui 的 Light/Dark 之间切
//! （分别对应 SkillStar 的 paper / current），再把 SkillStar 的 token 写进
//! `Theme::colors`。`Theme::update` 会同步 tokens、base 投影并刷新窗口。
//!
//! 只映射有明确同名语义的字段；gpui 组件的默认 token 名（button_*、list_*、
//! table_* 等）按 SkillStar 的 panel / secondary 语义对齐。看不准的留默认。

use gpui_kit::component::theme::{Theme, ThemeMode as GpuiThemeMode};
use gpui_kit::{App, px};

use crate::theme::{ThemeMode, Token};

/// SkillStar 的两种外观 → gpui-component 的 ThemeMode。
pub fn gpui_mode(mode: ThemeMode) -> GpuiThemeMode {
    match mode {
        ThemeMode::Current => GpuiThemeMode::Dark,
        ThemeMode::Paper => GpuiThemeMode::Light,
    }
}

/// 把全局 gpui-component Theme 设成 SkillStar 的 `mode` 外观。
pub fn apply(cx: &mut App, mode: ThemeMode) {
    Theme::change(gpui_mode(mode), None, cx);
    Theme::update(cx, |theme| {
        set_palette(theme, mode);
        theme.radius = px(10.0);
    });
}

/// 把 SkillStar 的 96 个 token 中与 gpui-component ThemeColor 有对应关系的写进去。
fn set_palette(theme: &mut Theme, mode: ThemeMode) {
    // Surface / text / border.
    theme.background = Token::Bg.color(mode);
    theme.foreground = Token::Fg.color(mode);
    theme.border = Token::Border.color(mode);
    theme.input = Token::Input.color(mode);
    theme.ring = Token::Ring.color(mode);
    theme.caret = Token::Fg.color(mode);
    theme.overlay = mode.veil();
    theme.window_border = Token::Border.color(mode);

    // Accent is gpui's hover/soft fill; SkillStar's `accent` is the solid action
    // colour (json `primary`), so the soft fill is `accent_soft`.
    theme.accent = Token::AccentSoft.color(mode);
    theme.accent_foreground = Token::AccentForeground.color(mode);

    theme.primary = Token::Primary.color(mode);
    theme.primary_foreground = Token::PrimaryForeground.color(mode);
    theme.primary_hover = Token::PrimaryHover.color(mode);
    theme.primary_active = Token::PrimaryHover.color(mode);

    theme.secondary = Token::Secondary.color(mode);
    theme.secondary_foreground = Token::SecondaryForeground.color(mode);
    theme.muted = Token::Muted.color(mode);
    theme.muted_foreground = Token::MutedForeground.color(mode);
    theme.popover = Token::Popover.color(mode);
    theme.popover_foreground = Token::PopoverForeground.color(mode);

    theme.danger = Token::Danger.color(mode);
    theme.danger_foreground = Token::DangerFg.color(mode);
    theme.danger_hover = Token::DangerHover.color(mode);
    theme.danger_active = Token::DangerHover.color(mode);
    theme.success = Token::Ok.color(mode);
    theme.warning = Token::Warn.color(mode);
    theme.info = Token::Info.color(mode);

    theme.chart_1 = Token::Chart1.color(mode);
    theme.chart_2 = Token::Chart2.color(mode);
    theme.chart_3 = Token::Chart3.color(mode);
    theme.chart_4 = Token::Chart4.color(mode);
    theme.chart_5 = Token::Chart5.color(mode);

    theme.sidebar = Token::Sidebar.color(mode);
    theme.sidebar_foreground = Token::SidebarForeground.color(mode);
    theme.sidebar_border = Token::SidebarBorder.color(mode);
    theme.sidebar_accent = Token::SidebarAccent.color(mode);
    theme.sidebar_accent_foreground = Token::SidebarAccentForeground.color(mode);
    theme.sidebar_primary = Token::SidebarPrimary.color(mode);
    theme.sidebar_primary_foreground = Token::SidebarPrimaryForeground.color(mode);

    theme.button = Token::Secondary.color(mode);
    theme.button_foreground = Token::SecondaryForeground.color(mode);
    theme.button_hover = Token::PanelHover.color(mode);
    theme.button_active = Token::PanelActive.color(mode);
    theme.button_primary = Token::Primary.color(mode);
    theme.button_primary_foreground = Token::PrimaryForeground.color(mode);
    theme.button_primary_hover = Token::PrimaryHover.color(mode);
    theme.button_primary_active = Token::PrimaryHover.color(mode);
    theme.button_danger = Token::Danger.color(mode);
    theme.button_danger_foreground = Token::DangerFg.color(mode);
    theme.button_danger_hover = Token::DangerHover.color(mode);
    theme.button_danger_active = Token::DangerHover.color(mode);

    theme.colors.list = Token::Panel.color(mode);
    theme.colors.list_hover = Token::PanelHover.color(mode);
    theme.colors.list_active = Token::PanelActive.color(mode);
    theme.colors.list_active_border = Token::Border.color(mode);
    theme.table = Token::Panel.color(mode);
    theme.table_hover = Token::PanelHover.color(mode);
    theme.table_active = Token::PanelActive.color(mode);

    theme.title_bar = Token::Bg.color(mode);
    theme.title_bar_border = Token::Border.color(mode);
    theme.status_bar = Token::Bg.color(mode);
    theme.status_bar_border = Token::Border.color(mode);
    theme.scrollbar = Token::Border.color(mode);
    theme.scrollbar_thumb = Token::MutedForeground.color(mode);
    theme.selection = Token::AccentSoft.color(mode);
    theme.drop_target = Token::AccentSoft.color(mode);
    theme.drag_border = Token::Accent.color(mode);
    theme.link = Token::Primary.color(mode);
    theme.link_hover = Token::PrimaryHover.color(mode);
}
