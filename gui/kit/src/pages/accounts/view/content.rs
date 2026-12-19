use super::*;

impl AccountsPage {
    pub(super) fn content(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let content = crate::chrome::workspace_pane(self.mode)
            .id("accounts-content")
            .flex_col();
        let mut inner = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .pt(px(crate::layout::SKILL_SCROLL_PT))
            .px(px(crate::layout::PAGE_PAD))
            .gap(px(12.0));
        if self.state.loading {
            let full_cards =
                self.state.view_mode == crate::pages::accounts::filter::AccountViewMode::Grid;
            let card_w = if full_cards {
                crate::layout::QUOTA_CARD_W
            } else {
                crate::layout::SKILL_CARD_W
            };
            let mut skeleton = div()
                .id("acct-skeleton")
                .flex()
                .flex_wrap()
                .gap(px(crate::layout::CARD_GAP))
                .w_full();
            for index in 0..3 {
                skeleton = skeleton.child(
                    div()
                        .id(format!("acct-skel-{index}"))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .w(px(card_w))
                        .py(px(10.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Card.color(self.mode))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-title"))
                                        .w(px(card_w * 0.56))
                                        .h(px(14.0))
                                        .rounded(px(6.0))
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-badge"))
                                        .w(px(46.0))
                                        .h(px(18.0))
                                        .rounded(px(999.0))
                                        .opacity(0.5)
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                ),
                        )
                        .child(
                            div()
                                .id(format!("acct-skel-{index}-sub"))
                                .w(px(card_w * 0.74))
                                .h(px(11.0))
                                .rounded(px(5.0))
                                .opacity(0.5)
                                .bg(Token::Well.color(self.mode))
                                .test_support(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .p(px(10.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(Token::BorderSoft.color(self.mode))
                                .bg(Token::Well.color(self.mode))
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-q1"))
                                        .w(px(card_w * 0.86))
                                        .h(px(10.0))
                                        .rounded(px(5.0))
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-q2"))
                                        .w(px(card_w * 0.68))
                                        .h(px(8.0))
                                        .rounded(px(4.0))
                                        .opacity(0.5)
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .pt(px(6.0))
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-meta"))
                                        .w(px(card_w * 0.40))
                                        .h(px(10.0))
                                        .rounded(px(5.0))
                                        .opacity(0.5)
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id(format!("acct-skel-{index}-act"))
                                        .w(px(58.0))
                                        .h(px(22.0))
                                        .rounded(px(999.0))
                                        .bg(Token::Well.color(self.mode))
                                        .test_support(),
                                ),
                        )
                        .test_support(),
                );
            }
            inner = inner.child(skeleton.test_support().test_support());
            return content.child(inner).test_support();
        }
        if let Some(error) = self.state.error.clone() {
            let mut error_el = div()
                .id("acct-error")
                .flex()
                .items_center()
                .gap(px(8.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::Danger.color(self.mode))
                .text_size(px(11.0))
                .text_color(Token::Danger.color(self.mode))
                .child(error)
                .child(
                    div()
                        .id("acct-error-close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(24.0))
                        .rounded(px(6.0))
                        .child(crate::icons::icon(
                            "x",
                            14.0,
                            Token::FgMuted.color(self.mode),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.dismiss_error();
                            cx.notify();
                        }))
                        .test_support(),
                )
                .test_support();
            error_el = error_el.test_support();
            inner = inner.child(error_el);
        }
        if let Some(banner) = self.state.banner.clone() {
            let mut banner_el = div()
                .id("acct-banner")
                .flex()
                .items_center()
                .gap(px(8.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::Info.color(self.mode))
                .text_size(px(11.0))
                .child(banner.text.clone())
                .child(
                    div()
                        .id("acct-banner-close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(24.0))
                        .rounded(px(6.0))
                        .child(crate::icons::icon(
                            "x",
                            14.0,
                            Token::FgMuted.color(self.mode),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.dismiss_banner();
                            cx.notify();
                        }))
                        .test_support(),
                );
            if let Some(retry_id) = banner.retry_id.clone() {
                banner_el = banner_el.child(
                    div()
                        .id("acct-banner-retry")
                        .h(px(26.0))
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .text_size(px(11.0))
                        .child(t(self.locale, "common.retry").to_string())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.run_refresh(&retry_id, cx);
                        }))
                        .test_support(),
                );
            }
            inner = inner.child(banner_el.test_support());
        }
        let rows = self.agent_rows();
        let visible = self.visible_rows();
        // 空态与无匹配态撑满面板后居中。上方没有横幅时去掉内容列的顶部内边距，
        // 整组才落在面板正中，而不是偏下半个内边距。
        if (rows.is_empty() || visible.is_empty())
            && self.state.error.is_none()
            && self.state.banner.is_none()
        {
            inner = inner.pt(px(0.0));
        }
        if rows.is_empty() {
            let agent_id = self.state.selected.clone().unwrap_or_default();
            let agent_name = self
                .state
                .agents
                .iter()
                .find(|row| row.id == agent_id)
                .map(|row| row.display_name.clone())
                .unwrap_or_else(|| agent_id.clone());
            let mode = self.mode;
            let mut empty = centered_state("acct-empty")
                .child(
                    div()
                        .id(format!("acct-empty-icon-{agent_id}"))
                        .text_size(px(24.0))
                        .child(crate::icons::icon(
                            "users",
                            28.0,
                            Token::FgMuted.color(self.mode),
                        ))
                        .test_support(),
                )
                .child(
                    div()
                        .id("acct-add-label")
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tf(
                            self.locale,
                            "accountsPage.emptyTitle",
                            &[("agent", &agent_name)],
                        ))
                        .test_support(),
                )
                .child(
                    div()
                        .id("acct-empty-hint")
                        .text_size(px(12.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .child(t(self.locale, "accountsPage.emptyHint"))
                        .test_support(),
                );
            if !agent_id.is_empty() {
                let add_id = agent_id.clone();
                empty = empty.child(
                    div()
                        .id(format!("acct-add-{agent_id}"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(Token::Accent.color(mode))
                        // 实心强调色按钮的字用 on_accent；`AccentFg` 是浅底上的蓝字。
                        .text_color(Token::OnAccent.color(mode))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                        .child(
                            div()
                                .id(format!("acct-add-{agent_id}-label"))
                                .child(t(self.locale, "accountsPage.addAccount").to_string())
                                .test_support(),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_add(Some(&add_id));
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            inner = inner.child(empty.test_support().test_support());
            return content.child(inner).test_support();
        }
        let visible_ids: Vec<String> = visible.iter().map(|row| row.id.clone()).collect();
        let count = visible_ids
            .iter()
            .filter(|id| self.state.selected_ids.contains(id))
            .count();
        // 选择栏只在有选中时出现，只读已选数；批量删除在工具栏（见 `toolbar`），
        // 刷新用工具栏原有的那枚。全选只有列表视图表头那一枚（见 `list::table`）；
        // 网格与紧凑视图没有全选入口，逐个勾选。
        if count > 0 {
            let bar = div()
                .id("acct-selection-bar")
                .border_1()
                .border_color(transparent_black())
                .flex()
                .items_center()
                .gap(px(10.0))
                .w_full()
                .flex_shrink_0()
                .min_h(px(40.0))
                .px(px(14.))
                .py(px(6.))
                .child(
                    div()
                        .id("acct-selected-count")
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tf(
                            self.locale,
                            "accountsPage.selectedCount",
                            &[("count", &count.to_string())],
                        ))
                        .test_support(),
                );
            inner = inner.child(bar.test_support());
        }
        if visible.is_empty() {
            inner = inner.child(
                centered_state("acct-no-match").child(
                    div()
                        .id("acct-no-match-title")
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(self.locale, "accountsPage.noMatchingTitle"))
                        .test_support(),
                )
                    .child(
                        div()
                            .id("acct-no-match-hint")
                            .text_size(px(12.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(t(self.locale, "accountsPage.noMatchingHint"))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("acct-clear-filters")
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(26.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .text_size(px(11.0))
                            .cursor_pointer()
                            .child(t(self.locale, "accountsPage.clearFilters"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.search_query.clear();
                                this.state.filter = AccountFilter::All;
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .test_support(),
            );
            return content.child(inner).test_support();
        }
        let list = self.account_rows(visible, cx);
        if self.state.view_mode == AccountViewMode::List {
            return content
                .child(
                    inner
                        .pb(px(crate::layout::PAGE_PAD))
                        .child(self.table(list, &visible_ids, cx)),
                )
                .test_support();
        }
        inner = inner.child(
            div()
                .id("acct-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(list.test_support())
                .test_support(),
        );
        content.child(inner).test_support()
    }
}

/// 空态与无匹配态的高度下限：面板比它还矮时（极矮窗口）才生效，容器从顶部
/// 排下来、溢出面板底部的部分被面板裁掉。
const EMPTY_STATE_MIN_H: f32 = 240.0;

/// 空态与无匹配态共用的容器：撑满面板的剩余高度，内容在水平和垂直方向居中。
/// 不撑满的话 `justify_center` 只在自身内容高度内生效，整组会贴在面板顶上。
fn centered_state(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(EMPTY_STATE_MIN_H))
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .p(px(24.0))
}
