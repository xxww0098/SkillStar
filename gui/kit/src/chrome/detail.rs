//! 技能库、市场和发布者详情共用的固定首尾与独立滚动正文。
use crate::theme::{ThemeMode, Token};
use gpui_kit::*;

pub(crate) fn track() -> Div {
    div()
        .w(px(crate::layout::DETAIL_COLUMN_W))
        .flex_shrink_0()
        .p(px(crate::layout::SKILL_SCROLL_PT))
        .flex()
        .flex_col()
}

pub(crate) fn sheet(mode: ThemeMode) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .overflow_hidden()
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .shadow(vec![BoxShadow {
            color: Token::Scrim.color(mode).opacity(0.22),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(-6.),
            inset: false,
        }])
        .text_size(px(12.))
        .text_color(Token::Fg.color(mode))
}
pub(crate) fn header(mode: ThemeMode) -> Div {
    div()
        .flex()
        .h(px(56.))
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .border_b_1()
        .border_color(Token::Border.color(mode))
}
pub(crate) fn title() -> Div {
    div()
        .min_w(px(0.))
        .flex_1()
        .truncate()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
}
pub(crate) fn close(mode: ThemeMode, id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .flex_shrink_0()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::CardHover.color(mode)))
        .child(crate::icons::icon("x", 16., Token::FgMuted.color(mode)))
}
pub(crate) fn scroll(id: &'static str) -> Stateful<Div> {
    div().id(id).min_h(px(0.)).flex_1().overflow_y_scroll()
}
pub(crate) fn body() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(16.))
        .px(px(16.))
        .py(px(12.))
}
pub(crate) fn footer(mode: ThemeMode) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
        .border_t_1()
        .border_color(Token::Border.color(mode))
}
pub(crate) enum Action {
    Normal,
    Install,
    Update,
    Uninstall,
}
pub(crate) fn action(
    mode: ThemeMode,
    id: SharedString,
    glyph: &str,
    kind: Action,
) -> Stateful<Div> {
    let (button, color) = action_frame(mode, id, kind);
    button.child(crate::icons::icon(glyph, 14., color))
}

pub(crate) fn action_frame(
    mode: ThemeMode,
    id: SharedString,
    kind: Action,
) -> (Stateful<Div>, Hsla) {
    let (bg, fg, border, hover) = match kind {
        Action::Normal => (Token::Well, Token::Fg, Token::Border, Token::CardHover),
        Action::Install => (Token::Accent, Token::OnAccent, Token::Accent, Token::Accent),
        Action::Update => (Token::Warn, Token::OnWarn, Token::Warn, Token::Warn),
        Action::Uninstall => (
            Token::DangerBg,
            Token::DangerFg,
            Token::DangerBorder,
            Token::DangerHover,
        ),
    };
    let button = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(32.))
        .w_full()
        .rounded(px(10.))
        .bg(bg.color(mode))
        .border_1()
        .border_color(border.color(mode))
        .text_color(fg.color(mode))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(hover.color(mode)).opacity(0.92));
    (button, fg.color(mode))
}
