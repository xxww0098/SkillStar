//! 页面工具栏控制刻度。
//!
//! 各页面共用搜索框、分段按钮和工具栏尺寸。

use nsh_core::prelude::*;

use crate::{
    layout::{SHELL_GAP, TOOLBAR_EDGE_GAP, TOOLBAR_H, WORKSPACE_PANE_GAP},
    page::Cx,
    theme::{ThemeMode, Token},
};

/// 页面的根：竖着排的一整块，顶栏在第一行，工作区跟在后面。
pub fn page_root() -> View {
    let mode = crate::theme::mode();
    view()
        .flex()
        .flex_col()
        .size_full()
        .text_color(move || Token::Fg.color(mode.get()))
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

/// 页面顶栏的组合壳。
#[derive(Default)]
pub struct PageBarProps {
    pub drag_id: Option<String>,
    pub title_extras: Vec<AnyElement>,
    pub search: Option<AnyElement>,
    pub filters: Vec<AnyElement>,
    pub actions: Vec<AnyElement>,
}

/// PageBar：`{dragId}-drag` 根（没给 `drag_id` 时是 `page-toolbar-drag`）+ titleExtras /
/// search / filters / actions。
///
/// 顶栏是窗口的拖动区（里面的输入框和按钮照常响应）。它量到自己多高以后写进页面的
/// `bar_height`：工具栏折成两行时，壳的浮层要让到它下面，所以变了才 `notify`。
pub fn page_bar<P: 'static>(
    props: PageBarProps,
    mode: ThemeMode,
    cx: &Cx<P>,
    bar_height: impl for<'a> Fn(&'a mut P) -> &'a mut f32 + 'static,
) -> AnyElement {
    let root_id = match props.drag_id {
        Some(drag_id) => format!("{drag_id}-drag"),
        None => "page-toolbar-drag".to_string(),
    };
    // 右上角的窗口按钮（Windows）在这里让出来，页面不用自己记着传。
    let caption_right = page_bar_right_inset(crate::caption::right());
    let mut root = view()
        .test_id(&root_id)
        .window_drag(true)
        .on_layout(cx.listener(move |page, cx, bounds: &Bounds<Points>| {
            let height = bounds.size.height.0;
            // 每次布局都会来：只有真的变了才记、才重画，不然自己把自己再画一遍。
            let changed = {
                let slot = bar_height(page);
                let changed = height > 0.0 && *slot != height;
                if changed {
                    *slot = height;
                }
                changed
            };
            if changed {
                cx.notify();
            }
        }))
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.0))
        .min_h(px(PAGE_BAR_BAND_MIN_HEIGHT))
        .pt(px(PAGE_BAR_BAND_PADDING_TOP))
        .pb(px(PAGE_BAR_BAND_PADDING_BOTTOM))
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
    if !props.actions.is_empty() {
        // Keep actions together and right-aligned even on the next line.
        let mut actions = view()
            .flex()
            .flex_row()
            .flex_grow(1.0)
            .flex_shrink_0()
            .items_center()
            .justify_end()
            .gap(px(8.0));
        for action in props.actions {
            actions = actions.child(action);
        }
        root = root.child(actions);
    }
    root.into_element()
}

/// 用外侧描边指示键盘焦点，避免改变控件宽度或挤压标签。
pub fn keyboard_target(button: View, mode: ThemeMode) -> View {
    // nsh 在透明元素下画整个投影，先铺菜单底色，控件可覆盖为自己的底色。
    focus_ring(button.bg(Token::Card.color(mode)), mode)
}

/// 已有不透明底色的开关和按钮保留自己的状态颜色。
pub fn focus_ring(button: View, mode: ThemeMode) -> View {
    button
        .focusable(true)
        .cursor_pointer()
        .focus_visible(move |style| style.shadow(crate::material::focus_ring(mode)))
}

/// 视图与页签共用的模式按钮。固定描边占位，切换时其他按钮不移动。
pub fn mode_slot(id: &str, selected: bool, mode: ThemeMode) -> View {
    let slot = keyboard_target(view().test_id(id), mode)
        .role(AccessibilityRole::Tab)
        .accessibility_state(AccessibilityState {
            selected,
            ..AccessibilityState::default()
        })
        .bg(Token::Well.color(mode))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .h(px(BAR_SLOT_H))
        .rounded(px(BAR_SLOT_RADIUS))
        .border_1()
        .border_color(transparent_black())
        .text_size(px(BAR_FONT))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(mode_slot_ink(selected, mode));
    if selected {
        slot.bg(Token::SegmentSelected.color(mode))
            .border_color(Token::Border.color(mode))
    } else {
        slot.hover(move |s| s.bg(Token::PanelHover.color(mode)))
    }
}

pub fn mode_slot_ink(selected: bool, mode: ThemeMode) -> Hsla {
    if !selected {
        Token::FgMuted
    } else if mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode)
}

pub fn view_slot(id: &str, icon: &str, label: String, selected: bool, mode: ThemeMode) -> View {
    mode_slot(id, selected, mode)
        .w(px(BAR_SLOT_W))
        .label(label.clone())
        .tooltip(crate::chrome::tip(label))
        .child(crate::icons::icon(
            icon,
            BAR_ICON,
            mode_slot_ink(selected, mode),
        ))
}

pub fn search_frame(id: &str, mode: ThemeMode, active: bool) -> View {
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
    view()
        .test_id(id)
        .flex()
        .items_center()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .w(px(BAR_SEARCH_W))
        .max_w(relative(1.0))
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

/// 工具栏按钮的色调。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarButtonTone {
    #[default]
    Default,
    Primary,
    Warn,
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
pub fn icon_action(
    props: BarIconButtonProps,
    mode: ThemeMode,
    glyph: impl FnOnce(Hsla) -> AnyElement,
    action: impl Fn(&PressEvent) + Clone + 'static,
) -> AnyElement {
    let inert = props.disabled || props.loading;
    let button = icon_surface(props, mode, glyph);
    let button = if inert {
        button
    } else {
        keyboard_target(button, mode).on_press(action)
    };
    button.disabled(inert).into_element()
}

fn icon_surface(
    props: BarIconButtonProps,
    mode: ThemeMode,
    glyph: impl FnOnce(Hsla) -> AnyElement,
) -> View {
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
    let face_id = format!("{id}-face");
    let mut face = view()
        .test_id(&face_id)
        .size(px(BAR_H - 2. * inset))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BAR_RADIUS - inset))
        .border_1()
        .border_color(edge.color(mode))
        .bg(fill.color(mode));
    if !inert {
        face = face.hover(move |s| s.bg(hover.color(mode)));
    }
    let face = face.child(glyph(ink));
    let mut button = view()
        .test_id(&id)
        .role(AccessibilityRole::Button)
        .size(px(BAR_H))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(BAR_RADIUS));
    if let Some(label) = props.label {
        button = button
            .label(label.clone())
            .tooltip(crate::chrome::tip(label));
    }
    if props.disabled && !props.loading {
        button = button.opacity(0.45);
    }
    button.child(face)
}

/// 页面 band 的右留白：右上角窗口按钮占 `caption_width`，页面离窗口 [`SHELL_GAP`]。
/// 宽度由 [`page_bar`] 自己从 [`crate::caption::right`] 读。
pub fn page_bar_right_inset(caption_width: f32) -> f32 {
    (caption_width - SHELL_GAP).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::{
        BAR_CHEVRON, BAR_FONT, BAR_H, BAR_ICON, BAR_MENU_ROW_H, BAR_PAD_X, BAR_RADIUS,
        BAR_SEARCH_W, BAR_SLOT_GAP, BAR_SLOT_H, BAR_SLOT_PAD, BAR_SLOT_RADIUS, BAR_SLOT_W,
        DETAIL_BAR_CLOSE, DETAIL_BAR_GAP, DETAIL_BAR_H, DETAIL_BAR_PAD_X, DETAIL_BAR_TILE,
        PAGE_BAR_BAND_MIN_HEIGHT, PAGE_BAR_BAND_PADDING_BOTTOM,
    };
    use crate::theme::{ThemeMode::*, Token};

    #[test]
    fn selected_mode_uses_the_theme_ink_and_inactive_modes_stay_muted() {
        use super::mode_slot_ink;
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

#[cfg(test)]
mod layout_tests {
    use std::time::Duration;

    use nsh_core::prelude::*;

    use super::{
        BAR_H, BAR_ICON, BAR_SEARCH_W, BAR_SLOT_GAP, BAR_SLOT_H, BAR_SLOT_PAD, BAR_SLOT_RADIUS,
        BAR_SLOT_W, BarButtonTone, BarIconButtonProps, PageBarProps, icon_action, page_bar,
        page_root, search_frame, view_slot,
    };
    use crate::{
        page::Cx,
        test_support::{self, Post, desktop},
        theme::{ThemeMode, Token},
    };

    /// 顶栏量到自己的高度后记进页面（壳给浮层让位的依据）。记完触发的那次重画
    /// 里高度没变，不再记、不再重画。
    #[test]
    fn the_page_bar_reports_its_height_to_the_page_once() -> Result<(), String> {
        #[derive(Default)]
        struct Page {
            bar_height: f32,
        }

        #[component]
        fn Harness() -> impl IntoElement {
            let page = Cx::live(Page::default());
            test_support::window(move || {
                page.view(|page, cx| {
                    page_root()
                        .child(page_bar(
                            PageBarProps::default(),
                            ThemeMode::Current,
                            cx,
                            |page| &mut page.bar_height,
                        ))
                        .child(text(format!("bar:{}", page.bar_height)).test_id("bar"))
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:bar:40")?;
        let bar = app
            .screen()
            .layout("id:page-toolbar-drag")
            .map_err(|error| error.to_string())?
            .unwrap_or_else(|| panic!("the page bar is on screen"));
        assert_eq!(bar.bounds.size.height.0, super::PAGE_BAR_BAND_MIN_HEIGHT);
        Ok(())
    }

    fn bounds_of(app: &nsh_testing::Headless, selector: &str) -> Result<Bounds<Points>, String> {
        app.screen()
            .layout(selector)?
            .map(|found| found.bounds)
            .ok_or_else(|| format!("{selector} is not on screen"))
    }

    /// 窄边不是整数点（布局取整），比的时候留一点。
    fn near(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 0.6
    }

    /// 页面在用的顶栏零件都画得出来、各是各的尺寸（Kit `tests/toolbar_page_bar.rs` 的四条合在
    /// 这里：Kit 的 `bar_primary` / `bar_secondary` / `bar_text_chip` / `bar_count` 没有页面在用，
    /// nsh 没有对应物）：`page_bar` 的四组槽位按先后排在同一行；视图切换的两格是带选中态的
    /// Tab；搜索框是一个控件盒；图标按钮带着自己的色块，禁用的和忙碌的都不接点击。
    #[test]
    fn the_page_bar_pieces_pages_use_render_at_their_sizes() -> Result<(), String> {
        #[derive(Default)]
        struct Page {
            bar_height: f32,
        }

        static PRESSES: Post<&'static str> = Post::new();
        let presses = PRESSES.open();

        #[component]
        fn Harness() -> impl IntoElement {
            let page = Cx::live(Page::default());
            test_support::window(move || {
                page.view(|page, cx| {
                    let mode = ThemeMode::Current;
                    let views = view()
                        .test_id("demo-views")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(BAR_SLOT_GAP))
                        .p(px(BAR_SLOT_PAD))
                        .rounded(px(BAR_SLOT_RADIUS))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .child(view_slot("demo-grid", "layoutGrid", "Grid".into(), true, mode))
                        .child(view_slot("demo-list", "panelLeftOpen", "List".into(), false, mode));
                    let icon_button = |id: &'static str, props: BarIconButtonProps| {
                        icon_action(
                            BarIconButtonProps {
                                test_id: Some(id.into()),
                                ..props
                            },
                            mode,
                            |ink| crate::icons::icon("plus", BAR_ICON, ink),
                            move |_press: &PressEvent| PRESSES.send(id),
                        )
                    };
                    page_root()
                        .child(page_bar(
                            PageBarProps {
                                drag_id: Some("demo".into()),
                                title_extras: vec![text("Title").test_id("demo-title").into_element()],
                                search: Some(search_frame("demo-search", mode, false).into_element()),
                                filters: vec![views.into_element()],
                                actions: vec![
                                    icon_button(
                                        "demo-add",
                                        BarIconButtonProps {
                                            label: Some("Add".into()),
                                            tone: BarButtonTone::Primary,
                                            ..Default::default()
                                        },
                                    ),
                                    icon_button(
                                        "demo-blocked",
                                        BarIconButtonProps {
                                            label: Some("Blocked".into()),
                                            disabled: true,
                                            ..Default::default()
                                        },
                                    ),
                                    icon_button(
                                        "demo-busy",
                                        BarIconButtonProps {
                                            label: Some("Busy".into()),
                                            loading: true,
                                            ..Default::default()
                                        },
                                    ),
                                ],
                            },
                            mode,
                            cx,
                            |page| &mut page.bar_height,
                        ))
                        .child(text(format!("bar:{}", page.bar_height)).test_id("bar"))
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:bar:40")?;
        let bar = bounds_of(&app, "id:demo-drag")?;
        // 两端留白分别扣掉壳和面板间隙，所有控件在剩余的 32 pt 中线上。
        let center_y = bar.origin.y.0 + super::PAGE_BAR_BAND_PADDING_TOP + BAR_H / 2.0;
        let mut right = bar.origin.x.0;
        for id in [
            "demo-title",
            "demo-search",
            "demo-views",
            "demo-add",
            "demo-blocked",
            "demo-busy",
        ] {
            let found = bounds_of(&app, &format!("id:{id}"))?;
            let center = found.origin.y.0 + found.size.height.0 / 2.0;
            assert!(
                found.origin.x.0 >= right && near(center, center_y),
                "{id} sits after the one before it on the bar's row: {found:?} (bar {bar:?})"
            );
            right = found.origin.x.0 + found.size.width.0;
        }

        assert!(near(right, bar.origin.x.0 + bar.size.width.0));

        // 视图切换：28×26 的两格，选中的那格读得到选中态。
        for (id, selected) in [("demo-grid", true), ("demo-list", false)] {
            let found = bounds_of(&app, &format!("id:{id}"))?;
            assert!(
                near(found.size.width.0, BAR_SLOT_W) && near(found.size.height.0, BAR_SLOT_H),
                "{id} is a {BAR_SLOT_W}×{BAR_SLOT_H} slot: {found:?}"
            );
            assert_eq!(app.screen().selected(&format!("id:{id}"))?, selected, "{id}'s selected state");
        }

        // 搜索框是一个控件盒：32 高，最宽 190。
        let search = bounds_of(&app, "id:demo-search")?;
        assert!(
            near(search.size.height.0, BAR_H) && search.size.width.0 <= BAR_SEARCH_W + 0.6,
            "the search frame is a {BAR_H}-high control at most {BAR_SEARCH_W} wide: {search:?}"
        );

        // 图标按钮 32×32；首选的那颗色块缩进 1，其余的色块占满。
        for (id, face, enabled) in [
            ("demo-add", BAR_H - 2.0, true),
            ("demo-blocked", BAR_H, false),
            ("demo-busy", BAR_H, false),
        ] {
            let button = bounds_of(&app, &format!("id:{id}"))?;
            let face_size = bounds_of(&app, &format!("id:{id}-face"))?;
            assert!(
                near(button.size.width.0, BAR_H)
                    && near(button.size.height.0, BAR_H)
                    && near(face_size.size.width.0, face)
                    && near(face_size.size.height.0, face),
                "{id} is a {BAR_H}×{BAR_H} button around a {face}×{face} face: {button:?} / {face_size:?}"
            );
            assert_eq!(app.screen().enabled(&format!("id:{id}"))?, enabled, "{id} takes presses");
        }

        // 能点的接了点击；禁用的和忙碌的不接（夹具也按不下）。
        app.press("id:demo-add")?;
        for id in ["demo-blocked", "demo-busy"] {
            let Err(error) = app.press(&format!("id:{id}")) else {
                return Err(format!("{id} took a press"));
            };
            assert!(error.contains("disabled"), "{id}: {error}");
        }
        assert_eq!(
            Post::next(&presses, "the add button's press"),
            "demo-add"
        );
        match presses.recv_timeout(Duration::from_millis(300)) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(()),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err("the press channel closed early".to_string())
            }
            Ok(other) => Err(format!("a disabled or busy button took a press: {other}")),
        }
    }
}
