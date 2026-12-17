//! task-19 GitHub 登录全链修复：sidebar 设备流轮询 + github_sign_in_view 的 start/poll/cancel。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::my_skills::github_sign_in_view::GitHubSignInBridge;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;
use ss_gui_kit::shell::ShellView;
use ss_gui_kit::sidebar_github::{
    GitHubAuthSummary, SidebarGitHubBridge, shared_github_auth_facade,
    summary_from_device_flow_poll,
};
use ss_skills::github_auth::{
    DeviceAuthorization, DeviceFlowPoll, GitHubConnectionStatus, GitHubIdentity,
};

fn connected_connection(login: &str) -> GitHubConnectionStatus {
    GitHubConnectionStatus::Connected {
        identity: GitHubIdentity {
            id: 1,
            login: login.into(),
            avatar_url: None,
        },
        access_expires_at: None,
    }
}

fn authorization() -> DeviceAuthorization {
    DeviceAuthorization {
        user_code: "ABCD-1234".into(),
        verification_uri: "https://github.com/login/device".into(),
        expires_at: chrono::Utc::now() + chrono::Duration::minutes(15),
        interval_seconds: 5,
    }
}

#[test]
fn shared_github_auth_facade_is_a_process_wide_singleton() {
    let first: *const _ = shared_github_auth_facade();
    let second: *const _ = shared_github_auth_facade();
    assert_eq!(first, second);
}

#[test]
fn device_flow_poll_maps_to_sidebar_summary() {
    let pending = summary_from_device_flow_poll(DeviceFlowPoll::Pending {
        retry_after_seconds: 5,
    })
    .unwrap();
    assert!(pending.polling);
    assert_eq!(pending.state, "unknown");

    let connected = summary_from_device_flow_poll(DeviceFlowPoll::Connected {
        connection: connected_connection("octo"),
    })
    .unwrap();
    assert_eq!(connected.state, "connected");
    assert_eq!(connected.login.as_deref(), Some("octo"));
    assert!(!connected.polling);

    assert!(summary_from_device_flow_poll(DeviceFlowPoll::Denied).is_err());
    assert!(summary_from_device_flow_poll(DeviceFlowPoll::Expired).is_err());
}

#[derive(Default)]
struct PollingSidebarBridge {
    calls: RefCell<Vec<&'static str>>,
    polls: Cell<usize>,
}

impl SidebarGitHubBridge for PollingSidebarBridge {
    fn summary(&self) -> GitHubAuthSummary {
        GitHubAuthSummary::default()
    }

    fn login(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("login");
        Err("login must not be called while a device flow is polling".into())
    }

    fn poll(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("poll");
        let n = self.polls.get() + 1;
        self.polls.set(n);
        if n == 1 {
            Ok(GitHubAuthSummary {
                polling: true,
                ..Default::default()
            })
        } else {
            Ok(GitHubAuthSummary {
                state: "connected".into(),
                login: Some("octo".into()),
                ..Default::default()
            })
        }
    }

    fn refresh(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("refresh");
        Ok(self.summary())
    }

    fn logout(&self) -> Result<GitHubAuthSummary, String> {
        self.calls.borrow_mut().push("logout");
        Ok(GitHubAuthSummary::default())
    }
}

#[gpui_kit::test]
fn sidebar_click_while_polling_polls_the_device_flow_then_connects(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(PollingSidebarBridge::default());
    let (handle, view) = common::open_window(cx, None, |_, cx| cx.new(ShellView::new));
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.set_github_auth_bridge(bridge.clone());
            view.set_github_auth(GitHubAuthSummary {
                polling: true,
                user_code: Some("ABCD".into()),
                ..Default::default()
            });
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-github-entry", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["poll"]);
    cx.update(|cx| {
        let summary = view.read(cx).github_auth();
        assert!(summary.polling);
        assert_eq!(summary.user_code.as_deref(), Some("ABCD"));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-github-entry", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["poll", "poll"]);
    cx.update(|cx| {
        let summary = view.read(cx).github_auth();
        assert_eq!(summary.state, "connected");
        assert_eq!(summary.login.as_deref(), Some("octo"));
        assert!(!summary.polling);
    });
}

struct FakeGitHubSignInBridge {
    calls: RefCell<Vec<&'static str>>,
    poll_results: RefCell<Vec<DeviceFlowPoll>>,
}

impl Default for FakeGitHubSignInBridge {
    fn default() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            poll_results: RefCell::new(Vec::new()),
        }
    }
}

impl GitHubSignInBridge for FakeGitHubSignInBridge {
    fn start(&self) -> Result<DeviceAuthorization, String> {
        self.calls.borrow_mut().push("start");
        Ok(authorization())
    }

    fn poll(&self) -> Result<DeviceFlowPoll, String> {
        self.calls.borrow_mut().push("poll");
        let mut results = self.poll_results.borrow_mut();
        if results.is_empty() {
            Ok(DeviceFlowPoll::Pending {
                retry_after_seconds: 5,
            })
        } else {
            Ok(results.remove(0))
        }
    }

    fn cancel(&self) -> bool {
        self.calls.borrow_mut().push("cancel");
        true
    }
}

#[gpui_kit::test]
fn github_sign_in_retry_starts_device_flow_and_poll_reaches_connected(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeGitHubSignInBridge::default());
    let page = MySkillsPage {
        github_sign_in_open: true,
        github_sign_in_phase: "failed".into(),
        github_sign_in_error: "boom".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_github_sign_in_bridge(bridge.clone())));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("github-sign-in-retry", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["start"]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.github_sign_in_phase, "waiting");
        assert_eq!(page.github_sign_in_code, "ABCD-1234");
        assert_eq!(page.github_sign_in_uri, "https://github.com/login/device");
        assert!(page.github_sign_in_error.is_empty());
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("github-sign-in-poll", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.github_sign_in_open);
        assert_eq!(page.github_sign_in_phase, "waiting");
    });

    bridge
        .poll_results
        .borrow_mut()
        .push(DeviceFlowPoll::Connected {
            connection: connected_connection("octo"),
        });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("github-sign-in-poll", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["start", "poll", "poll"]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.github_sign_in_open);
        assert!(page.channels_connected);
        assert_eq!(
            page.state.github.as_ref().and_then(|s| s.login.as_deref()),
            Some("octo")
        );
    });
}

#[gpui_kit::test]
fn github_sign_in_veil_only_dismisses_but_explicit_cancel_cancels_the_flow(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeGitHubSignInBridge::default());
    let page = MySkillsPage {
        github_sign_in_open: true,
        github_sign_in_phase: "waiting".into(),
        github_sign_in_code: "ABCD-1234".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_github_sign_in_bridge(bridge.clone())));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click_at("github-sign-in-veil", gpui_kit::point(px(4.0), px(4.0)), cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).github_sign_in_open));
    assert!(
        bridge.calls.borrow().is_empty(),
        "veil must not cancel the pending flow"
    );

    cx.update(|cx| view.update(cx, |page, _| page.github_sign_in_open = true));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("github-sign-in-cancel", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["cancel"]);
    cx.update(|cx| assert!(!view.read(cx).github_sign_in_open));
}

#[gpui_kit::test]
fn publish_modal_sign_in_branch_opens_the_device_flow_dialog(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeGitHubSignInBridge::default());
    let page = MySkillsPage {
        publish_skill_name: "sample".into(),
        publish_open: true,
        publish_phase: "not_authenticated".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_github_sign_in_bridge(bridge.clone())));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("publish-sign-in", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["start"]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.github_sign_in_open);
        assert_eq!(page.github_sign_in_phase, "waiting");
        assert_eq!(page.github_sign_in_code, "ABCD-1234");
    });
    bridge
        .poll_results
        .borrow_mut()
        .push(DeviceFlowPoll::Connected {
            connection: connected_connection("octo"),
        });
    view.update(cx, |page, cx| page.poll_github_sign_in(cx));
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.github_sign_in_open);
        assert!(page.publish_open);
        assert_eq!(page.publish_phase, "ready");
        assert_eq!(page.publish_epoch, 1);
    });
}

#[gpui_kit::test]
fn open_github_sign_in_is_the_shared_entry_that_starts_the_flow(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeGitHubSignInBridge::default());
    let page = MySkillsPage::default();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_github_sign_in_bridge(bridge.clone()));
        view.update(cx, |page, cx| page.open_github_sign_in(cx));
    });
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    assert_eq!(bridge.calls.borrow().as_slice(), &["start"]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.github_sign_in_open);
        assert_eq!(page.github_sign_in_phase, "waiting");
        assert_eq!(page.github_sign_in_code, "ABCD-1234");
    });
}

#[gpui_kit::test]
fn hidden_device_flow_honors_server_backoff_and_reopens_without_restarting(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeGitHubSignInBridge::default());
    bridge.poll_results.borrow_mut().extend([
        DeviceFlowPoll::SlowDown {
            retry_after_seconds: 8,
        },
        DeviceFlowPoll::Connected {
            connection: connected_connection("octo"),
        },
    ]);
    let (_, view) = common::open_window(cx, Some(size(px(960.), px(650.))), |_, cx| {
        cx.new(|_| MySkillsPage::default())
    });
    cx.update(|cx| {
        view.update(cx, |page, cx| {
            page.set_github_sign_in_bridge(bridge.clone());
            page.open_github_sign_in(cx);
            page.dismiss_github_sign_in(cx);
        })
    });
    for second in 1..=13 {
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        if second == 6 {
            cx.update(|cx| view.update(cx, |page, cx| page.open_github_sign_in(cx)));
        }
        let expected_calls = if second < 5 {
            1
        } else if second < 13 {
            2
        } else {
            3
        };
        assert_eq!(
            bridge.calls.borrow().len(),
            expected_calls,
            "second {second}"
        );
    }
    cx.update(|cx| assert!(view.read(cx).channels_connected));
    assert_eq!(&*bridge.calls.borrow(), &["start", "poll", "poll"]);
}
