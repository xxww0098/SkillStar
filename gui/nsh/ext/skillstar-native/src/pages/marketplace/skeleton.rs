//! 市场与发布者详情共用列宽与占位，卡内布局分别对应技能和仓库。

use nsh_core::prelude::*;

use crate::{
    card_shell::{BoardWidth, measured},
    layout::{CARD_GAP, PAGE_PAD, SKILL_CARD_H, SKILL_SCROLL_PB, SKILL_SCROLL_PT},
    page::Cx,
    theme::Token,
};

#[derive(Clone, Copy)]
pub(super) enum Grid {
    Market,
    Publisher,
}

impl Grid {
    pub(super) fn render<P: 'static>(
        self,
        width: &BoardWidth,
        detail: bool,
        cx: &Cx<P>,
    ) -> AnyElement {
        let mode = crate::theme::mode().get();
        let prefix = match self {
            Self::Market => "mk",
            Self::Publisher => "pd",
        };
        let mut cards = view()
            .test_id(&format!("{prefix}-skeletons"))
            .flex()
            .flex_wrap()
            .content_start()
            .items_start()
            .gap(px(CARD_GAP))
            .w_full()
            .px(px(PAGE_PAD))
            .when(matches!(self, Self::Market), |s| s.pt(px(SKILL_SCROLL_PT)))
            .pb(px(SKILL_SCROLL_PB));
        for index in 0..6 {
            let id = format!("{prefix}-skel-{index}");
            let bar = |part: &str, w: f32, h: f32, secondary: bool| {
                view()
                    .test_id(&format!("{id}-{part}"))
                    .w(px(w))
                    .h(px(h))
                    .when(part == "mark", |el| el.rounded(px(9.)))
                    .when(secondary, |el| el.opacity(0.5))
                    .bg(Token::Well.color(mode))
            };
            let bars = match self {
                Self::Publisher => view()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(bar("title", 160., 16., false))
                    .child(bar("line", 180., 12., true)),
                Self::Market => view()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(bar("mark", 32., 32., false))
                            .child(
                                view()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .flex_1()
                                    .child(bar("title", 120., 16., false))
                                    .child(bar("sub", 80., 12., true)),
                            ),
                    )
                    .child(bar("line1", 200., 12., true))
                    .child(bar("line2", 150., 12., true)),
            };
            // 占位卡明暗脉动照 Kit（2s 一轮、20fps；关动效就静止）。一张卡只调度一次。
            let bars = if crate::motion::motion_enabled() {
                bars.animation(crate::motion::pulse(2000.0)).into_element()
            } else {
                bars.into_element()
            };
            cards = cards.child(
                view()
                    .test_id(&id)
                    .w(px(width.card(detail)))
                    .when(matches!(self, Self::Market), |s| {
                        s.h(px(SKILL_CARD_H)).p(px(14.))
                    })
                    .when(matches!(self, Self::Publisher), |s| s.p(px(12.)))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .flex_shrink_0()
                    .child(bars),
            );
        }
        crate::chrome::scroller()
            .test_id(&format!("{prefix}-scroll"))
            .relative()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .child(measured(
                view().absolute().inset_0(),
                width,
                detail,
                PAGE_PAD,
                cx,
            ))
            .child(cards)
            .into_element()
    }
}
