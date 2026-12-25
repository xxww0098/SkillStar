//! GitHub 设备授权：发布弹窗的未登录分支、共享入口、隐藏中的退避与重开、
//! 遮罩只收层显式取消才调桥（Kit 的 github_auth_wiring 页面级用例）。

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use crate::{
    i18n::Locale,
    pages::my_skills::{github_sign_in_view::GitHubSignInBridge, state::MySkillsState},
    test_support::Steps,
};

use super::super::open_with_state;
use super::fixtures::lines;


/// 记桥调用的 GitHub 登录假桥：`start` 给一枚码，`poll` 吃预置的回包。
#[derive(Default)]
struct FakeGitHub {
    calls: Arc<Mutex<Vec<String>>>,
    poll: Arc<Mutex<Option<Result<ss_skills::github_auth::DeviceFlowPoll, String>>>>,
}

impl GitHubSignInBridge for FakeGitHub {
    fn start(&self) -> Result<ss_skills::github_auth::DeviceAuthorization, String> {
        self.calls.lock().unwrap().push("start".into());
        Ok(ss_skills::github_auth::DeviceAuthorization {
            user_code: "ABCD-1234".into(),
            verification_uri: "https://github.com/login/device".into(),
            expires_at: chrono::Utc::now() + std::time::Duration::from_secs(600),
            // 一小时的间隔：无头里页面的秒针任务按真实时间走，别让它抢在
            // 用例手动按「检查授权」之前自己轮询（hidden 的退避值覆盖它）。
            interval_seconds: 3600,
        })
    }

    fn poll(&self) -> Result<ss_skills::github_auth::DeviceFlowPoll, String> {
        self.calls.lock().unwrap().push("poll".into());
        match self.poll.lock().unwrap().take() {
            Some(result) => result,
            None => Ok(ss_skills::github_auth::DeviceFlowPoll::Pending {
                retry_after_seconds: 1,
            }),
        }
    }

    fn cancel(&self) -> bool {
        self.calls.lock().unwrap().push("cancel".into());
        true
    }
}


/// 发布弹窗的「未登录」分支：登录层走同一入口拿到码；连上后回到发布相重跑预检
/// （Kit 的 `publish_modal_sign_in_branch_opens_the_device_flow_dialog`）。
#[test]
fn publish_sign_in_branch_opens_the_device_flow() -> Result<(), String> {
    use ss_skills::github_auth::{DeviceFlowPoll, GitHubConnectionStatus, GitHubIdentity};
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.publish_skill_name = "sample".into();
        page.publish_open = true;
        page.publish_phase = "not_authenticated".into();
        cx.notify();
    });
    app.press("id:publish-sign-in")?;
    assert_eq!(lines(&calls), ["start".to_string()]);
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.github_sign_in_phase.clone(),
            page.github_sign_in_code.clone(),
        )
    });
    assert!(state.0);
    assert_eq!(state.1, "waiting");
    assert_eq!(state.2, "ABCD-1234");
    *poll.lock().unwrap() = Some(Ok(DeviceFlowPoll::Connected {
        connection: GitHubConnectionStatus::Connected {
            identity: GitHubIdentity {
                id: 1,
                login: "octo".into(),
                avatar_url: None,
            },
            access_expires_at: None,
        },
    }));
    steps.step(&mut app, |page, cx| page.poll_github_sign_in(cx));
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.publish_open,
            page.publish_phase.clone(),
            page.publish_epoch,
        )
    });
    assert!(!state.0);
    assert!(state.1);
    assert_eq!(state.2, "ready");
    assert_eq!(state.3, 1);
    Ok(())
}

/// `open_github_sign_in` 是共享入口：开层并发起设备流拿到码
/// （Kit 的 `open_github_sign_in_is_the_shared_entry_that_starts_the_flow`）。
#[test]
fn open_github_sign_in_is_the_shared_entry() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.open_github_sign_in(cx);
    });
    assert_eq!(lines(&calls), ["start".to_string()]);
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.github_sign_in_phase.clone(),
            page.github_sign_in_code.clone(),
        )
    });
    assert!(state.0);
    assert_eq!(state.1, "waiting");
    assert_eq!(state.2, "ABCD-1234");
    Ok(())
}

/// 藏起来的设备流认服务端的退避、重开不重启：dismiss 后再 open，桥只 start 一次、
/// 码还在；poll 回 SlowDown 时下一轮的间隔照服务端给的来（Kit 的
/// `hidden_device_flow_honors_server_backoff_and_reopens_without_restarting`；
/// 无头里 timer 是真实时间，十三秒的节奏不跑，钉退避值与不重启这两段）。
#[test]
fn hidden_device_flow_honors_server_backoff_and_reopens_without_restarting() -> Result<(), String> {
    use ss_skills::github_auth::DeviceFlowPoll;
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.open_github_sign_in(cx);
        page.dismiss_github_sign_in(cx);
    });
    assert_eq!(lines(&calls), ["start".to_string()]);
    // 重开：phase 还在 waiting → 流程不重启，码还在，桥没有第二次 start。
    steps.step(&mut app, |page, cx| page.open_github_sign_in(cx));
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.github_sign_in_phase.clone(),
            page.github_sign_in_code.clone(),
        )
    });
    assert!(state.0, "the layer reopens");
    assert_eq!(state.1, "waiting", "the pending flow is not restarted");
    assert_eq!(state.2, "ABCD-1234", "the user code survives the dismiss");
    assert_eq!(
        lines(&calls),
        ["start".to_string()],
        "reopening does not restart the flow"
    );
    // 服务端退避：SlowDown 的 retry_after_seconds 就是下一轮的间隔。
    *poll.lock().unwrap() = Some(Ok(DeviceFlowPoll::SlowDown {
        retry_after_seconds: 8,
    }));
    steps.step(&mut app, |page, cx| page.poll_github_sign_in(cx));
    let next = steps.step(&mut app, |page, _cx| {
        (page.github_next_poll, page.github_poll_busy)
    });
    assert_eq!(next.0, 8, "the server backoff is honored");
    assert!(!next.1, "the poll round finished");
    Ok(())
}

/// 弹层的遮罩（与 Esc 同一 `on_close`）只收层、不动流程；显式「取消」才调桥
/// （Kit 的 `github_sign_in_veil_only_dismisses_but_explicit_cancel_cancels_the_flow`）。
#[test]
fn the_github_veil_dismisses_without_cancelling_and_cancel_cancels_the_flow() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.open_github_sign_in(cx);
    });
    assert_eq!(lines(&calls), ["start".to_string()]);
    // Esc 收层：遮罩按压与 Esc 都走同一 on_close，桥不该收到 cancel。
    app.press_keys(&["Escape"])?;
    let dismissed = steps.step(&mut app, |page, _cx| page.github_sign_in_open);
    assert!(!dismissed, "the veil only dismisses the layer");
    assert_eq!(
        lines(&calls),
        ["start".to_string()],
        "dismissing must not cancel the pending flow"
    );
    // 重开（不重启流程）再显式取消：桥收到 cancel，层收掉。
    steps.step(&mut app, |page, cx| {
        page.github_sign_in_open = true;
        cx.notify();
    });
    app.wait_for("id:github-sign-in-code")?;
    app.press("id:github-sign-in-cancel")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.github_sign_in_open, page.github_sign_in_phase.clone())
    });
    assert!(!state.0, "cancel dismisses the layer");
    assert_eq!(state.1, "", "cancel clears the phase");
    assert_eq!(
        lines(&calls),
        ["start".to_string(), "cancel".to_string()],
        "the explicit cancel reaches the bridge"
    );
    Ok(())
}

/// 失败相的「重试」重新发起设备流：桥先收到 start，拿到码落回等待相；「检查授权」
/// 先停在等待相，服务端回「已连上」就收层、把频道与技能库的 GitHub 状态接上
/// （Kit 的 `github_sign_in_retry_starts_device_flow_and_poll_reaches_connected`）。
#[test]
fn retry_starts_the_device_flow_and_poll_reaches_connected() -> Result<(), String> {
    use ss_skills::github_auth::{DeviceFlowPoll, GitHubConnectionStatus, GitHubIdentity};
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.github_sign_in_open = true;
        page.github_sign_in_phase = "failed".into();
        page.github_sign_in_error = "boom".into();
        cx.notify();
    });
    app.wait_for("id:github-sign-in-retry")?;
    app.press("id:github-sign-in-retry")?;
    assert_eq!(lines(&calls), ["start".to_string()]);
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_phase.clone(),
            page.github_sign_in_code.clone(),
            page.github_sign_in_error.clone(),
        )
    });
    assert_eq!(state.0, "waiting");
    assert_eq!(state.1, "ABCD-1234");
    assert_eq!(state.2, "", "the retry clears the old error");
    // 服务器还没说话：层开着、停在等待相。
    app.wait_for("id:github-sign-in-poll")?;
    app.press("id:github-sign-in-poll")?;
    let state = steps.step(&mut app, |page, _cx| {
        (page.github_sign_in_open, page.github_sign_in_phase.clone())
    });
    assert!(state.0);
    assert_eq!(state.1, "waiting");
    assert_eq!(lines(&calls), ["start".to_string(), "poll".to_string()]);
    // 回包「已连上」：层收掉、频道连上、技能库里的 GitHub 状态写上登录名。
    *poll.lock().unwrap() = Some(Ok(DeviceFlowPoll::Connected {
        connection: GitHubConnectionStatus::Connected {
            identity: GitHubIdentity {
                id: 1,
                login: "octo".into(),
                avatar_url: None,
            },
            access_expires_at: None,
        },
    }));
    app.press("id:github-sign-in-poll")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.channels_connected,
            page.state
                .github
                .clone()
                .and_then(|github| github.login),
        )
    });
    assert!(!state.0, "the layer closes once connected");
    assert!(state.1, "the channels scope follows the connection");
    assert_eq!(state.2.as_deref(), Some("octo"));
    Ok(())
}

/// 等待授权时服务端回「拒绝授权」或「码过期」：层落到失败相，各写各的话，频道那边的
/// 连接状态不动（Kit 的 `github_auth_denied_and_expired_polls_fail_the_flow`）。
#[test]
fn denied_and_expired_polls_fail_the_flow_with_their_own_messages() -> Result<(), String> {
    use ss_skills::github_auth::DeviceFlowPoll;
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let poll = Arc::new(Mutex::new(None));
    let calls_in = calls.clone();
    let poll_in = poll.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(FakeGitHub {
            calls: calls_in,
            poll: poll_in,
        });
        page.set_github_sign_in_bridge(fake as Rc<dyn GitHubSignInBridge>);
        page.github_sign_in_open = true;
        page.github_sign_in_phase = "waiting".into();
        page.github_sign_in_code = "ABCD-1234".into();
        cx.notify();
    });
    // 拒绝授权：失败相写「你拒绝了本次 GitHub 授权」。
    *poll.lock().unwrap() = Some(Ok(DeviceFlowPoll::Denied));
    app.wait_for("id:github-sign-in-poll")?;
    app.press("id:github-sign-in-poll")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_phase.clone(),
            page.github_sign_in_error.clone(),
            page.channels_connected,
        )
    });
    let denied = crate::i18n::t(Locale::default(), "settings.githubAuthDenied").to_owned();
    assert_eq!(state.0, "failed");
    assert_eq!(state.1, denied);
    assert!(!state.2, "a denied poll connects nothing");
    // 失败相的错误话画在层上；重试回到等待相。
    app.wait_for("id:github-sign-in-error")?;
    app.press("id:github-sign-in-retry")?;
    app.wait_for("id:github-sign-in-poll")?;
    // 码过期：另一句话。
    *poll.lock().unwrap() = Some(Ok(DeviceFlowPoll::Expired));
    app.press("id:github-sign-in-poll")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_phase.clone(),
            page.github_sign_in_error.clone(),
            page.channels_connected,
        )
    });
    let expired = crate::i18n::t(Locale::default(), "settings.githubAuthExpired").to_owned();
    assert_eq!(state.0, "failed");
    assert_eq!(state.1, expired);
    assert!(!state.2, "an expired poll connects nothing");
    // 第一轮是摆上去的等待相（没经 start）；重试那一轮先 start 再 poll。
    assert_eq!(
        lines(&calls),
        ["poll".to_string(), "start".to_string(), "poll".to_string()],
        "the retry starts the device flow and each round polls once"
    );
    Ok(())
}
