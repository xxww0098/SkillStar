//! 入口对账（Kit `tests/entry.rs`）：主窗打开时的大小、最小尺寸、藏起的标题栏和「关窗先问壳」，
//! 以及入口函数的签名。都是纯数值，不进引擎。
//!
//! 建窗元素的 `default_size` 写进去读不回来（`Window` 的 `options` 是私有的），所以默认尺寸
//! 放在 [`super::main_default_size`] 里，[`super::main_window`] 和这里读同一处。

use nsh_core::{
    desktop::{TitleBarStyle, WindowAttributes},
    geometry::{Point, Size, px, size},
};

use super::{main_attributes, main_default_size};
use crate::layout;

#[test]
fn the_main_window_opens_at_the_layout_size() {
    let expected: Size<_> = size(px(layout::WINDOW_W), px(layout::WINDOW_H));
    assert_eq!(main_default_size(), expected);
    assert_eq!((layout::WINDOW_W, layout::WINDOW_H), (1286.0, 800.0));
    assert_eq!((layout::WINDOW_MIN_W, layout::WINDOW_MIN_H), (960.0, 600.0));
}

#[test]
fn the_main_window_never_shrinks_below_the_minimum() {
    let attributes: WindowAttributes = main_attributes();
    assert_eq!(
        attributes.min_size,
        Some(Some(size(px(layout::WINDOW_MIN_W), px(layout::WINDOW_MIN_H)))),
        "the minimum size follows layout::WINDOW_MIN_W / WINDOW_MIN_H",
    );
    // 关窗先交给壳：后台运行下关窗只是收起。
    assert_eq!(attributes.close_on_press, Some(false));
}

#[test]
fn the_main_window_hides_its_title_bar_and_leaves_the_buttons_to_the_system() {
    let attributes = main_attributes();
    let Some(title_bar) = attributes.title_bar else {
        panic!("the main window must say how its title bar looks");
    };
    assert_eq!(title_bar.style, TitleBarStyle::Hidden);
    // 系统的窗口按钮落在窗口左上角往里 12×12（macOS 的红绿灯）；壳靠 [`crate::caption`]
    // 让出它们占的地方。
    assert_eq!(title_bar.controls_offset, Some(Point::new(px(12.0), px(12.0))));
}
