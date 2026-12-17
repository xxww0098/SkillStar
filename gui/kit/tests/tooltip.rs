//! 提示条自动换行：悬停账号卡上的触发点，长文案在宽度上限内折成多行。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Background, Bounds, Pixels, TestAppContext, point, px, size,
};
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{AccountView, UsageSnapshot};
use ss_gui_kit::pages::accounts::view::AccountsPage;

/// 与 `chrome::tip` 的上限一致：提示条最宽 320 pt。
const TIP_MAX_WIDTH: f32 = 320.0;
/// 一行文字的提示条只有约 28 pt 高，折成多行才超过这个高度。
const TIP_ONE_LINE_MAX_HEIGHT: f32 = 40.0;
/// kit 提示条的显示延迟是 500 ms。
const TIP_SHOW_DELAY: Duration = Duration::from_millis(700);

const LONG_ERROR: &str = "usage unavailable: antigravity: UNSUPPORTED_LOCATION: Your current account is not eligible for Antigravity, because it is not currently available in your location.";
/// 没有任何断行点的长串：邮箱。
const UNBROKEN_EMAIL: &str = "dritkenkodram5580.backup.account.for.the.longest.address@gmail.com";

fn failing_account(id: &str) -> AccountView {
    AccountView {
        id: id.into(),
        agent: "antigravity".into(),
        email: Some(format!("{id}@gmail.com")),
        usage: Some(UsageSnapshot {
            error: Some(LONG_ERROR.into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn open_accounts(
    cx: &mut TestAppContext,
    size: gpui_kit::Size<Pixels>,
    accounts: Vec<AccountView>,
) -> AnyWindowHandle {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    handle.into()
}

/// 悬停 `trigger` 后画出来的提示条（逻辑像素）。页面底色与提示条同为 popover 色，按尺寸区分。
fn tip_box(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    trigger: &'static str,
) -> Bounds<Pixels> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.hover(trigger, cx);
    })
    .unwrap();
    cx.executor().advance_clock(TIP_SHOW_DELAY);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
    // 提示条入场有 150 ms 淡入，走完再读，读到的才是终态的底色。
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let popover: Background = cx.theme().tokens.popover.into();
        let scale = window.scale_factor();
        let viewport = window.viewport_size();
        let mut boxes: Vec<(f32, f32, f32, f32)> = window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == popover)
            .map(|quad| {
                (
                    quad.bounds.origin.x.0 / scale,
                    quad.bounds.origin.y.0 / scale,
                    quad.bounds.size.width.0 / scale,
                    quad.bounds.size.height.0 / scale,
                )
            })
            .filter(|(_, _, width, height)| {
                px(*width) < viewport.width || px(*height) < viewport.height
            })
            .collect();
        boxes.sort_by(|a, b| a.partial_cmp(b).unwrap());
        boxes.dedup();
        assert_eq!(boxes.len(), 1, "exactly one tooltip is painted: {boxes:?}");
        let (x, y, width, height) = boxes[0];
        assert!(x >= 0.0, "tooltip starts inside the window: {boxes:?}");
        assert!(
            x + width <= f32::from(viewport.width),
            "tooltip ends inside the window: {boxes:?} vs viewport {viewport:?}"
        );
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    })
    .unwrap()
}

fn assert_wrapped(tip: Bounds<Pixels>, max_width: f32) {
    assert!(
        tip.size.width <= px(max_width),
        "tooltip is no wider than {max_width}: {tip:?}"
    );
    assert!(
        tip.size.height > px(TIP_ONE_LINE_MAX_HEIGHT),
        "long text wraps onto several lines: {tip:?}"
    );
}

#[gpui_kit::test]
fn long_quota_failure_tooltip_wraps_inside_the_cap(cx: &mut TestAppContext) {
    let handle = open_accounts(cx, size(px(1286.), px(800.)), vec![failing_account("a")]);
    let tip = tip_box(cx, handle, "acct-warning-a");
    assert_wrapped(tip, TIP_MAX_WIDTH);
    // 文字长到折行时，提示条正好用到上限。
    assert_eq!(tip.size.width, px(TIP_MAX_WIDTH));
}

#[gpui_kit::test]
fn tooltip_breaks_unbroken_text_inside_the_cap(cx: &mut TestAppContext) {
    let mut account = failing_account("b");
    account.email = Some(UNBROKEN_EMAIL.into());
    let handle = open_accounts(cx, size(px(1286.), px(800.)), vec![account]);
    // 主标题被截断的邮箱在悬停气泡里给全文。
    let tip = tip_box(cx, handle, "acct-name-b");
    assert_wrapped(tip, TIP_MAX_WIDTH);
    assert_eq!(tip.size.width, px(TIP_MAX_WIDTH));
}

#[gpui_kit::test]
fn tooltip_yields_to_a_narrow_window(cx: &mut TestAppContext) {
    // 托盘额度窗的宽度。
    let handle = open_accounts(cx, size(px(340.), px(600.)), vec![failing_account("a")]);
    // 提示条两侧各留 16 pt（自身 12 pt 外边距 + 定位器 4 pt 窗口边距）。
    let tip = tip_box(cx, handle, "acct-warning-a");
    assert_wrapped(tip, 340.0 - 32.0);
}
