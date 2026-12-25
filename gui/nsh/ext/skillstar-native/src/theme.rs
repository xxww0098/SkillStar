//! 双主题调色板。Current 使用 `gui/theme.json` 的 dark，Paper 使用 light。
//! 实心操作色 `accent` 读取 primary，浅色填充 `accent_soft` 读取 accent。
//!
//! nsh 的组件只跑一次：取色要跟着主题切换，样式处得写成读 [`mode`] 的绑定
//! （`move || Token::Card.color(mode.get())`），不能在构建时取一次就完了。

use nsh_core::prelude::{Appearance, Signal, black, global, rgb, set_color_scheme};
use nsh_core::Hsla;

use crate::theme_data::{DARK, LIGHT};

/// 代码味道的文字（路径、命令、代号、环境变量的值）用的等宽字体栈，全应用只此一处。Kit 用
/// 主题的 `mono_font_family`（平台默认：macOS 的 Menlo、Windows 的 Consolas，缺了才换）；这里
/// 写成一条字体栈，按序落到装了的那一个。
pub const MONO_FONT: &str = "Menlo, Consolas, DejaVu Sans Mono, monospace";

/// current = 深色，paper = 浅色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// 深色画布（theme.json 的 `dark` 块，默认）。
    #[default]
    Current,
    /// 浅色画布（theme.json 的 `light` 块）。
    Paper,
}

/// 界面的当前主题模式，全应用一个信号：样式绑定里读它（订阅切换），
/// 设置页与 `run` 入口写它。界面外的代码（进程刚起来、纯逻辑）读不到，用
/// [`ThemeMode::default`]。
pub fn mode() -> Signal<ThemeMode> {
    global::<ThemeMode>()
}

/// 运行中换主题的唯一出口：全局的模式信号一跳，同时把外观告诉平台层。
///
/// 信号只管色板。弹窗遮罩底下的虚化是平台照视图自己的外观画的，不读这个信号：只切信号的
/// 话，运行中换了主题再开弹窗，遮罩底下的虚化还是启动时那一套——深色里起、切到浅色，弹窗
/// 外面压成一片深灰（页面底 250 → 97，按遮罩的透明度该是 205 左右）；反过来深色主题里是
/// 一片浅灰（20 → 111）。平台的外观要一起换（`set_color_scheme`，只能在引擎里调，所以只在
/// 事件回调里用）。启动那一回不用它：外观已经经 `Root::appearance` 给了平台。
pub(crate) fn set_mode(next: ThemeMode) {
    mode().set(next);
    set_color_scheme(platform_appearance(next));
}

/// 一种主题模式对应平台的外观。
const fn platform_appearance(mode: ThemeMode) -> Appearance {
    match mode {
        ThemeMode::Paper => Appearance::Light,
        ThemeMode::Current => Appearance::Dark,
    }
}

impl ThemeMode {
    /// 色板只存 RGB，遮罩的透明度只作用于背景，不能传给前景文字。
    pub(crate) fn veil(self) -> Hsla {
        black().opacity(if self.is_light() { 0.18 } else { 0.28 })
    }

    /// 是否浅色（TS `isLight()`）。
    pub const fn is_light(self) -> bool {
        matches!(self, ThemeMode::Paper)
    }

    /// 另一种模式（用户点主题切换）。
    pub const fn toggled(self) -> ThemeMode {
        match self {
            ThemeMode::Current => ThemeMode::Paper,
            ThemeMode::Paper => ThemeMode::Current,
        }
    }
}

/// 一枚调色板 token（`gui/theme.json` 的 96 个键，TS `PaletteToken` 的同名集合）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    Background,
    Foreground,
    Card,
    CardForeground,
    CardHover,
    CardActive,
    CardActiveHover,
    Popover,
    PopoverForeground,
    Primary,
    PrimaryForeground,
    PrimaryHover,
    Secondary,
    SecondaryForeground,
    Muted,
    MutedForeground,
    Accent,
    AccentForeground,
    Destructive,
    Border,
    Input,
    Ring,
    Sidebar,
    SidebarForeground,
    SidebarBorder,
    SidebarAccent,
    SidebarAccentForeground,
    SidebarPrimary,
    SidebarPrimaryForeground,
    SidebarRing,
    Chart1,
    Chart2,
    Chart3,
    Chart4,
    Chart5,
    Bg,
    Panel,
    PanelHover,
    PanelActive,
    SegmentSelected,
    Well,
    Scrim,
    TipBg,
    TipFg,
    Fg,
    FgMuted,
    FgFaint,
    Tag,
    OnAccent,
    OnWarn,
    BorderSoft,
    Edge,
    AccentHover,
    AccentFg,
    AccentSoft,
    AccentSoftEdge,
    Ok,
    OkBg,
    OkBorder,
    OkHover,
    Warn,
    WarnBg,
    WarnBorder,
    WarnHover,
    Danger,
    DangerBg,
    DangerBorder,
    DangerFg,
    DangerHover,
    Info,
    InfoBg,
    InfoBorder,
    Violet,
    VioletFg,
    Cyan,
    CyanFg,
    CyanBg,
    CyanBorder,
    Amber,
    AmberFg,
    AmberBg,
    AmberBorder,
    OsSurface,
    OsInk,
    OsLine,
    OsEdge,
    OsHair,
    OsFill,
    OsFill2,
    OsMuted,
    OsFaint,
    OsTag,
    OsActiveEdge,
    OsOk,
    OsWarn,
    OsBad,
}

impl Token {
    /// 全部 96 枚 token（按 theme.json 的键序）。
    pub const ALL: [Token; 96] = [
        Token::Background,
        Token::Foreground,
        Token::Card,
        Token::CardForeground,
        Token::CardHover,
        Token::CardActive,
        Token::CardActiveHover,
        Token::Popover,
        Token::PopoverForeground,
        Token::Primary,
        Token::PrimaryForeground,
        Token::PrimaryHover,
        Token::Secondary,
        Token::SecondaryForeground,
        Token::Muted,
        Token::MutedForeground,
        Token::Accent,
        Token::AccentForeground,
        Token::Destructive,
        Token::Border,
        Token::Input,
        Token::Ring,
        Token::Sidebar,
        Token::SidebarForeground,
        Token::SidebarBorder,
        Token::SidebarAccent,
        Token::SidebarAccentForeground,
        Token::SidebarPrimary,
        Token::SidebarPrimaryForeground,
        Token::SidebarRing,
        Token::Chart1,
        Token::Chart2,
        Token::Chart3,
        Token::Chart4,
        Token::Chart5,
        Token::Bg,
        Token::Panel,
        Token::PanelHover,
        Token::PanelActive,
        Token::SegmentSelected,
        Token::Well,
        Token::Scrim,
        Token::TipBg,
        Token::TipFg,
        Token::Fg,
        Token::FgMuted,
        Token::FgFaint,
        Token::Tag,
        Token::OnAccent,
        Token::OnWarn,
        Token::BorderSoft,
        Token::Edge,
        Token::AccentHover,
        Token::AccentFg,
        Token::AccentSoft,
        Token::AccentSoftEdge,
        Token::Ok,
        Token::OkBg,
        Token::OkBorder,
        Token::OkHover,
        Token::Warn,
        Token::WarnBg,
        Token::WarnBorder,
        Token::WarnHover,
        Token::Danger,
        Token::DangerBg,
        Token::DangerBorder,
        Token::DangerFg,
        Token::DangerHover,
        Token::Info,
        Token::InfoBg,
        Token::InfoBorder,
        Token::Violet,
        Token::VioletFg,
        Token::Cyan,
        Token::CyanFg,
        Token::CyanBg,
        Token::CyanBorder,
        Token::Amber,
        Token::AmberFg,
        Token::AmberBg,
        Token::AmberBorder,
        Token::OsSurface,
        Token::OsInk,
        Token::OsLine,
        Token::OsEdge,
        Token::OsHair,
        Token::OsFill,
        Token::OsFill2,
        Token::OsMuted,
        Token::OsFaint,
        Token::OsTag,
        Token::OsActiveEdge,
        Token::OsOk,
        Token::OsWarn,
        Token::OsBad,
    ];

    /// TS 侧的 token 名（下划线形，即 `paletteToken("fg_muted")` 的字符串）。
    pub const fn key(self) -> &'static str {
        match self {
            Token::Background => "background",
            Token::Foreground => "foreground",
            Token::Card => "card",
            Token::CardForeground => "card_foreground",
            Token::CardHover => "card_hover",
            Token::CardActive => "card_active",
            Token::CardActiveHover => "card_active_hover",
            Token::Popover => "popover",
            Token::PopoverForeground => "popover_foreground",
            Token::Primary => "primary",
            Token::PrimaryForeground => "primary_foreground",
            Token::PrimaryHover => "primary_hover",
            Token::Secondary => "secondary",
            Token::SecondaryForeground => "secondary_foreground",
            Token::Muted => "muted",
            Token::MutedForeground => "muted_foreground",
            Token::Accent => "accent",
            Token::AccentForeground => "accent_foreground",
            Token::Destructive => "destructive",
            Token::Border => "border",
            Token::Input => "input",
            Token::Ring => "ring",
            Token::Sidebar => "sidebar",
            Token::SidebarForeground => "sidebar_foreground",
            Token::SidebarBorder => "sidebar_border",
            Token::SidebarAccent => "sidebar_accent",
            Token::SidebarAccentForeground => "sidebar_accent_foreground",
            Token::SidebarPrimary => "sidebar_primary",
            Token::SidebarPrimaryForeground => "sidebar_primary_foreground",
            Token::SidebarRing => "sidebar_ring",
            Token::Chart1 => "chart_1",
            Token::Chart2 => "chart_2",
            Token::Chart3 => "chart_3",
            Token::Chart4 => "chart_4",
            Token::Chart5 => "chart_5",
            Token::Bg => "bg",
            Token::Panel => "panel",
            Token::PanelHover => "panel_hover",
            Token::PanelActive => "panel_active",
            Token::SegmentSelected => "segment_selected",
            Token::Well => "well",
            Token::Scrim => "scrim",
            Token::TipBg => "tip_bg",
            Token::TipFg => "tip_fg",
            Token::Fg => "fg",
            Token::FgMuted => "fg_muted",
            Token::FgFaint => "fg_faint",
            Token::Tag => "tag",
            Token::OnAccent => "on_accent",
            Token::OnWarn => "on_warn",
            Token::BorderSoft => "border_soft",
            Token::Edge => "edge",
            Token::AccentHover => "accent_hover",
            Token::AccentFg => "accent_fg",
            Token::AccentSoft => "accent_soft",
            Token::AccentSoftEdge => "accent_soft_edge",
            Token::Ok => "ok",
            Token::OkBg => "ok_bg",
            Token::OkBorder => "ok_border",
            Token::OkHover => "ok_hover",
            Token::Warn => "warn",
            Token::WarnBg => "warn_bg",
            Token::WarnBorder => "warn_border",
            Token::WarnHover => "warn_hover",
            Token::Danger => "danger",
            Token::DangerBg => "danger_bg",
            Token::DangerBorder => "danger_border",
            Token::DangerFg => "danger_fg",
            Token::DangerHover => "danger_hover",
            Token::Info => "info",
            Token::InfoBg => "info_bg",
            Token::InfoBorder => "info_border",
            Token::Violet => "violet",
            Token::VioletFg => "violet_fg",
            Token::Cyan => "cyan",
            Token::CyanFg => "cyan_fg",
            Token::CyanBg => "cyan_bg",
            Token::CyanBorder => "cyan_border",
            Token::Amber => "amber",
            Token::AmberFg => "amber_fg",
            Token::AmberBg => "amber_bg",
            Token::AmberBorder => "amber_border",
            Token::OsSurface => "os_surface",
            Token::OsInk => "os_ink",
            Token::OsLine => "os_line",
            Token::OsEdge => "os_edge",
            Token::OsHair => "os_hair",
            Token::OsFill => "os_fill",
            Token::OsFill2 => "os_fill_2",
            Token::OsMuted => "os_muted",
            Token::OsFaint => "os_faint",
            Token::OsTag => "os_tag",
            Token::OsActiveEdge => "os_active_edge",
            Token::OsOk => "os_ok",
            Token::OsWarn => "os_warn",
            Token::OsBad => "os_bad",
        }
    }

    /// 该 token 在 `theme.json` 里对应的原始键（`accent` 是 `primary`）。
    pub const fn json_key(self) -> &'static str {
        match self {
            Token::Background => "background",
            Token::Foreground => "foreground",
            Token::Card => "card",
            Token::CardForeground => "card-foreground",
            Token::CardHover => "card-hover",
            Token::CardActive => "card-active",
            Token::CardActiveHover => "card-active-hover",
            Token::Popover => "popover",
            Token::PopoverForeground => "popover-foreground",
            Token::Primary => "primary",
            Token::PrimaryForeground => "primary-foreground",
            Token::PrimaryHover => "primary-hover",
            Token::Secondary => "secondary",
            Token::SecondaryForeground => "secondary-foreground",
            Token::Muted => "muted",
            Token::MutedForeground => "muted-foreground",
            Token::Accent => "primary",
            Token::AccentForeground => "accent-foreground",
            Token::Destructive => "destructive",
            Token::Border => "border",
            Token::Input => "input",
            Token::Ring => "ring",
            Token::Sidebar => "sidebar",
            Token::SidebarForeground => "sidebar-foreground",
            Token::SidebarBorder => "sidebar-border",
            Token::SidebarAccent => "sidebar-accent",
            Token::SidebarAccentForeground => "sidebar-accent-foreground",
            Token::SidebarPrimary => "sidebar-primary",
            Token::SidebarPrimaryForeground => "sidebar-primary-foreground",
            Token::SidebarRing => "sidebar-ring",
            Token::Chart1 => "chart-1",
            Token::Chart2 => "chart-2",
            Token::Chart3 => "chart-3",
            Token::Chart4 => "chart-4",
            Token::Chart5 => "chart-5",
            Token::Bg => "bg",
            Token::Panel => "panel",
            Token::PanelHover => "panel-hover",
            Token::PanelActive => "panel-active",
            Token::SegmentSelected => "segment-selected",
            Token::Well => "well",
            Token::Scrim => "scrim",
            Token::TipBg => "tip-bg",
            Token::TipFg => "tip-fg",
            Token::Fg => "fg",
            Token::FgMuted => "fg-muted",
            Token::FgFaint => "fg-faint",
            Token::Tag => "tag",
            Token::OnAccent => "on-accent",
            Token::OnWarn => "on-warn",
            Token::BorderSoft => "border-soft",
            Token::Edge => "edge",
            Token::AccentHover => "accent-hover",
            Token::AccentFg => "accent-fg",
            Token::AccentSoft => "accent-soft",
            Token::AccentSoftEdge => "accent-soft-edge",
            Token::Ok => "ok",
            Token::OkBg => "ok-bg",
            Token::OkBorder => "ok-border",
            Token::OkHover => "ok-hover",
            Token::Warn => "warn",
            Token::WarnBg => "warn-bg",
            Token::WarnBorder => "warn-border",
            Token::WarnHover => "warn-hover",
            Token::Danger => "danger",
            Token::DangerBg => "danger-bg",
            Token::DangerBorder => "danger-border",
            Token::DangerFg => "danger-fg",
            Token::DangerHover => "danger-hover",
            Token::Info => "info",
            Token::InfoBg => "info-bg",
            Token::InfoBorder => "info-border",
            Token::Violet => "violet",
            Token::VioletFg => "violet-fg",
            Token::Cyan => "cyan",
            Token::CyanFg => "cyan-fg",
            Token::CyanBg => "cyan-bg",
            Token::CyanBorder => "cyan-border",
            Token::Amber => "amber",
            Token::AmberFg => "amber-fg",
            Token::AmberBg => "amber-bg",
            Token::AmberBorder => "amber-border",
            Token::OsSurface => "os-surface",
            Token::OsInk => "os-ink",
            Token::OsLine => "os-line",
            Token::OsEdge => "os-edge",
            Token::OsHair => "os-hair",
            Token::OsFill => "os-fill",
            Token::OsFill2 => "os-fill-2",
            Token::OsMuted => "os-muted",
            Token::OsFaint => "os-faint",
            Token::OsTag => "os-tag",
            Token::OsActiveEdge => "os-active-edge",
            Token::OsOk => "os-ok",
            Token::OsWarn => "os-warn",
            Token::OsBad => "os-bad",
        }
    }

    /// 按 `paletteToken(token, mode)` 的规则取色。
    pub fn color(self, mode: ThemeMode) -> Hsla {
        rgb(self.hex(mode)).into()
    }

    /// `theme.json` 的 `#rrggbb` 的 u32 形（无 `#`）。
    pub const fn hex(self, mode: ThemeMode) -> u32 {
        match mode {
            ThemeMode::Current => DARK[self as usize],
            ThemeMode::Paper => LIGHT[self as usize],
        }
    }
}

impl std::str::FromStr for Token {
    type Err = UnknownToken;

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        match key {
            "background" => Ok(Token::Background),
            "foreground" => Ok(Token::Foreground),
            "card" => Ok(Token::Card),
            "card_foreground" => Ok(Token::CardForeground),
            "card_hover" => Ok(Token::CardHover),
            "card_active" => Ok(Token::CardActive),
            "card_active_hover" => Ok(Token::CardActiveHover),
            "popover" => Ok(Token::Popover),
            "popover_foreground" => Ok(Token::PopoverForeground),
            "primary" => Ok(Token::Primary),
            "primary_foreground" => Ok(Token::PrimaryForeground),
            "primary_hover" => Ok(Token::PrimaryHover),
            "secondary" => Ok(Token::Secondary),
            "secondary_foreground" => Ok(Token::SecondaryForeground),
            "muted" => Ok(Token::Muted),
            "muted_foreground" => Ok(Token::MutedForeground),
            "accent" => Ok(Token::Accent),
            "accent_foreground" => Ok(Token::AccentForeground),
            "destructive" => Ok(Token::Destructive),
            "border" => Ok(Token::Border),
            "input" => Ok(Token::Input),
            "ring" => Ok(Token::Ring),
            "sidebar" => Ok(Token::Sidebar),
            "sidebar_foreground" => Ok(Token::SidebarForeground),
            "sidebar_border" => Ok(Token::SidebarBorder),
            "sidebar_accent" => Ok(Token::SidebarAccent),
            "sidebar_accent_foreground" => Ok(Token::SidebarAccentForeground),
            "sidebar_primary" => Ok(Token::SidebarPrimary),
            "sidebar_primary_foreground" => Ok(Token::SidebarPrimaryForeground),
            "sidebar_ring" => Ok(Token::SidebarRing),
            "chart_1" => Ok(Token::Chart1),
            "chart_2" => Ok(Token::Chart2),
            "chart_3" => Ok(Token::Chart3),
            "chart_4" => Ok(Token::Chart4),
            "chart_5" => Ok(Token::Chart5),
            "bg" => Ok(Token::Bg),
            "panel" => Ok(Token::Panel),
            "panel_hover" => Ok(Token::PanelHover),
            "panel_active" => Ok(Token::PanelActive),
            "segment_selected" => Ok(Token::SegmentSelected),
            "well" => Ok(Token::Well),
            "scrim" => Ok(Token::Scrim),
            "tip_bg" => Ok(Token::TipBg),
            "tip_fg" => Ok(Token::TipFg),
            "fg" => Ok(Token::Fg),
            "fg_muted" => Ok(Token::FgMuted),
            "fg_faint" => Ok(Token::FgFaint),
            "tag" => Ok(Token::Tag),
            "on_accent" => Ok(Token::OnAccent),
            "on_warn" => Ok(Token::OnWarn),
            "border_soft" => Ok(Token::BorderSoft),
            "edge" => Ok(Token::Edge),
            "accent_hover" => Ok(Token::AccentHover),
            "accent_fg" => Ok(Token::AccentFg),
            "accent_soft" => Ok(Token::AccentSoft),
            "accent_soft_edge" => Ok(Token::AccentSoftEdge),
            "ok" => Ok(Token::Ok),
            "ok_bg" => Ok(Token::OkBg),
            "ok_border" => Ok(Token::OkBorder),
            "ok_hover" => Ok(Token::OkHover),
            "warn" => Ok(Token::Warn),
            "warn_bg" => Ok(Token::WarnBg),
            "warn_border" => Ok(Token::WarnBorder),
            "warn_hover" => Ok(Token::WarnHover),
            "danger" => Ok(Token::Danger),
            "danger_bg" => Ok(Token::DangerBg),
            "danger_border" => Ok(Token::DangerBorder),
            "danger_fg" => Ok(Token::DangerFg),
            "danger_hover" => Ok(Token::DangerHover),
            "info" => Ok(Token::Info),
            "info_bg" => Ok(Token::InfoBg),
            "info_border" => Ok(Token::InfoBorder),
            "violet" => Ok(Token::Violet),
            "violet_fg" => Ok(Token::VioletFg),
            "cyan" => Ok(Token::Cyan),
            "cyan_fg" => Ok(Token::CyanFg),
            "cyan_bg" => Ok(Token::CyanBg),
            "cyan_border" => Ok(Token::CyanBorder),
            "amber" => Ok(Token::Amber),
            "amber_fg" => Ok(Token::AmberFg),
            "amber_bg" => Ok(Token::AmberBg),
            "amber_border" => Ok(Token::AmberBorder),
            "os_surface" => Ok(Token::OsSurface),
            "os_ink" => Ok(Token::OsInk),
            "os_line" => Ok(Token::OsLine),
            "os_edge" => Ok(Token::OsEdge),
            "os_hair" => Ok(Token::OsHair),
            "os_fill" => Ok(Token::OsFill),
            "os_fill_2" => Ok(Token::OsFill2),
            "os_muted" => Ok(Token::OsMuted),
            "os_faint" => Ok(Token::OsFaint),
            "os_tag" => Ok(Token::OsTag),
            "os_active_edge" => Ok(Token::OsActiveEdge),
            "os_ok" => Ok(Token::OsOk),
            "os_warn" => Ok(Token::OsWarn),
            "os_bad" => Ok(Token::OsBad),
            _ => Err(UnknownToken),
        }
    }
}

/// `Token::from_str` 的未知 token 错误（只用于把字符串恢复成 [Token]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownToken;

impl std::fmt::Display for UnknownToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("unknown palette token")
    }
}

impl std::error::Error for UnknownToken {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn relative_luminance(hex: u32) -> f64 {
        let channels = [
            ((hex >> 16) & 0xff) as f64 / 255.0,
            ((hex >> 8) & 0xff) as f64 / 255.0,
            (hex & 0xff) as f64 / 255.0,
        ];
        let linear = channels.map(|v| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    }

    fn contrast_ratio(a: u32, b: u32) -> f64 {
        let l1 = relative_luminance(a);
        let l2 = relative_luminance(b);
        (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
    }

    fn json_hex(value: &str) -> u32 {
        u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap()
    }

    fn token(key: &str) -> Token {
        Token::from_str(key).unwrap()
    }

    #[test]
    fn default_theme_mode_is_current() {
        assert_eq!(ThemeMode::default(), ThemeMode::Current);
        assert!(!ThemeMode::default().is_light());
        assert_eq!(ThemeMode::Current.toggled(), ThemeMode::Paper);
        assert!(ThemeMode::Paper.is_light());
    }

    #[test]
    fn each_mode_maps_to_its_platform_appearance() {
        assert_eq!(platform_appearance(ThemeMode::Paper), Appearance::Light);
        assert_eq!(platform_appearance(ThemeMode::Current), Appearance::Dark);
    }

    /// 运行中写模式信号的只有 [`set_mode`]：别处直接 `mode().set(..)` 会漏掉平台的外观，换了
    /// 主题之后弹窗遮罩底下的虚化还是原来那一套。启动那一回（`shell::windows::mount`）例外：
    /// 那时外观已经经 `Root::appearance` 给了平台。
    #[test]
    fn the_mode_signal_is_only_switched_through_set_mode() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        sources(&root, &mut found);
        let mut raw: Vec<_> = found
            .into_iter()
            .filter(|path| {
                // 按路径比，不按字符串比：Windows 上的分隔符是反斜杠，`shell/windows.rs` 比不上。
                let relative = path.strip_prefix(&root).unwrap_or(path);
                let here = relative == std::path::Path::new("theme.rs");
                let startup = relative == std::path::Path::new("shell").join("windows.rs");
                let fixture = relative.to_string_lossy().contains("tests");
                !here && !startup && !fixture
            })
            .filter(|path| {
                std::fs::read_to_string(path).is_ok_and(|text| text.contains("mode().set("))
            })
            .collect();
        raw.sort();
        assert!(raw.is_empty(), "switch themes with theme::set_mode; raw mode().set in {raw:#?}");
    }

    fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn token_keys_match_theme_json_in_both_modes() {
        let raw = include_str!("../../../../theme.json");
        let json: serde_json::Value = serde_json::from_str(raw).unwrap();
        let light = json["cssVars"]["light"].as_object().unwrap();
        let dark = json["cssVars"]["dark"].as_object().unwrap();

        assert_eq!(Token::ALL.len(), dark.len());
        assert_eq!(dark.len(), light.len());

        for token in Token::ALL {
            let json_key = token.json_key();
            assert_eq!(
                token.hex(ThemeMode::Current),
                json_hex(dark.get(json_key).unwrap().as_str().unwrap()),
                "dark {json_key}"
            );
            assert_eq!(
                token.hex(ThemeMode::Paper),
                json_hex(light.get(json_key).unwrap().as_str().unwrap()),
                "light {json_key}"
            );
            assert_eq!(Token::from_str(token.key()).unwrap(), token);
        }

        // TS 语义：`accent` 读 json 的 `primary`，`accent_soft` 读 json 的 `accent`。
        assert_eq!(token("accent").json_key(), "primary");
        assert_eq!(token("accent_soft").json_key(), "accent-soft");
        assert_eq!(
            token("accent").hex(ThemeMode::Current),
            json_hex(dark["primary"].as_str().unwrap())
        );
        assert_eq!(
            token("accent_soft").hex(ThemeMode::Current),
            json_hex(dark["accent-soft"].as_str().unwrap())
        );
        // theme.json 里 accent 与 accent-soft 同值。
        assert_eq!(
            token("accent_soft").hex(ThemeMode::Current),
            json_hex(dark["accent"].as_str().unwrap())
        );
    }

    #[test]
    fn both_themes_keep_navigation_controls_and_semantic_text_legible() {
        for mode in [ThemeMode::Current, ThemeMode::Paper] {
            for surface in ["bg", "panel", "card", "panel_active", "well"] {
                let surface = token(surface).hex(mode);
                assert!(contrast_ratio(token("fg_faint").hex(mode), surface) >= 4.5);
                assert!(contrast_ratio(token("fg").hex(mode), surface) >= 4.5);
                assert!(contrast_ratio(token("fg_muted").hex(mode), surface) >= 4.5);
                assert!(contrast_ratio(token("accent_fg").hex(mode), surface) >= 4.5);
                assert!(contrast_ratio(token("accent").hex(mode), surface) >= 3.0);
            }
            assert!(contrast_ratio(token("on_accent").hex(mode), token("accent").hex(mode)) >= 4.5);
            assert!(contrast_ratio(token("ok").hex(mode), token("ok_bg").hex(mode)) >= 4.5);
            assert!(contrast_ratio(token("warn").hex(mode), token("warn_bg").hex(mode)) >= 4.5);
            assert!(
                contrast_ratio(token("amber_fg").hex(mode), token("amber_bg").hex(mode)) >= 4.5
            );
            assert!(
                contrast_ratio(token("danger_fg").hex(mode), token("danger_bg").hex(mode)) >= 4.5
            );
            assert!(contrast_ratio(token("info").hex(mode), token("info_bg").hex(mode)) >= 4.5);
        }
    }

    #[test]
    fn unknown_token_is_an_error() {
        assert_eq!(Token::from_str("no_such_token"), Err(UnknownToken));
    }
}
