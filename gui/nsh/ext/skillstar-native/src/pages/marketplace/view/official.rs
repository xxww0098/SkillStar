use super::*;
use crate::events::PublisherRef;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_SCROLL_PB, SKILL_SCROLL_PT};

const HEADER_H: f32 = 36.;
const ROW_H: f32 = 76.;

impl MarketplacePage {
    pub(super) fn official_board(&self, cx: &Cx<Self>) -> AnyElement {
        let theme = mode();
        let page_cx = cx.clone();
        // 行自己的高不含缝（引擎按 estimated + gap 算步长）：官方表行距 16。
        // 行内容包在 `dynamic` 里、内部读 index：格子复用时引擎只重跑读了
        // `at.index()` 的绑定，不重调行闭包。
        let rows = list(self.state.publishers.len(), move |at| {
            let page_cx = page_cx.clone();
            dynamic(move || {
                let index = at.index();
                page_cx.read(|page| page.publisher_row(index, &page_cx))
            })
        })
        .row_gap(px(CARD_GAP))
        .viewport(ListViewport::Parent)
        .estimated_item_size(px(ROW_H))
        .pt(px(SKILL_SCROLL_PT + HEADER_H))
        .pb(px(SKILL_SCROLL_PB));
        let scroller = crate::chrome::scroller().test_id("mk-scroll").relative().child(rows);
        self.board_scroll.surface(scroller, theme, self.locale)
    }

    fn publisher_header(&self) -> impl IntoElement {
        let theme = mode();
        let count = self.state.publishers.len().to_string();
        view()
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
            .child(text(mt(self.locale, "marketplace.officialPublishersTitle")))
            .child(
                text(mtf(
                    self.locale,
                    "marketplace.publishersCount",
                    &[("count", count.as_str())],
                ))
                .test_id("mk-publishers-count")
                .bg(Token::SegmentSelected.color(theme))
                .px(px(8.))
                .py(px(2.))
                .rounded_full()
                .border_1()
                .border_color(Token::Border.color(theme))
                .text_color(Token::FgMuted.color(theme))
                .text_size(px(11.))
                .line_height(px(14.)),
            )
    }

    fn publisher_row(&self, index: usize, cx: &Cx<Self>) -> AnyElement {
        let theme = mode();
        // 头部占用列表的上内边距，跟首行一起滚走，不改变固定行高。
        // 行高不含缝（nsh 的虚拟列表行缝由 row_gap 给，16）。
        let mut row = view()
            .relative()
            .w_full()
            .h(px(ROW_H))
            .px(px(PAGE_PAD));
        if index == 0 {
            row = row.child(self.publisher_header());
        }
        let Some(publisher) = self.state.publishers.get(index) else {
            return row.into_element();
        };
        let name = publisher.name.clone();
        let repo = publisher.repo.clone();
        let card = view()
            .test_id(&format!("pub-card-{name}"))
            .h(px(ROW_H))
            .w_full()
            .flex_shrink_0()
            .p(px(14.))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Card.color(theme))
            .flex()
            .gap(px(12.))
            .items_center()
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::CardHover.color(theme))
                    .border_color(Token::Accent.color(theme))
            })
            .child(crate::repo_avatar::repo_avatar_element(
                Some(&name),
                false,
                false,
                36.,
                10.,
                theme,
            ))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                text(name.clone())
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                text(mt(self.locale, "marketplace.officialBadge"))
                                    .rounded(px(6.))
                                    .px(px(6.))
                                    .py(px(1.))
                                    .border_1()
                                    .border_color(Token::OkBorder.color(theme))
                                    .text_size(px(10.))
                                    .line_height(px(12.))
                                    .text_color(Token::Ok.color(theme))
                                    .bg(Token::OkBg.color(theme)),
                            ),
                    )
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(Token::FgMuted.color(theme))
                            .child(crate::icons::icon("folder", 12., Token::FgMuted.color(theme)))
                            .child(text(mtf(
                                self.locale,
                                "marketplace.repoCount",
                                &[("count", &publisher.repo_count.to_string())],
                            )))
                            .child(view().w(px(2.)))
                            .child(crate::icons::icon(
                                "package",
                                12.,
                                Token::FgMuted.color(theme),
                            ))
                            .child(text(mtf(
                                self.locale,
                                "marketplace.skillCount",
                                &[("count", &publisher.skill_count.to_string())],
                            ))),
                    ),
            )
            .child(crate::icons::icon(
                "chevronRight",
                14.,
                Token::FgMuted.color(theme),
            ))
            .on_press(cx.listener(move |_page, cx, _event: &PressEvent| {
                crate::events::publish_select_publisher(PublisherRef {
                    id: repo.clone(),
                    name: name.clone(),
                });
                cx.notify();
            }));
        row.child(card).into_element()
    }
}
