use super::super::usage_section_view::{
    MeterHost, credit_label, credit_line, value_line, window_meter,
};
use super::super::{equality::is_api_key, types::AccountView};
use super::super::{quota_popover::compact_identity, usage_backdrop};
use super::*;
use gpui_kit::prelude::FluentBuilder as _;

impl QuotaPopoverView {
    pub(super) fn refresh_control(
        &self,
        id: &str,
        drawer: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let id = id.to_owned();
        let mode = usage_backdrop::CARD_MODE;
        let ink = Token::FgMuted.color(mode);
        let active = self.state.refreshing_ids.contains(&id);
        let disabled = active || self.state.busy_id.is_some() || self.state.batch_busy.is_some();
        let size = if drawer { 10. } else { 12. };
        let key = if drawer {
            format!("quota-refresh-expanded-{id}")
        } else {
            format!("quota-refresh-{id}")
        };
        let label = t(self.locale, "common.refresh");
        div()
            .id(key)
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .text_color(ink)
            .aria_label(label)
            .child(if active {
                crate::icons::spin(format!("quota-refresh-spin-{id}"), "refresh", size, ink, cx)
            } else {
                crate::icons::icon("refresh", size, ink)
            })
            .when(drawer, |el| {
                el.h(px(16.)).px(px(5.)).gap(px(3.)).child(label)
            })
            .when(!drawer, |el| {
                el.size(px(20.)).tooltip(crate::chrome::tip(label))
            })
            .when(disabled && !active, |el| el.opacity(0.45))
            .when(!disabled, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.quota_refresh(&id, cx);
                    }))
            })
            .test_support()
    }

    pub(super) fn group_el(
        &self,
        group: &PopoverAgentGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = usage_backdrop::CARD_MODE;
        let (idle_border, hover_border) =
            usage_backdrop::borders(&group.agent_id, false, group.primary_serving);
        let masked = self.capturing || self.state.privacy_mode;
        let identity = match group.primary.as_ref() {
            Some(row) => compact_identity(row, masked),
            None => super::super::display::mask_account_text(
                group.untracked_identity.as_deref().unwrap_or_default(),
                masked,
            ),
        };
        let agent = group.agent_id.clone();
        let expanded = self.expanded.contains(&agent);
        let can_expand = !group.alternates.is_empty();
        let mut header = div()
            .id(format!("quota-group-head-{agent}"))
            .when(!self.capturing, |head| {
                head.cursor(CursorStyle::PointingHand)
            })
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(if group.primary.is_none() {
                16.
            } else if can_expand {
                18.
            } else {
                20.
            }))
            .w_full()
            .children(crate::agent_icons::agent_icon_image(
                &agent, false, 16., false,
            ))
            .child(
                div()
                    .id(format!("quota-group-identity-{agent}"))
                    .ml(px(2.))
                    .when(group.primary.is_none(), |el| {
                        el.text_color(Token::FgMuted.color(mode))
                    })
                    .min_w(px(0.))
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_ellipsis_middle()
                    .when_some(
                        group
                            .primary
                            .as_ref()
                            .and_then(|row| super::super::display::account_title_tip(row, masked)),
                        |el, tip| el.tooltip(crate::chrome::tip(tip)),
                    )
                    .aria_label(identity.clone())
                    .child(identity)
                    .test_support(),
            );
        if let Some(primary) = group.primary.as_ref() {
            if group.primary_serving {
                header = header.child(
                    div()
                        .id(format!("quota-serving-{agent}"))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(Token::OkBorder.color(mode))
                        .bg(Token::OkBg.color(mode))
                        .h(px(17.))
                        .px(px(5.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(10.))
                        .text_color(Token::Ok.color(mode))
                        .child(t(self.locale, "accountsPage.current"))
                        .test_support(),
                );
            }
            if !group.primary_serving && can_switch(primary) && !self.capturing {
                let id = primary.id.clone();
                let enabled = self.state.busy_id.is_none() && self.state.batch_busy.is_none();
                header = header.child(
                    div()
                        .id(format!("quota-standby-{id}"))
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap(px(3.))
                        .px(px(6.))
                        .h(px(18.))
                        .rounded_full()
                        .border_1()
                        .border_color(Token::OkBorder.color(mode))
                        .bg(Token::OkBg.color(mode))
                        .text_color(Token::Ok.color(mode))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(10.))
                        .child(crate::icons::icon("play", 9., Token::Ok.color(mode)))
                        .child(t(self.locale, "accountsPage.switch"))
                        .when(!enabled, |el| el.opacity(0.5))
                        .when(enabled, |el| {
                            el.cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.quota_activate(&id, cx);
                                }))
                        })
                        .test_support(),
                );
            }
            header = header.children(badges(primary, self.locale));
            if !self.capturing && !can_expand {
                header = header.child(self.refresh_control(&primary.id, false, cx));
            }
        }
        if can_expand {
            let ink = if expanded {
                Token::AccentFg
            } else {
                Token::FgMuted
            }
            .color(mode);
            header = header
                .child(
                    div()
                        .id(format!("quota-group-expand-{agent}"))
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .px(px(5.))
                        .h(px(18.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(if expanded {
                            Token::AccentSoftEdge.color(mode)
                        } else {
                            rgba(0xffffff1f).into()
                        })
                        .bg(if expanded {
                            Token::AccentSoft.color(mode)
                        } else {
                            rgba(0x090b128f).into()
                        })
                        .text_color(ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(10.))
                        .child(format!("1/{}", group.total_count))
                        .child(crate::icons::icon(
                            if expanded { "chevronUp" } else { "chevronDown" },
                            10.,
                            ink,
                        ))
                        .test_support(),
                )
                .cursor(CursorStyle::PointingHand)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.last_expand = Some(std::time::Instant::now());
                    this.expanded.clear();
                    if !expanded {
                        this.expanded.insert(agent.clone());
                    }
                    cx.notify();
                }));
        }
        let mut el = div()
            .id(format!("quota-group-{}", group.agent_id))
            .relative()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(7.))
            .py(px(9.))
            .px(px(11.))
            .rounded(px(12.))
            .border_1()
            .border_color(if expanded { hover_border } else { idle_border })
            .hover(move |el| el.border_color(hover_border))
            .bg(rgb(usage_backdrop::brand_card_bg(&group.agent_id)))
            .text_color(Token::Fg.color(mode))
            .text_size(px(11.))
            .child(
                div()
                    .id(format!("quota-backdrop-{}", group.agent_id))
                    .absolute()
                    .inset_0()
                    .rounded(px(12.))
                    .overflow_hidden()
                    .children(usage_backdrop::brand_artwork(&group.agent_id, 340.))
                    .test_support(),
            )
            .child(header.test_support());
        if !self.capturing
            && let Some(primary) = &group.primary
        {
            el = super::super::account_context_menu_view::with_context(el, &primary.id, cx);
        }
        if group.untracked_identity.is_some() {
            let target = group.agent_id.clone();
            el = el.child(
                div()
                    .id(format!("quota-untracked-{target}"))
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(27.))
                    .px(px(8.))
                    .rounded(px(9.))
                    .bg(rgba(0x090b128f))
                    .border_1()
                    .border_color(rgba(0xffffff21))
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(t(self.locale, "quotaPopover.importToTrack"))
                    .child(crate::icons::icon(
                        "chevronRight",
                        12.,
                        Token::FgFaint.color(mode),
                    ))
                    .when(!self.capturing, |el| {
                        el.cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(Intent::OpenAgent(target.clone()))
                            }))
                    })
                    .test_support(),
            );
        }
        if let Some(primary) = group.primary.as_ref().filter(|row| row.requires_reauth) {
            let id = primary.id.clone();
            let capturing = self.capturing;
            el = el.child(super::super::usage_section_view::reauth_bar(
                primary,
                self.locale,
                mode,
                true,
                self.state.row_busy(&id) || self.state.busy_id.is_some(),
                cx.listener(move |_, _, _, cx| {
                    if !capturing {
                        cx.emit(Intent::Reauth(id.clone()));
                    }
                }),
            ));
        } else if let Some(primary) = group.primary.as_ref() {
            let mut well = div()
                .id(format!("quota-well-{}", primary.id))
                .flex()
                .flex_col()
                .relative()
                .overflow_hidden()
                .gap(px(6.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgba(0xffffff21))
                .px(px(10.))
                .py(px(8.))
                .child(usage_backdrop::frosted_layer(
                    &group.agent_id,
                    34.,
                    11.,
                    340.,
                ));
            if !super::super::display::has_quota(primary.usage.as_ref()) {
                let error = primary
                    .usage
                    .as_ref()
                    .and_then(|u| u.error.as_deref())
                    .map(str::trim)
                    .filter(|e| !e.is_empty());
                well = well.child(
                    div()
                        .id(format!("quota-empty-{}", primary.id))
                        .text_size(px(10.))
                        .text_center()
                        .py(px(2.))
                        .text_color(
                            if error.is_some() {
                                Token::DangerFg
                            } else {
                                Token::FgFaint
                            }
                            .color(mode),
                        )
                        .line_clamp(2)
                        .child(
                            error
                                .unwrap_or_else(|| t(self.locale, "accountsPage.noQuota"))
                                .to_owned(),
                        )
                        .test_support(),
                );
            }
            if let Some(usage) = primary.usage.as_ref() {
                for window in &super::super::logic::window_order(&usage.windows) {
                    well = well.child(
                        div()
                            .id(format!("quota-window-{}", window.key))
                            .child(window_meter(
                                window,
                                self.locale,
                                mode,
                                chrono::Utc::now().timestamp(),
                                MeterHost::Popover,
                            ))
                            .test_support(),
                    );
                }
                let has_windows = !usage.windows.is_empty();
                if let Some(credits) = usage.credits.as_ref() {
                    well = well.child(credit_line(
                        "quota-credits".into(),
                        format!("{}:", credit_label(self.locale, credits)),
                        format_credit_value(credits, t(self.locale, "accountsPage.unlimited")),
                        false,
                        has_windows,
                        mode,
                    ));
                }
                for (index, reading) in reading_rows(Some(usage)).iter().enumerate() {
                    well = well.child(value_line(
                        format!("quota-reading-{index}"),
                        format!("{}:", reading_label(self.locale, reading)),
                        reading_value(self.locale, reading),
                        false,
                        has_windows || usage.credits.is_some() || index > 0,
                        mode,
                    ));
                }
            }
            if let Some(count) = reset_card_count(primary.usage.as_ref()) {
                let tip = super::super::reset_card::reset_card_tip(
                    self.locale,
                    primary.usage.as_ref(),
                    chrono::Utc::now().timestamp(),
                )
                .map(|lines| lines.join("\n"));
                well = well.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .when(
                            primary.usage.as_ref().is_some_and(|usage| {
                                !usage.windows.is_empty()
                                    || usage.credits.is_some()
                                    || !reading_rows(Some(usage)).is_empty()
                            }),
                            |el| el.pt(px(5.)).border_t_1().border_color(rgba(0xffffff21)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_size(px(10.))
                                .text_color(Token::FgMuted.color(mode))
                                .child(crate::icons::icon(
                                    "rotateCcw",
                                    10.,
                                    Token::FgMuted.color(mode),
                                ))
                                .child(format!("{}:", t(self.locale, "accountsPage.resetCards"))),
                        )
                        .child(
                            div()
                                .id("quota-reset-cards")
                                .when_some(tip, |s, text| s.tooltip(crate::chrome::tip(text)))
                                .when(
                                    !self.capturing
                                        && count > 0
                                        && self.state.busy_id.is_none()
                                        && self.state.batch_busy.is_none()
                                        && !self.state.refreshing_ids.contains(&primary.id)
                                        && !super::super::reset_card::usable_reset_cards(
                                            self.locale,
                                            Some(primary),
                                        )
                                        .is_empty(),
                                    |s| {
                                        let id = primary.id.clone();
                                        s.cursor_pointer().on_click(cx.listener(
                                            move |_, _, _, cx| {
                                                cx.stop_propagation();
                                                cx.emit(Intent::Reset(id.clone()));
                                            },
                                        ))
                                    },
                                )
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .rounded_full()
                                .bg(Token::Bg.color(mode))
                                .text_size(px(10.))
                                .px(px(7.))
                                .h(px(18.))
                                .child(
                                    div()
                                        .id("quota-reset-cards-count")
                                        .child(tf(
                                            self.locale,
                                            "accountsPage.resetCardsCount",
                                            &[("count", &count.to_string())],
                                        ))
                                        .test_support(),
                                )
                                .test_support(),
                        ),
                );
            }
            el = el.child(well.test_support());
        }
        let mut stack = div()
            .id(format!("quota-stack-{}", group.agent_id))
            .flex()
            .flex_col()
            .gap(px(5.))
            .w_full()
            .flex_shrink_0()
            .child(el.test_support());
        if expanded && can_expand {
            stack = stack.child(self.alternates(group, cx));
        }
        if self.capturing {
            return stack.into_any_element();
        }
        crate::chrome::reorder::draggable(
            stack,
            crate::chrome::reorder::List::Groups,
            format!("quota-grip-{}", group.agent_id),
            (&group.agent_id, group.agent_name.clone()),
            self.mode,
            cx,
            |this, from, to, cx| {
                super::super::order::move_agent(&mut this.state.agents, from, to);
                this.commit_order(cx);
            },
        )
    }
}

pub(super) fn badges(row: &AccountView, locale: Locale) -> Vec<AnyElement> {
    let mode = usage_backdrop::CARD_MODE;
    let mut badges = Vec::new();
    let badge = || {
        div()
            .flex_shrink_0()
            .rounded(px(5.))
            .px(px(5.))
            .text_size(px(10.))
    };
    if is_api_key(row) {
        badges.push(
            badge()
                .id(format!("quota-credential-{}", row.id))
                .tooltip(crate::chrome::tip(t(locale, "accountsPage.apiKeyBadgeTip")))
                .bg(Token::Well.color(mode))
                .child("API key")
                .test_support()
                .into_any_element(),
        );
    }
    badges.extend(super::super::plan_badge::badge(
        row,
        mode,
        true,
        true,
        format!("quota-plan-{}", row.id),
    ));
    badges
}
