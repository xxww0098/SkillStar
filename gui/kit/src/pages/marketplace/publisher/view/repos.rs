//! 发布者仓库列表随工作区宽度分列，按可见行创建卡片。
use super::*;
const REPO_HEIGHT: f32 = 76.;
impl PublisherPage {
    fn repo_card(&self, repo: &PublisherRepoRow, cx: &mut Context<Self>) -> impl IntoElement {
        let source = repo.source.clone();
        let mode = self.mode;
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
        let mut bottom = div().flex().flex_row().items_center().gap(px(12.0)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(crate::icons::icon(
                    "package",
                    12.0,
                    Token::FgMuted.color(self.mode),
                ))
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(px(14.))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(skill_label),
                ),
        );
        if !installs.is_empty() {
            bottom = bottom.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(crate::icons::icon(
                        "download",
                        12.0,
                        Token::FgMuted.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(installs),
                    ),
            );
        }
        div()
            .id(format!("pub-repo-row-{}", repo.repo))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(12.0))
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::CardHover.color(mode))
                    .border_color(Token::Accent.color(mode))
            })
            .w(self.width.card(false))
            .h(px(REPO_HEIGHT))
            .flex_shrink_0()
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .text_color(Token::Fg.color(self.mode))
                            .line_clamp(1)
                            .child(repo.source.clone()),
                    )
                    .child(crate::icons::icon(
                        "chevronRight",
                        14.0,
                        Token::FgMuted.color(self.mode),
                    )),
            )
            .child(bottom)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.board_scroll.reset();
                this.state.skills.clear();
                this.state.snapshot_error = None;
                this.error_expanded = false;
                this.state.snapshot_error_info = None;
                this.state.snapshot_status = SnapshotStatusTag::Unknown;
                this.state.open_repo(&source);
                this.reload(cx);
                cx.notify();
            }))
            .test_support()
    }

    pub(super) fn repo_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let repos = filter_repos(&self.state.repos, &self.state.query);
        if repos.is_empty() {
            self.board_scroll.reset();
            return empty_block(
                self.mode,
                "folder",
                mt(self.locale, "publisherDetail.noReposMatch"),
            );
        }
        let columns = self.width.columns(false);
        let rows = uniform_list(
            "pd-repo-rows",
            repos.len().div_ceil(columns),
            cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|row| {
                        let start = row * columns;
                        let end = (start + columns).min(repos.len());
                        div()
                            .flex()
                            .w_full()
                            .px(px(PAGE_PAD))
                            .items_start()
                            .gap(px(CARD_GAP))
                            .h(px(REPO_HEIGHT + CARD_GAP))
                            .children(
                                repos[start..end]
                                    .iter()
                                    .map(|repo| page.repo_card(repo, cx).into_any_element()),
                            )
                    })
                    .collect()
            }),
        )
        .pb(px(crate::layout::SKILL_SCROLL_PB));
        self.board_scroll
            .virtual_rows(
                div()
                    .id("pd-scroll")
                    .child(self.width.measure(false, PAGE_PAD, cx)),
                rows,
                self.mode,
                self.locale,
                cx,
            )
            .into_any_element()
    }
}
