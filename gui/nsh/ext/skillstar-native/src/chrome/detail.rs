//! 技能库、市场和发布者详情共用的固定首尾与独立滚动正文。

use nsh_core::prelude::*;

use crate::{icons, layout, material, theme::{ThemeMode, Token}};

pub(crate) fn track() -> View {
    view()
        .w(px(layout::DETAIL_COLUMN_W))
        .flex_shrink_0()
        .p(px(layout::SKILL_SCROLL_PT))
        .flex()
        .flex_col()
}

pub(crate) fn sheet(mode: ThemeMode) -> View {
    view()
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
        .shadow(material::track_shadow(mode))
        .text_size(px(12.))
        .text_color(Token::Fg.color(mode))
}

pub(crate) fn header(mode: ThemeMode) -> View {
    view()
        .flex()
        .h(px(56.))
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .border_b_1()
        .border_color(Token::Border.color(mode))
}

pub(crate) fn title() -> View {
    // 省略号写在放进去的那段文字上（`text(..).truncate()`）：写在 view 上管不到它。
    view()
        .min_w(px(0.))
        .flex_1()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
}

pub(crate) fn close(mode: ThemeMode, id: &str) -> View {
    view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .flex_shrink_0()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::CardHover.color(mode)))
        .child(icons::icon("x", 16., Token::FgMuted.color(mode)))
}

pub(crate) fn body() -> View {
    view()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(16.))
        .px(px(16.))
        .py(px(12.))
}

pub(crate) fn footer(mode: ThemeMode) -> View {
    view()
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

pub(crate) fn action(mode: ThemeMode, id: &str, glyph: &str, kind: Action) -> View {
    let (button, color) = action_frame(mode, id, kind);
    button.child(icons::icon(glyph, 14., color))
}

pub(crate) fn action_frame(mode: ThemeMode, id: &str, kind: Action) -> (View, Hsla) {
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
    let button = view()
        .test_id(id)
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
