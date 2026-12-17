use super::*;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_SCROLL_PB, SKILL_SCROLL_PT};

const HEADER_H: f32 = 36.;
const ROW_H: f32 = 76.;

impl MarketplacePage {
    pub(super) fn official_board(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = uniform_list(
            "market-publisher-rows",
            self.state.publishers.len(),
            cx.processor(|page, range: std::ops::Range<usize>, _, cx| {
                range.map(|index| page.publisher_row(index, cx)).collect()
            }),
        )
        .pt(px(SKILL_SCROLL_PT + HEADER_H))
        .pb(px(SKILL_SCROLL_PB));
        self.board_scroll
            .virtual_rows(div().id("mk-scroll"), rows, self.mode, self.locale, cx)
    }

    fn publisher_header(&self) -> Div {
        let count = self.state.publishers.len().to_string();
        div()
            .flex()
            .items_center()
            .justify_between()
            .absolute()
            .top(px(-HEADER_H))
            .left(px(crate::layout::PAGE_PAD))
            .right(px(crate::layout::PAGE_PAD))
            .h(px(HEADER_H - crate::layout::CARD_GAP))
            .text_size(px(13.))
            .line_height(px(16.))
            .child(mt(self.locale, "marketplace.officialPublishersTitle"))
            .child(
                div()
                    .id("mk-publishers-count")
                    .bg(Token::SegmentSelected.color(self.mode))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded_full()
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .text_color(Token::FgMuted.color(self.mode))
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .child(mtf(
                        self.locale,
                        "marketplace.publishersCount",
                        &[("count", count.as_str())],
                    ))
                    .test_support(),
            )
    }

    fn publisher_row(&self, index: usize, cx: &mut Context<Self>) -> Div {
        // 头部占用列表的上内边距，跟首行一起滚走，不改变固定行高。
        let row = div()
            .relative()
            .w_full()
            .h(px(ROW_H + CARD_GAP))
            .px(px(PAGE_PAD))
            .when(index == 0, |row| row.child(self.publisher_header()));
        let Some(publisher) = self.state.publishers.get(index) else {
            return row;
        };
        let name = publisher.name.clone();
        let repo = publisher.repo.clone();
        let mode = self.mode;
        let card = div()
            .id(format!("pub-card-{}", publisher.name))
            .h(px(ROW_H))
            .w_full()
            .flex_shrink_0()
            .p(px(14.))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .flex()
            .gap(px(12.))
            .items_center()
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::CardHover.color(mode))
                    .border_color(Token::Accent.color(mode))
            })
            .child(crate::repo_avatar::repo_avatar_element(
                Some(&name),
                false,
                false,
                36.,
                10.,
                self.mode,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .rounded(px(6.))
                                    .px(px(6.))
                                    .py(px(1.))
                                    .border_1()
                                    .border_color(Token::OkBorder.color(self.mode))
                                    .text_size(px(10.))
                                    .line_height(px(12.))
                                    .text_color(Token::Ok.color(self.mode))
                                    .bg(Token::OkBg.color(self.mode))
                                    .child(mt(self.locale, "marketplace.officialBadge")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(crate::icons::icon(
                                "folder",
                                12.,
                                Token::FgMuted.color(self.mode),
                            ))
                            .child(mtf(
                                self.locale,
                                "marketplace.repoCount",
                                &[("count", &publisher.repo_count.to_string())],
                            ))
                            .child(div().w(px(2.)))
                            .child(crate::icons::icon(
                                "package",
                                12.,
                                Token::FgMuted.color(self.mode),
                            ))
                            .child(mtf(
                                self.locale,
                                "marketplace.skillCount",
                                &[("count", &publisher.skill_count.to_string())],
                            )),
                    ),
            )
            .child(crate::icons::icon(
                "chevronRight",
                14.,
                Token::FgMuted.color(self.mode),
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(bus) = &this.bus {
                    let publisher_ref = PublisherRef {
                        id: repo.clone(),
                        name: name.clone(),
                    };
                    bus.update(cx, |_, cx| {
                        cx.emit(ShellEvent::SelectPublisher(publisher_ref));
                    });
                }
                cx.notify();
            }))
            .test_support();
        row.child(card)
    }
}
