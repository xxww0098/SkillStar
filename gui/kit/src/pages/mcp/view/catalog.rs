use super::*;

impl McpPage {
    fn status_summary(&self, visible: usize, cx: &Context<Self>) -> AnyElement {
        let mode = self.mode;
        let total = self.state.servers.len();
        let number = if total == visible {
            total.to_string()
        } else {
            format!("{visible} / {total}")
        };
        let mut bar = div()
            .id("mcp-status-summary")
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(34.))
            .pt(px(6.))
            .px(px(crate::layout::PAGE_PAD))
            .flex_shrink_0()
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Token::FgMuted.color(mode))
            .child(format!("{} {}", number, ms(self.locale, "countSuffix")))
            .when(!self.state.probing.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .items_center()
                        .text_size(px(10.))
                        .text_color(Token::AccentFg.color(mode))
                        .child(crate::icons::spin(
                            "mcp-checking".into(),
                            "loader",
                            12.,
                            Token::AccentFg.color(mode),
                            cx,
                        ))
                        .child(ms(self.locale, "probingShort")),
                )
            })
            .child(div().flex_1());
        if paused_count(&self.state.servers) > 0 {
            let mut switches = div().flex().gap(px(4.)).items_center();
            for (filter, label) in [
                (StatusFilter::All, "statusFilterAll"),
                (StatusFilter::Active, "statusFilterActive"),
                (StatusFilter::Paused, "statusFilterPaused"),
            ] {
                let selected = self.state.status_filter == filter;
                switches = switches.child(
                    div()
                        .id(format!("mcp-status-filter-{}", filter.as_str()))
                        .role(Role::Tab)
                        .aria_selected(selected)
                        .h(px(24.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .text_size(px(10.))
                        .rounded(px(999.))
                        .border_1()
                        .when(selected, |el| {
                            el.bg(Token::AccentSoft.color(mode))
                                .border_color(Token::AccentSoftEdge.color(mode))
                                .text_color(Token::AccentFg.color(mode))
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!selected, |el| {
                            el.border_color(transparent_black())
                                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                        })
                        .cursor_pointer()
                        .child(ms(self.locale, label))
                        .on_click(cx.listener(move |page, _, _, cx| {
                            page.state.status_filter = filter;
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            bar = bar.child(switches);
        }
        bar.test_support().into_any_element()
    }

    pub(super) fn library(&self, cx: &mut Context<Self>) -> AnyElement {
        let list = self.state.visible_server_indices();
        let batch_bar = self.state.selection_mode.then(|| self.batch_bar(&list, cx));
        let mut root = div()
            .id("mcp-scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.));
        if !self.state.warnings.is_empty() || !self.state.found.is_empty() {
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(crate::layout::PAGE_PAD))
                    .pt(px(10.))
                    .when(!self.state.warnings.is_empty(), |el| {
                        el.child(self.warning_strip(cx))
                    })
                    .when(!self.state.found.is_empty(), |el| {
                        el.child(self.found_strip(cx))
                    }),
            );
        }
        if !self.state.servers.is_empty() {
            root = root.child(self.status_summary(list.len(), cx));
        }
        if list.is_empty() {
            root = root.child(self.library_placeholder(cx));
        } else {
            let quick = crate::pages::mcp::state_filters::quick_agents(
                &self.state.agents,
                &self.state.servers,
            );
            let rows = uniform_list(
                "mcp-library-rows",
                list.len(),
                cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|i| {
                            let server = page.state.servers.get(*list.get(i)?)?;
                            Some(
                                div()
                                    .w_full()
                                    .h(px(78.))
                                    .px(px(crate::layout::PAGE_PAD))
                                    .child(page.server_row(server, &quick, cx)),
                            )
                        })
                        .collect()
                }),
            )
            .pt(px(6.))
            .pb(px(if self.state.selection_mode { 66. } else { 10. }))
            .size_full();
            root = root.child(
                div()
                    .id("mcp-library-list")
                    .flex_1()
                    .min_h(px(0.))
                    .child(rows)
                    .test_support(),
            );
        }
        root = root.children(batch_bar);
        root.test_support().into_any_element()
    }
    fn library_placeholder(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.state.loading && self.state.servers.is_empty() {
            let mut skeleton = div()
                .id("mcp-library-skeleton")
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(crate::layout::PAGE_PAD))
                .pt(px(6.0))
                .pb(px(20.0))
                .w_full();
            for index in 0..5 {
                skeleton = skeleton.child(
                    div()
                        .id(format!("mcp-skel-{index}"))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w_full()
                        .h(px(68.0))
                        .px(px(14.0))
                        .rounded(px(14.0))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Card.color(self.mode))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(format!("mcp-skel-{index}-icon"))
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded(px(10.0))
                                .bg(Token::Well.color(self.mode))
                                .flex_shrink_0()
                                .test_support(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(format!("mcp-skel-{index}-name"))
                                        .w(px(crate::layout::CARD_ROW_W * 0.32))
                                        .h(px(14.0))
                                        .rounded(px(6.0))
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id(format!("mcp-skel-{index}-cmd"))
                                        .w(px(crate::layout::CARD_ROW_W * 0.58))
                                        .h(px(12.0))
                                        .rounded(px(5.0))
                                        .opacity(0.5)
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                ),
                        )
                        .child(
                            div()
                                .id(format!("mcp-skel-{index}-switch"))
                                .w(px(38.0))
                                .h(px(22.0))
                                .rounded(px(11.0))
                                .opacity(0.5)
                                .bg(Token::Well.color(self.mode))
                                .flex_shrink_0()
                                .test_support(),
                        )
                        .test_support(),
                );
            }
            return skeleton.test_support().into_any_element();
        }
        if !self.state.servers.is_empty() {
            return div()
                .id("mcp-no-match")
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.))
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(Token::FgMuted.color(self.mode))
                .child(crate::icons::icon(
                    "search",
                    20.,
                    Token::FgFaint.color(self.mode),
                ))
                .child(ms(self.locale, "noMatchTitle"))
                .test_support()
                .into_any_element();
        }
        div()
            .id("mcp-empty-state")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .flex_1()
            .gap(px(10.0))
            .px(px(24.0))
            .pb(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .relative()
                    .top(px(6.0))
                    .w(px(52.0))
                    .h(px(52.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .bg(Token::Well.color(self.mode))
                    .child(crate::icons::icon(
                        "server",
                        22.0,
                        Token::FgMuted.color(self.mode),
                    )),
            )
            .child(
                div()
                    .id("mcp-empty-title")
                    .relative()
                    .top(px(3.0))
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ms(self.locale, "emptyManagedTitle"))
                    .test_support(),
            )
            .child(
                div()
                    .id("mcp-empty-body")
                    .relative()
                    .top(px(0.5))
                    .text_size(px(11.0))
                    .line_height(px(18.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .max_w(px(420.0))
                    .child(ms(self.locale, "emptyManagedBody"))
                    .test_support(),
            )
            .child(
                div()
                    .id("mcp-empty-actions")
                    .flex()
                    .gap(px(8.0))
                    .mt(px(4.0))
                    .child(
                        div()
                            .id("mcp-empty-store")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(Token::Accent.color(self.mode))
                            .bg(Token::Accent.color(self.mode))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::OnAccent.color(self.mode))
                            .child(crate::icons::icon(
                                "store",
                                14.0,
                                Token::OnAccent.color(self.mode),
                            ))
                            .child(ms(self.locale, "emptyStoreBtn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.select_tab(McpTab::Store, cx);
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("mcp-empty-new")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .bg(Token::Well.color(self.mode))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Token::Fg.color(self.mode))
                            .child(crate::icons::icon(
                                "plus",
                                14.0,
                                Token::FgMuted.color(self.mode),
                            ))
                            .child(ms(self.locale, "emptyAddBtn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::open_new_server_editor(this);
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .test_support(),
            )
            .test_support()
            .into_any_element()
    }

    pub(super) fn store_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut root = div()
            .id("mcp-store-view")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_hidden();
        root = root
            .child(self.store_filters(cx))
            .child(self.state.store_width.measure(false, 0., cx));
        if self.state.store_loading && self.state.store_items.is_empty() {
            if self.store_delay.is_some() {
                return root.test_support().into_any_element();
            }
            let mut skeleton = div()
                .id("mcp-store-skeletons")
                .flex()
                .flex_wrap()
                .gap(px(crate::layout::CARD_GAP))
                .w_full()
                .pt(px(4.0))
                .pb(px(20.0));
            for index in 0..6 {
                skeleton = skeleton.child(
                    div()
                        .id(format!("mcp-store-skel-{index}"))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .w(self.state.store_width.card(false))
                        .h(px(store::CARD_HEIGHT))
                        .rounded(px(16.0))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Card.color(self.mode))
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .p(px(14.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .id(format!("mcp-store-skel-{index}-avatar"))
                                                .w(px(34.0))
                                                .h(px(34.0))
                                                .rounded(px(9.0))
                                                .bg(Token::Well.color(self.mode))
                                                .flex_shrink_0()
                                                .test_support(),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .flex_1()
                                                .gap(px(5.0))
                                                .child(
                                                    div()
                                                        .id(format!("mcp-store-skel-{index}-title"))
                                                        .w(px(crate::layout::SKILL_CARD_W * 0.58))
                                                        .h(px(14.0))
                                                        .rounded(px(5.0))
                                                        .bg(Token::Well.color(self.mode))
                                                        .test_support(),
                                                )
                                                .child(
                                                    div()
                                                        .id(format!("mcp-store-skel-{index}-pub"))
                                                        .w(px(crate::layout::SKILL_CARD_W * 0.36))
                                                        .h(px(11.0))
                                                        .rounded(px(4.0))
                                                        .opacity(0.5)
                                                        .bg(Token::Well.color(self.mode))
                                                        .test_support(),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .id(format!("mcp-store-skel-{index}-d1"))
                                                .w(px(crate::layout::SKILL_CARD_W * 0.92))
                                                .h(px(12.0))
                                                .rounded(px(4.0))
                                                .opacity(0.5)
                                                .bg(Token::Well.color(self.mode))
                                                .test_support(),
                                        )
                                        .child(
                                            div()
                                                .id(format!("mcp-store-skel-{index}-d2"))
                                                .w(px(crate::layout::SKILL_CARD_W * 0.68))
                                                .h(px(12.0))
                                                .rounded(px(4.0))
                                                .opacity(0.5)
                                                .bg(Token::Well.color(self.mode))
                                                .test_support(),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .h(px(38.0))
                                .px(px(14.0))
                                .border_t_1()
                                .border_color(Token::BorderSoft.color(self.mode))
                                .bg(Token::Well.color(self.mode))
                                .child(
                                    div()
                                        .id(format!("mcp-store-skel-{index}-meta"))
                                        .w(px(88.0))
                                        .h(px(12.0))
                                        .rounded(px(4.0))
                                        .opacity(0.5)
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id(format!("mcp-store-skel-{index}-cta"))
                                        .w(px(64.0))
                                        .h(px(26.0))
                                        .rounded(px(7.0))
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                ),
                        )
                        .test_support(),
                );
            }
            return root
                .child(skeleton.test_support())
                .test_support()
                .into_any_element();
        }
        let items: Vec<_> = self
            .state
            .store_items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| self.state.store_filter.matches(item).then_some(index))
            .collect();
        if items.is_empty() {
            let mut empty = div()
                .id("mcp-store-empty")
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .text_size(px(12.))
                .text_color(Token::FgMuted.color(self.mode))
                .child(
                    div()
                        .flex()
                        .size(px(52.))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Well.color(self.mode))
                        .child(crate::icons::icon(
                            "store",
                            20.,
                            Token::FgMuted.color(self.mode),
                        )),
                )
                .child(ms(self.locale, "storeEmpty"));
            if !self.state.store_online {
                empty = empty.child(
                    div()
                        .id("mcp-store-try-online")
                        .cursor_pointer()
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .h(px(32.0))
                        .px(px(14.0))
                        .rounded(px(8.0))
                        .bg(Token::Accent.color(self.mode))
                        .text_size(px(11.0))
                        .text_color(Token::OnAccent.color(self.mode))
                        .child(crate::icons::icon(
                            "globe",
                            13.0,
                            Token::OnAccent.color(self.mode),
                        ))
                        .child(ms(self.locale, "storeTryOnlineBtn"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::pages::mcp::actions::set_store_online(this, true, cx);
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            return root
                .child(empty.test_support())
                .test_support()
                .into_any_element();
        }
        let columns = self.state.store_width.columns(false);
        let gap = crate::layout::CARD_GAP;
        let rows = uniform_list(
            "mcp-scroll",
            items.len().div_ceil(columns),
            cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|row| {
                        let indices = items.chunks(columns).nth(row)?;
                        Some(
                            div()
                                .flex()
                                .w_full()
                                .items_start()
                                .gap(px(gap))
                                .h(px(store::CARD_HEIGHT + gap))
                                .children(indices.iter().filter_map(|&index| {
                                    page.state
                                        .store_items
                                        .get(index)
                                        .map(|item| page.store_card(item, cx))
                                })),
                        )
                    })
                    .collect()
            }),
        )
        .pt(px(4.))
        .pb(px(20.))
        .size_full();
        let cards = div()
            .id("mcp-store-grid")
            .min_h(px(0.))
            .flex_1()
            .child(rows)
            .test_support();
        root.child(cards).test_support().into_any_element()
    }
}
