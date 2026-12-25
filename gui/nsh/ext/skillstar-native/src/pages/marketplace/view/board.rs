use super::*;

impl MarketplacePage {
    pub(super) fn empty_board(&self, cx: &Cx<Self>) -> impl IntoElement {
        let theme = mode();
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
        } else if self.state.snapshot_status == SnapshotStatusTag::Miss {
            mt(self.locale, "marketplace.snapshotMiss")
        } else {
            mt(self.locale, "marketplace.emptySectionDescription")
        };
        let show_sync = query.is_empty()
            && matches!(
                self.state.snapshot_status,
                SnapshotStatusTag::Miss | SnapshotStatusTag::RemoteError
            );
        let sync_label = if self.state.refreshing {
            mt(self.locale, "marketplace.retrying")
        } else if self.state.snapshot_status == SnapshotStatusTag::Miss {
            mt(self.locale, "marketplace.syncNow")
        } else {
            mt(self.locale, "common.retry")
        };
        let mut board = view()
            .test_id("mk-empty")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .flex_1()
            .gap(px(12.0))
            .py(px(48.0))
            .px(px(crate::layout::PAGE_PAD))
            .child(crate::icons::icon("search", 32.0, Token::FgMuted.color(theme)))
            .child(
                text(title)
                    .test_id("mk-empty-title")
                    .text_size(px(15.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(Token::Fg.color(theme)),
            )
            .child(
                text(description)
                    .test_id("mk-empty-desc")
                    .max_w(px(360.0))
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(theme)),
            );
        if !query.is_empty() {
            board = board.child(
                view()
                    .test_id("mk-empty-clear")
                    .role(AccessibilityRole::Button)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(Token::Accent.color(theme))
                    .text_size(px(11.0))
                    .text_color(Token::OnAccent.color(theme))
                    .cursor_pointer()
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.search_changed(String::new(), cx);
                        cx.notify();
                    }))
                    .child(text(mt(self.locale, "marketplace.clearSearch"))),
            );
        }
        if show_sync {
            board = board.child(
                view()
                    .test_id("mk-empty-sync")
                    .role(AccessibilityRole::Button)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(Token::Accent.color(theme))
                    .when(self.state.refreshing, |this| this.opacity(0.7))
                    .text_size(px(11.0))
                    .text_color(Token::OnAccent.color(theme))
                    .cursor_pointer()
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        if !page.state.refreshing {
                            page.sync_marketplace(cx);
                            cx.notify();
                        }
                    }))
                    .child(crate::icons::icon(
                        "refresh",
                        12.0,
                        Token::OnAccent.color(theme),
                    ))
                    .child(text(sync_label)),
            );
        }
        board
    }

    pub(super) fn skill_board(&self, cx: &Cx<Self>) -> AnyElement {
        let detail = self.state.selected.is_some();
        let list_mode = self.state.view_list;
        let total = self
            .repository
            .as_ref()
            .map_or(self.state.skills.len(), |repo| repo.rows.len());
        // 行自己的高不含缝（引擎按 estimated + gap 算步长），缝按模式给 8 / 16。
        let stride = self.board_width.row_stride(list_mode, detail);
        let row_gap = if list_mode {
            crate::card_shell::LIST_GAP
        } else {
            CARD_GAP
        };
        let rows = self.board_width.row_count(total, detail);
        let page_cx = cx.clone();
        // 格子的内容只建一次：滚走再滚回来，引擎只重跑读了 `at.index()` 的响应式
        // 绑定，所以行必须包在 `dynamic` 里、在它内部读 index（否则换行不换内容）。
        let grid = list(rows, move |at| {
            let page_cx = page_cx.clone();
            dynamic(move || {
                let index = at.index();
                page_cx.read(|page| page.board_row(index, &page_cx))
            })
        })
        .row_gap(px(row_gap))
        .viewport(ListViewport::Parent)
        .estimated_item_size(px(stride - row_gap))
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB));
        let scroller = crate::chrome::scroller()
            .test_id(if self.repository.is_some() {
                "pd-scroll"
            } else {
                "mk-scroll"
            })
            .relative()
            .child(crate::card_shell::measured(
                view().absolute().inset_0(),
                &self.board_width,
                detail,
                PAGE_PAD,
                cx,
            ))
            .child(grid);
        self.board_scroll.surface(scroller, mode(), self.locale)
    }

    /// 看板的一行：网格一行卡（`row_range` 打包），列表一列竖排。
    fn board_row(&self, row: usize, cx: &Cx<Self>) -> AnyElement {
        let detail = self.state.selected.is_some();
        let list_mode = self.state.view_list;
        let total = self
            .repository
            .as_ref()
            .map_or(self.state.skills.len(), |repo| repo.rows.len());
        let stride = self.board_width.row_stride(list_mode, detail);
        let range = self.board_width.row_range(row, total, detail);
        let mut element = view()
            .flex()
            .items_start()
            .w_full()
            .h(px(stride))
            .px(px(PAGE_PAD))
            .when(list_mode, |row| row.flex_col())
            .gap(px(if list_mode { crate::card_shell::LIST_GAP } else { CARD_GAP }));
        for index in range {
            let position = match &self.repository {
                Some(repo) => match repo.rows.get(index) {
                    Some(position) => *position,
                    None => break,
                },
                None => index,
            };
            let Some(skill) = self.state.skills.get(position) else {
                break;
            };
            let card = self.skill_card(skill, cx);
            element = element.child(if self.repository.is_some() {
                view()
                    .test_id(&format!("pd-skill-list-row-{index}"))
                    .flex_shrink_0()
                    .when(list_mode, |s| s.w_full())
                    .child(card)
                    .into_element()
            } else {
                card
            });
        }
        element.into_element()
    }

    pub(super) fn skill_card(&self, skill: &MarketSkill, cx: &Cx<Self>) -> AnyElement {
        let theme = mode();
        let skill = skill.clone();
        let selected = self
            .state
            .selected
            .as_ref()
            .is_some_and(|s| s.name == skill.name);
        let list_mode = self.state.view_list;
        let busy = self.action_busy(&skill.name);
        let phase = self.jobs.borrow().phase(&skill.name);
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
        let blurb = self.card_blurb(&skill);
        let name = skill.name.clone();
        let header = view()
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
                theme,
            ))
            .child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .when(rank_badge_visible(&skill), |this| {
                        this.child(
                            text(format!("#{}", skill.rank.unwrap_or_default() as i64))
                                .flex_shrink_0()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(6.0))
                                .bg(Token::WarnBg.color(theme))
                                .text_size(px(10.0))
                                .line_height(px(12.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(Token::Warn.color(theme)),
                        )
                    })
                    .child(
                        text(skill.name.clone())
                            .min_w(px(0.0))
                            .flex_1()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .number_of_lines(1),
                    ),
            )
            .child(
                view()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(2.))
                    .flex_shrink_0()
                    .child(
                        view()
                            .test_id(&format!("mk-act-{name}"))
                            .role(AccessibilityRole::Button)
                            .label(mt(self.locale, install_label_key(skill.installed)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .h(px(26.0))
                            .px(px(10.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(if skill.installed {
                                Token::DangerBorder.color(theme)
                            } else {
                                Token::Accent.color(theme)
                            })
                            .bg(if skill.installed {
                                Token::DangerBg.color(theme)
                            } else {
                                Token::Accent.color(theme)
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if skill.installed {
                                Token::Danger.color(theme)
                            } else {
                                Token::OnAccent.color(theme)
                            })
                            .when(busy, |this| {
                                this.child(crate::icons::spin(
                                    format!("market-button-{name}"),
                                    "loader",
                                    14.0,
                                    if skill.installed {
                                        Token::Danger.color(theme)
                                    } else {
                                        Token::OnAccent.color(theme)
                                    },
                                ))
                            })
                            .child(text(mt(self.locale, install_label_key(skill.installed))))
                            .cursor_pointer()
                            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                page.request_install(&action_skill, cx);
                            })),
                    )
                    .when(phase, |s| {
                        s.child(
                            text(crate::i18n::tf(
                                self.locale,
                                "wait.installing",
                                &[("name", &skill.name)],
                            ))
                            .test_id(&format!("mk-install-phase-{name}"))
                            .max_w(px(148.))
                            .truncate()
                            .text_size(px(10.))
                            .text_color(Token::FgMuted.color(theme)),
                        )
                    }),
            );
        let mut footer = view()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(38.0))
            .flex_shrink_0()
            .gap(px(8.))
            .mx(px(14.0))
            .border_t_1()
            .border_color(Token::BorderSoft.color(theme))
            .child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .when_some(source_label, |this, source| {
                        this.child(
                            text(source.clone())
                                .test_id(&format!("mk-source-{name}"))
                                .text_size(px(10.0))
                                .line_height(px(14.0))
                                .text_color(Token::FgMuted.color(theme))
                                .max_w(px(168.))
                                .truncate()
                                .tooltip(crate::chrome::tip(source.clone()))
                                .when_some(url.clone(), |el, url| {
                                    el.cursor_pointer()
                                        .hover(move |s| s.text_color(Token::Accent.color(theme)))
                                        .on_press(move |_: &PressEvent| {
                                            drop(open_url(url.clone()));
                                        })
                                }),
                        )
                    })
                    .when_some(card_exception(&skill), |this, exception| {
                        let tone = exception.label_key();
                        this.child(
                            text(mt(self.locale, tone))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(if tone.contains("removed") {
                                    Token::DangerBorder.color(theme)
                                } else {
                                    Token::WarnBorder.color(theme)
                                })
                                .bg(if tone.contains("removed") {
                                    Token::DangerBg.color(theme)
                                } else {
                                    Token::WarnBg.color(theme)
                                })
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if tone.contains("removed") {
                                    Token::Danger.color(theme)
                                } else {
                                    Token::Warn.color(theme)
                                }),
                        )
                    }),
            );
        if stars_visible(&skill) {
            footer = footer.child(
                text(stars_label(&skill))
                    .flex_shrink_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Warn.color(theme)),
            );
        }
        let card = view()
            .test_id(&format!("mk-card-{name}"))
            .relative()
            .children(self.observe_description(&skill, cx))
            .flex()
            .flex_col()
            .justify_between()
            .rounded(px(16.0))
            .border_1()
            .cursor_pointer()
            .border_color(Token::Border.color(theme))
            .hover(move |s| {
                s.bg(if selected {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(theme))
            })
            .bg(if selected {
                Token::CardActive.color(theme)
            } else {
                Token::Card.color(theme)
            })
            .text_color(Token::Fg.color(theme))
            .flex_shrink_0()
            .h(px(crate::layout::SKILL_CARD_H))
            .when(!list_mode, |this| {
                this.w(px(self.board_width.card(self.state.selected.is_some())))
            })
            .when(list_mode, |this| this.w_full())
            .overflow_hidden()
            .child(
                view()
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
                        text(blurb)
                            .test_id(&format!("mk-blurb-{name}"))
                            .text_size(px(11.0))
                            .line_height(px(17.0))
                            .text_color(Token::FgMuted.color(theme))
                            .number_of_lines(2),
                    ),
            )
            .child(footer);
        card.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state.toggle_selected(&skill);
            if page.repository.is_some() {
                page.emit_repository_change(RepositoryChange::Selection(
                    page.state.selected.clone(),
                ));
            }
            match &page.state.selected {
                Some(selected) => {
                    let fallback = DetailIdentity {
                        source: None,
                        name: selected.name.clone(),
                    };
                    let identity = resolve_identity(&skill, &fallback);
                    if let Some(epoch) = page.detail.open(Some(identity.clone())) {
                        page.fetch_detail(epoch, identity, false, cx);
                    }
                }
                None => {
                    page.detail.open(None);
                }
            }
            cx.notify();
        }))
        .into_element()
    }

    pub(super) fn body(&self, cx: &Cx<Self>) -> AnyElement {
        if show_skeleton(
            self.state.snapshot_status,
            self.state.loading,
            self.state.skills.len(),
            self.state.publishers.len(),
            !self.state.started || self.requests.skeleton_ready,
        ) {
            return super::super::skeleton::Grid::Market.render(
                &self.board_width,
                self.state.selected.is_some(),
                cx,
            );
        }
        if self.state.loading && self.state.skills.is_empty() && self.state.publishers.is_empty()
        {
            return view().flex_1().into_element();
        }
        if self.state.tab == MarketTabId::Official && self.state.query.trim().is_empty() {
            if self.state.publishers.is_empty() {
                return self.empty_board(cx).into_element();
            }
            return self.official_board(cx);
        }
        if self.state.skills.is_empty() {
            return self.empty_board(cx).into_element();
        }
        self.skill_board(cx)
    }
}
