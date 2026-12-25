//! 回到顶部按钮与看板的滚动记忆（迁自原 Kit 的 `scroll_top.rs`）。
//!
//! Kit 靠 `uniform_list` 的滚动句柄；nsh 的滚动容器是 [`scroll`]，[`BoardScroll`]
//! 挂一个 `ElementRef` 在它上面：`on_scroll` 把偏移记进一个 signal，按钮挂不挂、
//! 读数牌显示多少都跟着信号走——这些是「跟着滚动每帧都变」的东西，照页面模型的
//! 约定走 nsh 自己的绑定，不经过整页重画。
//!
//! 点击回去用的是引擎的滚动动画（`ElementRef::scroll_to` 动画着滚到 0，偏移一路
//! 更新，越过阈值按钮自己退场）；Kit 里手写的十步缓动和「新手势优先」的检查交给
//! 引擎了。浮层层级由树序决定，Kit 的 `BUTTON_Z_INDEX` 在这里没有对应物。

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use nsh_core::prelude::*;

use crate::{
    i18n::{Locale, t},
    motion::{BEZIER_OUT_STRONG, DURATION_REDUCED, DURATION_SM, motion_enabled},
    theme::{ThemeMode, Token},
};

thread_local! {
    // 只让背景时钟在原来的节拍读取，不给每个滚动事件挂计时器或触发壳层重绘。
    static LAST_SCROLL: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn scrolling() -> bool {
    LAST_SCROLL
        .get()
        .is_some_and(|last| last.elapsed() < Duration::from_millis(120))
}

/// 滚过这么多像素才挂载返回顶部按钮。
pub const SHOW_AFTER_PX: f32 = 300.0;
/// 点击后箭头「跳一下」的动画时长。
pub const CLICK_POP_MS: u64 = 160;
pub const BUTTON_BOTTOM: f32 = 32.0;
pub const BUTTON_RIGHT: f32 = 32.0;
pub const BUTTON_SIZE: f32 = 40.0;
/// 挂载时从下方升起这么多像素（Kit 的进入动画）。
const ENTER_DROP: f32 = 14.0;
/// 点击时箭头向上跳这么多像素。
const HOP: f32 = 5.0;
/// 箭头 glyph 的大小。
const ARROW: f32 = 16.0;

/// 只在滚过 [`SHOW_AFTER_PX`] 之后挂载返回顶部按钮。
pub fn should_show_back_to_top(scroll_y: f32) -> bool {
    scroll_y > SHOW_AFTER_PX
}

/// 看板的滚动记忆：挂在 [`scroll`] 容器上，记住当前偏移、提供 [`BoardScroll::reset`]
/// 和回到顶部按钮。
///
/// 在组件体里建（`element_ref()`、`signal()`、`animated_value()` 要 reactive 上下文），
/// 放进页面状态：页面在组件体里构造（`Cx::live(Page::default())` 就是），字段放
/// `BoardScroll` 照样行；别在渲染函数、监听器里建页面。它自己是 `Copy` 的一组
/// 句柄，闭包里随便传。
///
/// 常驻浮层的挂法：[`BoardScroll::surface`] 是渲染时现搭的元素树（按钮跟着偏移
/// 信号进出，没有自己的页面），调用方在页面渲染函数里直接 `.child(board.surface(..))`
/// 挂上就行，不用并排挂子视图——带输入框、滚动位置要独立存活的子状态才需要那样。
#[derive(Clone, Copy)]
pub struct BoardScroll {
    element: ElementRef,
    offset: Signal<f32>,
    hop: AnimatedValue,
    enter_alpha: AnimatedValue,
    enter_drop: AnimatedValue,
}

/// [`BoardScroll::new`] 的别名：同样要在组件体里调（要 reactive 上下文）。
impl Default for BoardScroll {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardScroll {
    pub fn new() -> Self {
        Self {
            element: element_ref(),
            offset: signal(0.0),
            hop: animated_value(0.0),
            enter_alpha: animated_value(1.0),
            enter_drop: animated_value(0.0),
        }
    }
    /// 当前滚动偏移（向下为正）。监听器和任务里读它：拿的是当下的值，不订阅。
    pub fn scroll_y(&self) -> f32 {
        self.offset.get()
    }

    /// 偏移信号本体：给要跟着滚动每帧变的绑定（读数牌、派生样式）。
    pub fn offset(&self) -> Signal<f32> {
        self.offset
    }

    /// 回到顶部并立刻归零：筛选变化、切换分页这类时机调。动画中的回去会被它
    /// 让位（先发的滚动命令立即生效，偏移记忆不再追旧值）。
    ///
    /// 归顶命令排到当前这轮更新之后：调用方常常同时改了看板的状态（换视图、
    /// 换层、改查询），本轮重画会把滚动容器重建，当轮发的命令追的是旧提交里的
    /// 节点，落不到重建后的容器上。
    pub fn reset(&self) {
        self.offset.set(0.0);
        let offset = self.offset;
        let element = self.element;
        spawn(async move {
            element.scroll_to(point(px(0.0), px(0.0)), false);
            // 状态变更的重排会带着旧偏移的滚动事件过来，列表重挂还会按可见行重锚
            // 一次：等它们过去、归顶命令落地，再把信号落零、把容器再压回顶。
            timer(std::time::Duration::from_millis(16)).await;
            offset.set(0.0);
            element.scroll_to(point(px(0.0), px(0.0)), false);
        });
    }

    /// 组装看板：`scroller` 是调用方搭好的滚动容器（行和卡片在它里面），这里挂上
    /// ref、偏移监听，套上 relative 外壳和浮层按钮。外壳 `flex_1()` 填满页面给它
    /// 的那块，浮层按钮钉在外壳的右下角。
    pub fn surface(&self, scroller: Scroll, mode: ThemeMode, locale: Locale) -> AnyElement {
        let offset = self.offset;
        let scroller = scroller
            .element_ref(&self.element)
            .on_scroll(move |event: &ScrollEvent| {
                // 弹性拉过头的负偏移不算「往上滚」。
                let next = event.offset.y.0.max(0.0);
                if next != offset.get_untracked() {
                    LAST_SCROLL.set(Some(Instant::now()));
                    offset.set(next);
                }
            })
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.));
        let board = *self;
        view()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(scroller)
            .child(when(
                move || should_show_back_to_top(offset.get()),
                move || board.button(mode, locale),
            ))
            .into_element()
    }

    /// 浮层按钮：点击区始终留在最终位置（`when` 建它一次，之后不再重建），挂载
    /// 那一次播进入动画（淡入 + 从下方升起），视觉材质取 [`crate::material::Surface::Floating`]。
    fn button(&self, mode: ThemeMode, locale: Locale) -> View {
        let label = t(locale, "mySkills.backToTop").to_owned();
        let reduced = !motion_enabled();
        let duration = if reduced {
            DURATION_REDUCED as f32
        } else {
            DURATION_SM as f32
        };
        if reduced {
            self.enter_alpha.set(1.0);
            self.enter_drop.set(0.0);
        } else {
            let curve = Easing::Bezier(
                BEZIER_OUT_STRONG[0],
                BEZIER_OUT_STRONG[1],
                BEZIER_OUT_STRONG[2],
                BEZIER_OUT_STRONG[3],
            );
            self.enter_alpha.set(0.0);
            self.enter_alpha.timing(1.0, duration, curve);
            self.enter_drop.set(ENTER_DROP);
            self.enter_drop.timing(0.0, duration, curve);
        }
        let face = view()
            .test_id("back-to-top-face")
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bind_opacity(&self.enter_alpha)
            .bind_translate_y(&self.enter_drop)
            .child(
                // 箭头的「跳一下」只在点击那一下（translate 的负值向上）。
                view()
                    .test_id("back-to-top-arrow")
                    .bind_translate_y(&self.hop)
                    .child(crate::icons::icon("arrowUp", ARROW, Token::FgMuted.color(mode))),
            );
        let face = crate::material::Surface::Floating.style(face, mode)
            .hover(move |s| s.bg(Token::PanelActive.color(mode)))
            .active(move |s| s.bg(Token::PanelActive.color(mode)));
        let board = *self;
        view()
            .test_id("back-to-top")
            .role(AccessibilityRole::Button)
            .label(label.clone())
            .tooltip(crate::chrome::tip(label))
            .focusable(true)
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(crate::material::focus_ring(mode)))
            .absolute()
            .right(px(BUTTON_RIGHT))
            .bottom(px(BUTTON_BOTTOM))
            .size(px(BUTTON_SIZE))
            .rounded_full()
            .child(face)
            .on_press(move |_: &PressEvent| {
                let mut timing = KeyframeTiming::default();
                timing.duration_ms = CLICK_POP_MS as f32;
                timing.easing = Easing::EaseOut;
                board.hop.keyframes(
                    [Keyframe::new(0.0), Keyframe::at(0.5, -HOP), Keyframe::new(0.0)],
                    timing,
                );
                board.element.scroll_to(point(px(0.0), px(0.0)), !reduced);
            })
    }
}

/// 画廊演示件：一块定高的小看板（十几行占位行），滚过阈值时右下角出现回到顶部
/// 按钮。调用方在页面状态里持有一个 [`BoardScroll`]（页面在组件体里构造）：
///
/// ```text
/// struct Gallery { board: BoardScroll, .. }
/// // 组件体：Cx::live(Gallery::default())
/// // 渲染：child(scroll_top::gallery_demo(&page.board, mode, locale))
/// ```
pub(crate) fn gallery_demo(board: &BoardScroll, mode: ThemeMode, locale: Locale) -> AnyElement {
    let board = *board;
    view()
        .h(px(180.0))
        .flex_shrink_0()
        .w_full()
        .child(board.surface(
            crate::chrome::scroller()
                .test_id("gallery-board")
                .child(
                    // 内容要高出定高 SHOW_AFTER_PX + 一点：滚动会被夹在
                    // 内容高 − 视口高，卡在阈值上按钮就不出现了。
                    (0..26).map(|at| {
                        text(format!("gallery row {at}"))
                            .h(px(24.0))
                            .flex_shrink_0()
                    }).collect::<Vec<_>>(),
                ),
            mode,
            locale,
        ))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::{BUTTON_SIZE, CLICK_POP_MS, should_show_back_to_top};

    #[test]
    fn background_resumes_when_scroll_events_stop() {
        use super::{Duration, Instant, LAST_SCROLL, scrolling};

        LAST_SCROLL.set(None);
        assert!(!scrolling());
        LAST_SCROLL.set(Some(Instant::now()));
        assert!(scrolling());
        LAST_SCROLL.set(Instant::now().checked_sub(Duration::from_millis(120)));
        assert!(!scrolling());
        LAST_SCROLL.set(None);
    }

    #[test]
    fn back_to_top_waits_for_300px() {
        assert!(!should_show_back_to_top(299.0));
        assert!(!should_show_back_to_top(300.0));
        assert!(should_show_back_to_top(301.0));
        assert_eq!(CLICK_POP_MS, 160);
        assert_eq!(BUTTON_SIZE, 40.0);
    }
}

#[cfg(test)]
mod layout_tests {
    use nsh_core::prelude::*;

    use super::{BoardScroll, gallery_demo};
    use crate::{
        i18n::Locale,
        test_support::{self, desktop},
        theme::ThemeMode,
    };

    /// 夹具：一块 200 高的看板（40 行 × 20 pt），滚动偏移的读数牌和 reset 按钮
    /// 挂在旁边，读数牌跟着 [`BoardScroll`] 的偏移信号走。
    #[component]
    fn Harness() -> impl IntoElement {
        let board = BoardScroll::new();
        test_support::window(move || {
            let board = board;
            view()
                .flex()
                .flex_col()
                .child(
                    view()
                        .h(px(200.0))
                        .flex_shrink_0()
                        .child(board.surface(
                            crate::chrome::scroller()
                                .test_id("board")
                                .child(
                                    (0..40)
                                        .map(|at| text(format!("row {at}")).h(px(20.0)))
                                        .collect::<Vec<_>>(),
                                ),
                            ThemeMode::Current,
                            Locale::En,
                        )),
                )
                .child(text(move || format!("offset:{}", board.scroll_y())).test_id("offset"))
                .child(
                    view()
                        .test_id("reset")
                        .px_2()
                        .py_1()
                        .flex_shrink_0()
                        .child(text("reset"))
                        .on_press(move || board.reset()),
                )
                .into_element()
        })
    }

    fn offset(app: &nsh_testing::Headless) -> f32 {
        let text = app
            .screen()
            .texts()
            .into_iter()
            .find(|text| text.starts_with("offset:"))
            .unwrap_or_else(|| panic!("the offset readout is on screen"));
        text.strip_prefix("offset:")
            .and_then(|number| number.parse::<f32>().ok())
            .unwrap_or_else(|| panic!("the readout holds a number: {text}"))
    }

    /// 滚过 300 pt 阈值后按钮出现；reset 把偏移和按钮一起收掉；再滚上去点按钮，
    /// 滚动动画带着偏移回 0，按钮跟着退场。
    #[test]
    fn the_button_appears_past_the_threshold_and_scrolls_back() -> Result<(), String> {
        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:board")?;
        assert!(
            app.screen().layout("id:back-to-top")?.is_none(),
            "the button stays away near the top"
        );
        // 滚过阈值：按钮挂载，读数牌跟着 on_scroll 记下的偏移走。
        app.scroll("id:board", Points(400.0))?;
        app.wait_for("id:back-to-top")?;
        app.wait_until("the readout settles at 400", std::time::Duration::from_secs(2), |screen| {
            screen.texts().contains(&"offset:400")
        })?;
        assert_eq!(offset(&app), 400.0);

        // reset：立即归零，按钮退场。
        app.press("id:reset")?;
        app.wait_for("text:offset:0")?;
        app.wait_for_gone("id:back-to-top", std::time::Duration::from_secs(2))?;

        // 再滚上去，点按钮：滚回 0，按钮跟着退场。
        app.scroll("id:board", Points(400.0))?;
        app.wait_for("id:back-to-top")?;
        app.press("id:back-to-top")?;
        app.wait_for("text:offset:0")?;
        app.wait_for_gone("id:back-to-top", std::time::Duration::from_secs(2))?;
        assert_eq!(offset(&app), 0.0);
        Ok(())
    }

    /// 演示件：定高小看板照常滚得动，滚过阈值按钮在右下角出现。
    #[test]
    fn the_gallery_demo_scrolls_and_raises_the_button() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            let board = BoardScroll::new();
            test_support::window(move || {
                let board = board;
                view()
                    .flex()
                    .flex_col()
                    .child(gallery_demo(&board, ThemeMode::Current, Locale::En))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-board")?;
        assert!(
            app.screen().layout("id:back-to-top")?.is_none(),
            "the button stays away near the top"
        );
        app.scroll("id:gallery-board", Points(400.0))?;
        app.wait_for("id:back-to-top")?;
        Ok(())
    }
}
