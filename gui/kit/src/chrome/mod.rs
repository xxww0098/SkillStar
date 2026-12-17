pub(crate) mod agent_rail;
pub(crate) mod detail;
pub(crate) mod field;
pub(crate) mod focus;
pub(crate) mod markdown;
pub(crate) mod picker;
pub(crate) mod source;

use crate::theme::{ThemeMode, Token};
use gpui_kit::*;

pub(crate) fn tip(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    move |window, cx| component::tooltip::Tooltip::new(label.clone()).build(window, cx)
}

/// Workspaces share the same border and outer geometry, including empty states.
pub(crate) fn workspace_pane(mode: ThemeMode) -> Div {
    div()
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .mt(px(crate::layout::WORKSPACE_PANE_GAP))
        .rounded(px(crate::layout::PANEL_RADIUS))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Panel.color(mode))
        .overflow_hidden()
}
pub(crate) mod reorder;

/// Anchor the deferred layer to its own trigger so wrapping the toolbar
/// does not change the menu's position relative to that button.
pub(crate) fn dropdown<V: 'static>(
    trigger: impl IntoElement,
    menu: Option<impl IntoElement>,
    align_right: bool,
    cx: &Context<V>,
    close: impl Fn(&mut V) + 'static,
) -> Div {
    menu_at(
        trigger,
        menu,
        if align_right {
            Anchor::BottomRight
        } else {
            Anchor::BottomLeft
        },
        cx,
        close,
    )
}

pub(crate) fn menu_at<V: 'static>(
    trigger: impl IntoElement,
    menu: Option<impl IntoElement>,
    corner: Anchor,
    cx: &Context<V>,
    close: impl Fn(&mut V) + 'static,
) -> Div {
    let root = div().relative().child(trigger);
    let Some(menu) = menu else { return root };
    // Outside press runs before click. Leave presses on the trigger to its own toggle.
    let trigger_bounds = std::rc::Rc::new(std::cell::Cell::new(None));
    let measure = trigger_bounds.clone();
    let root = root.on_children_prepainted(move |bounds, _, _| {
        measure.set(bounds.first().copied());
    });
    let panel = div()
        .absolute()
        .occlude()
        .shadow_lg()
        .on_mouse_down_out(cx.listener(move |view, event: &MouseDownEvent, _, cx| {
            if trigger_bounds
                .get()
                .is_some_and(|rect| rect.contains(&event.position))
            {
                return;
            }
            close(view);
            cx.notify();
        }))
        .child(menu);
    let panel = match corner {
        Anchor::TopLeft | Anchor::TopRight => panel.bottom(px(34.)),
        _ => panel.top(px(38.)),
    };
    let panel = if matches!(corner, Anchor::TopRight | Anchor::BottomRight) {
        panel.right(px(0.))
    } else {
        panel.left(px(0.))
    };
    root.child(deferred(panel).with_priority(1))
}

pub(crate) fn error_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "xCircle",
        [
            Token::DangerFg,
            Token::Danger,
            Token::DangerBg,
            Token::DangerBorder,
        ],
    )
}

pub(crate) fn warning_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "alertTriangle",
        [Token::Warn, Token::Warn, Token::WarnBg, Token::WarnBorder],
    )
}

pub(crate) fn info_alert(mode: ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "info",
        [Token::Info, Token::Info, Token::InfoBg, Token::InfoBorder],
    )
}

fn alert(
    mode: ThemeMode,
    id: &'static str,
    message: &str,
    glyph: &'static str,
    [ink, tone, bg, border]: [Token; 4],
) -> AnyElement {
    let ink = ink.color(mode);
    let (bg, border) = if mode.is_light() {
        (bg.color(mode), border.color(mode))
    } else {
        let color = tone.color(mode);
        (color.opacity(0.1), color.opacity(0.28))
    };
    div()
        .id(id)
        .role(Role::Alert)
        .aria_label(message.to_owned())
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .child(crate::icons::icon(glyph, 14., ink))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(ink)
                .child(message.to_owned()),
        )
        .test_support()
        .into_any_element()
}
