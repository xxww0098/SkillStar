//! 账号页错峰自动刷新调度器的集成测试：启动与选项变更后按间隔走 bridge.refresh。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::bridge::AccountsBridge;
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{
    AccountView, ActivateOutcome, AgentRow, CheckInOutcome, CheckInState, LoginStart,
    RestartOutcome, StartLoginOptions, UseResetCardOutcome,
};
use ss_gui_kit::pages::accounts::view::AccountsPage;

#[derive(Default, Clone)]
struct FakeBridge {
    threaded: bool,
    check_result: CheckInOutcome,
    log: Arc<Mutex<Vec<String>>>,
    refresh_result: RefCell<Option<Result<AccountView, String>>>,
}

impl FakeBridge {
    fn record(&self, line: impl Into<String>) {
        self.log.lock().unwrap().push(line.into());
    }

    fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

impl AccountsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn AccountsBridge + Send>> {
        if self.threaded {
            Some(Box::new(self.clone()))
        } else {
            None
        }
    }

    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("refresh:{id}"));
        match self.refresh_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: id.to_string(),
                agent: "codex".to_string(),
                display_name: "Auto Refreshed".to_string(),
                ..Default::default()
            }),
        }
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        self.record(format!("activate:{id}"));
        Ok(ActivateOutcome::default())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.record(format!("remove:{id}"));
        Ok(())
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("check_in:{id}"));
        Ok(AccountView::default())
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        self.record(format!("set_auto_check_in:{id}:{enabled}"));
        Ok(AccountView {
            auto_check_in: Some(enabled),
            supports_check_in: Some(true),
            check_in: Some(CheckInState {
                outcome: self.check_result,
                message: Some("Try again later".to_owned()),
                ask_again_at: i64::MAX,
                ..Default::default()
            }),
            ..account(id)
        })
    }

    fn start_login(&self, agent: &str, _options: &StartLoginOptions) -> Result<LoginStart, String> {
        self.record(format!("start_login:{agent}"));
        Ok(LoginStart::default())
    }

    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
        self.record(format!("submit_callback:{login_id}:{text}"));
        Ok(())
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        self.record(format!("finish_login:{login_id}"));
        Ok(AccountView::default())
    }

    fn cancel_login(&self, login_id: &str) {
        self.record(format!("cancel_login:{login_id}"));
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_token:{agent}:{payload}"));
        Ok(AccountView::default())
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_local:{agent}"));
        Ok(AccountView::default())
    }

    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
        self.record(format!("restart_client:{id}"));
        Ok(RestartOutcome::default())
    }

    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
        self.record(format!("use_reset_card:{id}:{window}"));
        Ok(UseResetCardOutcome {
            account: AccountView {
                display_name: "After reset".into(),
                ..account(id)
            },
            ..Default::default()
        })
    }

    fn save_auto_refresh(&self, ms: Option<i64>) -> Result<(), String> {
        self.record(format!(
            "save_auto_refresh:{}",
            ms.map_or_else(|| "off".to_string(), |value| value.to_string())
        ));
        Ok(())
    }
}

fn account(id: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: "codex".to_string(),
        display_name: format!("Account {id}"),
        ..Default::default()
    }
}

fn state_with(accounts: Vec<AccountView>) -> AccountsState {
    AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        agents: vec![AgentRow {
            id: "codex".to_string(),
            display_name: "Codex".to_string(),
            ..Default::default()
        }],
        accounts,
        ..Default::default()
    }
}

#[gpui_kit::test]
fn auto_refresh_scheduler_fires_after_the_interval_and_reads_the_new_view(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut state = state_with(vec![account("a")]);
    state.auto_refresh_interval = Some(30_000);
    let page = AccountsPage {
        state,
        bridge: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());

    // 30s 周期、1 个账号：步进最大 34.5s，35s 必触发一次。
    cx.executor().advance_clock(Duration::from_millis(35_000));
    cx.run_until_parked();
    let log = fake.take_log();
    assert_eq!(log, vec!["refresh:a".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.accounts[0].display_name, "Auto Refreshed");
        assert!(
            page.auto_refresh_scheduler
                .slots
                .get("a")
                .is_some_and(|slot| slot.last_refreshed_at.is_some())
        );
    });

    // 再过一轮：调度器继续按间隔走下一拍。
    cx.executor().advance_clock(Duration::from_millis(40_000));
    cx.run_until_parked();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
}

#[gpui_kit::test]
fn set_auto_refresh_interval_starts_and_stops_the_scheduler(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let page = AccountsPage {
        state: state_with(vec![account("a")]),
        bridge: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    // 选项默认关闭：时间过去多少都不刷新。
    cx.executor().advance_clock(Duration::from_millis(120_000));
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());

    // 走产品入口改选项：acct-auto-refresh-opt-30000 → 落盘 + 重建调度任务。
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("acct-auto-refresh-trigger", cx);
        window.render_frame(cx);
        window.click("acct-auto-refresh-opt-30000", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["save_auto_refresh:30000".to_string()]);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(35_000));
    cx.run_until_parked();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);

    // 改回关闭：旧任务被取消，再等也不刷新。
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("acct-auto-refresh-trigger", cx);
        window.render_frame(cx);
        window.click("acct-auto-refresh-opt-off", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["save_auto_refresh:off".to_string()]);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(120_000));
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());
    cx.update(|cx| assert_eq!(view.read(cx).state.auto_refresh_interval, None));
}

#[gpui_kit::test]
fn auto_refresh_failure_is_recorded_as_a_cooldown(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.refresh_result
        .borrow_mut()
        .replace(Err("HTTP 429 too many requests".to_string()));
    let mut state = state_with(vec![account("a")]);
    state.auto_refresh_interval = Some(30_000);
    let page = AccountsPage {
        state,
        bridge: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(35_000));
    cx.run_until_parked();
    assert_eq!(fake.take_log().len(), 1);
    cx.update(|cx| {
        let slot = view.read(cx).auto_refresh_scheduler.slots["a"].clone();
        assert_eq!(slot.consecutive_errors, 1);
        assert!(slot.cooldown_until.is_some());
    });
}

#[gpui_kit::test]
fn background_schedule_uses_live_identity_for_ties_and_preserves_its_deadline(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::pages::accounts::types::AgentLive;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut state = state_with(vec![account("standby"), account("serving")]);
    state.live.push(AgentLive {
        agent: "codex".into(),
        account_id: Some("serving".into()),
        ..Default::default()
    });
    state.auto_refresh_interval = Some(30_000);
    // No window is mounted. The app may stay on a different page.
    let page = cx.new(|_| AccountsPage {
        state,
        bridge: Some(fake.clone()),
        ..Default::default()
    });
    page.update(cx, |page, cx| page.ensure_auto_refresh_scheduler(cx));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(10));
    page.update(cx, |page, cx| page.ensure_auto_refresh_scheduler(cx));
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());
    cx.executor().advance_clock(Duration::from_secs(8));
    cx.run_until_parked();
    assert_eq!(fake.take_log(), ["refresh:serving"]);
    page.update(cx, |page, cx| {
        page.state.accounts.clear();
        page.ensure_auto_refresh_scheduler(cx);
        assert!(page.auto_refresh_scheduler.task.is_none());
    });
    cx.executor().advance_clock(Duration::from_secs(45));
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());
}

#[gpui_kit::test]
fn snapshot_warning_backs_off_without_reauth_and_retries_at_the_cooldown_boundary(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::pages::accounts::types::UsageSnapshot;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut row = account("demo");
    row.usage = Some(UsageSnapshot {
        error: Some("401 login required: stale snapshot".into()),
        ..Default::default()
    });
    fake.refresh_result.replace(Some(Ok(row)));
    let mut state = state_with(vec![account("demo")]);
    state.auto_refresh_interval = Some(300_000);
    let page = cx.new(|_| AccountsPage {
        state,
        bridge: Some(fake.clone()),
        ..Default::default()
    });
    page.update(cx, |page, cx| {
        page.ensure_auto_refresh_scheduler(cx);
        page.run_refresh("demo", cx);
        let slot = &page.auto_refresh_scheduler.slots["demo"];
        assert!(!slot.is_forbidden && !page.state.accounts[0].requires_reauth);
        assert!(slot.last_refreshed_at.is_none());
        assert_eq!(
            slot.cooldown_until.unwrap() - slot.last_attempted_at.unwrap(),
            15_000
        );
        assert!(
            page.state.accounts[0]
                .usage
                .as_ref()
                .unwrap()
                .error
                .is_some()
        );
    });
    assert_eq!(fake.take_log(), ["refresh:demo"]);
    fake.refresh_result.replace(None);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(14_999));
    cx.run_until_parked();
    assert!(fake.take_log().is_empty());
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(fake.take_log(), ["refresh:demo"]);
    cx.update(|cx| {
        let slot = &page.read(cx).auto_refresh_scheduler.slots["demo"];
        assert!(slot.cooldown_until.is_none());
        assert!(slot.last_refreshed_at.is_some());
    });
    fake.refresh_result.replace(Some(Err("HTTP 401".into())));
    page.update(cx, |page, cx| {
        page.run_refresh("demo", cx);
        assert!(page.state.accounts[0].requires_reauth);
        assert!(page.auto_refresh_scheduler.task.is_none());
    });
}

fn reset_account(remaining: u32) -> AccountView {
    use ss_gui_kit::pages::accounts::types::{ResetCardKind, UsageSnapshot};
    AccountView {
        supports_reset_card: Some(true),
        usage: Some(UsageSnapshot {
            reset_credit_kinds: Some(vec![
                ResetCardKind {
                    key: "five_hour".into(),
                    count: 1,
                    ..Default::default()
                },
                ResetCardKind {
                    key: "week".into(),
                    count: remaining,
                    ..Default::default()
                },
            ]),
            ..Default::default()
        }),
        ..account("a")
    }
}

#[gpui_kit::test]
fn reset_waits_for_the_inflight_refresh_and_never_substitutes_another_kind(
    cx: &mut TestAppContext,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    for remaining in [1, 0] {
        let bridge = Rc::new(FakeBridge {
            threaded: true,
            refresh_result: RefCell::new(Some(Ok(reset_account(remaining)))),
            ..Default::default()
        });
        let page = cx.new(|_| AccountsPage {
            state: state_with(vec![reset_account(1)]),
            bridge: Some(bridge.clone()),
            reset_confirm_account: Some("a".into()),
            reset_card_chosen: "week".into(),
            ..Default::default()
        });
        page.update(cx, |p, cx| {
            p.run_refresh("a", cx);
            p.run_use_reset_card("a", cx);
            p.run_use_reset_card("a", cx);
            assert!(p.reset_confirm_account.is_none());
            assert!(p.pending_reset.is_some());
            assert_eq!(p.state.busy_id.as_deref(), Some("a"));
            assert_eq!(p.state.refreshing_ids, ["a"]);
        });
        for _ in 0..250 {
            cx.run_until_parked();
            if cx.update(|cx| page.read(cx).state.busy_id.is_none()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        cx.update(|cx| {
            let p = page.read(cx);
            assert!(p.state.busy_id.is_none() && p.pending_reset.is_none());
            assert!(p.state.refreshing_ids.is_empty());
            if remaining == 0 {
                assert_eq!(bridge.take_log(), ["refresh:a"]);
                assert_eq!(p.state.accounts[0].display_name, "Account a");
            } else {
                assert_eq!(bridge.take_log(), ["refresh:a", "use_reset_card:a:week"]);
                assert_eq!(p.state.accounts[0].display_name, "After reset");
            }
        });
    }
}

#[gpui_kit::test]
fn cancelling_queued_refresh_releases_the_confirmed_reset_once(cx: &mut TestAppContext) {
    use ss_gui_kit::shell::ShellView;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeBridge {
        threaded: true,
        ..Default::default()
    });
    let (handle, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let page = cx.update(|cx| shell.read(cx).accounts_page().unwrap().clone());
    cx.update_window(handle.into(), |_, window, cx| {
        page.update(cx, |p, cx| {
            let mut target = reset_account(1);
            target.is_active = true;
            p.state = state_with(vec![account("first"), target]);
            p.set_bridge(bridge.clone());
            p.reset_confirm_account = Some("a".into());
            p.reset_card_chosen = "week".into();
            p.run_refresh_all(cx);
            p.run_use_reset_card("a", cx);
            assert_eq!(p.state.refreshing_ids, ["first", "a"]);
            assert!(p.pending_reset.is_some());
        });
        window.render_frame(cx);
        window.click("accounts-refresh-cancel", cx);
        assert_eq!(page.read(cx).state.refreshing_ids, ["first"]);
        assert!(page.read(cx).pending_reset.is_none());
    })
    .unwrap();
    for _ in 0..250 {
        cx.run_until_parked();
        if cx.update(|cx| {
            let state = &page.read(cx).state;
            state.busy_id.is_none() && !state.batch_refreshing
        }) {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    cx.update(|cx| {
        let state = &page.read(cx).state;
        assert!(
            state.refreshing_ids.is_empty() && state.busy_id.is_none() && !state.batch_refreshing
        );
        assert!(state.accounts[1].is_active);
        assert_eq!(state.accounts[1].display_name, "After reset");
    });
    let mut log = bridge.take_log();
    log.sort();
    assert_eq!(log, ["refresh:first", "use_reset_card:a:week"]);
}

#[gpui_kit::test]
fn refreshing_blocks_switch_and_reauth_in_all_three_views(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::filter::AccountViewMode::{Compact, Grid, List};
    use ss_gui_kit::pages::accounts::{
        add_flow::AddStep,
        types::{AgentLive, CredentialKind},
    };
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut row = account("a");
    row.agent = "opencode".into();
    row.requires_reauth = true;
    row.is_active = true;
    row.credential_kind = Some(CredentialKind::ApiKey);
    let state = AccountsState {
        loading: false,
        selected: Some("opencode".into()),
        accounts: vec![row],
        agents: vec![AgentRow {
            id: "opencode".into(),
            display_name: "OpenCode".into(),
            ..Default::default()
        }],
        live: vec![AgentLive {
            agent: "opencode".into(),
            ..Default::default()
        }],
        refreshing_ids: vec!["a".into()],
        ..Default::default()
    };
    let (handle, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            bridge: Some(fake.clone()),
            ..Default::default()
        })
    });
    for mode in [Grid, Compact, List] {
        page.update(cx, |p, cx| {
            p.state.view_mode = mode;
            cx.notify();
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("acct-current-a").is_none());
            let button = w.find("acct-reauth-a").bounds();
            assert_eq!(button.size.height, px(22.));
            if mode == Grid {
                assert!(button.bottom() < w.find("acct-quota-a").bounds().origin.y);
            }
            w.click("acct-switch-a", cx);
            w.click("acct-reauth-a", cx);
            assert!(page.read(cx).add.agent.is_none());
        })
        .unwrap();
        assert!(fake.take_log().is_empty());
    }
    page.update(cx, |p, cx| {
        p.state.refreshing_ids.clear();
        p.state.live.clear();
        cx.notify();
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("acct-current-a").visible());
        w.click("acct-reauth-a", cx);
        assert_eq!(page.read(cx).add.step, AddStep::Token);
    })
    .unwrap();
    assert!(fake.take_log().is_empty());
}

#[gpui_kit::test]
fn automatic_check_in_only_refreshes_after_a_new_claim(cx: &mut TestAppContext) {
    use CheckInOutcome::*;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    for (enabled, outcome) in [
        (true, Claimed),
        (true, Done),
        (true, Failed),
        (true, NotYet),
        (true, Unavailable),
        (false, Claimed),
    ] {
        let bridge = Rc::new(FakeBridge {
            threaded: true,
            check_result: outcome,
            refresh_result: RefCell::new(Some(Err("HTTP 401".into()))),
            ..Default::default()
        });
        let mut row = account("a");
        row.supports_check_in = Some(true);
        row.auto_check_in = Some(!enabled);
        let page = cx.new(|_| AccountsPage {
            state: state_with(vec![row]),
            bridge: Some(bridge.clone()),
            ..Default::default()
        });
        page.update(cx, |p, cx| {
            p.state.refreshing_ids.push("a".into());
            p.run_set_auto_check_in("a", cx);
            p.run_check_in("a", cx);
            assert!(p.state.busy_id.is_none());
            p.state.refreshing_ids.clear();
            p.run_set_auto_check_in("a", cx);
            p.run_set_auto_check_in("a", cx);
            assert_eq!(p.state.busy_id.as_deref(), Some("a"));
        });
        for _ in 0..250 {
            cx.run_until_parked();
            if cx.update(|cx| {
                let s = &page.read(cx).state;
                s.busy_id.is_none() && s.refreshing_ids.is_empty()
            }) {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let claimed = enabled && outcome == Claimed;
        cx.update(|cx| {
            let s = &page.read(cx).state;
            assert!(s.busy_id.is_none() && s.refreshing_ids.is_empty());
            assert_eq!(s.accounts[0].auto_check_in, Some(enabled));
            assert_eq!(s.accounts[0].requires_reauth, claimed);
            if outcome == Failed {
                assert!(s.banner.as_ref().unwrap().text.contains("Try again later"));
            } else {
                assert!(s.banner.is_none());
                assert!(s.status.is_some());
            }
        });
        let mut expected = vec![format!("set_auto_check_in:a:{enabled}")];
        if claimed {
            expected.push("refresh:a".into());
        }
        assert_eq!(bridge.take_log(), expected);
    }
}
