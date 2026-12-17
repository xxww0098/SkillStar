//! accounts 的 reset 确认卡渲染（从 view.rs 拆出）。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::dialog::Confirm;
use crate::i18n::{t, tf};
use crate::pages::accounts::reset_card::{usable_reset_cards, use_reset_card_body};
use crate::pages::accounts::types::AccountView;
use crate::pages::accounts::view::AccountsPage;
use crate::theme::Token;

pub fn reset_confirm_dialog(
    page: &AccountsPage,
    account: &AccountView,
    cx: &mut Context<AccountsPage>,
) -> impl IntoElement {
    let cards = usable_reset_cards(page.locale, Some(account));
    let chosen = cards.iter().find(|card| card.key == page.reset_card_chosen);
    let (m, l) = (page.mode, page.locale);
    let (title, body) = match cards.as_slice() {
        [single] => (
            tf(
                l,
                "accountsPage.resetCardUseTitle",
                &[("kind", &single.label)],
            ),
            use_reset_card_body(l, single),
        ),
        [] => (
            t(l, "accountsPage.resetCardUse").to_owned(),
            t(l, "accountsPage.resetCardNoCredit").to_owned(),
        ),
        _ => (
            t(l, "accountsPage.resetCardUsePickTitle").to_owned(),
            t(l, "accountsPage.resetCardUsePickBody").to_owned(),
        ),
    };
    let id = account.id.clone();
    let enabled = chosen.is_some() && !page.action_locked();
    let prompt = Confirm {
        title,
        body,
        ok: t(l, "accountsPage.resetCardUseOk").into(),
    };
    let close = |button: Stateful<Div>| {
        button
            .on_click(cx.listener(|page, _, _, cx| page.close_reset(cx)))
            .test_support()
    };
    let card = div()
        .id("reset-card-confirm")
        .occlude()
        .flex()
        .flex_col()
        .gap(px(16.))
        .w(px(Confirm::WIDTH))
        .max_w_full()
        .p(px(20.))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_color(Token::Fg.color(m))
        .child(
            prompt
                .title_label("reset-card-confirm-title", m)
                .test_support(),
        )
        .child(
            prompt
                .body_label("reset-card-confirm-body", m)
                .test_support(),
        )
        .when(cards.len() > 1, |s| {
            s.child(super::reset_card_view::picker(
                &cards,
                &page.reset_card_chosen,
                m,
                cx,
                |page, key| page.reset_card_chosen = key,
            ))
        })
        .child(
            div()
                .flex()
                .justify_center()
                .gap(px(8.))
                .pt(px(4.))
                .child(close(
                    Confirm::cancel_button("reset-card-confirm-cancel", l, m).cursor_pointer(),
                ))
                .child(
                    prompt
                        .ok_button("reset-card-confirm-ok", m)
                        .when(!enabled, |s| s.opacity(0.45))
                        .when(enabled, |s| {
                            s.cursor_pointer().on_click(
                                cx.listener(move |page, _, _, cx| page.run_use_reset_card(&id, cx)),
                            )
                        })
                        .test_support(),
                ),
        )
        .test_support();
    div()
        .id("reset-card-layer")
        .absolute()
        .inset_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(20.))
        .bg(m.veil())
        .child(close(
            div().id("reset-card-scrim").absolute().inset_0().occlude(),
        ))
        .child(card)
        .test_support()
}
