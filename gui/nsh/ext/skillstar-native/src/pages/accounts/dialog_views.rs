//! 页内弹窗：重置卡「使用」确认（Kit 的 `dialog_views.rs` + `reset_card_view.rs`）。
//! 三种标题与正文（单卡问「用掉一张 {kind}？」、无卡写「使用重置卡」、多卡问
//! 「用哪一种重置卡？」附卡种选择器）；不可逆的删除走壳层确认卡
//! ([`crate::dialog::Confirm`])；添加账号弹窗在 [`super::add_dialog_view`]。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::reset_card::{usable_reset_cards, use_reset_card_body};
use super::types::AccountView;
use super::view::{AccountsPage, PageCx};
use crate::chrome::{modal, modal_card, modal_fit};
use crate::i18n::{t, tf};
use crate::theme::Token;

/// 重置卡确认弹窗：正文取当前选中卡种的 `use_reset_card_body`，多卡时附选择器。
pub(super) fn reset_confirm_dialog(
    page: &AccountsPage,
    cx: &PageCx,
    account: &AccountView,
) -> AnyElement {
    let theme = crate::theme::mode().get();
    let locale = page.locale;
    let cards = usable_reset_cards(locale, Some(account));
    let chosen = cards.iter().find(|card| card.key == page.reset_card_chosen);
    let (title, body) = match cards.as_slice() {
        [single] => (
            tf(locale, "accountsPage.resetCardUseTitle", &[("kind", &single.label)]),
            use_reset_card_body(locale, single),
        ),
        [] => (
            t(locale, "accountsPage.resetCardUse").to_owned(),
            t(locale, "accountsPage.resetCardNoCredit").to_owned(),
        ),
        _ => (
            t(locale, "accountsPage.resetCardUsePickTitle").to_owned(),
            t(locale, "accountsPage.resetCardUsePickBody").to_owned(),
        ),
    };
    let id = account.id.clone();
    let enabled = chosen.is_some() && !page.action_locked();
    let ok_label = t(locale, "accountsPage.resetCardUseOk");
    let mut sheet = modal_card(theme)
        .test_id("reset-card-confirm")
        .flex()
        .flex_col()
        .gap(px(16.0))
        .w(px(crate::dialog::Confirm::WIDTH))
        .max_w(relative(1.0))
        .p(px(20.0))
        .on_press(|_event: &PressEvent| {})
        .text_color(Token::Fg.color(theme))
        .child(
            view()
                .test_id("reset-card-confirm-title")
                .label(title.clone())
                .text_size(px(15.0))
                .line_height(px(18.0))
                .text_color(Token::Fg.color(theme))
                .child(text(title)),
        )
        .child(
            view()
                .test_id("reset-card-confirm-body")
                .label(body.clone())
                .text_size(px(11.0))
                .line_height(px(18.0))
                .text_color(Token::FgMuted.color(theme))
                .child(text(body)),
        );
    if cards.len() > 1 {
        sheet = sheet.child(card_picker(page, cx, &cards, theme));
    }
    sheet = sheet.child(
        view()
            .flex()
            .justify_center()
            .gap(px(8.0))
            .pt(px(4.0))
            .child(
                view()
                    .test_id("reset-card-confirm-cancel")
                    .label(t(locale, "common.cancel"))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(28.0))
                    .min_w(px(88.0))
                    .px(px(16.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::Border.color(theme))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Fg.color(theme))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(theme)))
                    .on_press(cx.listener(|page, cx, _: &PressEvent| page.close_reset(cx)))
                    .child(text(t(locale, "common.cancel"))),
            )
            .child({
                let mut ok = view()
                    .test_id("reset-card-confirm-ok")
                    .label(ok_label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(28.0))
                    .min_w(px(88.0))
                    .px(px(16.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::DangerBorder.color(theme))
                    .bg(Token::DangerBg.color(theme))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::DangerFg.color(theme))
                    .child(text(ok_label));
                if !enabled {
                    ok = ok.opacity(0.45);
                } else {
                    ok = ok
                        .cursor_pointer()
                        .hover(move |s| s.bg(Token::DangerHover.color(theme)))
                        .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                            page.run_use_reset_card(&id, cx)
                        }));
                }
                ok
            }),
    );
    let card = modal_fit(sheet);
    let close = cx.clone();
    modal(card, move || {
        close.with(|page, cx| page.close_reset(cx));
    })
}

/// 卡种选择器（Kit 的 `reset_card_view::picker`）：横向 wrap 的按钮，选中的是
/// 强调色底；「任意一张」的 key 是空串，option id 用 `any`。
fn card_picker(
    page: &AccountsPage,
    cx: &PageCx,
    cards: &[super::reset_card::UsableResetCard],
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let mut picker = view()
        .test_id("reset-card-picker")
        .flex()
        .gap(px(8.0))
        .flex_wrap();
    for card in cards {
        let key = card.key.clone();
        let option = if key.is_empty() { "any" } else { &key };
        let active = key == page.reset_card_chosen;
        let count_color = if active {
            Token::OnAccent
        } else {
            Token::FgMuted
        };
        picker = picker.child(
            view()
                .test_id(format!("reset-card-option-{option}").as_str())
                .label(card.label.clone())
                .accessibility_state(AccessibilityState {
                    selected: active,
                    ..AccessibilityState::default()
                })
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(28.0))
                .px(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .cursor_pointer()
                .border_color(if active {
                    Token::Accent.color(theme)
                } else {
                    Token::Border.color(theme)
                })
                .bg(if active {
                    Token::Accent.color(theme)
                } else {
                    Token::Well.color(theme)
                })
                .text_size(px(11.0))
                .text_color(if active {
                    Token::OnAccent.color(theme)
                } else {
                    Token::Fg.color(theme)
                })
                .hover(move |s| {
                    s.bg(if active {
                        Token::AccentHover
                    } else {
                        Token::PanelHover
                    }
                    .color(theme))
                })
                .on_press(cx.listener({
                    let key = key.clone();
                    move |page, cx, _: &PressEvent| {
                        page.reset_card_chosen = key.clone();
                        cx.notify();
                    }
                }))
                .child(
                    view()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(card.label.clone())),
                )
                .child(
                    view()
                        .text_color(count_color.color(theme))
                        .child(text(format!("x{}", card.count))),
                ),
        );
    }
    picker.into_element()
}
