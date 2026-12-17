//! accounts 上下文菜单视图测试。
#![allow(clippy::unwrap_used, reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it")]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::account_context_menu::AccountContextMenuOptions;
use ss_gui_kit::pages::accounts::account_context_menu_view::AccountContextMenuView;
use ss_gui_kit::pages::accounts::types::AccountView;

#[gpui_kit::test]
fn account_context_menu_view_lists_items(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let view = AccountContextMenuView {
        account: AccountView { id: "a".into(), agent: "codex".into(), display_name: "Alice".into(), ..Default::default() },
        opts: AccountContextMenuOptions {
            on_activate: true,
            on_refresh: true,
            on_delete: true,
            ..Default::default()
        },
    };
    let (handle, _) = common::open_window(cx, Some(size(px(300.), px(300.))), |_, cx| cx.new(|_| view));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("account-context-menu").visible());
        assert!(window.find("account-context-menu-activate").visible());
        assert!(window.find("account-context-menu-refresh").visible());
        assert!(window.find("account-context-menu-delete").visible());
    })
    .unwrap();
}
