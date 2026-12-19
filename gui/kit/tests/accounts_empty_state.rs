//! 账号页空态与筛选无匹配态：撑满内容面板并居中，按钮里的字在按钮内居中。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Pixels, TestAppContext, Window, WindowHandle, base::Root, px,
    size,
};
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{AccountView, AgentRow};
use ss_gui_kit::pages::accounts::view::AccountsPage;

const WINDOW_W: f32 = 1286.0;
const WINDOW_H: f32 = 800.0;

fn open(
    cx: &mut TestAppContext,
    state: AccountsState,
) -> (WindowHandle<Root>, Entity<AccountsPage>) {
    common::open_window(
        cx,
        Some(size(px(WINDOW_W), px(WINDOW_H))),
        |_, cx| {
            cx.new(|_| AccountsPage {
                state,
                ..Default::default()
            })
        },
    )
}

fn state_fills_pane(window: &Window, state: &'static str) -> Bounds<Pixels> {
    let pane = window.find("accounts-content").bounds();
    let r#box = window.find(state).bounds();
    // 面板有 1 pt 描边，状态容器贴着描边内侧占满。
    assert_eq!(r#box.top(), pane.top() + px(1.0), "{state} top");
    assert_eq!(r#box.bottom(), pane.bottom() - px(1.0), "{state} bottom");
    pane
}

fn assert_group_centered(pane: Bounds<Pixels>, top: Pixels, bottom: Pixels, what: &str) {
    let group = (f32::from(top) + f32::from(bottom)) / 2.0;
    let center = f32::from(pane.center().y);
    assert!(
        (group - center).abs() <= 0.5,
        "{what}: group center {group} should sit on the pane center {center}"
    );
}

#[gpui_kit::test]
fn empty_state_fills_the_pane_and_centers_its_group(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);

    // 没选智能体：只有图标、标题和说明。
    let (handle, _view) = open(
        cx,
        AccountsState {
            loading: false,
            ..Default::default()
        },
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let pane = state_fills_pane(window, "acct-empty");
        assert_group_centered(
            pane,
            window.find("acct-empty-icon-").bounds().top(),
            window.find("acct-empty-hint").bounds().bottom(),
            "empty state without an agent",
        );
    })
    .unwrap();

    // 选了智能体：多一枚「添加账号」，字在按钮里居中。
    let (handle, _view) = open(
        cx,
        AccountsState {
            loading: false,
            selected: Some("claude".into()),
            agents: vec![AgentRow {
                id: "claude".into(),
                display_name: "Claude".into(),
                ..Default::default()
            }],
            accounts: vec![],
            ..Default::default()
        },
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let pane = state_fills_pane(window, "acct-empty");
        let add = window.find("acct-add-claude").bounds();
        assert_group_centered(
            pane,
            window.find("acct-empty-icon-claude").bounds().top(),
            add.bottom(),
            "empty state with an agent",
        );
        let label = window.find("acct-add-claude-label").bounds();
        assert!(
            (f32::from(label.center().y) - f32::from(add.center().y)).abs() <= 0.5,
            "label {label:?} should sit on the button center {add:?}"
        );
        assert!(
            (f32::from(label.center().x) - f32::from(add.center().x)).abs() <= 0.5,
            "label {label:?} should sit on the button center {add:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn no_match_state_fills_the_pane_and_centers_its_group(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = open(
        cx,
        AccountsState {
            loading: false,
            selected: Some("claude".into()),
            accounts: vec![AccountView {
                id: "a".into(),
                agent: "claude".into(),
                display_name: "Alice".into(),
                ..Default::default()
            }],
            search_query: "zzz".into(),
            ..Default::default()
        },
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let pane = state_fills_pane(window, "acct-no-match");
        assert_group_centered(
            pane,
            window.find("acct-no-match-title").bounds().top(),
            window.find("acct-clear-filters").bounds().bottom(),
            "no-match state",
        );
    })
    .unwrap();
}
