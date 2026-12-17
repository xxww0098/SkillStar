//! Sidebar GitHub 入口的无头测试。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext, ClickEvent, Context, IntoElement, ParentElement as _, Render, TestAppContext,
    Window, div, px, size,
};
use ss_gui_kit::i18n::Locale;
use ss_gui_kit::sidebar_github::{
    GitHubAuthSummary, SidebarGitHubBridge, SidebarGitHubHandler, SidebarGitHubHandlers,
    github_entry_label, sidebar_github_entry, sidebar_github_show_refresh,
};
use ss_gui_kit::theme::ThemeMode;

#[test]
fn github_entry_label_covers_the_four_states() {
    let polling = GitHubAuthSummary {
        polling: true,
        user_code: Some("ABCD".into()),
        ..Default::default()
    };
    assert_eq!(github_entry_label(&polling, Locale::ZhCn).text, "等待授权");
    assert!(
        github_entry_label(&polling, Locale::ZhCn)
            .tip
            .contains("ABCD")
    );
    let connected = GitHubAuthSummary {
        state: "connected".into(),
        login: Some("octo".into()),
        ..Default::default()
    };
    assert_eq!(github_entry_label(&connected, Locale::ZhCn).text, "@octo");
    assert!(sidebar_github_show_refresh(&connected));
    let expired = GitHubAuthSummary {
        state: "expired".into(),
        ..Default::default()
    };
    assert_eq!(github_entry_label(&expired, Locale::En).text, "Expired");
    assert_eq!(
        github_entry_label(&GitHubAuthSummary::default(), Locale::En).text,
        "Sign in"
    );
    assert!(!sidebar_github_show_refresh(&GitHubAuthSummary::default()));
}

struct GhHarness;

impl Render for GhHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let summary = GitHubAuthSummary {
            state: "connected".into(),
            login: Some("octo".into()),
            ..Default::default()
        };
        div().child(sidebar_github_entry(
            &summary,
            false,
            Locale::ZhCn,
            ThemeMode::default(),
            &SidebarGitHubHandlers::default(),
        ))
    }
}

#[gpui_kit::test]
fn connected_sidebar_github_entry_shows_status_refresh_and_logout(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(400.), px(200.))), |_, cx| {
        cx.new(|_| GhHarness)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("sidebar-github-entry").visible());
        assert!(window.find("sidebar-github-status").visible());
        assert!(window.find("sidebar-github-refresh").visible());
        assert!(window.find("sidebar-github-logout").visible());
    })
    .unwrap();
}

struct HandlerHarness {
    hits: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for HandlerHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let summary = GitHubAuthSummary {
            state: "connected".into(),
            login: Some("octo".into()),
            ..Default::default()
        };
        let make =
            |tag: &'static str, hits: Rc<RefCell<Vec<&'static str>>>| -> SidebarGitHubHandler {
                Rc::new(move |_: &ClickEvent, _: &mut Window, _: &mut App| {
                    hits.borrow_mut().push(tag);
                })
            };
        div().child(sidebar_github_entry(
            &summary,
            false,
            Locale::ZhCn,
            ThemeMode::default(),
            &SidebarGitHubHandlers {
                on_entry: Some(make("entry", self.hits.clone())),
                on_refresh: Some(make("refresh", self.hits.clone())),
                on_logout: Some(make("logout", self.hits.clone())),
            },
        ))
    }
}

#[gpui_kit::test]
fn sidebar_github_handlers_fire_for_the_three_buttons(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let hits = Rc::new(RefCell::new(Vec::new()));
    let (handle, _view) = common::open_window(cx, Some(size(px(400.), px(200.))), |_, cx| {
        cx.new(|_| HandlerHarness { hits: hits.clone() })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-github-refresh", cx);
        assert_eq!(hits.borrow().as_slice(), &["refresh"]);
        window.click("sidebar-github-logout", cx);
        assert_eq!(hits.borrow().as_slice(), &["refresh", "logout"]);
        window.click("sidebar-github-entry", cx);
        assert_eq!(hits.borrow().as_slice(), &["refresh", "logout", "entry"]);
    })
    .unwrap();
}

#[derive(Default)]
struct RecordingSidebarGitHubBridge {
    calls: RefCell<Vec<&'static str>>,
}

impl SidebarGitHubBridge for RecordingSidebarGitHubBridge {
    fn summary(&self) -> GitHubAuthSummary {
        GitHubAuthSummary::default()
    }

    fn login(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("login");
        Ok(GitHubAuthSummary {
            state: "connected".into(),
            login: Some("octo".into()),
            ..Default::default()
        })
    }

    fn refresh(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("refresh");
        Ok(GitHubAuthSummary {
            state: "connected".into(),
            login: Some("octo".into()),
            ..Default::default()
        })
    }

    fn logout(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("logout");
        Ok(GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        })
    }
}

#[gpui_kit::test]
fn shell_sidebar_github_clicks_drive_the_bridge(cx: &mut TestAppContext) {
    use ss_gui_kit::shell::ShellView;

    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingSidebarGitHubBridge::default());
    let (handle, view) = common::open_window(cx, None, |_, cx| cx.new(ShellView::new));
    cx.update(|cx| view.update(cx, |view, _| view.set_github_auth_bridge(bridge.clone())));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-github-entry", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["login"]);
    cx.update(|cx| assert_eq!(view.read(cx).github_auth().state, "connected"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("sidebar-github-refresh").visible());
        window.click("sidebar-github-refresh", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["login", "refresh"]);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("sidebar-github-logout", cx);
    })
    .unwrap();
    assert_eq!(
        bridge.calls.borrow().as_slice(),
        &["login", "refresh", "logout"]
    );
    cx.update(|cx| assert_eq!(view.read(cx).github_auth().state, "signed_out"));
}

#[gpui_kit::test]
fn channel_refresh_and_logout_share_the_sidebar_session(cx: &mut TestAppContext) {
    use ss_gui_kit::{events::ShellEvent, shell::ShellView};
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingSidebarGitHubBridge::default());
    let (handle, view) = common::open_window(cx, None, |_, cx| cx.new(ShellView::new));
    cx.update(|cx| {
        view.update(cx, |shell, cx| {
            shell.set_github_auth_bridge(bridge.clone());
            let bus = shell.bus().unwrap().clone();
            bus.update(cx, |_, cx| {
                cx.emit(ShellEvent::RequestChannelsScope);
                cx.emit(ShellEvent::GitHubExpired);
            });
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-refresh-auth", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("channels-sign-out", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["refresh", "logout"]);
    cx.update(|cx| assert_eq!(view.read(cx).github_auth().state, "signed_out"));
}
