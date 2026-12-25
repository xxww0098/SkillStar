//! 无可展示读数时，操作入口与错误说明分别取自快照（Kit 的 `usage_section_view/empty.rs`）。

use nsh_core::prelude::*;

use super::types::AccountView;
use super::view::PageCx;
use crate::i18n::{Locale, t};
use crate::theme::{ThemeMode, Token};

pub(super) fn content(
    account: &AccountView,
    grid: bool,
    masked: bool,
    locale: Locale,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let usage = account.usage.as_ref();
    let error = usage
        .and_then(|u| u.error.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let message = match error {
        Some(_) if masked => t(locale, "accountsPage.quotaFailed").to_owned(),
        Some(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
        None => t(locale, "accountsPage.noQuota").to_owned(),
    };
    let message_el = view()
        .test_id(
            if error.is_some() {
                format!("acct-quota-error-{}", account.id)
            } else {
                "acct-quota-empty".to_owned()
            }
            .as_str(),
        )
        .min_w(px(0.0))
        .w_full()
        .text_size(px(if grid && error.is_none() { 11.0 } else { 10.0 }))
        .line_height(px(if error.is_some() && grid { 15.0 } else { 13.0 }))
        .text_color(
            if error.is_some() {
                Token::DangerFg
            } else if grid {
                Token::FgMuted
            } else {
                Token::FgFaint
            }
            .color(mode),
        )
        .when(grid, |el| {
            el.text_center()
                .when(error.is_some(), |s| s.p(px(4.0)))
                .when(error.is_none(), |s| s.py(px(8.0)))
        })
        // 悬停给全文（Kit 的错误块同款；气泡文本照抄上游原文，不抄换行归一后的卡面）。
        .when_some(
            error.map(str::to_owned),
            |el, tip| el.tooltip(crate::chrome::tip(tip)),
        )
        .when(!grid, |el| el.child(text(message.clone()).truncate()))
        .when(grid, |el| el.child(text(message)))
        .into_element();
    let mut body = view()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .w_full()
        .gap(px(5.0))
        .child(message_el);
    if grid
        && let Some(action) = usage.and_then(|u| u.action.as_ref())
        && action.url.starts_with("https://")
    {
        let url = action.url.clone();
        body = body.child(
            view()
                .test_id(format!("acct-quota-action-{}", account.id).as_str())
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .max_w(relative(1.0))
                .gap(px(4.0))
                .h(px(22.0))
                .px(px(9.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(mode))
                .bg(Token::AccentSoft.color(mode))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::AccentFg.color(mode))
                .child(crate::icons::icon(
                    "externalLink",
                    11.0,
                    Token::AccentFg.color(mode),
                ))
                .child(
                    view()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(text(action.label.clone()).truncate()),
                )
                .cursor_pointer()
                .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                    drop(open_url(url.clone()));
                    let _ = page;
                    cx.notify();
                }))
                .into_element(),
        );
    }
    body.into_element()
}
