//! accounts 余项 P1 接线集成测试：reset 确认、自动刷新落盘、右键菜单、banner retry、quota popover。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Mutex;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::add_flow::AddStep;
use ss_gui_kit::pages::accounts::bridge::{AccountsBridge, RealAccountsBridge};
use ss_gui_kit::pages::accounts::quota_popover_view::QuotaPopoverView;
use ss_gui_kit::pages::accounts::state::{AccountsState, BannerState};
use ss_gui_kit::pages::accounts::types::{
    AccountView, ActivateOutcome, AgentRow, CredentialKind, LoginFlow, LoginStart, ResetCardKind,
    ResetCardResult, RestartOutcome, StartLoginOptions, UsageSnapshot, UseResetCardOutcome,
};
use ss_gui_kit::pages::accounts::view::AccountsPage;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct FakeBridge {
    log: RefCell<Vec<String>>,
    refresh_result: RefCell<Option<Result<AccountView, String>>>,
    activate_result: RefCell<Option<Result<ActivateOutcome, String>>>,
    use_reset_card_result: RefCell<Option<Result<UseResetCardOutcome, String>>>,
    restart_result: RefCell<Option<Result<RestartOutcome, String>>>,
    login_result: RefCell<Option<Result<LoginStart, String>>>,
}

impl FakeBridge {
    fn record(&self, line: impl Into<String>) {
        self.log.borrow_mut().push(line.into());
    }

    fn take_log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl AccountsBridge for FakeBridge {
    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("refresh:{id}"));
        match self.refresh_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: id.to_string(),
                ..Default::default()
            }),
        }
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        self.record(format!("activate:{id}"));
        match self.activate_result.borrow().clone() {
            Some(result) => result,
            None => Ok(ActivateOutcome {
                account: AccountView {
                    id: id.to_string(),
                    is_active: true,
                    ..Default::default()
                },
                target: id.to_string(),
                ..Default::default()
            }),
        }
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
        match self.login_result.borrow().clone() {
            Some(result) => result,
            None => Ok(LoginStart {
                login_id: "login-1".to_string(),
                flow: LoginFlow::LocalCallback,
                auth_url: "https://example.test/login".to_string(),
                ..Default::default()
            }),
        }
    }

    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
        self.record(format!("submit_callback:{login_id}:{text}"));
        Ok(())
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        self.record(format!("finish_login:{login_id}"));
        Ok(AccountView {
            id: "new-account".to_string(),
            ..Default::default()
        })
    }

    fn cancel_login(&self, login_id: &str) {
        self.record(format!("cancel_login:{login_id}"));
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_token:{agent}:{payload}"));
        Ok(AccountView {
            id: "token-account".to_string(),
            ..Default::default()
        })
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_local:{agent}"));
        Ok(AccountView {
            id: "local-account".to_string(),
            ..Default::default()
        })
    }

    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
        self.record(format!("restart_client:{id}"));
        match self.restart_result.borrow().clone() {
            Some(result) => result,
            None => Ok(RestartOutcome {
                restarted: true,
                reapplied: false,
                warning: None,
            }),
        }
    }

    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
        self.record(format!("use_reset_card:{id}:{window}"));
        match self.use_reset_card_result.borrow().clone() {
            Some(result) => result,
            None => Ok(UseResetCardOutcome::default()),
        }
    }

    fn save_auto_refresh(&self, ms: Option<i64>) -> Result<(), String> {
        self.record(format!(
            "save_auto_refresh:{}",
            ms.map_or_else(|| "off".to_string(), |value| value.to_string())
        ));
        Ok(())
    }
}

fn account(id: &str, agent: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: agent.to_string(),
        display_name: format!("Account {id}"),
        ..Default::default()
    }
}

fn page_with(state: AccountsState, fake: &Rc<FakeBridge>) -> AccountsPage {
    AccountsPage {
        state,
        bridge: Some(fake.clone()),
        ..Default::default()
    }
}

fn reset_account() -> AccountView {
    let mut row = account("a", "codex");
    row.supports_reset_card = Some(true);
    row.usage = Some(UsageSnapshot {
        reset_credits: Some(1),
        reset_credit_kinds: Some(vec![ResetCardKind {
            key: "week".into(),
            count: 1,
            ..Default::default()
        }]),
        ..Default::default()
    });
    row
}

#[gpui_kit::test]
fn reset_card_confirm_click_spends_the_chosen_card_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.use_reset_card_result
        .borrow_mut()
        .replace(Ok(UseResetCardOutcome {
            account: AccountView {
                id: "a".to_string(),
                agent: "codex".to_string(),
                display_name: "Alice After".to_string(),
                ..Default::default()
            },
            result: ResetCardResult::Spent,
            note: None,
        }));
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![reset_account()],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.reset_confirm_account = Some("a".to_string());
    page.reset_card_chosen = "week".to_string();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("reset-card-confirm-title").visible());
        assert!(window.find("reset-card-confirm-ok").visible());
        window.click("reset-card-confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["use_reset_card:a:week".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.reset_confirm_account.is_none());
        assert_eq!(page.state.accounts[0].display_name, "Alice After");
        assert!(page.state.busy_id.is_none());
        assert!(page.state.banner.is_none());
    });
}

#[gpui_kit::test]
fn banner_retry_click_retries_the_failed_account(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![account("a", "codex")],
        banner: Some(BannerState {
            tone: "error".to_string(),
            text: "refresh: boom".to_string(),
            retry_id: Some("a".to_string()),
        }),
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-banner-retry", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
    cx.update(|cx| assert!(view.read(cx).state.banner.is_none()));
}

#[gpui_kit::test]
fn single_refresh_failure_sets_the_banner_retry_id(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.refresh_result
        .borrow_mut()
        .replace(Err("boom".to_string()));
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![account("a", "codex")],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-refresh-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let banner = view.read(cx).state.banner.as_ref().expect("error banner");
        assert_eq!(banner.retry_id.as_deref(), Some("a"));
    });
}

#[gpui_kit::test]
fn context_menu_reauth_opens_the_add_dialog_and_starts_oauth(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut row = account("a", "codex");
    row.requires_reauth = true;
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        agents: vec![AgentRow {
            id: "codex".to_string(),
            display_name: "Codex".to_string(),
            supports_oauth: Some(true),
            ..Default::default()
        }],
        accounts: vec![row],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.context_menu_account = Some("a".to_string());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("account-context-menu-reauth").visible());
        window.click("account-context-menu-reauth", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["start_login:codex".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.add.agent.as_deref(), Some("codex"));
        assert_eq!(page.add.step, AddStep::OAuth);
        assert!(page.context_menu_account.is_none());
    });
}

#[gpui_kit::test]
fn context_menu_reauth_for_api_key_opens_the_token_step(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut row = account("a", "opencode");
    row.requires_reauth = true;
    row.credential_kind = Some(CredentialKind::ApiKey);
    let state = AccountsState {
        loading: false,
        selected: Some("opencode".to_string()),
        agents: vec![AgentRow {
            id: "opencode".to_string(),
            display_name: "OpenCode".to_string(),
            ..Default::default()
        }],
        accounts: vec![row],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.context_menu_account = Some("a".to_string());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("account-context-menu-reauth", cx);
    })
    .unwrap();
    assert!(fake.take_log().is_empty());
    cx.update(|cx| assert_eq!(view.read(cx).add.step, AddStep::Token));
}

#[gpui_kit::test]
fn context_menu_copy_identity_copies_the_email(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut row = account("a", "codex");
    row.email = Some("alice@example.com".to_string());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![row],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.context_menu_account = Some("a".to_string());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("account-context-menu-copy-identity", cx);
    })
    .unwrap();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("alice@example.com")
    );
    cx.update(|cx| assert!(view.read(cx).context_menu_account.is_none()));
}

#[gpui_kit::test]
fn auto_refresh_option_click_saves_the_interval_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![account("a", "codex")],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-auto-refresh-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-auto-refresh-opt-30000", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["save_auto_refresh:30000".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.auto_refresh_interval, Some(30_000));
        assert!(!page.auto_refresh_open);
    });
}

#[gpui_kit::test]
fn quota_popover_refresh_and_switch_and_retry_go_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.refresh_result.borrow_mut().replace(Ok(AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        display_name: "Alice Refreshed".to_string(),
        ..Default::default()
    }));
    let mut view_model = QuotaPopoverView {
        state: AccountsState {
            agents: vec![AgentRow {
                id: "codex".to_string(),
                display_name: "Codex".to_string(),
                ..Default::default()
            }],
            accounts: vec![account("a", "codex"), account("b", "codex")],
            ..Default::default()
        },
        expanded: BTreeSet::from(["codex".to_string()]),
        ..Default::default()
    };
    view_model.set_bridge(fake.clone());
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| view_model)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-refresh-expanded-a", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.accounts[0].display_name,
            "Alice Refreshed"
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-switch-b", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["refresh:a".to_string(), "activate:b".to_string()]
    );
}

#[gpui_kit::test]
fn quota_popover_restart_button_restarts_the_offered_account(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut view_model = QuotaPopoverView {
        state: AccountsState {
            accounts: vec![account("a", "antigravity")],
            ..Default::default()
        },
        restart_client: Some("Antigravity".to_string()),
        restart_account: Some("a".to_string()),
        ..Default::default()
    };
    view_model.set_bridge(fake.clone());
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| view_model)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-popover-restart-button", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["restart_client:a".to_string()]);
    cx.update(|cx| assert!(view.read(cx).restart_client.is_none()));
}

#[gpui_kit::test]
fn quota_popover_error_retry_refreshes_the_retry_account(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut view_model = QuotaPopoverView {
        state: AccountsState {
            accounts: vec![account("a", "codex")],
            banner: Some(BannerState {
                tone: "error".to_string(),
                text: "boom".to_string(),
                retry_id: Some("a".to_string()),
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    view_model.set_bridge(fake.clone());
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| view_model)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-error").visible());
        window.click("quota-popover-error-retry", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
}

#[gpui_kit::test]
fn quota_popover_auto_option_click_saves_the_interval_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut view_model = QuotaPopoverView::default();
    view_model.set_bridge(fake.clone());
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| view_model)
    });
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
    assert_eq!(fake.take_log(), vec!["save_auto_refresh:30000".to_string()]);
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.auto_refresh_interval, Some(30_000));
    });
}

#[test]
fn real_bridge_save_auto_refresh_writes_gui_prefs_json() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = std::env::temp_dir().join(format!(
        "skillstar-accounts-residual-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config")).expect("create temp data dir");
    let prefs = dir.join("config").join("gui_prefs.json");
    std::fs::write(
        &prefs,
        r#"{"language":"en","accounts_auto_refresh_ms":60000}"#,
    )
    .expect("seed gui_prefs");
    // SAFETY: this test blocks on ENV_LOCK for all SKILLSTAR_DATA_DIR readers in this file.
    unsafe { std::env::set_var("SKILLSTAR_DATA_DIR", &dir) };
    RealAccountsBridge
        .save_auto_refresh(Some(30_000))
        .expect("save interval");
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&prefs).expect("read prefs"))
            .expect("valid json");
    assert_eq!(saved["accounts_auto_refresh_ms"], 30_000);
    assert_eq!(saved["language"], "en");
    RealAccountsBridge
        .save_auto_refresh(None)
        .expect("save off");
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&prefs).expect("read prefs"))
            .expect("valid json");
    assert!(saved["accounts_auto_refresh_ms"].is_null());
    // SAFETY: same ENV_LOCK guard; restore the process environment for later tests.
    unsafe { std::env::remove_var("SKILLSTAR_DATA_DIR") };
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn remote_poll_distinguishes_pairing_code_link_and_browser_destination(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let auth = "https://example.test/device?pair=sample";
    *fake.login_result.borrow_mut() = Some(Ok(LoginStart {
        login_id: "device".into(),
        flow: LoginFlow::RemotePoll,
        auth_url: auth.into(),
        verification_uri: Some("https://example.test/device".into()),
        user_code: Some("SAMPLE".into()),
        ..Default::default()
    }));
    let state = AccountsState {
        loading: false,
        selected: Some("kiro".into()),
        agents: vec![AgentRow {
            id: "kiro".into(),
            display_name: "Kiro".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| page_with(state, &fake))
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-toolbar-add", cx);
        window.render_frame(cx);
        window.click("acct-add-oauth", cx);
        window.render_frame(cx);
        assert!(window.find("acct-add-user-code").visible());
        assert!(window.try_find("acct-add-callback").is_none());
    })
    .unwrap();
    for (id, text) in [
        ("acct-add-copy-code", "SAMPLE"),
        ("acct-add-copy-url", auth),
    ] {
        cx.update_window(win.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .unwrap();
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(text)
        );
        cx.update(|cx| assert!(page.read(cx).add.copied));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(850));
    }
    cx.update(|cx| assert!(page.read(cx).add.copied));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(800));
    cx.run_until_parked();
    cx.update(|cx| assert!(!page.read(cx).add.copied));
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-tab-local", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), ["start_login:kiro", "cancel_login:device"]);
}

#[gpui_kit::test]
fn restart_offer_is_shared_one_shot_and_bound_to_the_latest_switch(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::RestartOffer;
    use ss_gui_kit::shell::ShellView;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let (handle, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let page = cx.update(|cx| shell.read(cx).accounts_page().unwrap().clone());
    let band = cx.update(|cx| shell.read(cx).notice_band().unwrap().clone());
    let switch = |id: &str, cx: &mut TestAppContext| {
        let mut row = account(id, "antigravity");
        row.is_active = true;
        fake.activate_result.replace(Some(Ok(ActivateOutcome {
            account: row,
            client_restart: Some(RestartOffer {
                agent: "antigravity".into(),
                client: "Antigravity".into(),
            }),
            ..Default::default()
        })));
        page.update(cx, |p, cx| p.run_activate(id, cx));
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
    };
    page.update(cx, |p, _| {
        p.set_bridge(fake.clone());
        p.state.accounts = vec![account("a", "antigravity"), account("b", "antigravity")];
    });
    switch("a", cx);
    let first = cx.update(|cx| {
        let request = &band.read(cx).board.current().unwrap().request;
        assert_eq!(request.ttl_ms, Some(15000));
        request.action.clone().unwrap()
    });
    switch("b", cx);
    cx.update(|cx| (first.run)(cx));
    assert_eq!(fake.take_log(), ["activate:a", "activate:b"]);
    page.update(cx, |p, cx| p.open_quota_popover(cx));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-restart-button").visible());
        window.click("quota-popover-restart-button", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("quota-popover-restart-button").is_none());
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        ["activate:a", "activate:b", "restart_client:b"]
    );
    page.update(cx, |p, cx| p.close_quota_popover(cx));
    switch("a", cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("notice-action", cx)
    })
    .unwrap();
    assert_eq!(fake.take_log().last().unwrap(), "restart_client:a");
    cx.update(|cx| assert!(page.read(cx).state.busy_id.is_none()));
}
