use super::*;

impl AccountsPage {
    pub(super) fn card(
        &self,
        account: &AccountView,
        drag_columns: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let list = self.state.view_mode == AccountViewMode::List;
        let compact = self.state.view_mode == AccountViewMode::Compact;
        let mode = if list {
            self.mode
        } else {
            usage_backdrop::CARD_MODE
        };
        let selected = self
            .state
            .selected_ids
            .iter()
            .any(|entry| entry == &account.id);
        let active = self.state.serving(account);
        let usage_error = account
            .usage
            .as_ref()
            .and_then(|usage| usage.error.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let crowded = list
            && self.account_scroll.narrow()
            && is_api_key(account)
            && (active || usage_error.is_some());
        let masked = self.state.privacy_mode;
        let raw = account_name(account);
        let title = if raw.is_empty() {
            t(self.locale, "accountsPage.noEmail").to_owned()
        } else {
            super::super::display::mask_account_text(&raw, masked)
        };
        let tip = super::super::display::account_title_tip(account, masked);
        let backdrop_bg: gpui_kit::Hsla =
            gpui_kit::rgb(usage_backdrop::brand_card_bg(&account.agent)).into();
        let (card_border, hover_border) = usage_backdrop::borders(&account.agent, selected, active);
        let mut card = div()
            .id(format!("acct-card-{}", account.id))
            .aria_description(t(self.locale, "accountsPage.reorderHint"))
            .text_color(Token::Fg.color(mode))
            .relative()
            .flex()
            .w_full()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let id = account.id.clone();
                    move |p, event: &MouseDownEvent, window, cx| {
                        super::super::account_context_menu_view::open(
                            p,
                            &id,
                            event.position,
                            window,
                            cx,
                        );
                    }
                }),
            );
        if list {
            card = card
                .items_center()
                .flex_shrink_0()
                .min_h(px(56.))
                .px(px(14.))
                .py(px(10.))
                .gap(px(12.))
                .border_b_1()
                .border_color(Token::BorderSoft.color(mode))
                .when(selected, |el| el.bg(Token::CardActive.color(mode)))
                .hover(move |el| {
                    el.bg(if selected {
                        Token::CardActiveHover
                    } else {
                        Token::PanelHover
                    }
                    .color(mode))
                });
        } else {
            card = card
                .flex_col()
                .gap(px(if compact { 8. } else { 6. }))
                .px(px(12.))
                .pt(px(10.))
                .pb(px(if compact { 10. } else { 9. }))
                .rounded(px(12.))
                .border_1()
                .border_color(card_border)
                .hover(move |el| el.border_color(hover_border))
                .bg(backdrop_bg);
            card = card.child(
                div()
                    .id(format!("acct-backdrop-{}", account.id))
                    .absolute()
                    .inset_0()
                    .children(usage_backdrop::brand_artwork(&account.agent, 336.))
                    .test_support(),
            );
        }
        let selection = div()
            .id(format!("acct-select-{}", account.id))
            .role(Role::CheckBox)
            .aria_toggled(selected.into())
            .aria_label(title.clone())
            .flex_shrink_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(list::SELECT))
            .rounded(px(5.0))
            .hover(move |s| {
                s.bg(if list {
                    Token::PanelHover.color(mode)
                } else {
                    rgba(0xffffff1a).into()
                })
            })
            .child(crate::icons::icon(
                if selected { "squareCheck" } else { "square" },
                14.0,
                if selected {
                    Token::Accent.color(mode)
                } else {
                    Token::FgFaint.color(mode)
                },
            ))
            .on_click(cx.listener({
                let select_id = account.id.clone();
                move |this, _, _, cx| {
                    this.state.toggle_select(&select_id);
                    cx.notify();
                }
            }))
            .test_support();
        let mut head = div()
            .id(format!("acct-card-head-{}", account.id))
            .when(list, |s| s.line_height(px(15.)))
            .when(drag_columns.is_some(), |head| {
                head.cursor(CursorStyle::PointingHand)
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(if crowded {
                2.
            } else if list || compact {
                6.
            } else {
                5.
            }))
            .w_full();
        if list {
            card = card.child(selection.flex_shrink_0());
        } else {
            head = head.child(selection);
        }
        head = head
            .child(
                div()
                    .id(format!("acct-agent-icon-{}", account.id))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(14.0))
                    .child(
                        crate::agent_icons::agent_icon_image(
                            &account.agent,
                            mode.is_light(),
                            14.0,
                            false,
                        )
                        .unwrap_or_else(|| {
                            crate::icons::icon("sparkles", 14.0, Token::AccentFg.color(mode))
                                .into_any_element()
                        }),
                    )
                    .test_support(),
            )
            .child(
                div()
                    .id(format!("acct-name-{}", account.id))
                    .flex_shrink(1.)
                    .min_w(px(0.0))
                    .text_size(px(if compact || list { 12. } else { 13. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(
                        if raw.is_empty() {
                            Token::FgMuted
                        } else {
                            Token::Fg
                        }
                        .color(mode),
                    )
                    .overflow_hidden()
                    .line_height(px(if list {
                        15.
                    } else if compact {
                        18.
                    } else {
                        19.
                    }))
                    .when_some(tip, |el, tip| el.tooltip(crate::chrome::tip(tip)))
                    .aria_label(title.clone())
                    .child(super::title::AccountTitle(title.clone()))
                    .test_support(),
            );
        if active {
            head = head.child(
                div()
                    .id(format!("acct-current-{}", account.id))
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(if list || compact { 17. } else { 18. }))
                    .px(px(if crowded {
                        2.
                    } else if list || compact {
                        5.
                    } else {
                        6.
                    }))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(Token::OkBorder.color(mode))
                    .bg(Token::OkBg.color(mode))
                    .text_size(px(10.0))
                    .text_color(Token::Ok.color(mode))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(self.locale, "accountsPage.current").to_string())
                    .test_support(),
            );
        }
        let warning = usage_error.as_ref().map(|error| {
            let prefix = t(self.locale, "accountsPage.quotaFailed");
            let warning = if masked {
                prefix.to_owned()
            } else {
                format!("{prefix}: {error}")
            };
            div().flex_shrink_0().child(
                div()
                    .id(format!("acct-warning-{}", account.id))
                    .tooltip(crate::chrome::tip(warning))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(18.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(Token::DangerBorder.color(mode))
                    .bg(Token::DangerBg.color(mode))
                    .child(crate::icons::icon(
                        "alertTriangle",
                        10.0,
                        Token::Danger.color(mode),
                    ))
                    .test_support(),
            )
        });
        let mut tags = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(if crowded {
                2.
            } else if list {
                6.
            } else {
                4.
            }));
        if is_api_key(account) {
            tags = tags.child(
                div()
                    .id(format!("acct-credential-{}", account.id))
                    .tooltip(crate::chrome::tip(t(
                        self.locale,
                        "accountsPage.apiKeyBadgeTip",
                    )))
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(if list || compact { 17. } else { 18. }))
                    .px(px(if crowded {
                        2.
                    } else if list || compact {
                        5.
                    } else {
                        6.
                    }))
                    .rounded(px(999.))
                    .bg(rgba(0xffffff1a))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(mode))
                    .child("API key")
                    .test_support(),
            );
        }
        tags = tags.children(super::super::plan_badge::badge(
            account,
            mode,
            list || compact,
            !list,
            format!("acct-plan-{}", account.id),
        ));
        head = if list {
            head.child(tags).children(warning)
        } else {
            head.children(warning).child(tags.ml_auto())
        };
        if list {
            let mut identity = list::identity().child(head.test_support());
            if account.supports_check_in == Some(true) {
                identity = identity.child(self.checkin_section(account, cx));
            }
            card = card.child(identity);
        } else {
            card = card.child(head.test_support());
            if !compact && account.requires_reauth {
                card = card.child(self.reauth(account, mode, cx));
            }
        }
        let mut quota = if list {
            list::quota()
        } else {
            div().flex().flex_col().w_full().flex_1()
        };
        if (list || compact) && account.requires_reauth {
            quota = quota.child(self.reauth(account, mode, cx));
        } else {
            quota = quota.child(usage_section_view::usage_section(
                account,
                self.state.view_mode,
                self.locale,
                mode,
                self.state.row_busy(&account.id),
                masked,
                cx,
            ));
        }
        card = card.child(
            quota
                .id(format!("acct-quota-{}", account.id))
                .test_support(),
        );
        if list {
            card = card.child(self.subscription_column(account));
        } else {
            if account.supports_check_in == Some(true) {
                card = card.child(self.checkin_section(account, cx));
            }
        }
        let mut actions = div()
            .id(format!("acct-actions-{}", account.id))
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(4.0))
            .w_full();
        if list {
            actions = actions.w(px(list::ACTIONS)).flex_shrink_0();
        }
        if !list {
            let mut meta = div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(4.))
                .min_w(px(0.));
            meta = meta.children(self.subscription_meta(account, mode));
            actions = actions.child(meta);
        }
        actions = actions
            .pt(px(if list {
                0.
            } else if compact {
                2.
            } else {
                3.
            }))
            .children(self.card_actions(account, mode, list, cx));
        card = card.child(actions.test_support());
        if let Some(columns) = drag_columns {
            use crate::chrome::reorder::{List, draggable};
            let agent = account.agent.clone();
            let layout = if list {
                List::Accounts(agent.clone())
            } else {
                List::Grid(agent.clone(), columns)
            };
            return draggable(
                card,
                layout,
                format!("acct-grip-{}", account.id),
                (&account.id, title),
                self.mode,
                cx,
                move |this, from, to, cx| {
                    let visible = this.visible_rows();
                    let rows = this.sorted_rows("", AccountFilter::All);
                    this.state
                        .move_account(&agent, &rows, &visible, from, to, true);
                    this.commit_order(cx);
                },
            );
        }
        card.test_support().into_any_element()
    }

    fn reauth(&self, account: &AccountView, mode: ThemeMode, cx: &Context<Self>) -> AnyElement {
        let id = account.id.clone();
        usage_section_view::reauth_bar(
            account,
            self.locale,
            mode,
            false,
            self.state.row_busy(&id),
            cx.listener(move |page, _, _, cx| {
                cx.stop_propagation();
                page.run_reauth(&id, cx)
            }),
        )
        .into_any_element()
    }

    pub(super) fn checkin_section(
        &self,
        account: &AccountView,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = if self.state.view_mode == AccountViewMode::List {
            self.mode
        } else {
            usage_backdrop::CARD_MODE
        };
        let face = check_in_face(account.check_in.as_ref(), chrono::Utc::now().timestamp());
        let list = self.state.view_mode == AccountViewMode::List;
        let compact = self.state.view_mode != AccountViewMode::Grid;
        let busy = self.state.row_busy(&account.id);
        let (dot, tone) = match &face {
            CheckInFace::Done { .. } => (Token::Ok, Token::Fg),
            CheckInFace::Failed { .. } => (Token::Danger, Token::DangerFg),
            CheckInFace::None => (Token::FgFaint, Token::FgFaint),
            CheckInFace::Pending => (Token::Warn, Token::FgMuted),
        };
        let line = check_in_line(self.locale, &face);
        let mut status = div()
            .id(format!("acct-checkin-text-{}", account.id))
            .min_w(px(0.))
            .truncate()
            .text_size(px(if compact { 10. } else { 11. }))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tone.color(mode))
            .aria_label(line.clone());
        // Reserve the first glyph before truncating the remainder in a narrow
        // identity column. The check-in actions must not shrink.
        if list && let Some(first) = line.chars().next() {
            status = status
                .flex()
                .child(div().flex_shrink_0().child(first.to_string()))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .child(line[first.len_utf8()..].to_owned()),
                );
        } else {
            status = status.child(line.clone());
        }
        if let CheckInFace::Failed {
            message: Some(message),
        } = &face
            && !message.trim().is_empty()
        {
            status = status.tooltip(crate::chrome::tip(message.clone()));
        } else if list {
            status = status.tooltip(crate::chrome::tip(line));
        }
        let pill = |auto: Option<bool>| {
            let (key, slug) = if auto.is_some() {
                ("accountsPage.checkInAuto", "auto")
            } else {
                ("accountsPage.checkInAction", "press")
            };
            let id = account.id.clone();
            let label = t(self.locale, key);
            let button = div()
                .id(format!("acct-checkin-{slug}-{id}"))
                .role(if auto.is_some() {
                    Role::Switch
                } else {
                    Role::Button
                })
                .flex_shrink_0()
                .aria_label(label)
                .flex()
                .items_center()
                .gap(px(3.))
                .h(px(if compact { 18. } else { 20. }))
                .px(px(8.))
                .rounded_full()
                .border_1()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD);
            let button = match auto {
                None => button
                    .bg(Token::Accent.color(mode))
                    .border_color(Token::Accent.color(mode))
                    .text_color(Token::OnAccent.color(mode)),
                Some(true) => button
                    .aria_toggled(true.into())
                    .bg(Token::OkBg.color(mode))
                    .border_color(Token::OkBorder.color(mode))
                    .text_color(Token::Ok.color(mode))
                    .child(crate::icons::icon("check", 10., Token::Ok.color(mode))),
                Some(false) => button
                    .aria_toggled(false.into())
                    .bg(if list {
                        Token::Well.color(mode)
                    } else {
                        rgba(0x0709108f).into()
                    })
                    .border_color(if list {
                        Token::Border.color(mode)
                    } else {
                        rgba(0xffffff24).into()
                    })
                    .text_color(Token::FgMuted.color(mode)),
            };
            button
                .child(label)
                .when(busy, |b| b.opacity(0.48))
                .when(!busy, |b| {
                    b.cursor_pointer()
                        .hover(move |s| match auto {
                            None => s.bg(Token::AccentHover.color(mode)),
                            Some(true) => s.border_color(Token::Ok.color(mode)),
                            Some(false) => s
                                .bg(Token::PanelHover.color(mode))
                                .border_color(Token::Edge.color(mode)),
                        })
                        .on_click(cx.listener(move |page, _, _, cx| {
                            cx.stop_propagation();
                            if auto.is_some() {
                                page.run_set_auto_check_in(&id, cx);
                            } else {
                                page.run_check_in(&id, cx);
                            }
                        }))
                })
                .test_support()
        };
        let retry = matches!(face, CheckInFace::Pending | CheckInFace::Failed { .. });
        div()
            .id(format!("acct-checkin-{}", account.id))
            .line_height(px(if compact { 13. } else { 14. }))
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w(px(0.))
            .child(if matches!(face, CheckInFace::Failed { .. }) {
                crate::icons::icon("x", 11., dot.color(mode)).into_any_element()
            } else {
                div()
                    .size(px(6.))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(dot.color(mode))
                    .into_any_element()
            })
            .child(status.test_support())
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .flex_shrink_0()
                    .when(retry, |row| row.child(pill(None)))
                    .child(pill(Some(account.auto_check_in.unwrap_or(false)))),
            )
            .test_support()
    }
}
