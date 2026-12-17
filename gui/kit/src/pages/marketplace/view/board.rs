use super::*;

impl MarketplacePage {
    pub(super) fn empty_board(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.state.query.trim().to_string();
        let title = if query.is_empty() {
            mt(self.locale, "marketplace.emptySectionTitle")
        } else {
            mtf(
                self.locale,
                "marketplace.emptySearchTitle",
                &[("query", query.as_str())],
            )
        };
        let description = if !query.is_empty() {
            mt(self.locale, "marketplace.emptySearchDescription")
        } else if self.state.snapshot_status
            == crate::pages::marketplace::types::SnapshotStatusTag::Miss
        {
            mt(self.locale, "marketplace.snapshotMiss")
        } else {
            mt(self.locale, "marketplace.emptySectionDescription")
        };
        let show_sync = query.is_empty()
            && matches!(
                self.state.snapshot_status,
                crate::pages::marketplace::types::SnapshotStatusTag::Miss
                    | crate::pages::marketplace::types::SnapshotStatusTag::RemoteError
            );
        let sync_label = if self.state.refreshing {
            mt(self.locale, "marketplace.retrying")
        } else if self.state.snapshot_status
            == crate::pages::marketplace::types::SnapshotStatusTag::Miss
        {
            mt(self.locale, "marketplace.syncNow")
        } else {
            mt(self.locale, "common.retry")
        };
        let mut board = div()
            .id("mk-empty")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .flex_1()
            .gap(px(12.0))
            .py(px(48.0))
            .px(px(crate::layout::PAGE_PAD))
            .child(crate::icons::icon(
                "search",
                32.0,
                Token::FgMuted.color(self.mode),
            ))
            .child(
                div()
                    .id("mk-empty-title")
                    .text_size(px(15.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(Token::Fg.color(self.mode))
                    .child(title)
                    .test_support(),
            )
            .child(
                div()
                    .id("mk-empty-desc")
                    .max_w(px(360.0))
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(description)
                    .test_support(),
            );
        if !query.is_empty() {
            board = board.child(
                div()
                    .id("mk-empty-clear")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(Token::Accent.color(self.mode))
                    .text_size(px(11.0))
                    .text_color(Token::OnAccent.color(self.mode))
                    .child(mt(self.locale, "marketplace.clearSearch"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.search_changed(String::new(), cx);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if show_sync {
            board = board.child(
                div()
                    .id("mk-empty-sync")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(Token::Accent.color(self.mode))
                    .when(self.state.refreshing, |this| this.opacity(0.7))
                    .text_size(px(11.0))
                    .text_color(Token::OnAccent.color(self.mode))
                    .child(crate::icons::icon(
                        "refresh",
                        12.0,
                        Token::OnAccent.color(self.mode),
                    ))
                    .child(sync_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.state.refreshing {
                            this.sync_marketplace(cx);
                            cx.notify();
                        }
                    }))
                    .test_support(),
            );
        }
        board.test_support()
    }

    pub(super) fn skill_board(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let detail = self.state.selected.is_some();
        let container = div()
            .id(if self.repository.is_some() {
                "pd-scroll"
            } else {
                "mk-scroll"
            })
            .child(
                self.board_width
                    .measure(detail, crate::layout::PAGE_PAD, cx),
            );
        let rows = self.board_width.rows(
            detail,
            self.state.view_list,
            self.repository
                .as_ref()
                .map_or(self.state.skills.len(), |repo| repo.rows.len()),
            cx,
            |page, index, cx| {
                let position = match &page.repository {
                    Some(repo) => *repo.rows.get(index)?,
                    None => index,
                };
                let card = page.skill_card(page.state.skills.get(position)?, cx);
                Some(if page.repository.is_some() {
                    div()
                        .id(format!("pd-skill-list-row-{index}"))
                        .flex_shrink_0()
                        .when(page.state.view_list, |s| s.w_full())
                        .child(card)
                        .test_support()
                        .into_any_element()
                } else {
                    card.into_any_element()
                })
            },
        );
        self.board_scroll
            .virtual_rows(container, rows, self.mode, self.locale, cx)
    }

    pub(super) fn skill_card(
        &self,
        skill: &MarketSkill,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let skill = skill.clone();
        let selected = self
            .state
            .selected
            .as_ref()
            .is_some_and(|s| s.name == skill.name);
        let list_mode = self.state.view_list;
        let busy = self.action_busy(&skill.name, cx);
        let phase = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.read(cx).phase(&skill.name));
        let action_skill = skill.clone();
        let owner = github_owner_for_skill(&skill);
        let source_label = distinct_source(skill.source.as_deref(), &skill.name);
        let url = crate::chrome::source::browser_url(Some(&skill.git_url))
            .or_else(|| crate::chrome::source::browser_url(source_label.as_deref()))
            .or_else(|| {
                source_label
                    .as_deref()
                    .and_then(crate::chrome::source::github_page_url)
            });
        let mode = self.mode;
        let blurb = self.card_blurb(&skill);
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .w_full()
            .child(crate::repo_avatar::repo_avatar_element(
                owner.as_deref(),
                false,
                selected,
                32.0,
                9.0,
                self.mode,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .when(rank_badge_visible(&skill), |this| {
                        this.child(
                            div()
                                .flex_shrink_0()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(6.0))
                                .bg(Token::WarnBg.color(self.mode))
                                .text_size(px(10.0))
                                .line_height(px(12.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(Token::Warn.color(self.mode))
                                .child(format!("#{}", skill.rank.unwrap_or_default() as i64)),
                        )
                    })
                    .child(
                        div()
                            .min_w(px(0.0))
                            .flex_1()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(skill.name.clone())
                            .line_clamp(1),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(2.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(format!("mk-act-{}", skill.name))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .h(px(26.0))
                            .px(px(10.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(if skill.installed {
                                Token::DangerBorder.color(self.mode)
                            } else {
                                Token::Accent.color(self.mode)
                            })
                            .bg(if skill.installed {
                                Token::DangerBg.color(self.mode)
                            } else {
                                Token::Accent.color(self.mode)
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if skill.installed {
                                Token::Danger.color(self.mode)
                            } else {
                                Token::OnAccent.color(self.mode)
                            })
                            .when(busy, |this| {
                                this.child(crate::icons::spin(
                                    format!("market-button-{}", skill.name),
                                    "loader",
                                    14.0,
                                    if skill.installed {
                                        Token::Danger.color(self.mode)
                                    } else {
                                        Token::OnAccent.color(self.mode)
                                    },
                                    cx,
                                ))
                            })
                            .child(mt(self.locale, install_label_key(skill.installed)))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.request_install(&action_skill, window, cx);
                            }))
                            .test_support(),
                    )
                    .when(phase, |s| {
                        s.child(
                            div()
                                .id(format!("mk-install-phase-{}", skill.name))
                                .max_w(px(148.))
                                .truncate()
                                .text_size(px(10.))
                                .text_color(Token::FgMuted.color(mode))
                                .child(crate::i18n::tf(
                                    self.locale,
                                    "wait.installing",
                                    &[("name", &skill.name)],
                                ))
                                .test_support(),
                        )
                    }),
            );
        let mut footer = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(38.0))
            .flex_shrink_0()
            .gap(px(8.))
            .mx(px(14.0))
            .border_t_1()
            .border_color(Token::BorderSoft.color(self.mode))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .when_some(source_label, |this, source| {
                        this.child(
                            div()
                                .text_size(px(10.0))
                                .line_height(px(14.0))
                                .text_color(Token::FgMuted.color(self.mode))
                                .id(format!("mk-source-{}", skill.name))
                                .max_w(px(168.))
                                .truncate()
                                .when_some(url, |el, url| {
                                    el.cursor_pointer()
                                        .hover(move |s| s.text_color(Token::Accent.color(mode)))
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            cx.open_url(&url);
                                        })
                                })
                                .child(source.clone())
                                .tooltip(move |window, cx| {
                                    component::tooltip::Tooltip::new(source.clone())
                                        .build(window, cx)
                                })
                                .test_support(),
                        )
                    })
                    .when_some(card_exception(&skill), |this, exception| {
                        let tone = exception.label_key();
                        this.child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if tone.contains("removed") {
                                    Token::DangerBorder.color(self.mode)
                                } else {
                                    Token::WarnBorder.color(self.mode)
                                })
                                .bg(if tone.contains("removed") {
                                    Token::DangerBg.color(self.mode)
                                } else {
                                    Token::WarnBg.color(self.mode)
                                })
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if tone.contains("removed") {
                                    Token::Danger.color(self.mode)
                                } else {
                                    Token::Warn.color(self.mode)
                                })
                                .child(mt(self.locale, tone)),
                        )
                    }),
            );
        if stars_visible(&skill) {
            footer = footer.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Warn.color(self.mode))
                    .child(stars_label(&skill)),
            );
        }
        let card = div()
            .id(format!("mk-card-{}", skill.name))
            .relative()
            .children(self.observe_description(&skill, cx))
            .flex()
            .flex_col()
            .justify_between()
            .rounded(px(16.0))
            .border_1()
            .cursor_pointer()
            .border_color(Token::Border.color(self.mode))
            .hover({
                let mode = self.mode;
                move |s| {
                    s.bg(if selected {
                        Token::CardActiveHover
                    } else {
                        Token::CardHover
                    }
                    .color(mode))
                }
            })
            .bg(if selected {
                Token::CardActive.color(self.mode)
            } else {
                Token::Card.color(self.mode)
            })
            .text_color(Token::Fg.color(self.mode))
            .flex_shrink_0()
            .h(px(crate::layout::SKILL_CARD_H))
            .when(!list_mode, |this| {
                this.w(self.board_width.card(self.state.selected.is_some()))
            })
            .when(list_mode, |this| this.w_full())
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .p(px(14.0))
                    .pb(px(8.0))
                    .child(header)
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(17.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .line_clamp(2)
                            .id(format!("mk-blurb-{}", skill.name))
                            .child(blurb)
                            .test_support(),
                    ),
            )
            .child(footer);
        card.on_click(cx.listener(move |this, _, _, cx| {
            this.state.toggle_selected(&skill);
            if this.repository.is_some() {
                cx.emit(RepositoryChange::Selection(this.state.selected.clone()));
            }
            match &this.state.selected {
                Some(selected) => {
                    let fallback = DetailIdentity {
                        source: None,
                        name: selected.name.clone(),
                    };
                    let identity = resolve_identity(&skill, &fallback);
                    if let Some(epoch) = this.detail.open(Some(identity.clone())) {
                        this.fetch_detail(epoch, identity, false, cx);
                    }
                }
                None => {
                    this.detail.open(None);
                }
            }
            cx.notify();
        }))
        .test_support()
    }

    pub(super) fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        if super::super::board_state::show_skeleton(
            self.state.snapshot_status,
            self.state.loading,
            self.state.skills.len(),
            self.state.publishers.len(),
            !self.state.started || self.requests.skeleton_ready,
        ) {
            return super::super::skeleton::Grid::Market.render(
                &self.board_width,
                self.mode,
                self.state.selected.is_some(),
                cx,
            );
        }
        if self.state.loading && self.state.skills.is_empty() && self.state.publishers.is_empty() {
            return div().flex_1().into_any_element();
        }
        if self.state.tab == MarketTabId::Official && self.state.query.trim().is_empty() {
            if self.state.publishers.is_empty() {
                return self.empty_board(cx).into_any_element();
            }
            return self.official_board(cx).into_any_element();
        }
        if self.state.skills.is_empty() {
            return self.empty_board(cx).into_any_element();
        }
        self.skill_board(cx).into_any_element()
    }
}
