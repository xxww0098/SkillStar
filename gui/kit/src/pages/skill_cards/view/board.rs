use super::*;

impl SkillCardsPage {
    pub(super) fn page_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let count = self.state.matching_decks().count();
        div()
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
                    "deck-search-editor",
                    &self.state.search_query,
                    dt(self.locale, "skillCards.searchPlaceholder"),
                    |page, text, _| page.state.search_query = text,
                )
                .toolbar_search("deck-search", self.mode, self.locale)
                .test_support(),
            )
            .child(
                div()
                    .id("deck-count-filter")
                    .relative()
                    .left(px(-1.0))
                    .top(px(-1.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Well.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Fg.color(mode))
                    .child(crate::icons::icon(
                        "layers",
                        14.0,
                        Token::AccentFg.color(mode),
                    ))
                    .child(count.to_string())
                    .test_support(),
            )
            .child(crate::caption::drag_space())
            .child(
                crate::toolbar::keyboard_target(div().id("deck-import-btn"), mode)
                    .role(Role::Button)
                    .relative()
                    .top(px(-1.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Input.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::Fg.color(mode))
                    .child(crate::icons::icon(
                        "download",
                        14.0,
                        Token::FgMuted.color(mode),
                    ))
                    .child(dt(self.locale, "common.import"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_import();
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                crate::toolbar::keyboard_target(div().id("deck-new-btn"), mode)
                    .role(Role::Button)
                    .relative()
                    .top(px(-1.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Accent.color(mode))
                    .bg(Token::Accent.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::OnAccent.color(mode))
                    .child(crate::icons::icon(
                        "plus",
                        14.0,
                        Token::OnAccent.color(mode),
                    ))
                    .child(dt(self.locale, "skillCards.newGroup"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_create_group(cx);
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                div()
                    .id("deck-view-switcher")
                    .relative()
                    .top(px(-1.0))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .h(px(32.0))
                    .px(px(2.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Well.color(mode))
                    .child(
                        crate::toolbar::view_slot(
                            "deck-view-grid",
                            "layoutGrid",
                            dt(self.locale, "toolbar.viewGrid"),
                            !self.state.view_list,
                            mode,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.state.view_list {
                                this.board_scroll.reset();
                                this.state.set_view_list(false);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                    )
                    .child(
                        crate::toolbar::view_slot(
                            "deck-view-list",
                            "list",
                            dt(self.locale, "toolbar.viewList"),
                            self.state.view_list,
                            mode,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.state.view_list {
                                this.board_scroll.reset();
                                this.state.set_view_list(true);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                    )
                    .test_support(),
            )
    }

    pub(super) fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let skeleton_visible = self.snapshot.gate.is_shown();
        if !self.state.loaded && self.snapshot.active.is_some() && !skeleton_visible {
            return div().into_any_element();
        }
        if !self.state.loaded || skeleton_visible {
            let list_mode = self.state.view_list;
            let mut skeleton = div()
                .id("deck-skeleton")
                .flex()
                .gap(px(if list_mode {
                    8.0
                } else {
                    crate::layout::CARD_GAP
                }))
                .px(px(crate::layout::PAGE_PAD))
                .pt(px(crate::layout::SKILL_SCROLL_PT))
                .pb(px(crate::layout::SKILL_SCROLL_PB))
                .w_full();
            skeleton = if list_mode {
                skeleton.flex_col()
            } else {
                skeleton.flex_wrap()
            };
            for index in 0usize..6 {
                let mut block = div()
                    .id(format!("deck-skel-{index}"))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .bg(Token::Card.color(self.mode))
                    .flex_shrink_0()
                    .h(px(crate::layout::SKILL_CARD_H));
                block = if list_mode {
                    block.w_full()
                } else {
                    block.w(px(crate::layout::SKILL_CARD_W))
                };
                block = block
                    .child(
                        div()
                            .id(format!("deck-skel-{index}-title"))
                            .h(px(16.0))
                            .w(px(140.0))
                            .rounded(px(6.0))
                            .bg(Token::Well.color(self.mode))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("deck-skel-{index}-line"))
                            .h(px(12.0))
                            .w_full()
                            .rounded(px(6.0))
                            .opacity(0.5)
                            .bg(Token::Well.color(self.mode))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("deck-skel-{index}-meta"))
                            .h(px(12.0))
                            .w(px(200.0))
                            .rounded(px(6.0))
                            .opacity(0.5)
                            .bg(Token::Well.color(self.mode))
                            .test_support(),
                    );
                if skeleton_visible && !cx.reduce_motion() {
                    skeleton = skeleton.child(
                        block.with_animation(
                            ("deck-pulse", index),
                            Animation::new(std::time::Duration::from_secs(2))
                                .repeat()
                                .with_max_fps(20.),
                            |el, phase| {
                                let amount = 0.75 + 0.25 * (std::f32::consts::TAU * phase).cos();
                                el.opacity(amount)
                            },
                        ),
                    );
                } else {
                    skeleton = skeleton.child(block.test_support());
                }
            }
            return skeleton.test_support().into_any_element();
        }
        if self.state.decks.is_empty() {
            return div()
                .id("deck-empty")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .flex_1()
                .gap(px(12.0))
                .child(
                    div()
                        .id("deck-empty-icon")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(56.0))
                        .rounded(px(16.0))
                        .bg(Token::AccentSoft.color(self.mode))
                        .border_1()
                        .border_color(Token::Accent.color(self.mode))
                        .child(crate::icons::icon(
                            "deck",
                            28.0,
                            Token::AccentFg.color(self.mode),
                        ))
                        .test_support(),
                )
                .child(
                    div()
                        .id("deck-empty-title")
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(Token::Fg.color(self.mode))
                        .child(dt(self.locale, "skillCards.emptyTitle"))
                        .test_support(),
                )
                .child(
                    div()
                        .id("deck-empty-desc")
                        .max_w(px(360.0))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(dt(self.locale, "skillCards.emptyDesc"))
                        .test_support(),
                )
                .child(
                    div()
                        .id("deck-empty-create")
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(10.0))
                        .bg(Token::Accent.color(self.mode))
                        .text_color(Token::AccentFg.color(self.mode))
                        .text_size(px(12.0))
                        .child(crate::icons::icon(
                            "plus",
                            14.0,
                            Token::AccentFg.color(self.mode),
                        ))
                        .child(dt(self.locale, "skillCards.createFirst"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_create_group(cx);
                            cx.notify();
                        }))
                        .test_support(),
                )
                .test_support()
                .into_any_element();
        }
        let filtered: Vec<_> = self
            .state
            .matching_decks()
            .map(|(index, _)| index)
            .collect();
        if filtered.is_empty() {
            return div()
                .id("deck-no-match")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .flex_1()
                .gap(px(8.0))
                .child(crate::icons::icon(
                    "search",
                    32.0,
                    Token::FgMuted.color(self.mode),
                ))
                .child(
                    div()
                        .id("deck-no-match-title")
                        .text_size(px(15.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::Fg.color(self.mode))
                        .child(dt(self.locale, "skillCards.noMatching"))
                        .test_support(),
                )
                .child(
                    div()
                        .id("deck-no-match-desc")
                        .max_w(px(360.0))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(dt(self.locale, "skillCards.tryDifferent"))
                        .test_support(),
                )
                .test_support()
                .into_any_element();
        }
        let detail = self.state.selected_deck().is_some();
        let container = div().id("deck-grid").child(self.board_width.measure(
            detail,
            crate::layout::PAGE_PAD,
            cx,
        ));
        let width = self.board_width.card(detail);
        let rows = self.board_width.rows(
            detail,
            self.state.view_list,
            filtered.len(),
            cx,
            move |page, index, cx| {
                let deck = page.state.decks.get(*filtered.get(index)?)?;
                Some(crate::pages::skill_cards::deck_card::deck_card(
                    width,
                    deck,
                    &page.state,
                    page.locale,
                    page.mode,
                    cx,
                ))
            },
        );
        let grid = self
            .board_scroll
            .virtual_rows(container, rows, self.mode, self.locale, cx);
        if self.state.selected_deck().is_some() {
            return div()
                .flex()
                .flex_1()
                .child(grid)
                .child(crate::pages::skill_cards::detail_drawer::detail_drawer(
                    &self.state,
                    self.locale,
                    self.mode,
                    cx,
                ))
                .into_any_element();
        }
        grid.into_any_element()
    }
}
