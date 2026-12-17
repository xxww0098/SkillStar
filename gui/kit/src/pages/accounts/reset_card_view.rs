//! 重置卡种类选择器。

use gpui_kit::TestSupportExt as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::accounts::reset_card::{UsableResetCard, use_reset_card_body};
use crate::theme::{ThemeMode, Token};

#[derive(Default)]
pub struct ResetCardKindPickerView {
    pub cards: Vec<UsableResetCard>,
    pub chosen: String,
}

pub(super) fn picker<V: 'static>(
    cards: &[UsableResetCard],
    chosen: &str,
    mode: ThemeMode,
    cx: &Context<V>,
    select: fn(&mut V, String),
) -> impl IntoElement + use<V> {
    let mut picker = div().id("reset-card-picker").flex().gap(px(8.)).flex_wrap();
    for card in cards {
        let key = card.key.clone();
        let option = if key.is_empty() { "any" } else { &key };
        let active = key == chosen;
        let count_color = if active {
            Token::OnAccent
        } else {
            Token::FgMuted
        };
        picker = picker.child(
            div()
                .id(format!("reset-card-option-{option}"))
                .aria_label(card.label.clone())
                .aria_selected(active)
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(28.))
                .px(px(12.))
                .rounded(px(8.))
                .border_1()
                .cursor_pointer()
                .border_color(if active { Token::Accent } else { Token::Border }.color(mode))
                .bg(if active { Token::Accent } else { Token::Well }.color(mode))
                .text_size(px(11.))
                .text_color(if active { Token::OnAccent } else { Token::Fg }.color(mode))
                .hover(move |s| {
                    s.bg(if active {
                        Token::AccentHover
                    } else {
                        Token::PanelHover
                    }
                    .color(mode))
                })
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(card.label.clone()),
                )
                .child(
                    div()
                        .text_color(count_color.color(mode))
                        .child(format!("x{}", card.count)),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    select(view, key.clone());
                    cx.notify();
                }))
                .test_support(),
        );
    }
    picker.test_support()
}

impl Render for ResetCardKindPickerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        picker(
            &self.cards,
            &self.chosen,
            ThemeMode::Current,
            cx,
            |v, key| v.chosen = key,
        )
    }
}

/// 重置卡确认卡：正文取当前选中卡种的 `use_reset_card_body`，附卡种选择器。
#[derive(Default)]
pub struct ResetCardConfirmView {
    pub cards: Vec<UsableResetCard>,
    pub chosen: String,
}

impl ResetCardConfirmView {
    pub fn body(&self) -> String {
        self.cards
            .iter()
            .find(|card| card.key == self.chosen)
            .map(|card| use_reset_card_body(Locale::ZhCn, card))
            .unwrap_or_default()
    }
}

impl Render for ResetCardConfirmView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let confirm = div().id("reset-card-confirm").flex().flex_col().child(
            div()
                .id("reset-card-confirm-body")
                .child(self.body())
                .test_support(),
        );
        confirm
            .child(picker(
                &self.cards,
                &self.chosen,
                ThemeMode::Current,
                cx,
                |v, key| v.chosen = key,
            ))
            .test_support()
    }
}
