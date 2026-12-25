//! 侧栏底部 GitHub 入口的视图（Kit `sidebar_github::sidebar_github_entry`）：图标 + 状态
//! 文字，连上以后右边多出「刷新」「退出」两个小动作；侧栏收起时只剩图标那一个按钮。
//!
//! 入口归技能页：壳每次重画经 [`crate::shell::PageHost::sidebar_entry`] 来取，这里照此刻
//! 的摘要现搭一棵元素树（手册 §2.2：壳重画的区域里不放输入框和滚动位置）。点击处理在
//! [`super::github_entry_actions`]。

use nsh_core::prelude::*;

use super::{
    MySkillsPage,
    sidebar_github::{
        GitHubAuthSummary, github_entry_label, sidebar_github_is_connected,
        sidebar_github_show_refresh,
    },
    view::PageCx,
};
use crate::{chrome, i18n::Locale, icons::icon, theme::Token, theme::ThemeMode};

/// 入口条。`collapsed` 是侧栏收没收起；`cx` 是技能页的句柄（点击都在页面上处理）。
pub(super) fn sidebar_github_entry(
    summary: &GitHubAuthSummary,
    locale: Locale,
    collapsed: bool,
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let info = github_entry_label(summary, locale);
    let connected = sidebar_github_is_connected(summary);
    let show_refresh = sidebar_github_show_refresh(summary);
    let accent = if summary.polling {
        Token::AmberFg.color(mode)
    } else if summary.state == "connected" {
        Token::AccentFg.color(mode)
    } else if summary.state == "expired" {
        Token::Danger.color(mode)
    } else {
        Token::FgMuted.color(mode)
    };
    let text_color = if connected {
        Token::Fg.color(mode)
    } else {
        accent
    };
    let mut entry = view()
        .test_id("sidebar-github-entry")
        .role(AccessibilityRole::Button)
        .label(info.tip.clone())
        .tooltip(chrome::tip(info.tip.clone()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_start()
        .gap(px(6.0))
        .rounded(px(6.0))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.github_entry_clicked(cx);
            cx.notify();
        }))
        .child(icon("gitBranch", 14.0, accent));
    entry = if collapsed {
        entry.justify_center().w(px(28.0)).h(px(28.0))
    } else {
        entry.flex_1().h_full()
    };
    let mut status = view()
        .test_id("sidebar-github-status")
        .flex_1()
        .min_w(px(0.0))
        .text_color(text_color)
        .child(
            text(info.text)
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM),
        );
    if collapsed {
        status = status.hidden();
    }
    entry = entry.child(status);
    // nsh 里嵌套的可按元素不冒泡：两个小动作按了只做自己的事，不会连入口的按压一起触发。
    if !collapsed && show_refresh {
        entry = entry.child(small_button(
            "sidebar-github-refresh",
            crate::i18n::t(locale, "ch.refreshAuthBtn").to_string(),
            "refresh",
            mode,
            cx,
            |page, cx, _event| {
                page.github_refresh_clicked(cx);
                cx.notify();
            },
        ));
    }
    if !collapsed && connected {
        entry = entry.child(small_button(
            "sidebar-github-logout",
            crate::i18n::t(locale, "ch.signOutBtn").to_string(),
            "x",
            mode,
            cx,
            |page, cx, _event| {
                page.github_logout_clicked(cx);
                cx.notify();
            },
        ));
    }
    let mut strip = view()
        .flex()
        .items_center()
        .gap(px(4.0))
        .w_full()
        .relative()
        .left(px(if collapsed { 0.0 } else { -8.0 }))
        .mx(px(if collapsed { 6.0 } else { 8.0 }))
        .mb(px(6.0))
        .flex_shrink_0()
        .px(px(if collapsed { 0.0 } else { 8.0 }))
        .h(px(30.0))
        .rounded(px(8.0));
    if !collapsed {
        strip = strip
            .justify_between()
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode));
    }
    strip.child(entry).into_element()
}

/// 入口右边的小动作：20 的方按钮，只有一个图标。
fn small_button(
    id: &'static str,
    label: String,
    glyph: &'static str,
    mode: ThemeMode,
    cx: &PageCx,
    on_press: impl Fn(&mut MySkillsPage, &PageCx, &PressEvent) + 'static,
) -> View {
    view()
        .test_id(id)
        .role(AccessibilityRole::Button)
        .label(label)
        .cursor_pointer()
        .size(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .hover(move |style| style.bg(Token::PanelHover.color(mode)))
        .on_press(cx.listener(on_press))
        .child(icon(glyph, 12.0, Token::FgMuted.color(mode)))
}
