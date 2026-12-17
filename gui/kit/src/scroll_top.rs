//! Back-to-top 的显示阈值与点击 hop。

pub const SHOW_AFTER_PX: f32 = 300.0;
pub const CLICK_POP_MS: u64 = 160;
pub const BUTTON_BOTTOM: f32 = 32.0;
pub const BUTTON_RIGHT: f32 = 32.0;
pub const BUTTON_SIZE: f32 = 40.0;
pub const BUTTON_Z_INDEX: i32 = 20;

/// 只在滚过 `SHOW_AFTER_PX` 之后挂载返回顶部按钮。
pub fn should_show_back_to_top(scroll_y: f32) -> bool {
    scroll_y > SHOW_AFTER_PX
}

use crate::{
    i18n::{Locale, t},
    motion::{DURATION_REDUCED, DURATION_SM, DURATION_SM_OUT},
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

#[derive(Default)]
pub struct BoardScroll {
    handle: UniformListScrollHandle,
    shown: Rc<Cell<bool>>,
    hop: Rc<Cell<Option<f32>>>,
    returning: Rc<RefCell<Option<Task<()>>>>,
}

impl BoardScroll {
    fn base(&self) -> ScrollHandle {
        self.handle.0.borrow().base_handle.clone()
    }

    pub(crate) fn reset(&self) {
        self.returning.borrow_mut().take();
        self.hop.set(None);
        self.shown.set(false);
        self.base().set_offset(Point::default());
    }

    pub(crate) fn virtual_rows<V: 'static>(
        &self,
        container: Stateful<Div>,
        rows: UniformList,
        mode: ThemeMode,
        locale: Locale,
        cx: &Context<V>,
    ) -> Div {
        let list = container
            .relative()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_hidden()
            .child(rows.size_full().track_scroll(&self.handle));
        self.surface(list, mode, locale, cx)
    }

    fn surface<V: 'static>(
        &self,
        list: Stateful<Div>,
        mode: ThemeMode,
        locale: Locale,
        cx: &Context<V>,
    ) -> Div {
        let shown = self.shown.clone();
        let handle = self.base();
        let view = cx.weak_entity();
        // Scroll offsets are clamped during layout, including after a filter change.
        let observer = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let visible = should_show_back_to_top(-f32::from(handle.offset().y));
                if shown.replace(visible) != visible {
                    let view = view.clone();
                    window.on_next_frame(move |_, cx| {
                        if let Some(view) = view.upgrade() {
                            cx.notify(view.entity_id())
                        }
                    });
                }
            },
        )
        .absolute()
        .inset_0();
        let list = list.test_support();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(list)
            .child(observer)
            .when(self.shown.get() || self.hop.get().is_some(), |root| {
                root.child(self.button(mode, locale, cx))
            })
    }

    fn button<V: 'static>(
        &self,
        mode: ThemeMode,
        locale: Locale,
        cx: &Context<V>,
    ) -> impl IntoElement + use<V> {
        let label = t(locale, "mySkills.backToTop").to_owned();
        let reduced = cx.reduce_motion();
        let duration = if reduced {
            DURATION_REDUCED
        } else {
            DURATION_SM
        };
        let handle = self.base();
        let hop = self.hop.clone();
        let shown = self.shown.clone();
        let returning = self.returning.clone();
        // 点击区域始终留在最终位置，避免动画过程中鼠标命中周围的卡片。
        let face = div()
            .id("back-to-top-face")
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
            .group_hover("back-to-top", move |el| {
                el.bg(Token::PanelActive.color(mode))
            })
            .group_active("back-to-top", move |el| {
                el.bg(Token::PanelActive.color(mode))
            })
            .child(
                div()
                    .id("back-to-top-arrow")
                    .relative()
                    .top(px(hop.get().unwrap_or_default()))
                    .child(crate::icons::icon(
                        "arrowUp",
                        16.,
                        Token::FgMuted.color(mode),
                    ))
                    .test_support(),
            )
            .test_support()
            .with_animation(
                "back-to-top-enter",
                Animation::new(Duration::from_millis(duration.into())),
                move |el, phase| {
                    let fade = if reduced {
                        phase
                    } else {
                        (phase * duration as f32 / DURATION_SM_OUT as f32).min(1.)
                    };
                    let remaining = if reduced { 0. } else { (1. - phase).powi(5) };
                    let inset = BUTTON_SIZE * 0.025 * remaining;
                    el.opacity(1. - (1. - fade).powi(2))
                        .left(px(inset))
                        .top(px(inset + remaining * 14.))
                        .size(px(BUTTON_SIZE - 2. * inset))
                },
            );
        div()
            .id("back-to-top")
            .group("back-to-top")
            .role(Role::Button)
            .aria_label(label.clone())
            .focusable()
            .tab_stop(true)
            .absolute()
            .right(px(BUTTON_RIGHT))
            .bottom(px(BUTTON_BOTTOM))
            .size(px(BUTTON_SIZE))
            .rounded_full()
            .cursor_pointer()
            .focus_visible(move |el| {
                el.shadow(vec![BoxShadow {
                    color: Token::Accent.color(mode),
                    offset: Point::default(),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                    inset: false,
                }])
            })
            .child(face)
            .tooltip(crate::chrome::tip(label))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                returning.borrow_mut().take();
                if cx.reduce_motion() {
                    handle.set_offset(Point::default());
                    shown.set(false);
                    hop.set(None);
                    cx.notify();
                    return;
                }
                let handle = handle.clone();
                let hop = hop.clone();
                let shown = shown.clone();
                let start = handle.offset().y;
                hop.set(Some(0.));
                *returning.borrow_mut() = Some(cx.spawn(async move |view, cx| {
                    let mut previous = start;
                    for step in 1..=10 {
                        cx.background_executor()
                            .timer(Duration::from_millis(CLICK_POP_MS / 10))
                            .await;
                        // 新滚动手势或布局收缩优先，不把列表拉回旧位置。
                        if (handle.offset().y - previous).abs() > px(1.) {
                            break;
                        }
                        let phase = step as f32 / 10.;
                        previous = start * (1. - phase).powi(3);
                        handle.set_offset(point(px(0.), previous));
                        let distance = (phase * 2. - 1.).abs();
                        hop.set(Some(-5. * (1. - distance.powi(5))));
                        if view.update(cx, |_, cx| cx.notify()).is_err() {
                            return;
                        }
                    }
                    hop.set(None);
                    shown.set(should_show_back_to_top(-f32::from(handle.offset().y)));
                    // 页面关闭时无需再绘制。
                    view.update(cx, |_, cx| cx.notify()).ok();
                }));
            }))
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use super::{BUTTON_SIZE, CLICK_POP_MS, should_show_back_to_top};

    #[test]
    fn back_to_top_waits_for_300px() {
        assert!(!should_show_back_to_top(299.0));
        assert!(!should_show_back_to_top(300.0));
        assert!(should_show_back_to_top(301.0));
        assert_eq!(CLICK_POP_MS, 160);
        assert_eq!(BUTTON_SIZE, 40.0);
    }
}
