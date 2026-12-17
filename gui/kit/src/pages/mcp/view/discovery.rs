use super::*;

impl McpPage {
    pub(super) fn warnings_retry(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("mcp-warnings-retry")
            .role(Role::Button)
            .flex_shrink_0()
            .cursor_pointer()
            .font_weight(FontWeight::MEDIUM)
            .hover({
                let bg = Token::PanelHover.color(self.mode);
                move |s| s.bg(bg)
            })
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(Token::WarnBorder.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .text_size(px(10.0))
            .text_color(Token::Warn.color(self.mode))
            .child(ms(self.locale, "warningsRetrySync"))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                crate::pages::mcp::actions::sync_all(this);
                cx.notify();
            }))
            .test_support()
    }

    pub(super) fn warning_strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let warnings = &self.state.warnings;
        if warnings.is_empty() {
            return div().into_any_element();
        }
        let m = self.mode;
        let warn = Token::Warn.color(m);
        let (bg, border) = if m.is_light() {
            (Token::WarnBg.color(m), Token::WarnBorder.color(m))
        } else {
            (warn.opacity(0.08), warn.opacity(0.28))
        };
        if warnings.len() == 1 {
            let warning = &warnings[0];
            return div()
                .id("mcp-warnings-banner")
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(border)
                .bg(bg)
                .child(crate::icons::icon(
                    "alertTriangle",
                    14.0,
                    Token::Warn.color(self.mode),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .line_height(px(18.))
                        .text_color(Token::Warn.color(self.mode))
                        .child(format!(
                            "{} · [{}] {}",
                            ms(self.locale, "warningsTitle"),
                            warning.agent_id,
                            warning.message
                        )),
                )
                .child(self.warnings_retry(cx))
                .test_support()
                .into_any_element();
        }
        let mut group = div()
            .id("mcp-warnings-banner")
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(12.0))
            .border_1()
            .border_color(border)
            .bg(bg)
            .overflow_hidden()
            .child(
                div()
                    .id("mcp-warnings-toggle")
                    .role(Role::Button)
                    .aria_expanded(self.state.warnings_expanded)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(36.0))
                    .px(px(12.0))
                    .child(crate::icons::icon(
                        "alertTriangle",
                        14.0,
                        Token::Warn.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Warn.color(self.mode))
                            .child(ms(self.locale, "warningsTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(Token::Warn.color(self.mode))
                            .font_family(component::Theme::global(cx).mono_font_family.clone())
                            .child(warnings.len().to_string()),
                    )
                    .child(div().flex_1())
                    .child(self.warnings_retry(cx))
                    .child(crate::icons::icon(
                        if self.state.warnings_expanded {
                            "chevronUp"
                        } else {
                            "chevronDown"
                        },
                        12.0,
                        Token::Warn.color(self.mode),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.warnings_expanded = !this.state.warnings_expanded;
                        cx.notify();
                    }))
                    .test_support(),
            );
        if self.state.warnings_expanded {
            let mut list = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(12.0))
                .pt(px(4.0))
                .pb(px(8.0))
                .border_t_1()
                .border_color(border);
            for warning in warnings {
                list = list.child(
                    div()
                        .text_size(px(10.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .line_height(px(16.))
                        .line_clamp(2)
                        .child(format!("[{}] {}", warning.agent_id, warning.message)),
                );
            }
            group = group.child(list);
        }
        group.test_support().into_any_element()
    }

    pub(super) fn found_strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let items = filtered_found(&self.state.found, &self.state.search);
        let mut names: Vec<String> = Vec::new();
        for item in &items {
            if !names.contains(&item.agent_name) {
                names.push(item.agent_name.clone());
            }
        }
        let suffix = if items.is_empty() {
            ms(self.locale, "foundEmptyHint").to_string()
        } else if names.is_empty() {
            ms(self.locale, "discoveryLosslessHint").to_string()
        } else {
            let listed = names
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            let more = if names.len() > 2 {
                format!("{}{}", ms(self.locale, "foundMoreAgents"), names.len() - 2)
            } else {
                String::new()
            };
            format!(
                "{} {}{} · {}",
                ms(self.locale, "foundAgentsPrefix"),
                listed,
                more,
                ms(self.locale, "discoveryLosslessHint")
            )
        };
        let mut banner = div()
            .id("mcp-found-banner")
            .flex()
            .flex_col()
            .w_full()
            .mt(px(-6.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Token::AccentSoftEdge.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(40.0))
                    .pl(px(12.0))
                    .pr(px(10.0))
                    .child(crate::icons::icon(
                        "scan",
                        14.0,
                        Token::Accent.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "foundLabel")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(20.0))
                            .min_w(px(20.0))
                            .px(px(6.0))
                            .rounded(px(6.0))
                            .bg(Token::AccentSoft.color(self.mode))
                            .text_size(px(10.0))
                            .text_color(Token::AccentFg.color(self.mode))
                            .child(items.len().to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(suffix),
                    )
                    .when(items.len() > 1, |this| {
                        this.child(
                            div()
                                .id("mcp-adopt-all")
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(Token::Accent.color(self.mode))
                                .text_size(px(10.0))
                                .text_color(Token::OnAccent.color(self.mode))
                                .child(ms(self.locale, "adoptAllBtn"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::pages::mcp::actions::adopt_all_found(this);
                                    cx.notify();
                                }))
                                .test_support(),
                        )
                    })
                    .child(
                        div()
                            .id("mcp-found-toggle")
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .h(px(26.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .bg(Token::Well.color(self.mode))
                            .text_size(px(10.0))
                            .text_color(Token::Fg.color(self.mode))
                            .child(if self.state.found_open {
                                ms(self.locale, "foundCollapse")
                            } else {
                                ms(self.locale, "foundExpand")
                            })
                            .child(crate::icons::icon(
                                if self.state.found_open {
                                    "chevronDown"
                                } else {
                                    "chevronRight"
                                },
                                11.0,
                                Token::FgMuted.color(self.mode),
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.found_open_chosen = true;
                                this.state.found_open = !this.state.found_open;
                                cx.notify();
                            }))
                            .test_support(),
                    ),
            );
        if self.state.found_open {
            if items.is_empty() {
                banner = banner.child(
                    div()
                        .border_t_1()
                        .border_color(Token::BorderSoft.color(self.mode))
                        .px(px(12.0))
                        .py(px(8.0))
                        .text_size(px(10.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(ms(self.locale, "foundEmptyHint")),
                );
            } else {
                let mut rows = div()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(self.mode))
                    .p(px(4.0));
                for found in &items {
                    let slug = format!("{}-{}", found.agent_id, found.server.name);
                    let adopt_agent = found.agent_id.clone();
                    let adopt_name = found.server.name.clone();
                    let drop_agent = found.agent_id.clone();
                    let drop_name = found.server.name.clone();
                    rows = rows.child(
                        div()
                            .id(format!("mcp-found-{slug}"))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .h(px(36.0))
                            .pl(px(8.0))
                            .pr(px(4.0))
                            .rounded(px(8.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Token::Fg.color(self.mode))
                                    .child(found.server.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(Token::FgMuted.color(self.mode))
                                    .child(format!(
                                        "{} · {}",
                                        found.agent_name,
                                        found.server.transport.as_str().to_uppercase()
                                    )),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id(format!("mcp-adopt-{slug}"))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(Token::Accent.color(self.mode))
                                    .text_size(px(10.0))
                                    .text_color(Token::OnAccent.color(self.mode))
                                    .child(ms(self.locale, "adoptBtn"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        crate::pages::mcp::actions::adopt_found_server(
                                            this,
                                            &adopt_agent,
                                            &adopt_name,
                                        );
                                        cx.notify();
                                    }))
                                    .test_support(),
                            )
                            .child(
                                div()
                                    .id(format!("mcp-drop-found-{slug}"))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .border_1()
                                    .border_color(Token::Border.color(self.mode))
                                    .text_size(px(10.0))
                                    .text_color(Token::FgMuted.color(self.mode))
                                    .child(ms(self.locale, "dropFoundBtn"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        crate::pages::mcp::actions::drop_found_server(
                                            this,
                                            &drop_agent,
                                            &drop_name,
                                        );
                                        cx.notify();
                                    }))
                                    .test_support(),
                            )
                            .test_support(),
                    );
                }
                banner = banner.child(rows);
            }
        }
        banner.test_support().into_any_element()
    }

    pub(super) fn batch_bar(&self, visible: &[usize], cx: &mut Context<Self>) -> AnyElement {
        let count = self.state.selected_names.len();
        let mode = self.mode;
        let all = !visible.is_empty()
            && visible.iter().all(|&i| {
                self.state
                    .selected_names
                    .contains(&self.state.servers[i].name)
            });
        let divider = || {
            div()
                .h(px(16.))
                .w(px(1.))
                .mx(px(2.))
                .bg(Token::BorderSoft.color(mode))
        };
        let mut bar = div()
            .id("mcp-batch-pill")
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .flex_wrap()
            .max_w_full()
            .pl(px(6.))
            .pr(px(8.))
            .py(px(6.))
            .rounded(px(999.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
            .text_size(px(11.))
            .line_height(px(14.))
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.))
                    .py(px(3.))
                    .rounded(px(999.))
                    .bg(Token::Accent.color(mode))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::OnAccent.color(mode))
                    .child(format!(
                        "{} {}",
                        ms(self.locale, "batchSelectedCount"),
                        count
                    )),
            );
        for (id, key) in [
            ("mcp-batch-select-all", "batchSelectAll"),
            ("mcp-batch-clear", "batchClear"),
            ("mcp-batch-enable", "batchEnable"),
            ("mcp-batch-pause", "batchPause"),
            ("mcp-batch-delete", "batchDelete"),
        ] {
            let enabled = id == "mcp-batch-select-all" || count > 0;
            let danger = id == "mcp-batch-delete";
            if id == "mcp-batch-enable" {
                bar = bar.child(divider());
            }
            bar = bar.child(
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(ms(self.locale, key))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .h(px(26.))
                    .px(px(9.))
                    .rounded(px(999.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if danger { Token::DangerFg } else { Token::Fg }.color(mode))
                    .when(enabled, |el| {
                        el.cursor_pointer().hover(move |s| {
                            s.bg(if danger {
                                Token::DangerBg
                            } else {
                                Token::PanelHover
                            }
                            .color(mode))
                        })
                    })
                    .when(!enabled, |el| el.opacity(0.45).cursor_default())
                    .when(id == "mcp-batch-select-all", |el| {
                        el.child(crate::icons::icon(
                            if all { "squareCheck" } else { "square" },
                            12.,
                            Token::FgMuted.color(mode),
                        ))
                    })
                    .when(danger, |el| {
                        el.child(crate::icons::icon(
                            "trash",
                            12.,
                            Token::DangerFg.color(mode),
                        ))
                    })
                    .child(ms(self.locale, key))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !enabled {
                            return;
                        }
                        match id {
                            "mcp-batch-select-all" => {
                                this.state.selected_names = this
                                    .state
                                    .visible_server_indices()
                                    .into_iter()
                                    .map(|i| this.state.servers[i].name.clone())
                                    .collect();
                            }
                            "mcp-batch-clear" => this.state.selected_names.clear(),
                            "mcp-batch-enable" => {
                                crate::pages::mcp::actions::batch_set_paused(this, false);
                            }
                            "mcp-batch-pause" => {
                                crate::pages::mcp::actions::batch_set_paused(this, true);
                            }
                            "mcp-batch-delete" => {
                                let names = this.state.selected_names.clone();
                                let locale = this.locale;
                                crate::dialog::Confirm {
                                    title: ms(locale, "batchDeleteConfirmTitle"),
                                    body: ms(locale, "batchDeleteConfirmBody"),
                                    ok: ms(locale, "batchDeleteConfirmOk"),
                                }
                                .open(
                                    locale,
                                    this.mode,
                                    window,
                                    cx,
                                    move |page, _| {
                                        if names != page.state.selected_names {
                                            return;
                                        }
                                        crate::pages::mcp::actions::batch_remove_selected(page);
                                    },
                                );
                            }
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        bar = bar.child(divider()).child(
            div()
                .id("mcp-batch-done")
                .role(Role::Button)
                .aria_label(ms(self.locale, "batchDoneBtn"))
                .cursor_pointer()
                .tooltip(crate::chrome::tip(ms(self.locale, "batchDoneBtn")))
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(999.0))
                .child(crate::icons::icon(
                    "x",
                    13.0,
                    Token::FgMuted.color(self.mode),
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.selection_mode = false;
                    this.state.selected_names.clear();
                    cx.notify();
                }))
                .test_support(),
        );
        let pill = bar.test_support();
        let pill = if cx.reduce_motion() {
            pill.into_any_element()
        } else {
            use crate::motion::{DURATION_SM, DURATION_SM_OUT};
            pill.with_animation(
                "mcp-batch-entrance",
                Animation::new(std::time::Duration::from_millis(DURATION_SM.into())),
                |el, time| {
                    let fade = (time * DURATION_SM as f32 / DURATION_SM_OUT as f32).min(1.);
                    el.relative()
                        .top(px(14. * (1. - time).powi(3)))
                        .opacity(fade)
                },
            )
            .into_any_element()
        };
        div()
            .id("mcp-batch-bar")
            .absolute()
            .bottom(px(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(pill)
            .test_support()
            .into_any_element()
    }
}
