//! 页面工具栏控制刻度。
//!
//! 各页面共用搜索框、分段按钮和工具栏尺寸。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::layout::{SHELL_GAP, TOOLBAR_EDGE_GAP, TOOLBAR_H, WORKSPACE_PANE_GAP};
use crate::theme::{ThemeMode, Token};

/// Each workbench lays out its toolbar first. Keep overlays below wrapped controls.
pub(crate) struct BarHeight(pub Pixels);
pub(crate) fn page_root<V: EventEmitter<BarHeight> + 'static>(cx: &Context<V>) -> Div {
    let view = cx.weak_entity();
    div().on_children_prepainted(move |bounds, _, cx| {
        let Some(height) = bounds
            .first()
            .map(|rect| rect.size.height)
            .filter(|h| *h > px(0.))
        else {
            return;
        };
        let page = view.clone();
        cx.defer(move |cx| {
            if let Some(page) = page.upgrade() {
                page.update(cx, |_, cx| cx.emit(BarHeight(height)));
            }
        });
    })
}

/// 一个控件的盒高（= 布局的 BAR_H）。
pub const BAR_H: f32 = crate::layout::BAR_H;
pub const BAR_RADIUS: f32 = 10.0;
/// 带标签控件的水平内边距。
pub const BAR_PAD_X: f32 = 10.0;
/// 控件内 glyph ↔ 标签的间距。
pub const BAR_GAP: f32 = 6.0;
/// 控件的前导 glyph。
pub const BAR_ICON: f32 = 14.0;
/// 菜单触发器的尾随 chevron。
pub const BAR_CHEVRON: f32 = 11.0;
/// 搜索框的清除（×）glyph。
pub const BAR_CLEAR_ICON: f32 = 12.0;
/// 所有 bar 标签的字号。
pub const BAR_FONT: f32 = 11.0;
/// segmented 轨道：26 高、7 圆角 slot，slot 外 2px 内边距、2px 间距。
pub const BAR_SLOT_PAD: f32 = 2.0;
pub const BAR_SLOT_GAP: f32 = 2.0;
pub const BAR_SLOT_H: f32 = 26.0;
pub const BAR_SLOT_RADIUS: f32 = 7.0;
/// glyph-only segmented slot 宽（视图切换）。
pub const BAR_SLOT_W: f32 = 28.0;
/// 首选搜索宽度。
pub const BAR_SEARCH_W: f32 = 190.0;
/// bar 菜单的行高。
pub const BAR_MENU_ROW_H: f32 = 32.0;

/// 顶部页面条（`PAGE_BAR_BAND`）。
pub const PAGE_BAR_BAND_MIN_HEIGHT: f32 = TOOLBAR_H;
pub const PAGE_BAR_BAND_PADDING_TOP: f32 = TOOLBAR_EDGE_GAP - SHELL_GAP;
pub const PAGE_BAR_BAND_PADDING_BOTTOM: f32 = TOOLBAR_EDGE_GAP - WORKSPACE_PANE_GAP;

/// 右侧 detail 列顶栏（skill / market / deck / MCP / project 共用）。
pub const DETAIL_BAR_H: f32 = 56.0;
pub const DETAIL_BAR_PAD_X: f32 = 16.0;
pub const DETAIL_BAR_GAP: f32 = 10.0;
/// detail bar 的前导 glyph tile。
pub const DETAIL_BAR_TILE: f32 = 32.0;
/// detail bar 的关闭 / 图标动作盒。
pub const DETAIL_BAR_CLOSE: f32 = 28.0;

#[cfg(test)]
mod tests {
    use super::{
        BAR_CHEVRON, BAR_FONT, BAR_H, BAR_ICON, BAR_MENU_ROW_H, BAR_PAD_X, BAR_RADIUS,
        BAR_SEARCH_W, BAR_SLOT_GAP, BAR_SLOT_H, BAR_SLOT_PAD, BAR_SLOT_RADIUS, BAR_SLOT_W,
        DETAIL_BAR_CLOSE, DETAIL_BAR_GAP, DETAIL_BAR_H, DETAIL_BAR_PAD_X, DETAIL_BAR_TILE,
        PAGE_BAR_BAND_MIN_HEIGHT, PAGE_BAR_BAND_PADDING_BOTTOM,
    };

    #[test]
    fn selected_mode_uses_the_theme_ink_and_inactive_modes_stay_muted() {
        use super::{ThemeMode::*, Token, mode_slot_ink};
        for (mode, active) in [(Paper, Token::Accent), (Current, Token::Fg)] {
            assert_eq!(mode_slot_ink(true, mode), active.color(mode));
            assert_eq!(mode_slot_ink(false, mode), Token::FgMuted.color(mode));
        }
    }

    #[test]
    fn toolbar_control_scale_is_one_scale_for_all_six_pages() {
        assert_eq!(BAR_H, 32.0);
        assert_eq!(BAR_RADIUS, 10.0);
        // segmented 轨道就是一个控件盒：26 slot + 2×2 内边距 + 1px 边框×2。
        assert_eq!(BAR_SLOT_H + BAR_SLOT_PAD * 2.0 + 2.0, BAR_H);
        assert_eq!(BAR_SLOT_GAP, 2.0);
        assert_eq!(BAR_SLOT_RADIUS, 7.0);
        assert_eq!(BAR_SLOT_W, 28.0);
        assert_eq!(BAR_FONT, 11.0);
        assert_eq!(BAR_ICON, 14.0);
        assert_eq!(BAR_CHEVRON, 11.0);
        assert_eq!(BAR_PAD_X, 10.0);
        assert_eq!(BAR_SEARCH_W, 190.0);
        assert_eq!(BAR_MENU_ROW_H, BAR_H);
    }

    #[test]
    fn page_bar_band_and_detail_bar_numbers_match_toolbar_tsx() {
        assert_eq!(PAGE_BAR_BAND_MIN_HEIGHT, 40.0);
        assert_eq!(PAGE_BAR_BAND_PADDING_BOTTOM, 6.0);
        assert_eq!(DETAIL_BAR_H, 56.0);
        assert_eq!(DETAIL_BAR_PAD_X, 16.0);
        assert_eq!(DETAIL_BAR_GAP, 10.0);
        assert_eq!(DETAIL_BAR_TILE, 32.0);
        assert_eq!(DETAIL_BAR_CLOSE, 28.0);
    }

    #[test]
    fn page_bar_right_inset_uses_the_caption_safe_area() {
        assert_eq!(super::page_bar_right_inset(0.0), 0.0);
        assert_eq!(super::page_bar_right_inset(138.0), 130.0);
    }
}

/// 页面顶栏的组合壳。
#[derive(Default)]
pub struct PageBarProps {
    pub drag_id: Option<String>,
    /// Windows 的 caption 按钮宽（右上角安全区）。
    pub caption_width: f32,
    pub title_extras: Vec<AnyElement>,
    pub search: Option<AnyElement>,
    pub filters: Vec<AnyElement>,
    pub actions: Vec<AnyElement>,
}

/// PageBar：{dragId ?? "page-toolbar-drag"}-drag 根 + titleExtras / search / filters / actions。
pub fn page_bar(props: PageBarProps, mode: ThemeMode) -> AnyElement {
    let drag_id = props
        .drag_id
        .clone()
        .unwrap_or_else(|| "page-toolbar-drag".to_string());
    let caption_right = page_bar_right_inset(props.caption_width);
    let mut root = div()
        .id(SharedString::from(format!("{drag_id}-drag")))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .h(px(PAGE_BAR_BAND_MIN_HEIGHT))
        .w_full()
        .text_color(Token::Fg.color(mode))
        .pr(px(caption_right));
    for child in props.title_extras {
        root = root.child(child);
    }
    if let Some(search) = props.search {
        root = root.child(search);
    }
    for filter in props.filters {
        root = root.child(filter);
    }
    for action in props.actions {
        root = root.child(action);
    }
    root.test_support().into_any_element()
}

/// BarCount 的简单文字 chip（统一工具栏刻度）。
pub fn bar_count(label: impl Into<String>) -> AnyElement {
    div()
        .id("bar-count")
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .child(label.into())
        .test_support()
        .into_any_element()
}

/// BarTextChip 的简单文字 chip。
pub fn bar_text_chip(label: impl Into<String>) -> AnyElement {
    div()
        .id("bar-text-chip")
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .child(label.into())
        .test_support()
        .into_any_element()
}

/// 用外侧描边指示键盘焦点，避免改变控件宽度或挤压标签。
pub(crate) fn keyboard_target(button: Stateful<Div>, mode: ThemeMode) -> Stateful<Div> {
    // GPUI 在透明元素下绘制整个阴影，先铺菜单底色，控件可覆盖为自己的底色。
    focus_ring(button.bg(Token::Card.color(mode)), mode)
}

/// 已有不透明底色的开关和按钮保留自己的状态颜色。
pub(crate) fn focus_ring(button: Stateful<Div>, mode: ThemeMode) -> Stateful<Div> {
    button
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .focus_visible(move |style| {
            style.shadow(vec![BoxShadow {
                color: Token::Accent.color(mode),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
                inset: false,
            }])
        })
}

/// 视图与页签共用的模式按钮。固定描边占位，切换时其他按钮不移动。
pub(crate) fn mode_slot(
    id: impl Into<SharedString>,
    selected: bool,
    mode: ThemeMode,
) -> Stateful<Div> {
    keyboard_target(div().id(id.into()), mode)
        .role(Role::Tab)
        .bg(Token::Well.color(mode))
        .aria_selected(selected)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .h(px(BAR_SLOT_H))
        .rounded(px(BAR_SLOT_RADIUS))
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .text_size(px(BAR_FONT))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(mode_slot_ink(selected, mode))
        .when(selected, |slot| {
            slot.bg(Token::SegmentSelected.color(mode))
                .border_color(Token::Border.color(mode))
        })
        .when(!selected, |slot| {
            slot.hover(move |s| s.bg(Token::PanelHover.color(mode)))
        })
}

pub(crate) fn mode_slot_ink(selected: bool, mode: ThemeMode) -> Hsla {
    if !selected {
        Token::FgMuted
    } else if mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode)
}

pub(crate) fn view_slot(
    id: impl Into<SharedString>,
    icon: &str,
    label: String,
    selected: bool,
    mode: ThemeMode,
) -> Stateful<Div> {
    mode_slot(id, selected, mode)
        .w(px(BAR_SLOT_W))
        .aria_label(label.clone())
        .tooltip(crate::chrome::tip(label))
        .child(crate::icons::icon(
            icon,
            BAR_ICON,
            mode_slot_ink(selected, mode),
        ))
}

/// segmented track 的选中语义：mode = 当前模式卡；filter = 筛选已开启（accent-soft）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarSegmentTone {
    #[default]
    Mode,
    Filter,
}

/// `BarSegmentSlot` 的形态（glyph 不参与语义，只影响有没有 label 文本）。
#[derive(Clone, Debug, Default)]
pub struct BarSegmentSlotProps {
    pub test_id: String,
    pub label: Option<String>,
    pub selected: bool,
    pub tone: BarSegmentTone,
}

/// 一个 26 高的 segmented slot（`BAR_SLOT_H` / `BAR_SLOT_RADIUS`）。
pub fn bar_segment_slot(props: BarSegmentSlotProps, mode: ThemeMode) -> AnyElement {
    let mut slot = match props.tone {
        BarSegmentTone::Mode => mode_slot(props.test_id, props.selected, mode),
        BarSegmentTone::Filter => div()
            .id(props.test_id)
            .role(Role::Tab)
            .aria_selected(props.selected)
            .flex()
            .items_center()
            .justify_center()
            .h(px(BAR_SLOT_H))
            .rounded(px(BAR_SLOT_RADIUS))
            .text_size(px(BAR_FONT))
            .text_color(Token::FgMuted.color(mode))
            .when(props.selected, |s| {
                s.bg(Token::AccentSoft.color(mode))
                    .text_color(Token::AccentFg.color(mode))
            }),
    };
    if let Some(label) = props.label {
        slot = slot
            .px(px(BAR_PAD_X))
            .aria_label(label.clone())
            .child(label);
    } else {
        slot = slot.w(px(BAR_SLOT_W));
    }
    slot.test_support().into_any_element()
}

/// Segmented 轨道：32 高的条 + BAR_SLOT_PAD 内边距 + BAR_SLOT_GAP 间距。
pub fn bar_segmented(test_id: Option<&str>, slots: Vec<AnyElement>, mode: ThemeMode) -> AnyElement {
    let mut track = div()
        .id(SharedString::from(
            test_id.unwrap_or("bar-segmented").to_string(),
        ))
        .flex()
        .flex_row()
        .items_center()
        .h(px(BAR_H))
        .rounded(px(BAR_RADIUS))
        .p(px(BAR_SLOT_PAD))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .gap(px(BAR_SLOT_GAP))
        .text_color(Token::Fg.color(mode));
    for slot in slots {
        track = track.child(slot);
    }
    track.test_support().into_any_element()
}

/// `BarViewToggle` 的形态（grid / list 两枚 glyph slot 的二选一）。
#[derive(Clone, Debug, Default)]
pub struct BarViewToggleProps {
    pub grid_test_id: String,
    pub list_test_id: String,
    pub test_id: Option<String>,
    pub list_mode: bool,
}

/// `BarViewToggle`：32 高轨上放 grid / list 两枚 26 高 glyph slot。
pub fn bar_view_toggle(props: BarViewToggleProps, mode: ThemeMode) -> AnyElement {
    let slot = |id, icon, key, selected| {
        view_slot(
            id,
            icon,
            crate::i18n::t(crate::i18n::Locale::default(), key).to_string(),
            selected,
            mode,
        )
        .test_support()
        .into_any_element()
    };
    let grid = slot(
        props.grid_test_id,
        "layoutGrid",
        "toolbar.viewGrid",
        !props.list_mode,
    );
    let list = slot(
        props.list_test_id,
        "list",
        "toolbar.viewList",
        props.list_mode,
    );
    bar_segmented(props.test_id.as_deref(), vec![grid, list], mode)
}

pub(crate) fn search_frame(
    id: impl Into<SharedString>,
    mode: ThemeMode,
    active: bool,
) -> Stateful<Div> {
    let icon = match (active, mode.is_light()) {
        (false, _) => Token::FgMuted,
        (true, true) => Token::Accent,
        (true, false) => Token::Fg,
    };
    let border = if active {
        Token::AccentSoftEdge
    } else {
        Token::Border
    };
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .w(px(BAR_SEARCH_W))
        .max_w_full()
        .flex_shrink_0()
        .px(px(BAR_PAD_X))
        .rounded(px(BAR_RADIUS))
        .border_1()
        .border_color(border.color(mode))
        .bg(Token::Well.color(mode))
        .text_size(px(BAR_FONT))
        .text_color(Token::Fg.color(mode))
        .child(crate::icons::icon("search", BAR_ICON, icon.color(mode)))
}

/// `BarSearchInput` 的形态。
#[derive(Clone, Debug, Default)]
pub struct BarSearchInputProps {
    pub value: String,
    pub placeholder: String,
    pub input_test_id: String,
    pub box_test_id: Option<String>,
    pub clear_test_id: Option<String>,
}

/// `BarSearchInput`：统一 32 高搜索框（值非空时出 clear glyph）。
pub fn bar_search_input(props: BarSearchInputProps, mode: ThemeMode) -> AnyElement {
    let box_id = props
        .box_test_id
        .clone()
        .unwrap_or_else(|| "bar-search-input-box".to_string());
    let clear_id = props
        .clear_test_id
        .clone()
        .unwrap_or_else(|| "bar-search-clear".to_string());
    let has_value = !props.value.is_empty();
    let text = if has_value {
        props.value.clone()
    } else {
        props.placeholder.clone()
    };
    let mut root = search_frame(box_id, mode, has_value).child(
        div()
            .id(SharedString::from(props.input_test_id))
            .child(text)
            .test_support(),
    );
    if has_value {
        root = root.child(
            div()
                .id(SharedString::from(clear_id))
                .child("×")
                .test_support(),
        );
    }
    root.test_support().into_any_element()
}

/// 工具栏按钮的色调。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarButtonTone {
    #[default]
    Default,
    Primary,
    Warn,
}

/// `BarPrimary` 的形态：accent 填充主命令。
#[derive(Clone, Debug, Default)]
pub struct BarPrimaryProps {
    pub test_id: Option<String>,
    pub label: String,
    pub disabled: bool,
}

/// `BarPrimary`：BAR_H 高、BAR_PAD_X 内边距的 accent 主按钮。
pub fn bar_primary(props: BarPrimaryProps, mode: ThemeMode) -> AnyElement {
    let id = props.test_id.unwrap_or_else(|| "bar-primary".to_string());
    div()
        .id(SharedString::from(id))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .rounded(px(BAR_RADIUS))
        .text_color(Token::Fg.color(mode))
        .when(props.disabled, |this| this.opacity(0.5))
        .child(props.label)
        .test_support()
        .into_any_element()
}

/// `BarSecondary` 的形态：描边次级命令。
#[derive(Clone, Debug, Default)]
pub struct BarSecondaryProps {
    pub test_id: Option<String>,
    pub label: String,
    pub disabled: bool,
}

/// `BarSecondary`：同刻度的描边按钮。
pub fn bar_secondary(props: BarSecondaryProps, mode: ThemeMode) -> AnyElement {
    let id = props.test_id.unwrap_or_else(|| "bar-secondary".to_string());
    div()
        .id(SharedString::from(id))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .rounded(px(BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(mode))
        .text_color(Token::Fg.color(mode))
        .when(props.disabled, |this| this.opacity(0.45))
        .child(props.label)
        .test_support()
        .into_any_element()
}

/// `BarIconButton` 的形态：BAR_H×BAR_H 的方图标按钮。
#[derive(Clone, Debug, Default)]
pub struct BarIconButtonProps {
    pub test_id: Option<String>,
    pub label: Option<String>,
    pub loading: bool,
    pub disabled: bool,
    pub active: bool,
    pub tone: BarButtonTone,
}

/// 图标的色块可以小于点击区，键盘、鼠标与辅助功能共用相同的忙碌状态。
pub(crate) fn icon_action(
    props: BarIconButtonProps,
    mode: ThemeMode,
    glyph: impl FnOnce(Hsla) -> AnyElement,
    action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    use gpui_kit::base::A11yDisabledExt as _;
    let inert = props.disabled || props.loading;
    icon_surface(props, mode, glyph)
        .when(!inert, |button| {
            keyboard_target(button, mode).on_click(action)
        })
        .test_support()
        .a11y_disabled(inert)
        .into_any_element()
}

fn icon_surface(
    props: BarIconButtonProps,
    mode: ThemeMode,
    glyph: impl FnOnce(Hsla) -> AnyElement,
) -> Stateful<Div> {
    let id = props.test_id.unwrap_or_else(|| "bar-icon-button".into());
    let inert = props.disabled || props.loading;
    let primary = props.tone == BarButtonTone::Primary;
    let inset = if primary { 1. } else { 0. };
    let (fill, edge, hover, ink) = match props.tone {
        BarButtonTone::Primary => (
            Token::Accent,
            Token::Accent,
            Token::AccentHover,
            Token::OnAccent.color(mode),
        ),
        BarButtonTone::Warn => (
            Token::WarnBg,
            Token::WarnBorder,
            Token::WarnHover,
            Token::Warn.color(mode),
        ),
        BarButtonTone::Default if props.active => (
            Token::AccentSoft,
            Token::AccentSoftEdge,
            Token::AccentSoft,
            mode_slot_ink(true, mode),
        ),
        BarButtonTone::Default => (
            Token::Input,
            Token::Border,
            Token::PanelHover,
            mode_slot_ink(props.loading, mode),
        ),
    };
    let face = div()
        .id(format!("{id}-face"))
        .size(px(BAR_H - 2. * inset))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BAR_RADIUS - inset))
        .border_1()
        .border_color(edge.color(mode))
        .bg(fill.color(mode))
        .when(!inert, |el| el.hover(move |s| s.bg(hover.color(mode))))
        .child(glyph(ink))
        .test_support();
    div()
        .id(id)
        .role(Role::Button)
        .size(px(BAR_H))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(BAR_RADIUS))
        .when_some(props.label, |button, label| {
            button
                .aria_label(label.clone())
                .tooltip(crate::chrome::tip(label))
        })
        .when(props.disabled && !props.loading, |button| {
            button.opacity(0.45)
        })
        .child(face)
}

/// 无业务动作的工具栏预览。
pub fn bar_icon_button(props: BarIconButtonProps, mode: ThemeMode) -> AnyElement {
    use gpui_kit::base::A11yDisabledExt as _;
    let icon = if props.loading { "refresh" } else { "ellipsis" };
    let inert = props.disabled || props.loading;
    icon_surface(props, mode, |color| {
        crate::icons::icon(icon, BAR_ICON, color)
    })
    .test_support()
    .a11y_disabled(inert)
    .into_any_element()
}

/// 页面 band 的右留白（caption 安全区）。
pub fn page_bar_right_inset(caption_width: f32) -> f32 {
    crate::caption::band_pad_right(caption_width)
}
