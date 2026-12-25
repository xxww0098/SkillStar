//! 窗口控件让出来的地方。
//!
//! nsh 自己摆系统的窗口按钮：macOS 的红绿灯在左上角，Windows 的标题栏按钮在右上角
//! （标题栏藏起时也一样，见 [`crate::shell::main_attributes`]）。
//! [`title_bar`] 报出它们占的宽高，这里换算成壳要的几个数：
//!
//! - 左侧是红绿灯（macOS）：侧栏顶部垫一条 [`lane`] 高的车道，品牌标落在红绿灯下面；
//! - 右侧是标题栏按钮（Windows）：页面顶栏右端让出 [`right`]，进出全屏时跟着变；
//! - 四周贴边的 [`gutters`] 也是拖动区：顶栏自己只占中间一条，窗口边上的留白照样能拖。
//!
//! 无头引擎里没有窗口控件，[`insets`] 全是 0；测试用 [`override_for_tests`] 摆一个。

use nsh_core::{
    element::desktop::title_bar,
    geometry::{Edges, Points},
    prelude::*,
};

use crate::layout::{SHELL_GAP, TOOLBAR_H};

#[cfg(test)]
use std::cell::Cell;

/// Windows 标题栏按钮的高：右边那条拖动区从它下面起。
const BUTTON_H: f32 = 44.0;

/// 窗口控件占的地方：`top` 是标题栏那条的高度，`left`（macOS 的红绿灯）和 `right`
/// （Windows 的标题栏按钮）是它们各占的宽。读它订阅变化（进出全屏）。
pub fn insets() -> Edges<Points> {
    #[cfg(test)]
    if let Some(insets) = TEST_INSETS.with(Cell::get) {
        return insets;
    }
    title_bar()
}

/// 右上角窗口按钮占的宽（Windows 有，macOS 和全屏时是 0）。
pub fn right() -> f32 {
    right_of(insets())
}

/// 侧栏顶部给红绿灯让的车道高度：按钮在左上角的平台才有。
pub fn lane() -> f32 {
    lane_of(insets())
}

fn right_of(insets: Edges<Points>) -> f32 {
    insets.right.0.max(0.0)
}

fn lane_of(insets: Edges<Points>) -> f32 {
    if insets.left.0 > 0.0 {
        insets.top.0.max(0.0)
    } else {
        0.0
    }
}

/// 贴着窗口四边的拖动区：上边一条、左右各一条、侧栏和主面板之间一条。只盖壳的留白，
/// 顶栏、侧栏和页面自己的控件都在它之外；有弹窗压着工作区时壳不铺它。
pub(crate) fn gutters(rail_width: f32) -> View {
    let right = right();
    let end = SHELL_GAP + TOOLBAR_H + 24.0;
    let side = |id: &'static str, left: f32, top: f32| {
        view()
            .test_id(id)
            .window_drag(true)
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(SHELL_GAP))
            .h(px((end - top).max(0.0)))
    };
    let right_top = if right > 0.0 { BUTTON_H } else { SHELL_GAP };
    // 容器自己不接点击（`BoxNone`），只有里面那几条接。
    view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::BoxNone)
        .child(
            view()
                .test_id("shell-top-drag")
                .window_drag(true)
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(right))
                .h(px(SHELL_GAP)),
        )
        .child(side("shell-left-drag", 0.0, SHELL_GAP))
        .child(side("shell-rail-drag", SHELL_GAP + rail_width, SHELL_GAP))
        .child(
            view()
                .test_id("shell-right-drag")
                .window_drag(true)
                .absolute()
                .right(px(0.0))
                .top(px(right_top))
                .w(px(SHELL_GAP))
                .h(px((end - right_top).max(0.0))),
        )
}

#[cfg(test)]
thread_local! {
    static TEST_INSETS: Cell<Option<Edges<Points>>> = const { Cell::new(None) };
}

/// 测试里摆一个窗口控件占位（无头引擎没有窗口控件）；`None` 恢复成读 [`title_bar`]。
#[cfg(test)]
pub(crate) fn override_for_tests(insets: Option<Edges<Points>>) {
    TEST_INSETS.with(|slot| slot.set(insets));
}

#[cfg(test)]
mod tests {
    use super::{TEST_INSETS, lane, lane_of, override_for_tests, right, right_of};
    use nsh_core::geometry::{Edges, Points};

    fn edges(left: f32, right: f32, top: f32) -> Edges<Points> {
        Edges {
            top: Points(top),
            left: Points(left),
            right: Points(right),
            bottom: Points(0.0),
        }
    }

    /// macOS 的红绿灯在左上角：侧栏垫出一条标题栏高的车道，右边不让；Windows 反过来。
    #[test]
    fn the_left_lane_is_for_the_mac_traffic_lights_only() {
        assert_eq!(lane_of(edges(72.0, 0.0, 36.0)), 36.0);
        assert_eq!(lane_of(edges(0.0, 138.0, 44.0)), 0.0);
        assert_eq!(lane_of(Edges::default()), 0.0);
        assert_eq!(right_of(edges(72.0, 0.0, 36.0)), 0.0);
        assert_eq!(right_of(edges(0.0, 138.0, 44.0)), 138.0);
    }

    /// 测试摆的占位只在那条测试线程上生效，`None` 之后回到读引擎的值。
    #[test]
    fn the_test_override_is_thread_local_and_clearable() {
        override_for_tests(Some(edges(0.0, 138.0, 44.0)));
        assert_eq!(right(), 138.0);
        assert_eq!(lane(), 0.0);
        override_for_tests(Some(edges(72.0, 0.0, 36.0)));
        assert_eq!(lane(), 36.0);
        assert_eq!(right(), 0.0);
        override_for_tests(None);
        assert!(TEST_INSETS.with(|slot| slot.get()).is_none());
    }
}
