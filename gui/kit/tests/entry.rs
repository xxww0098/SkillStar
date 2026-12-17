//! P5 入口 preflight：`ss_gui_kit::window_options` 的字号 / 最小尺寸对齐 `layout`。
#![allow(clippy::unwrap_used, reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it")]

use gpui_kit::{TestAppContext, px, size};
use ss_gui_kit::layout::{WINDOW_H, WINDOW_MIN_H, WINDOW_MIN_W, WINDOW_W};

#[gpui_kit::test]
fn window_options_use_the_layout_window_numbers(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let options = cx.update(|cx| ss_gui_kit::window_options(cx));
    assert_eq!(options.window_min_size, Some(size(px(WINDOW_MIN_W), px(WINDOW_MIN_H))));
    assert!(options.window_bounds.is_some());
    let _: fn(&'static str) -> anyhow::Result<()> = ss_gui_kit::run;
    assert_eq!((WINDOW_W, WINDOW_H), (1286.0, 800.0));
}
