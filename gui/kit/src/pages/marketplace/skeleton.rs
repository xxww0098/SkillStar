//! 市场与发布者详情共用列宽与占位动画，卡内布局分别对应技能和仓库。
use crate::card_shell::BoardWidth;
use crate::layout::{CARD_GAP, PAGE_PAD, SKILL_CARD_H, SKILL_SCROLL_PB, SKILL_SCROLL_PT};
use crate::theme::{ThemeMode, Token};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

#[derive(Clone, Copy)]
pub(super) enum Grid {
    Market,
    Publisher,
}

impl Grid {
    pub(super) fn render<V: 'static>(
        self,
        width: &BoardWidth,
        mode: ThemeMode,
        detail: bool,
        cx: &Context<V>,
    ) -> AnyElement {
        let prefix = match self {
            Self::Market => "mk",
            Self::Publisher => "pd",
        };
        let mut cards = div()
            .id(format!("{prefix}-skeletons"))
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
                div()
                    .id(format!("{id}-{part}"))
                    .w(px(w))
                    .h(px(h))
                    .when(part == "mark", |el| el.rounded(px(9.)))
                    .when(secondary, |el| el.opacity(0.5))
                    .bg(Token::Well.color(mode))
                    .test_support()
            };
            let bars = match self {
                Self::Publisher => div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(bar("title", 160., 16., false))
                    .child(bar("line", 180., 12., true)),
                Self::Market => div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(bar("mark", 32., 32., false))
                            .child(
                                div()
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
            // 一张卡只调度一次重绘，卡面和边框不参与明暗变化。
            let bars = if cx.reduce_motion() {
                bars.into_any_element()
            } else {
                bars.with_animation(
                    SharedString::from(format!("{id}-pulse")),
                    Animation::new(std::time::Duration::from_secs(2))
                        .repeat()
                        .with_max_fps(20.),
                    |el, phase| el.opacity(0.75 + 0.25 * (std::f32::consts::TAU * phase).cos()),
                )
                .into_any_element()
            };
            cards = cards.child(
                div()
                    .id(id)
                    .w(width.card(detail))
                    .when(matches!(self, Self::Market), |s| {
                        s.h(px(SKILL_CARD_H)).p(px(14.))
                    })
                    .when(matches!(self, Self::Publisher), |s| s.p(px(12.)))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .flex_shrink_0()
                    .child(bars)
                    .test_support(),
            );
        }
        div()
            .id(format!("{prefix}-scroll"))
            .relative()
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(width.measure(detail, PAGE_PAD, cx))
            .child(cards.test_support())
            .test_support()
            .into_any_element()
    }
}
