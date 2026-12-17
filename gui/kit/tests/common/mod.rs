//! 无头测试的窗口挂载助手：在同步测试窗口里把 Base Root 套在视图外。
//!
//! 结构跟随 gpui-kit 自己的 `tests/common/mod.rs`（Apache-2.0，Longbridge gpui-kit 1.0.0）。
#![allow(
    dead_code,
    reason = "test helper: not every helper is used by every test file"
)]
#![allow(
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-expect-in-tests does not reach it"
)]

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Context, Entity, Pixels, Render, Size, TestAppContext,
    Window, WindowHandle, base::Root,
};

pub fn open_window<V: Render>(
    cx: &mut TestAppContext,
    size: Option<Size<Pixels>>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (WindowHandle<Root>, Entity<V>) {
    let mut content = None;
    let build = |window: &mut Window, cx: &mut Context<Root>| {
        let view = build(window, cx);
        content = Some(view.clone());
        Root::new(view, window, cx)
    };
    let window = match size {
        Some(size) => cx.open_window(size, build),
        None => cx.add_window(build),
    };
    (window, content.expect("the window ran its builder"))
}

pub fn update_content<V: Render, R>(
    window: impl Into<AnyWindowHandle>,
    content: &Entity<V>,
    cx: &mut TestAppContext,
    update: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
) -> gpui_kit::Result<R> {
    cx.update_window(window.into(), |_, window, cx| {
        content.update(cx, |view, cx| update(view, window, cx))
    })
}
