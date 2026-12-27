use super::*;

impl MarketplacePage {
    pub(super) fn tabs(&self, cx: &Cx<Self>) -> impl IntoElement {
        let theme = mode();
        let mut tabs = view()
            .test_id("mk-tabs")
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme));
        for tab in MARKET_TAB_IDS {
            let active = self.state.tab == tab;
            tabs = tabs.child(
                crate::toolbar::mode_slot(&format!("mk-tab-{}", tab.as_str()), active, theme)
                    .px(px(crate::toolbar::BAR_PAD_X))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        if page.state.select_tab(tab) {
                            page.board_scroll.reset();
                            page.reload_from_local(cx);
                        }
                        cx.notify();
                    }))
                    .child(text(mt(self.locale, tab_label_key(tab)))),
            );
        }
        tabs
    }

    pub(super) fn sort_segmented(&self, cx: &Cx<Self>) -> impl IntoElement {
        let theme = mode();
        view()
            .test_id("mk-sort")
            .relative()
            .left(px(2.0))
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme))
            .child(
                crate::toolbar::mode_slot(
                    "mk-sort-stars",
                    self.state.sort == MarketSort::Stars,
                    theme,
                )
                .px(px(crate::toolbar::BAR_PAD_X))
                .on_press(cx.listener(|page, _cx, _event: &PressEvent| {
                    page.state.set_sort(MarketSort::Stars);
                }))
                .child(text(mt(self.locale, "toolbar.stars"))),
            )
            .child(
                crate::toolbar::mode_slot(
                    "mk-sort-updated",
                    self.state.sort == MarketSort::Updated,
                    theme,
                )
                .px(px(crate::toolbar::BAR_PAD_X))
                .on_press(cx.listener(|page, _cx, _event: &PressEvent| {
                    page.state.set_sort(MarketSort::Updated);
                }))
                .child(text(mt(self.locale, "toolbar.updated"))),
            )
    }

    pub(super) fn view_switcher(&self, cx: &Cx<Self>) -> impl IntoElement {
        let theme = mode();
        view()
            .test_id("mk-view-switcher")
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme))
            .child(
                crate::toolbar::view_slot(
                    "mk-view-grid",
                    "layoutGrid",
                    mt(self.locale, "toolbar.viewGrid"),
                    !self.state.view_list,
                    theme,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if page.state.view_list {
                        page.board_scroll.reset();
                        page.state.view_list = false;
                    }
                    cx.notify();
                })),
            )
            .child(
                crate::toolbar::view_slot(
                    "mk-view-list",
                    "list",
                    mt(self.locale, "toolbar.viewList"),
                    self.state.view_list,
                    theme,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    if !page.state.view_list {
                        page.board_scroll.reset();
                        page.state.view_list = true;
                    }
                    cx.notify();
                })),
            )
    }

    pub(super) fn search_changed(&mut self, text: String, cx: &Cx<Self>) {
        let Some(epoch) = self.state.on_search_input(&text) else {
            return;
        };
        if text.trim().is_empty() {
            self.board_scroll.reset();
            self.reload_from_local(cx);
            return;
        }
        cx.spawn_with(|cx| async move {
            timer(std::time::Duration::from_millis(
                crate::pages::marketplace::read_side::SEARCH_DEBOUNCE_MS,
            ))
            .await;
            // 关闭窗口或切换查询后，旧搜索不再写回。
            cx.with(|page, cx| {
                if page.state.load_epoch == epoch {
                    page.reload_from_local(cx);
                    cx.notify();
                }
            });
        });
    }

    pub(super) fn page_bar(
        page: &mut MarketplacePage,
        cx: &Cx<MarketplacePage>,
        focus_search: bool,
    ) -> AnyElement {
        let theme = mode();
        let locale = page.locale;
        let count = page.state.skills.len().to_string();
        let count_text = mtf(locale, "marketplace.skillsCount", &[("count", count.as_str())]);
        // 刷新中不把「正在刷新快照」画进状态条（refresh 按钮的转圈已经在说了）。
        let status_text = snapshot_label(locale, page.state.snapshot_status, false);
        let refresh_hint = mt(locale, "common.refresh");
        let refreshing = page.state.refreshing;
        // 顶栏是窗口的拖动区（里面的输入框和按钮照常响应），和别的页的
        // [`crate::toolbar::page_bar`] 一样。它窄了会折行，所以量到多高写进 `bar_height`：
        // 壳的通知带和浮层照它让位（变了才重画）。
        let mut bar = view()
            .test_id("mk-toolbar")
            .window_drag(true)
            .on_layout(cx.listener(move |page, cx, bounds: &Bounds<Points>| {
                let height = bounds.size.height.0;
                let changed = height > 0.0 && page.bar_height != height;
                if changed {
                    page.bar_height = height;
                }
                if changed {
                    cx.notify();
                }
            }))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .min_h(px(crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT))
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .w_full()
            .flex_shrink_0()
            // 右上角的窗口按钮（Windows）在这里让出来。
            .pr(px(crate::toolbar::page_bar_right_inset(
                crate::caption::right(),
            )))
            .child(
                crate::chrome::field::field(
                    cx,
                    "mk-search-editor",
                    &page.state.query,
                    mt(locale, "marketplace.searchPlaceholder"),
                    |page, text, cx| page.search_changed(text, cx),
                )
                .request_focus(focus_search)
                .toolbar_search("mk-search", theme, locale),
            )
            .child(page.tabs(cx));
        if page.state.tab != MarketTabId::Official || !page.state.query.trim().is_empty() {
            bar = bar.child(
                view()
                    .test_id("mk-count-chip")
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(theme))
                    .bg(Token::Well.color(theme))
                    .child(
                        text(count_text)
                            .test_id("mk-count-chip-label")
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Token::Fg.color(theme)),
                    ),
            );
        }
        // Kit 的 drag_space：把右侧的状态与动作推到条带右缘。
        bar = bar.child(view().flex_1());
        if let Some(label) = status_text {
            bar = bar.child(
                text(label)
                    .test_id("mk-snapshot-status")
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(theme)),
            );
        }
        bar = bar.child(crate::toolbar::icon_action(
            crate::toolbar::BarIconButtonProps {
                test_id: Some("mk-refresh".into()),
                label: Some(refresh_hint.clone()),
                loading: refreshing,
                ..Default::default()
            },
            theme,
            |ink| {
                if refreshing {
                    crate::icons::spin("snapshot-spin".into(), "refresh", 14., ink)
                } else {
                    crate::icons::icon("refresh", 14., ink)
                }
            },
            cx.listener(|page, cx, _event: &PressEvent| {
                if !page.state.refreshing {
                    page.sync_marketplace(cx);
                    cx.notify();
                }
            }),
        ));
        bar.child(page.sort_segmented(cx))
            .child(page.view_switcher(cx))
            .into_element()
    }
}
