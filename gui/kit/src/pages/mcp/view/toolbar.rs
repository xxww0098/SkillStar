use super::*;

impl McpPage {
    pub(super) fn tab_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = div()
            .id("mcp-tabs")
            .flex()
            .flex_row()
            .items_center()
            .h(px(crate::toolbar::BAR_H))
            .rounded(px(crate::toolbar::BAR_RADIUS))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode))
            .p(px(crate::toolbar::BAR_SLOT_PAD))
            .gap(px(crate::toolbar::BAR_SLOT_GAP));
        let tabs = [
            (McpTab::Managed, "mcp-tab-managed", "tabManaged"),
            (McpTab::Store, "mcp-tab-store", "tabStore"),
            (McpTab::Project, "mcp-tab-project", "tabProject"),
            (McpTab::Calls, "mcp-calls-tab", "tabCalls"),
        ];
        for (tab, id, key) in tabs {
            let active = self.state.tab == tab;
            bar = bar.child(
                crate::toolbar::mode_slot(id, active, self.mode)
                    .px(px(crate::toolbar::BAR_PAD_X))
                    .child(ms(self.locale, key))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_tab(tab, cx);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        bar.test_support()
    }

    pub(super) fn store_search_changed(&mut self, text: String, cx: &mut Context<Self>) {
        self.state.store_query = text;
        self.state.store_query_epoch += 1;
        // 搜索属于商店。切换页签不会取消，继续输入或切换联网状态才替换任务。
        self.store_delay = Some(cx.spawn(async move |page, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(
                    crate::pages::mcp::store_state::STORE_DEBOUNCE_MS,
                ))
                .await;
            // 页面销毁时不再发起请求。
            page.update(cx, |page, cx| {
                page.store_delay = None;
                crate::pages::mcp::actions::search_store(page, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_list_tab = matches!(self.state.tab, McpTab::Managed | McpTab::Store);
        let mut bar = div()
            .id("mcp-toolbar")
            .relative()
            .top(px(-1.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .min_h(px(crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .pl(px(0.0))
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .child(self.tab_bar(cx))
            .child(
                div()
                    .w(px(1.0))
                    .h(px(18.0))
                    .ml(px(4.0))
                    .mr(px(2.0))
                    .bg(Token::BorderSoft.color(self.mode)),
            );
        if self.state.tab == McpTab::Store {
            bar = bar.child(
                crate::chrome::field::field(
                    cx,
                    "mcp-store-search-input-editor",
                    &self.state.store_query,
                    ms(self.locale, "searchStore"),
                    Self::store_search_changed,
                )
                .toolbar_search("mcp-store-search-input", self.mode, self.locale)
                .test_support(),
            );
        } else if self.state.tab == McpTab::Managed {
            bar = bar.child(
                crate::chrome::field::field(
                    cx,
                    "mcp-search-input-editor",
                    &self.state.search,
                    ms(self.locale, "searchManaged"),
                    |page, text, _| page.state.search = text,
                )
                .toolbar_search("mcp-search-input", self.mode, self.locale)
                .relative()
                .left(px(5.))
                .test_support(),
            );
        }
        if on_list_tab {
            bar = bar.child(crate::caption::drag_space());
            bar = bar
                .child(crate::chrome::focus::dropdown(
                    "mcp-btn-more-focus",
                    crate::toolbar::keyboard_target(div().id("mcp-btn-more"), self.mode)
                        .role(Role::Button)
                        .aria_expanded(self.state.more_open)
                        .aria_label(ms(self.locale, "btnMore"))
                        .tooltip(crate::chrome::tip(ms(self.locale, "btnMore")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(32.0))
                        .rounded(px(crate::toolbar::BAR_RADIUS))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Input.color(self.mode))
                        .child(crate::icons::icon(
                            "ellipsis",
                            14.0,
                            Token::FgMuted.color(self.mode),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.more_open = !this.state.more_open;
                            cx.notify();
                        }))
                        .test_support(),
                    self.state.more_open.then(|| self.more_menu(cx)),
                    true,
                    window,
                    cx,
                    |page: &mut McpPage| page.state.more_open = false,
                ))
                .child(
                    crate::toolbar::keyboard_target(div().id("mcp-btn-new"), self.mode)
                        .role(Role::Button)
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(crate::toolbar::BAR_RADIUS))
                        .border_1()
                        .border_color(Token::Accent.color(self.mode))
                        .bg(Token::Accent.color(self.mode))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::OnAccent.color(self.mode))
                        .child(crate::icons::icon(
                            "plus",
                            14.0,
                            Token::OnAccent.color(self.mode),
                        ))
                        .child(ms(self.locale, "btnNew"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            crate::pages::mcp::actions::open_new_server_editor(this);
                            cx.notify();
                        }))
                        .test_support(),
                );
        }
        if self.state.tab == McpTab::Calls {
            let mode = self.mode;
            let icon = |id: &'static str, glyph: &'static str, key: &str| {
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(crate::toolbar::BAR_H))
                    .rounded(px(crate::toolbar::BAR_RADIUS))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .role(Role::Button)
                    .aria_label(ms(self.locale, key))
                    .tooltip(crate::chrome::tip(ms(self.locale, key)))
                    .child(
                        if id == "mcp-calls-refresh"
                            && self.state.calls.activity_loading
                            && self.page_active
                        {
                            crate::icons::spin(
                                "mcp-calls-refresh-spin".into(),
                                glyph,
                                14.,
                                Token::FgMuted.color(mode),
                                cx,
                            )
                        } else {
                            crate::icons::icon(glyph, 14., Token::FgMuted.color(mode))
                        },
                    )
            };
            bar = bar
                .child(crate::caption::drag_space())
                .child(
                    icon("mcp-calls-refresh", "refresh", "callsRefresh")
                        .when(!self.state.calls.activity_loading, |b| {
                            crate::toolbar::keyboard_target(b, mode)
                        })
                        .when(self.state.calls.activity_loading, |s| s.opacity(0.5))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.state.calls.activity_loading {
                                crate::pages::mcp::actions::refresh_calls(this, cx);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                )
                .child(
                    icon("mcp-calls-clear", "trash", "callsClear")
                        .when(!self.state.calls.clearing, |b| {
                            crate::toolbar::keyboard_target(b, mode)
                        })
                        .when(self.state.calls.clearing, |s| s.opacity(0.5))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.state.calls.clearing {
                                return;
                            }
                            let locale = this.locale;
                            crate::dialog::Confirm {
                                title: ms(locale, "callsClearConfirmTitle"),
                                body: ms(locale, "callsClearConfirmBody"),
                                ok: ms(locale, "callsClearConfirmOk"),
                            }
                            .open(
                                locale,
                                this.mode,
                                window,
                                cx,
                                move |page, cx| {
                                    crate::pages::mcp::actions::clear_calls(page, cx);
                                },
                            );
                            cx.notify();
                        }))
                        .test_support(),
                );
        }
        bar.test_support()
    }

    fn more_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::pages::mcp::actions;
        let mode = self.mode;
        let mut items = vec![("mcp-btn-sync", "refreshCw", "btnSync")];
        if self.state.tab == McpTab::Managed {
            items.extend([
                ("mcp-btn-probe-all", "activity", "libraryProbeAll"),
                (
                    "mcp-sort-toggle",
                    "arrowUpDown",
                    if self.state.sort_order == SortOrder::Asc {
                        "sortAsc"
                    } else {
                        "sortDesc"
                    },
                ),
                (
                    "mcp-select-toggle",
                    "check",
                    if self.state.selection_mode {
                        "cancelSelectBtn"
                    } else {
                        "selectBtn"
                    },
                ),
            ]);
        }
        items.push(("mcp-btn-backups", "rotateCcw", "btnBackups"));
        div()
            .id("mcp-more-menu")
            .flex()
            .flex_col()
            .w(px(192.))
            .p(px(5.))
            .rounded(px(12.))
            .bg(Token::Card.color(mode))
            .border_1()
            .border_color(Token::Border.color(mode))
            .children(items.into_iter().map(|(id, icon, label)| {
                crate::toolbar::keyboard_target(div().id(id), mode)
                    .role(Role::MenuItem)
                    .aria_label(ms(self.locale, label))
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(7.))
                    .text_size(px(11.))
                    .hover(move |s| s.bg(Token::CardHover.color(mode)))
                    .child(crate::icons::icon(icon, 14., Token::FgMuted.color(mode)))
                    .child(ms(self.locale, label))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.state.more_open = false;
                        match id {
                            "mcp-btn-sync" => actions::sync_all(page),
                            "mcp-btn-probe-all" => actions::probe_all(page, cx),
                            "mcp-btn-backups" => actions::open_backups(page),
                            "mcp-sort-toggle" => {
                                page.state.sort_order = match page.state.sort_order {
                                    SortOrder::Asc => SortOrder::Desc,
                                    SortOrder::Desc => SortOrder::Asc,
                                }
                            }
                            "mcp-select-toggle" => {
                                page.state.selection_mode = !page.state.selection_mode;
                                if !page.state.selection_mode {
                                    page.state.selected_names.clear();
                                }
                            }
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .test_support()
            }))
            .test_support()
            .into_any_element()
    }
}
