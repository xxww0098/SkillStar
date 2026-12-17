//! Exercise the real form controls with local state and no account bridge.
#![allow(
    clippy::unwrap_used,
    reason = "window updates in integration tests must succeed"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::i18n::Locale;
use ss_gui_kit::pages::accounts::{
    add_flow::{AddBusy, AddStep},
    types::{AgentRow, LoginFlow, LoginStart},
    view::AccountsPage,
};

fn waiting(flow: LoginFlow) -> AccountsPage {
    let mut page = AccountsPage::default();
    page.state.loading = false;
    page.locale = Locale::ZhCn;
    page.add.open(Some("codex"));
    page.add.login = Some(LoginStart {
        login_id: "fixture".into(),
        flow,
        user_code: (flow == LoginFlow::RemotePoll).then(|| "DEMO-0000".into()),
        auth_url: format!("https://example.invalid/sign-in/{}", "long".repeat(50)),
        ..Default::default()
    });
    page.add.busy = Some(AddBusy::Finish);
    page
}

#[gpui_kit::test]
fn callback_error_changes_language_without_restarting_login(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| waiting(LoginFlow::LocalCallback))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-add-callback-submit", cx);
        w.render_frame(cx);
        assert_eq!(w.find("acct-add-error").label(), Some("请先粘贴回调链接"));
        assert_eq!(w.find("acct-add-error").bounds().size.height, px(32.));
        assert_eq!(
            w.find("acct-add-callback-submit").bounds().size.height,
            px(34.)
        );
        assert!(w.find("acct-add-callback").bounds().size.width > px(300.));
    })
    .unwrap();
    page.update(cx, |p, cx| {
        p.locale = Locale::En;
        cx.notify();
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("acct-add-error").label(),
            Some("Paste the callback link first")
        );
        assert_eq!(page.read(cx).add.busy, Some(AddBusy::Finish));
        assert_eq!(
            page.read(cx).add.login.as_ref().unwrap().login_id,
            "fixture"
        );
        w.click("acct-add-token", cx);
        w.render_frame(cx);
        assert!(w.try_find("acct-add-error").is_none());
        assert!(page.read(cx).add.login.is_none());
        assert_eq!(w.find("acct-add-token-input").bounds().size.height, px(36.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn device_login_keeps_the_code_and_long_url_inside_the_modal(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, _page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| waiting(LoginFlow::RemotePoll))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let card = w.find("acct-add-card").bounds();
        let code = w.find("acct-add-user-code").bounds();
        let link = w.find("acct-add-url").bounds();
        let wait = w.find("acct-add-waiting").bounds();
        assert_eq!(card.size.width, px(488.));
        assert!(wait.bottom() < code.top());
        assert!(code.bottom() < link.top());
        assert_eq!(code.left(), card.left() + px(32.));
        assert!(link.right() <= card.right() - px(30.));
        assert_eq!(link.size.height, px(13.));
        assert!(w.try_find("acct-add-callback").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_api_key_uses_the_provider_hint_and_preserves_other_errors(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| {
            let mut page = AccountsPage::default();
            page.state.loading = false;
            page.locale = Locale::En;
            page.state.agents.push(AgentRow {
                id: "opencode".into(),
                supports_api_key: Some(true),
                ..Default::default()
            });
            page.add.open(Some("opencode"));
            page.add.step = AddStep::Token;
            page
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-add-token-submit", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("acct-add-error").label(),
            Some("Paste the API key or credential JSON first")
        );
    })
    .unwrap();
    page.update(cx, |p, cx| {
        p.add.error = Some("Offline".into());
        p.locale = Locale::ZhCn;
        cx.notify();
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("acct-add-error").label(), Some("Offline"));
    })
    .unwrap();
}
