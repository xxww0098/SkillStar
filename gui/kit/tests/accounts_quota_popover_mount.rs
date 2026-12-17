//! 账号额度速览浮层（`QuotaPopoverView`）生产挂载的集成测试。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::bridge::AccountsBridge;
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{
    AccountView, ActivateOutcome, AgentRow, LoginStart, RestartOutcome, StartLoginOptions,
    UseResetCardOutcome,
};
use ss_gui_kit::pages::accounts::view::AccountsPage;

#[derive(Default)]
struct FakeBridge {
    log: RefCell<Vec<String>>,
    refreshed: RefCell<Option<AccountView>>,
}

impl FakeBridge {
    fn record(&self, line: impl Into<String>) {
        self.log.borrow_mut().push(line.into());
    }

    fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.borrow_mut())
    }
}

impl AccountsBridge for FakeBridge {
    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("refresh:{id}"));
        Ok(self
            .refreshed
            .borrow()
            .clone()
            .unwrap_or_else(|| AccountView {
                id: id.to_string(),
                agent: "codex".to_string(),
                ..Default::default()
            }))
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        self.record(format!("activate:{id}"));
        Ok(ActivateOutcome {
            account: AccountView {
                id: id.to_string(),
                is_active: true,
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.record(format!("remove:{id}"));
        Ok(())
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("check_in:{id}"));
        Ok(AccountView {
            id: id.to_string(),
            ..Default::default()
        })
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        self.record(format!("set_auto_check_in:{id}:{enabled}"));
        Ok(AccountView {
            id: id.to_string(),
            ..Default::default()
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
        Ok(UseResetCardOutcome::default())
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
fn quota_popover_trigger_creates_the_view_and_wires_the_accounts_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.refreshed.borrow_mut().replace(AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        display_name: "Alice Refreshed".to_string(),
        ..Default::default()
    });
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
        assert!(window.try_find("quota-popover-panel").is_none());
        assert!(window.find("acct-quota-popover-trigger").visible());
        window.click("acct-quota-popover-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-panel").visible());
        assert!(window.find("quota-popover-title").visible());
        assert!(window.find("quota-group-codex").visible());
        window.click("quota-refresh-a", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.quota_popover_open);
        let popover = page.quota_popover.as_ref().expect("quota popover entity");
        assert_eq!(
            popover.read(cx).state.accounts[0].display_name,
            "Alice Refreshed"
        );
    });
    // 关掉浮层：浮层里的刷新结果并回账号页。
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("acct-quota-popover-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.quota_popover_open);
        assert_eq!(page.state.accounts[0].display_name, "Alice Refreshed");
    });
}

#[gpui_kit::test]
fn quota_popover_auto_refresh_option_updates_the_scheduler_before_close(cx: &mut TestAppContext) {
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
        window.click("acct-quota-popover-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-popover-auto-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-popover-auto-opt-30000", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("quota-popover-auto-panel").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.quota_popover_open);
        assert_eq!(page.state.auto_refresh_interval, Some(30_000));
        assert!(page.auto_refresh_scheduler.task.is_some());
    });
    assert_eq!(fake.take_log(), ["save_auto_refresh:30000"]);
    view.update(cx, |page, cx| {
        page.set_auto_refresh_interval(Some(60_000), cx)
    });
    cx.update(|cx| {
        let panel = view.read(cx).quota_popover.as_ref().unwrap().read(cx);
        assert_eq!(panel.state.auto_refresh_interval, Some(60_000));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("acct-quota-popover-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.quota_popover_open);
        assert_eq!(page.state.auto_refresh_interval, Some(60_000));
        assert_eq!(fake.take_log(), ["save_auto_refresh:60000"]);
    });
}

#[gpui_kit::test]
fn attention_opens_the_problem_account_and_dismisses_quota(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut rows = (0..20)
        .map(|n| account(&format!("a{n:02}")))
        .collect::<Vec<_>>();
    rows[19].requires_reauth = true;
    rows[19].is_active = true;
    let mut state = state_with(rows);
    state.account_order.insert(
        "codex".to_string(),
        state.accounts.iter().map(|a| a.id.clone()).collect(),
    );
    state.selected = Some("claude".into());
    state.search_query = "not found".into();
    let (win, page) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    page.update(cx, |page, cx| page.open_quota_popover(cx));
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-popover-privacy", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(page.read(cx).state.privacy_mode);
        window.click("quota-popover-alerts", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("quota-popover-panel").is_none());
        let bounds = window.find("acct-scroll").bounds();
        assert!(bounds.contains(&window.find("acct-card-a19").bounds().center()));
    })
    .unwrap();
    cx.update(|cx| {
        let state = &page.read(cx).state;
        assert_eq!(state.selected.as_deref(), Some("codex"));
        assert!(state.search_query.is_empty());
        assert!(state.reveal_account_id.is_none());
    });
}

#[gpui_kit::test]
fn quota_refresh_all_includes_agents_outside_the_workbench_selection(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut other = account("other");
    other.agent = "kiro".into();
    let page = AccountsPage {
        state: state_with(vec![account("current"), other]),
        bridge: Some(fake.clone()),
        ..Default::default()
    };
    let (window, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-quota-popover-trigger", cx);
        w.render_frame(cx);
        w.click("quota-popover-refresh-all", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(fake.take_log(), ["refresh:current", "refresh:other"]);
    cx.update(|cx| assert_eq!(view.read(cx).state.selected.as_deref(), Some("codex")));
}

#[gpui_kit::test]
fn both_refresh_menus_count_the_same_eligible_accounts_across_agents(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::auto_refresh::auto_refresh_preview_text;
    cx.update(gpui_kit::init);
    let mut reauth = account("reauth");
    reauth.requires_reauth = true;
    let mut other = account("other");
    other.agent = "claude".into();
    let mut page = AccountsPage {
        state: state_with(vec![
            account("active"),
            account("paused"),
            account("cooling"),
            reauth,
            other,
        ]),
        ..Default::default()
    };
    page.state.refreshing_ids.push("active".into());
    page.state.auto_refresh_interval = Some(300_000);
    let now = chrono::Utc::now().timestamp_millis();
    page.auto_refresh_scheduler
        .record_failure("paused", "login required: expired", now);
    page.auto_refresh_scheduler
        .record_failure("cooling", "HTTP 429", now);
    let preview = auto_refresh_preview_text(page.locale, Some(300_000), 2);
    let (handle, _) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-auto-refresh-trigger", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("acct-auto-refresh-preview").label(),
            Some(preview.as_str())
        );
        w.click("acct-quota-popover-trigger", cx);
        w.render_frame(cx);
        w.click("quota-popover-auto-trigger", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("quota-popover-auto-preview").label(),
            Some(preview.as_str())
        );
        assert_eq!(
            w.find("quota-popover-auto-panel").bounds().size.width,
            px(196.)
        );
        assert_eq!(
            w.find("quota-popover-auto-opt-off").bounds().size.height,
            px(32.)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn untracked_identity_opens_its_agent_without_switching_or_importing(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::AgentLive;
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeBridge::default());
    let mut state = state_with(vec![]);
    state.selected = Some("claude".into());
    state.live.push(AgentLive {
        agent: "codex".into(),
        identity: Some("local@example.org".into()),
        ..Default::default()
    });
    let (win, page) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            bridge: Some(bridge.clone()),
            ..Default::default()
        })
    });
    page.update(cx, |page, cx| page.open_quota_popover(cx));
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("quota-popover-panel").bounds().size.height, px(162.));
        w.click("quota-untracked-codex", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(page.read(cx).state.selected.as_deref(), Some("codex"));
        assert!(!page.read(cx).quota_popover_open);
    });
    assert!(bridge.take_log().is_empty());
}

#[gpui_kit::test]
fn tray_context_menu_uses_target_row_and_navigates_without_activating(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut active = account("a");
    active.is_active = true;
    let bridge = Rc::new(FakeBridge::default());
    let mut state = state_with(vec![active, account("b"), account("c")]);
    state.selected = Some("claude".into());
    state.refreshing_ids.push("a".to_owned());
    let (win, page) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            locale: ss_gui_kit::i18n::Locale::En,
            bridge: Some(bridge.clone()),
            ..Default::default()
        })
    });
    page.update(cx, |page, cx| page.open_quota_popover(cx));
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.right_click("quota-group-codex", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("account-context-menu-refresh").label(),
            Some("Refresh")
        );
        assert!(w.try_find("account-context-menu-delete").is_none());
        w.click("account-context-menu-refresh", cx);
        w.render_frame(cx);
        w.click("account-context-menu-activate", cx);
        assert!(w.find("account-context-menu").visible());
    })
    .unwrap();
    assert!(bridge.take_log().is_empty());
    cx.update_window(win.into(), |_, w, cx| {
        w.click("quota-group-expand-codex", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("account-context-menu").is_none());
        assert!(w.find("quota-alt-grip-b").visible());
        w.right_click("quota-alt-b", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("account-context-menu-refresh", cx);
    })
    .unwrap();
    assert_eq!(bridge.take_log(), vec!["refresh:b"]);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.right_click("quota-alt-b", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("account-context-menu-open-agent", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(page.read(cx).state.selected.as_deref(), Some("codex"));
        assert!(!page.read(cx).quota_popover_open);
    });
    assert!(bridge.take_log().is_empty());
}

#[gpui_kit::test]
fn error_strip_dismissal_survives_reopen_and_keeps_footer_in_bounds(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::state::BannerState;
    cx.update(gpui_kit::init);
    let mut state = state_with((0..12).map(|n| account(&format!("acct{n}"))).collect());
    state.banner = Some(BannerState {
        tone: "error".into(),
        text: "Failed to refresh. ".repeat(20),
        retry_id: Some("acct0".into()),
    });
    let (win, page) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    page.update(cx, |page, cx| page.open_quota_popover(cx));
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("quota-group-expand-codex", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let panel = w.find("quota-popover-panel").bounds();
        let footer = w.find("quota-popover-footer").bounds();
        assert_eq!(panel.size.height, px(468.));
        assert!(footer.bottom() <= panel.bottom());
        assert_eq!(footer.size.height, px(34.));
        assert!(w.find("quota-popover-error-text").bounds().size.height <= px(30.));
        assert!(w.find("quota-popover-error-retry").visible());
        w.click("quota-popover-error-close", cx);
    })
    .unwrap();
    page.update(cx, |page, cx| {
        assert!(page.state.banner.is_none());
        page.close_quota_popover(cx);
        page.open_quota_popover(cx);
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("quota-popover-error").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn tray_reorder_is_visible_before_close_and_keeps_the_workbench_sort(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, test::TestEventExt as _};
    use ss_gui_kit::pages::accounts::filter::{AccountSortBy, SortDirection};
    cx.update(gpui_kit::init);
    let mut current = account("a");
    current.is_active = true;
    let mut state = state_with(vec![current, account("b"), account("c")]);
    state
        .account_order
        .insert("codex".into(), vec!["b".into(), "a".into(), "c".into()]);
    state.sort_by = AccountSortBy::Quota;
    state.sort_dir = SortDirection::Asc;
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    view.update(cx, |p, cx| p.open_quota_popover(cx));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("quota-group-expand-codex", cx);
        w.render_frame(cx);
        let start = w.find("quota-alt-grip-c").bounds().center();
        let end = w.find("quota-alt-grip-b").bounds().center() - point(px(0.), px(3.));
        w.pointer_move(start, None, cx);
        w.pointer_down(start, Left, cx);
        w.pointer_move(end, Some(Left), cx);
        w.pointer_up(end, Left, cx);
        w.pointer_move(start, None, cx);
        assert!(!cx.has_active_drag());
    })
    .unwrap();
    cx.run_until_parked();
    view.update(cx, |p, cx| {
        assert!(p.quota_popover_open);
        assert_eq!(p.state.sort_by, AccountSortBy::Quota);
        assert_eq!(p.state.sort_dir, SortDirection::Asc);
        assert_eq!(p.state.account_order["codex"], ["c", "b", "a"]);
        p.close_quota_popover(cx);
        assert_eq!(p.state.account_order["codex"], ["c", "b", "a"]);
    });
}
