use super::super::{
    equality::reauth_copy_keys, logic::percent_text, types::AccountView,
    usage_section_view::meter_tone,
};
use super::super::{quota_popover::compact_identity, usage_backdrop};
use super::group::badges;
use super::*;
use gpui_kit::prelude::FluentBuilder as _;

impl QuotaPopoverView {
    pub(super) fn alternates(
        &self,
        group: &PopoverAgentGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let masked = self.capturing || self.state.privacy_mode;
        let mode = usage_backdrop::CARD_MODE;
        let mut title = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(16.))
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(Token::FgFaint.color(mode))
            .child(t(
                self.locale,
                if group.custom_account_order {
                    "quotaPopover.alternatesHeaderCustom"
                } else {
                    "quotaPopover.alternatesHeader"
                },
            ));
        if !self.capturing
            && let Some(primary) = group.primary.as_ref()
        {
            title = title.child(self.refresh_control(&primary.id, true, cx));
        }
        let mut alts = div()
            .id(format!("quota-alternates-{}", group.agent_id))
            .gap(px(5.))
            .rounded(px(11.))
            .px(px(9.))
            .py(px(7.))
            .bg(rgb(0x14151c))
            .border_1()
            .border_color(rgba(0xffffff21))
            .text_color(Token::Fg.color(mode))
            .text_size(px(11.))
            .flex()
            .flex_col()
            .child(title);
        for row in &group.alternates {
            let agent = group.agent_id.clone();
            let row_el = div()
                .id(format!("quota-alt-{}", row.id))
                .aria_description(t(self.locale, "accountsPage.reorderHint"))
                .flex()
                .items_center()
                .gap(px(6.))
                .min_h(px(32.))
                .pl(px(if group.alternates.len() > 1 { 13. } else { 7. }))
                .pr(px(7.))
                .py(px(4.))
                .rounded(px(7.))
                .border_1()
                .border_color(rgba(0xffffff21))
                .bg(rgba(0x090b128f))
                .hover(move |el| el.bg(Token::PanelHover.color(mode)));
            let row_el = row_el.when(!self.capturing, |el| {
                super::super::account_context_menu_view::with_context(el, &row.id, cx)
            });
            let mut alt = row_el
                .child(
                    div()
                        .id(format!("quota-alt-title-{}", row.id))
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_ellipsis_middle()
                        .when_some(
                            super::super::display::account_title_tip(row, masked),
                            |el, tip| el.tooltip(crate::chrome::tip(tip)),
                        )
                        .font_weight(FontWeight::SEMIBOLD)
                        .aria_label(compact_identity(row, masked))
                        .child(compact_identity(row, masked))
                        .test_support(),
                )
                .children(badges(row, self.locale));
            if row.requires_reauth {
                alt = alt.child(
                    div()
                        .id(format!("quota-alt-reauth-{}", row.id))
                        .when(!self.capturing, |s| {
                            let id = row.id.clone();
                            s.cursor_pointer().on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(Intent::Reauth(id.clone()));
                            }))
                        })
                        .px(px(6.))
                        .h(px(20.))
                        .rounded(px(5.))
                        .bg(Token::DangerBg.color(mode))
                        .border_1()
                        .border_color(Token::DangerBorder.color(mode))
                        .flex()
                        .items_center()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::DangerFg.color(mode))
                        .child(t(self.locale, reauth_copy_keys(row).action))
                        .test_support(),
                );
            } else {
                alt = alt.child(alternate_reading(row, self.locale));
            }
            if self.capturing {
                alts = alts.child(alt.test_support());
                continue;
            }
            let switchable = can_switch(row);
            let enabled =
                switchable && self.state.busy_id.is_none() && self.state.batch_busy.is_none();
            let tip = if switchable {
                t(self.locale, "accountsPage.switch").to_owned()
            } else {
                switch_unsupported_tip(self.locale, &group.agent_name)
            };
            let mut switch = div()
                .id(format!("quota-switch-{}", row.id))
                .relative()
                .size(px(24.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .border_1()
                .aria_label(tip.clone())
                .tooltip(crate::chrome::tip(tip))
                .border_color(
                    if switchable {
                        Token::OkBorder
                    } else {
                        Token::Border
                    }
                    .color(mode),
                )
                .bg(if switchable { Token::OkBg } else { Token::Well }.color(mode))
                .when(enabled, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.border_color(Token::Ok.color(mode)))
                })
                .when(!enabled, |el| el.opacity(0.48))
                .child(crate::icons::icon(
                    "play",
                    11.,
                    if switchable {
                        Token::Ok
                    } else {
                        Token::FgFaint
                    }
                    .color(mode),
                ));
            if enabled {
                let switch_id = row.id.clone();
                switch = switch.on_click(cx.listener(move |this, _, _, cx| {
                    this.quota_activate(&switch_id, cx);
                }));
            } else if !switchable {
                switch = switch.child(
                    div()
                        .id(format!("quota-switch-tip-{}", row.id))
                        .size(px(14.))
                        .absolute()
                        .inset_0()
                        .aria_label(switch_unsupported_tip(self.locale, &group.agent_name))
                        .test_support(),
                );
            }
            alt = alt.child(switch.test_support());
            let alt = if group.alternates.len() > 1 {
                crate::chrome::reorder::draggable(
                    alt,
                    crate::chrome::reorder::List::Alternates(agent.clone()),
                    format!("quota-alt-grip-{}", row.id),
                    (&row.id, compact_identity(row, masked)),
                    mode,
                    cx,
                    move |this: &mut Self, from, to, cx| {
                        if let Some(group) = this.groups().into_iter().find(|g| g.agent_id == agent)
                        {
                            let all: Vec<_> = group
                                .primary
                                .into_iter()
                                .chain(group.alternates.iter().cloned())
                                .collect();
                            let saved = this.state.account_order.get(&agent).map(Vec::as_slice);
                            let ordered = super::super::order::apply_account_order(&all, saved);
                            this.state.move_account(
                                &agent,
                                &ordered,
                                &group.alternates,
                                from,
                                to,
                                false,
                            );
                            this.commit_order(cx);
                        }
                    },
                )
            } else {
                alt.test_support().into_any_element()
            };
            alts = alts.child(alt);
        }

        alts.test_support()
    }
}
fn alternate_reading(row: &AccountView, locale: Locale) -> impl IntoElement {
    let mode = usage_backdrop::CARD_MODE;
    let mut line = div()
        .id(format!("quota-alt-reading-{}", row.id))
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::FgMuted.color(mode));
    if let Some(usage) = row.usage.as_ref() {
        let mut windows = usage
            .windows
            .iter()
            .filter(|w| !w.disabled)
            .take(2)
            .peekable();
        if windows.peek().is_some() {
            for window in windows {
                let color = meter_tone(window).color(mode);
                let text = percent_text(window.remaining_percent);
                line = line.child(
                    div()
                        .id(format!("quota-alt-pill-{}-{}", row.id, window.key))
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .px(px(5.))
                        .h(px(18.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_color(color)
                        .aria_label(text.clone())
                        .child(div().size(px(5.)).rounded_full().bg(color))
                        .child(text)
                        .test_support(),
                );
            }
        } else if let Some(text) = usage
            .credits
            .as_ref()
            .map(|c| format_credit_value(c, t(locale, "accountsPage.unlimited")))
            .or_else(|| {
                reading_rows(Some(usage))
                    .first()
                    .map(|r| reading_value(locale, r))
            })
        {
            line = line.aria_label(text.clone()).child(text);
        }
    }
    line.test_support()
}
