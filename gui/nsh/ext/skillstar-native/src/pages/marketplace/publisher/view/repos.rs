use super::*;

const REPO_HEIGHT: f32 = 76.;

impl PublisherPage {
    fn repo_card(
        &self,
        repo: &crate::pages::marketplace::publisher::read_side::PublisherRepoRow,
        cx: &Cx<Self>,
    ) -> AnyElement {
        let theme = crate::theme::mode().get();
        let source = repo.source.clone();
        let skill_count = format!("{}", repo.skill_count as i64);
        let skill_label = mtf(
            self.locale,
            "marketplace.skillCount",
            &[("count", skill_count.as_str())],
        );
        let installs = if repo.installs_label.is_empty() {
            if repo.installs > 0.0 {
                format_installs(repo.installs)
            } else {
                String::new()
            }
        } else {
            repo.installs_label.clone()
        };
        let mut bottom = view()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(crate::icons::icon("package", 12.0, Token::FgMuted.color(theme)))
                    .child(
                        text(skill_label)
                            .text_size(px(11.0))
                            .line_height(px(14.))
                            .text_color(Token::FgMuted.color(theme)),
                    ),
            );
        if !installs.is_empty() {
            bottom = bottom.child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(crate::icons::icon("download", 12.0, Token::FgMuted.color(theme)))
                    .child(
                        text(installs)
                            .text_size(px(11.0))
                            .line_height(px(14.))
                            .text_color(Token::FgMuted.color(theme)),
                    ),
            );
        }
        let repo_id = repo.repo.clone();
        view()
            .test_id(&format!("pub-repo-row-{repo_id}"))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(12.0))
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::CardHover.color(theme))
                    .border_color(Token::Accent.color(theme))
            })
            .w(px(self.width.card(false)))
            .h(px(REPO_HEIGHT))
            .flex_shrink_0()
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Card.color(theme))
            .child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .min_w(px(0.0))
                    .child(
                        text(repo.source.clone())
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_family(super::super::MONO_FONT)
                            .text_color(Token::Fg.color(theme))
                            .number_of_lines(1),
                    )
                    .child(crate::icons::icon(
                        "chevronRight",
                        14.0,
                        Token::FgMuted.color(theme),
                    )),
            )
            .child(bottom)
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.open_repo(&source, cx);
            }))
            .into_element()
    }

    pub(super) fn repo_list(&self, cx: &Cx<Self>) -> AnyElement {
        let theme = crate::theme::mode().get();
        let repos = crate::pages::marketplace::publisher::read_side::filter_repos(
            &self.state.repos,
            &self.state.query,
        );
        if repos.is_empty() {
            return empty_block("folder", mt(self.locale, "publisherDetail.noReposMatch"));
        }
        let columns = self.width.columns(false);
        let rows_count = repos.len().div_ceil(columns);
        // 行自己的高不含缝（引擎按 estimated + gap 算步长）：仓库表行距 16。
        let page_cx = cx.clone();
        // 格子复用不重调行闭包：行内容包在 `dynamic` 里、内部读 index。
        let grid = list(rows_count, move |at| {
            let page_cx = page_cx.clone();
            let repos = repos.clone();
            dynamic(move || {
                let index = at.index();
                page_cx.read(|page| page.repo_grid_row(index, columns, &repos, &page_cx))
            })
        })
        .row_gap(px(CARD_GAP))
        .viewport(ListViewport::Parent)
        .estimated_item_size(px(REPO_HEIGHT))
        .pb(px(crate::layout::SKILL_SCROLL_PB));
        let scroller = crate::chrome::scroller()
            .test_id("pd-scroll")
            .relative()
            .child(crate::card_shell::measured(
                view().absolute().inset_0(),
                &self.width,
                false,
                PAGE_PAD,
                cx,
            ))
            .child(grid);
        self.board_scroll.surface(scroller, theme, self.locale)
    }

    fn repo_grid_row(
        &self,
        row: usize,
        columns: usize,
        repos: &[crate::pages::marketplace::publisher::read_side::PublisherRepoRow],
        cx: &Cx<Self>,
    ) -> AnyElement {
        let start = row * columns;
        let end = (start + columns).min(repos.len());
        // 行高不含缝：行缝由列表的 row_gap 给（16），行自己的高与 estimated 一致。
        view()
            .flex()
            .w_full()
            .px(px(PAGE_PAD))
            .items_start()
            .gap(px(CARD_GAP))
            .h(px(REPO_HEIGHT))
            .children(
                repos[start..end]
                    .iter()
                    .map(|repo| self.repo_card(repo, cx)),
            )
            .into_element()
    }
}

impl PublisherPage {
    /// 点开一个仓库：清技能、换上下文、装载、同步板面。
    pub(crate) fn open_repo(&mut self, source: &str, cx: &Cx<Self>) {
        self.board_scroll.reset();
        self.state.skills.clear();
        self.state.snapshot_error = None;
        self.error_expanded = false;
        self.state.snapshot_error_info = None;
        self.state.snapshot_status = SnapshotStatusTag::Unknown;
        self.state.open_repo(source);
        self.board_epoch = self.board_epoch.wrapping_add(1);
        self.sync_skeleton(cx);
        self.reload(cx);
        self.sync_board(cx);
        cx.notify();
    }
}
