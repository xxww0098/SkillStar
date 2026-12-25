//! 侧栏 GitHub 入口（Kit `tests/sidebar_github.rs`，和 `github_auth_wiring.rs` 里经侧栏走
//! 的那一段）：入口画出来什么样、点了之后桥上收到什么、共享频道工作区的「重新授权 /
//! 退出登录」和它是同一条会话、登录弹层的阶段怎么改入口的文字。
//!
//! Kit 的入口由壳持有、壳替它调桥；nsh 的入口归技能页（壳经 `sidebar_entry` 来取），
//! 所以这些都在页面的夹具里钉，壳里画出来什么样另见 `shell/tests_pages.rs`。

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::install_shell_subscriptions;
use crate::{
    events::ShellEvent,
    i18n::Locale,
    page::Cx,
    pages::my_skills::{
        MySkillsPage,
        sidebar_github::{GitHubAuthSummary, SidebarGitHubBridge},
        sidebar_github_view::sidebar_github_entry,
    },
    test_support::{
        self, Steps, WithSteps,
        geom::{label, takes_presses, visible},
    },
};

fn unlocked<T>(slot: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    slot.lock().expect("a test slot is never poisoned")
}

/// 记录桥在测试线程上的那一份句柄（`Send`）：`calls` 是桥收到的调用，`summary` 是它报的
/// 摘要，`refreshed` 是「刷新」的回包（`None` 照旧连着；测试随时改）。
#[derive(Clone, Default)]
pub(crate) struct Recording {
    pub calls: Arc<Mutex<Vec<&'static str>>>,
    pub summary: Arc<Mutex<GitHubAuthSummary>>,
    pub refreshed: Arc<Mutex<Option<GitHubAuthSummary>>>,
}

impl Recording {
    /// 报「连着 `login`」的一份。
    pub(crate) fn connected(login: &str) -> Self {
        Self {
            summary: Arc::new(Mutex::new(GitHubAuthSummary {
                state: "connected".into(),
                login: Some(login.to_string()),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    pub(crate) fn calls(&self) -> Vec<&'static str> {
        unlocked(&self.calls).clone()
    }
}

/// 记调用的侧栏桥（在引擎线程上拼出来装进页面）。没有 `worker`：调用在页面上直接跑。
pub(crate) struct RecordingSidebarBridge(pub(crate) Recording);

impl SidebarGitHubBridge for RecordingSidebarBridge {
    fn summary(&self) -> GitHubAuthSummary {
        unlocked(&self.0.summary).clone()
    }
    fn refresh(&self) -> Result<GitHubAuthSummary, String> {
        unlocked(&self.0.calls).push("refresh");
        Ok(unlocked(&self.0.refreshed).clone().unwrap_or_else(|| {
            GitHubAuthSummary {
                state: "connected".into(),
                login: unlocked(&self.0.summary).login.clone(),
                ..Default::default()
            }
        }))
    }
    fn logout(&self) -> Result<GitHubAuthSummary, String> {
        unlocked(&self.0.calls).push("logout");
        Ok(GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        })
    }
}

/// 等桥收到恰好 `expected` 这些调用（刷新走事件订阅，是延后到页面上的）。
fn wait_calls(recording: &Recording, expected: &[&'static str]) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while recording.calls() != expected {
        assert!(
            Instant::now() < deadline,
            "the bridge never saw {expected:?}: {:?}",
            recording.calls()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 等入口的状态文字变成 `text`（回包经事件订阅落回来，是延后到页面上的）。
fn wait_label(app: &mut Headless, text: &str) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if label(app, "id:sidebar-github-status") == text {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("the entry never read {text:?}"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 只装着侧栏入口的窗口。壳里入口挂在侧栏重画的区域里、每次照此刻的摘要现搭；夹具照
/// 同款把它放进跟页面重画的区域（`page::repaint`）。
#[component]
fn EntryHarness(props: WithSteps<MySkillsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(MySkillsPage::default());
    steps.listen(&page);
    let entry_page = page.clone();
    test_support::window(move || {
        let entry_page = entry_page.clone();
        crate::page::repaint(
            {
                let entry_page = entry_page.clone();
                move || {
                    entry_page.dirty_signal().map(|signal| signal.get());
                }
            },
            {
                let entry_page = entry_page.clone();
                move || {
                    let cx = entry_page.clone();
                    view()
                        .test_id("entry-host")
                        .w(px(232.0))
                        .flex()
                        .items_center()
                        .child(entry_page.read(|page| {
                            sidebar_github_entry(&page.github_auth, page.locale, false, &cx)
                        }))
                }
            },
        )
    })
}

fn open_entry(steps: &Arc<Steps<MySkillsPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<EntryHarness>(move || WithSteps(steps.clone())))
}

/// 装上跨页订阅和记录桥，说英文。
fn install(
    steps: &Arc<Steps<MySkillsPage>>,
    app: &mut Headless,
    recording: Recording,
) {
    steps.step(app, |_page, cx| install_shell_subscriptions(cx));
    steps.step(app, |page, cx| {
        page.locale = Locale::En;
        page.set_github_bridge(Rc::new(RecordingSidebarBridge(recording)));
        cx.notify();
    });
}

/// 连着的时候入口写登录名，右边有「刷新」「退出」。（Kit
/// `connected_sidebar_github_entry_shows_status_refresh_and_logout`）
#[test]
fn a_connected_entry_shows_the_login_with_refresh_and_logout() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_entry(&steps);
    install(&steps, &mut app, Recording::connected("octo"));
    app.wait_for("id:sidebar-github-logout")?;
    assert_eq!(label(&app, "id:sidebar-github-status"), "@octo");
    assert!(visible(&app, "id:sidebar-github-refresh"));
    assert!(takes_presses(&app, "id:sidebar-github-refresh"));
    Ok(())
}

/// 「刷新」「退出」各自驱动桥、互不串扰，入口跟着回包改文字：刷新回来还是连着的就照旧；
/// 回来是「已过期」写 Expired、收走「退出」；退出之后写回 Sign in，两个小动作都没了。
/// （Kit `sidebar_github_handlers_fire_for_the_three_buttons` +
/// `shell_sidebar_github_clicks_drive_the_bridge`）
#[test]
fn the_two_actions_drive_the_bridge_and_the_entry_follows() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_entry(&steps);
    let recording = Recording::connected("octo");
    install(&steps, &mut app, recording.clone());
    app.wait_for("id:sidebar-github-logout")?;

    app.press("id:sidebar-github-refresh")?;
    wait_calls(&recording, &["refresh"]);
    assert_eq!(
        label(&app, "id:sidebar-github-status"),
        "@octo",
        "a refresh that stays connected changes nothing"
    );
    assert!(
        visible(&app, "id:sidebar-github-logout"),
        "refreshing does not log out"
    );

    *unlocked(&recording.refreshed) = Some(GitHubAuthSummary {
        state: "expired".into(),
        login: Some("octo".into()),
        ..Default::default()
    });
    app.press("id:sidebar-github-refresh")?;
    wait_calls(&recording, &["refresh", "refresh"]);
    wait_label(&mut app, "Expired")?;
    assert!(
        !visible(&app, "id:sidebar-github-logout"),
        "an expired session has no sign-out"
    );
    assert!(
        visible(&app, "id:sidebar-github-refresh"),
        "an expired session keeps refresh"
    );

    *unlocked(&recording.refreshed) = None;
    app.press("id:sidebar-github-refresh")?;
    wait_calls(&recording, &["refresh", "refresh", "refresh"]);
    app.wait_for("id:sidebar-github-logout")?;
    app.press("id:sidebar-github-logout")?;
    wait_calls(&recording, &["refresh", "refresh", "refresh", "logout"]);
    wait_label(&mut app, "Sign in")?;
    assert!(
        !visible(&app, "id:sidebar-github-refresh") && !visible(&app, "id:sidebar-github-logout"),
        "signed out: just the entry"
    );
    Ok(())
}

/// 没登录时点入口开的是这一页的登录弹层（设备授权由它发起）；弹层等着授权的时候入口
/// 写「Authorizing…」——登录弹层的阶段经 `GitHubFlowChanged` 改入口的文字。（Kit 壳对
/// `GitHubFlowChanged` 的处理；侧栏自己轮询设备授权的那条路 nsh 没有，见 D-144）
#[test]
fn a_signed_out_entry_opens_the_sign_in_flow_and_shows_it_is_waiting() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_entry(&steps);
    let recording = Recording::default();
    install(&steps, &mut app, recording.clone());
    app.wait_for("id:sidebar-github-entry")?;
    assert_eq!(label(&app, "id:sidebar-github-status"), "Sign in");
    app.press("id:sidebar-github-entry")?;
    let phase = steps.until(&mut app, "the sign-in flow starts", |page| {
        page.github_sign_in_open
            .then(|| page.github_sign_in_phase.clone())
    });
    // 夹具没装登录桥：弹层直接停在「等待授权」。
    assert_eq!(phase, "waiting");
    steps.until(&mut app, "the entry follows the flow", |page| {
        page.github_auth.polling.then_some(())
    });
    wait_label(&mut app, "Authorizing\u{2026}")?;
    assert!(
        recording.calls().is_empty(),
        "opening the dialog does not touch the sidebar bridge: {:?}",
        recording.calls()
    );
    // 等待授权时再点入口：弹层开着、设备流不重启、侧栏桥照旧一下不碰（Kit 的
    // `sidebar_click_while_polling_polls_the_device_flow_then_connects` 在产品入口上的那
    // 一条：产品把 `github_hosted` 置真，等待中再点走的就是页面的登录弹层）。
    let generation = steps.step(&mut app, |page, _cx| page.github_generation);
    app.press("id:sidebar-github-entry")?;
    let after = steps.step(&mut app, |page, _cx| {
        (
            page.github_sign_in_open,
            page.github_sign_in_phase.clone(),
            page.github_auth.polling,
            page.github_generation,
        )
    });
    assert!(after.0, "the sign-in dialog stays open");
    assert_eq!(after.1, "waiting", "the flow keeps waiting for the same grant");
    assert!(after.2, "the entry keeps saying it is authorizing");
    assert_eq!(after.3, generation, "a press while polling restarts nothing");
    assert!(
        recording.calls().is_empty(),
        "the press while polling never falls back to the sidebar bridge: {:?}",
        recording.calls()
    );
    Ok(())
}

/// 共享频道工作区的「重新授权」「退出登录」和侧栏入口是同一条会话：频道报令牌过期后
/// 入口写「已过期」、工作区出「重新授权」；点它走桥的 `refresh`，连上了就换出「退出
/// 登录」；点它走桥的 `logout`，入口回到未登录。（Kit
/// `channel_refresh_and_logout_share_the_sidebar_session`）
#[test]
fn channel_refresh_and_sign_out_share_the_entry_session() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = super::open(&steps);
    let recording = Recording::connected("octo");
    install(&steps, &mut app, recording.clone());
    assert!(recording.calls().is_empty());
    steps.step(&mut app, |page, cx| {
        page.emit_channel_event(ShellEvent::RequestChannelsScope, cx);
        page.emit_channel_event(ShellEvent::GitHubExpired, cx);
    });
    steps.until(&mut app, "the entry turns expired", |page| {
        (page.github_auth.state == "expired" && page.channels_auth_expired)
            .then_some(())
    });
    app.wait_for("id:channels-refresh-auth")?;
    app.press("id:channels-refresh-auth")?;
    wait_calls(&recording, &["refresh"]);
    app.wait_for("id:channels-sign-out")?;
    steps.until(&mut app, "the refresh reconnects", |page| {
        page.channels_connected.then_some(())
    });
    app.press("id:channels-sign-out")?;
    wait_calls(&recording, &["refresh", "logout"]);
    let (state, connected) = steps.until(&mut app, "the entry is signed out", |page| {
        (page.github_auth.state == "signed_out").then_some((page.github_auth.state.clone(), page.channels_connected))
    });
    assert_eq!(state, "signed_out");
    assert!(!connected);
    Ok(())
}
