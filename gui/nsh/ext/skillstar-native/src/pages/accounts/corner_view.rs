//! 批量刷新的后台任务卡（壳的 `corner_cards`；Kit 的 ShellView job 卡）：进度条加
//! 「中止」。批次只刷一个账号时不占角（单行的刷新在行自己的转圈里）。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::view::PageCx;
use crate::i18n::{Locale, t};
use crate::theme::{ThemeMode, Token};

/// 批量刷新在飞时的那一枚角卡，画 [`crate::desktop_shell::Job`]（`refresh_job` 报上来的
/// 那一份：标题带进度读数，fraction 是完成比）。壳每次重画都现搭元素树，卡片里不放
/// 页面的视图。
pub(super) fn refresh_card(
    job: &crate::desktop_shell::Job,
    locale: Locale,
    m: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let fraction = job.fraction.unwrap_or(0.0) as f32;
    let cancel = t(locale, "common.cancel");
    let card = view()
        .test_id("acct-refresh-corner")
        .w(px(260.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(12.0))
        .rounded(px(16.0))
        .child(
            view()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(text(job.title.clone()).text_size(px(12.0)))
                .child(
                    view()
                        .test_id("acct-refresh-corner-cancel")
                        .label(cancel.to_owned())
                        .flex_shrink_0()
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(7.0))
                        .border_1()
                        .border_color(Token::Border.color(m))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::FgMuted.color(m))
                        .child(text(cancel))
                        .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                            page.cancel_refresh(cx);
                        })),
                ),
        )
        .child(
            view()
                .h(px(4.0))
                .rounded_full()
                .overflow_hidden()
                .bg(Token::Well.color(m))
                .child(
                    view()
                        .h_full()
                        .rounded_full()
                        .bg(Token::Accent.color(m))
                        .w(relative(fraction)),
                ),
        );
    crate::material::Surface::Floating.style(card, m).into_element()
}
