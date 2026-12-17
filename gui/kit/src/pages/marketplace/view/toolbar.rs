use super::*;

impl MarketplacePage {
    pub(super) fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div()
            .id("mk-tabs")
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode));
        for tab in MARKET_TAB_IDS {
            let active = self.state.tab == tab;
            tabs = tabs.child(
                crate::toolbar::mode_slot(format!("mk-tab-{}", tab.as_str()), active, self.mode)
                    .px(px(crate::toolbar::BAR_PAD_X))
                    .child(mt(self.locale, tab_label_key(tab)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.state.select_tab(tab) {
                            this.board_scroll.reset();
                            this.reload_from_local(cx);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        tabs.test_support()
    }

    pub(super) fn sort_segmented(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("mk-sort")
            .relative()
            .left(px(2.0))
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode))
            .child(
                crate::toolbar::mode_slot(
                    "mk-sort-stars",
                    self.state.sort == MarketSort::Stars,
                    self.mode,
                )
                .px(px(crate::toolbar::BAR_PAD_X))
                .child(mt(self.locale, "toolbar.stars"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.set_sort(MarketSort::Stars);
                    cx.notify();
                }))
                .test_support(),
            )
            .child(
                crate::toolbar::mode_slot(
                    "mk-sort-updated",
                    self.state.sort == MarketSort::Updated,
                    self.mode,
                )
                .px(px(crate::toolbar::BAR_PAD_X))
                .child(mt(self.locale, "toolbar.updated"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.set_sort(MarketSort::Updated);
                    cx.notify();
                }))
                .test_support(),
            )
            .test_support()
    }

    pub(super) fn view_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("mk-view-switcher")
            .flex()
            .items_center()
            .h(px(32.0))
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode))
            .child(
                crate::toolbar::view_slot(
                    "mk-view-grid",
                    "layoutGrid",
                    mt(self.locale, "toolbar.viewGrid"),
                    !self.state.view_list,
                    self.mode,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.state.view_list {
                        this.board_scroll.reset();
                        this.state.view_list = false;
                    }
                    cx.notify();
                }))
                .test_support(),
            )
            .child(
                crate::toolbar::view_slot(
                    "mk-view-list",
                    "list",
                    mt(self.locale, "toolbar.viewList"),
                    self.state.view_list,
                    self.mode,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.state.view_list {
                        this.board_scroll.reset();
                        this.state.view_list = true;
                    }
                    cx.notify();
                }))
                .test_support(),
            )
            .test_support()
    }

    pub(super) fn search_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(epoch) = self.state.on_search_input(&text) else {
            return;
        };
        if text.trim().is_empty() {
            self.board_scroll.reset();
            self.reload_from_local(cx);
            return;
        }
        cx.spawn(async move |page, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(
                    super::super::read_side::SEARCH_DEBOUNCE_MS,
                ))
                .await;
            // 关闭窗口或切换查询后，旧搜索不再写回。
            page.update(cx, |page, cx| {
                if page.state.load_epoch == epoch {
                    page.reload_from_local(cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn page_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.skills.len().to_string();
        let count_text = mtf(
            self.locale,
            "marketplace.skillsCount",
            &[("count", count.as_str())],
        );
        let status_text = snapshot_label(self.locale, self.state.snapshot_status, false);

        let refresh_hint = mt(self.locale, "common.refresh");
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .min_h(px(crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT))
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .w_full()
            .flex_shrink_0()
            .pl(px(0.0))
            .child(
                crate::chrome::field::field(
                    cx,
                    "mk-search-editor",
                    &self.state.query,
                    mt(self.locale, "marketplace.searchPlaceholder"),
                    Self::search_changed,
                )
                .request_focus(self.focus_search.take())
                .toolbar_search("mk-search", self.mode, self.locale)
                .test_support(),
            )
            .child(self.tabs(cx));

        if self.state.tab != MarketTabId::Official || !self.state.query.trim().is_empty() {
            bar = bar.child(
                div()
                    .id("mk-count-chip")
                    .flex()
                    .items_center()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .bg(Token::Well.color(self.mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Fg.color(self.mode))
                    .child(count_text)
                    .test_support(),
            );
        }
        bar = bar.child(crate::caption::drag_space());
        if let Some(label) = status_text {
            bar = bar.child(
                div()
                    .id("mk-snapshot-status")
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(label)
                    .test_support(),
            );
        }
        bar = bar.child(crate::toolbar::icon_action(
            crate::toolbar::BarIconButtonProps {
                test_id: Some("mk-refresh".into()),
                label: Some(refresh_hint),
                loading: self.state.refreshing,
                ..Default::default()
            },
            self.mode,
            |ink| {
                if self.state.refreshing {
                    crate::icons::spin("snapshot-spin".into(), "refresh", 14., ink, cx)
                } else {
                    crate::icons::icon("refresh", 14., ink)
                }
            },
            cx.listener(|this, _, _, cx| {
                if !this.state.refreshing {
                    this.sync_marketplace(cx);
                    cx.notify();
                }
            }),
        ));
        bar.child(self.sort_segmented(cx))
            .child(self.view_switcher(cx))
    }
}
