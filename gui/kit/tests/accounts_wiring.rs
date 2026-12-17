//! accounts 真动作接线的集成测试：点击 → 走 AccountsBridge（假桥记录调用）→ 页面状态。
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
use ss_gui_kit::pages::accounts::add_flow::{AddBusy, AddDialogState, AddStep};
use ss_gui_kit::pages::accounts::bridge::AccountsBridge;
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{
    AccountView, ActivateOutcome, AgentRow, CheckInOutcome, CheckInState, CredentialKind,
    LoginFlow, LoginStart, RestartOutcome, StartLoginOptions, UseResetCardOutcome,
};
use ss_gui_kit::pages::accounts::view::AccountsPage;

#[derive(Default)]
struct FakeBridge {
    log: RefCell<Vec<String>>,
    refresh_result: RefCell<Option<Result<AccountView, String>>>,
    activate_result: RefCell<Option<Result<ActivateOutcome, String>>>,
    remove_result: RefCell<Option<Result<(), String>>>,
    check_in_result: RefCell<Option<Result<AccountView, String>>>,
    auto_check_in_result: RefCell<Option<Result<AccountView, String>>>,
    start_login_result: RefCell<Option<Result<LoginStart, String>>>,
    submit_callback_result: RefCell<Option<Result<(), String>>>,
    finish_login_result: RefCell<Option<Result<AccountView, String>>>,
    add_from_token_result: RefCell<Option<Result<AccountView, String>>>,
    add_from_local_result: RefCell<Option<Result<AccountView, String>>>,
    last_start_options: RefCell<Option<StartLoginOptions>>,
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
                agent: "codex".to_string(),
                display_name: format!("Refreshed {id}"),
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
        match self.remove_result.borrow().clone() {
            Some(result) => result,
            None => Ok(()),
        }
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("check_in:{id}"));
        match self.check_in_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: id.to_string(),
                ..Default::default()
            }),
        }
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        self.record(format!("set_auto_check_in:{id}:{enabled}"));
        match self.auto_check_in_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: id.to_string(),
                ..Default::default()
            }),
        }
    }

    fn start_login(&self, agent: &str, options: &StartLoginOptions) -> Result<LoginStart, String> {
        self.record(format!("start_login:{agent}"));
        self.last_start_options.replace(Some(options.clone()));
        match self.start_login_result.borrow().clone() {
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
        match self.submit_callback_result.borrow().clone() {
            Some(result) => result,
            None => Ok(()),
        }
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        self.record(format!("finish_login:{login_id}"));
        match self.finish_login_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: "new-account".to_string(),
                agent: "codex".to_string(),
                display_name: "New Account".to_string(),
                ..Default::default()
            }),
        }
    }

    fn cancel_login(&self, login_id: &str) {
        self.record(format!("cancel_login:{login_id}"));
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_token:{agent}:{payload}"));
        match self.add_from_token_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: "token-account".to_string(),
                agent: agent.to_string(),
                ..Default::default()
            }),
        }
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_local:{agent}"));
        match self.add_from_local_result.borrow().clone() {
            Some(result) => result,
            None => Ok(AccountView {
                id: "local-account".to_string(),
                agent: agent.to_string(),
                ..Default::default()
            }),
        }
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

#[gpui_kit::test]
fn accounts_refresh_click_calls_bridge_and_patches_the_row(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.refresh_result.borrow_mut().replace(Ok(AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        display_name: "Alice Refreshed".to_string(),
        is_active: true,
        ..Default::default()
    }));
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
    assert_eq!(fake.take_log(), vec!["refresh:a".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.accounts[0].display_name, "Alice Refreshed");
        assert!(page.state.refreshing_ids.is_empty());
    });
}

#[gpui_kit::test]
fn accounts_refresh_failure_keeps_the_row_and_sets_error_banner(cx: &mut TestAppContext) {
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
        let page = view.read(cx);
        assert_eq!(page.state.accounts[0].display_name, "Account a");
        let banner = page.state.banner.as_ref().expect("error banner");
        assert_eq!(banner.tone, "error");
        assert!(banner.text.contains("boom"));
        assert!(page.state.refreshing_ids.is_empty());
    });
}

#[gpui_kit::test]
fn accounts_switch_click_calls_activate_and_updates_active_row(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.activate_result
        .borrow_mut()
        .replace(Ok(ActivateOutcome {
            account: AccountView {
                id: "a".to_string(),
                agent: "codex".to_string(),
                display_name: "Alice".to_string(),
                is_active: true,
                ..Default::default()
            },
            previous: None,
            target: "a".to_string(),
            client_restart: None,
        }));
    let mut a = account("a", "codex");
    a.is_active = false;
    a.supports_switch = Some(true);
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![a],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-switch-a", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["activate:a".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state.accounts[0].is_active);
        assert_eq!(
            page.state
                .live
                .first()
                .and_then(|row| row.account_id.as_deref()),
            Some("a")
        );
        let expected = ss_gui_kit::i18n::tf(
            page.locale,
            "accountsPage.switchedBanner",
            &[("name", "a")],
        );
        assert_eq!(page.state.status.as_deref(), Some(expected.as_str()));
        assert!(page.state.busy_id.is_none());
    });
}

#[gpui_kit::test]
fn accounts_check_in_and_auto_toggle_clicks_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut view_row = account("a", "codex");
    view_row.supports_check_in = Some(true);
    view_row.auto_check_in = Some(false);
    fake.check_in_result.borrow_mut().replace(Ok(AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        supports_check_in: Some(true),
        auto_check_in: Some(false),
        check_in: Some(CheckInState {
            outcome: CheckInOutcome::Claimed,
            at: 1,
            credit: Some(100.0),
            ask_again_at: i64::MAX,
            ..Default::default()
        }),
        ..Default::default()
    }));
    fake.refresh_result.replace(fake.check_in_result.borrow().clone());
    let mut auto_result = view_row.clone();
    auto_result.auto_check_in = Some(true);
    fake.auto_check_in_result
        .borrow_mut()
        .replace(Ok(auto_result));
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![view_row],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-checkin-press-a", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), ["check_in:a", "refresh:a"]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(
            page.state.accounts[0]
                .check_in
                .as_ref()
                .map(|state| state.outcome),
            Some(CheckInOutcome::Claimed)
        );
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-checkin-auto-a", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec![
            "check_in:a".to_string(),
            "refresh:a".to_string(),
            "set_auto_check_in:a:true".to_string()
        ]
    );
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.accounts[0].auto_check_in, Some(true));
    });
}

#[gpui_kit::test]
fn accounts_delete_and_batch_clicks_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![account("a", "codex"), account("b", "codex")],
        selected_ids: vec!["a".to_string(), "b".to_string()],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        // 「刷新选中」并入了工具栏的刷新全部；「删除选中」也在工具栏里。
        assert!(window.try_find("acct-batch-refresh").is_none());
        assert!(
            window
                .find("acct-toolbar")
                .bounds()
                .contains(&window.find("acct-batch-delete").bounds().center())
        );
        window.click("acct-toolbar-refresh-all", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["refresh:a".to_string(), "refresh:b".to_string()]
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-batch-delete", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec![
            "refresh:a".to_string(),
            "refresh:b".to_string(),
            "remove:a".to_string(),
            "remove:b".to_string()
        ]
    );
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state.accounts.is_empty());
        assert!(page.state.selected_ids.is_empty());
        assert!(page.state.batch_busy.is_none());
    });
}

#[gpui_kit::test]
fn accounts_single_delete_click_calls_remove(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![account("a", "codex"), account("b", "codex")],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-delete-a", cx);
        window.render_frame(cx);
        window.click("confirm-cancel", cx);
        window.render_frame(cx);
        assert!(fake.take_log().is_empty());
        window.click("acct-delete-a", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["remove:a".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.accounts.len(), 1);
        assert_eq!(page.state.accounts[0].id, "b");
        assert!(page.state.busy_id.is_none());
        assert!(page.state.deleting_id.is_none());
    });
}

#[gpui_kit::test]
fn accounts_toolbar_refresh_all_click_calls_bridge_for_selected_agent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        accounts: vec![
            account("a", "codex"),
            account("b", "codex"),
            account("c", "claude"),
        ],
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-toolbar-refresh-all", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["refresh:a".to_string(), "refresh:b".to_string()]
    );
}

#[gpui_kit::test]
fn accounts_add_dialog_oauth_and_callback_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        agents: vec![AgentRow {
            id: "codex".to_string(),
            display_name: "Codex".to_string(),
            supports_oauth: Some(true),
            supports_api_key: Some(false),
            ..Default::default()
        }],
        accounts: vec![account("a", "codex")],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.add = AddDialogState {
        agent: Some("codex".to_string()),
        step: AddStep::OAuth,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-oauth", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["start_login:codex".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(
            page.add.login.as_ref().map(|login| login.login_id.as_str()),
            Some("login-1")
        );
        assert_eq!(page.add.busy, Some(AddBusy::Finish));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-callback", cx);
        window.render_frame(cx);
        window.input("https://example.test/callback?code=abc", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-callback-submit", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec![
            "start_login:codex".to_string(),
            "submit_callback:login-1:https://example.test/callback?code=abc".to_string(),
            "finish_login:login-1".to_string()
        ]
    );
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.add.is_open());
        assert!(
            page.state
                .accounts
                .iter()
                .any(|row| row.id == "new-account")
        );
    });
}

#[gpui_kit::test]
fn accounts_add_dialog_token_and_local_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.add_from_token_result
        .borrow_mut()
        .replace(Ok(AccountView {
            id: "token-account".to_string(),
            agent: "codex".to_string(),
            credential_kind: Some(CredentialKind::ApiKey),
            ..Default::default()
        }));
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        agents: vec![AgentRow {
            id: "codex".to_string(),
            display_name: "Codex".to_string(),
            supports_oauth: Some(true),
            supports_api_key: Some(true),
            ..Default::default()
        }],
        accounts: vec![account("a", "codex")],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.add = AddDialogState {
        agent: Some("codex".to_string()),
        step: AddStep::Token,
        token: "tok-123".to_string(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-token-submit", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["add_from_token:codex:tok-123".to_string()]
    );
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(!page.add.is_open());
        assert!(
            page.state
                .accounts
                .iter()
                .any(|row| row.id == "token-account")
        );
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.add = AddDialogState {
                agent: Some("codex".to_string()),
                step: AddStep::Local,
                ..Default::default()
            };
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-local", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec![
            "add_from_token:codex:tok-123".to_string(),
            "add_from_local:codex".to_string()
        ]
    );
    cx.update(|cx| {
        assert!(
            view.read(cx)
                .state
                .accounts
                .iter()
                .any(|row| row.id == "local-account")
        );
    });
}

#[gpui_kit::test]
fn accounts_add_dialog_cancel_cancels_pending_login(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".to_string()),
        agents: vec![AgentRow {
            id: "codex".to_string(),
            display_name: "Codex".to_string(),
            supports_oauth: Some(true),
            ..Default::default()
        }],
        accounts: vec![account("a", "codex")],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.add = AddDialogState {
        agent: Some("codex".to_string()),
        step: AddStep::OAuth,
        login: Some(LoginStart {
            login_id: "login-1".to_string(),
            flow: LoginFlow::LocalCallback,
            auth_url: "https://example.test/login".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-cancel", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["cancel_login:login-1".to_string()]);
    cx.update(|cx| assert!(!view.read(cx).add.is_open()));
}

#[gpui_kit::test]
fn accounts_add_dialog_oauth_sends_selected_oauth_mode_options(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::OAuthModeOption;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("kiro".to_string()),
        agents: vec![AgentRow {
            id: "kiro".to_string(),
            display_name: "Kiro".to_string(),
            supports_oauth: Some(true),
            oauth_modes: Some(vec![
                OAuthModeOption {
                    id: "portal".to_string(),
                    label: "Kiro Portal".to_string(),
                    option_key: Some("leg".to_string()),
                    fields: Some(Vec::new()),
                },
                OAuthModeOption {
                    id: "idc".to_string(),
                    label: "AWS IdC".to_string(),
                    option_key: Some("leg".to_string()),
                    fields: Some(vec!["idcRegion".to_string(), "idcStartUrl".to_string()]),
                },
            ]),
            ..Default::default()
        }],
        accounts: vec![],
        ..Default::default()
    };
    let mut page = page_with(state, &fake);
    page.add = AddDialogState {
        agent: Some("kiro".to_string()),
        step: AddStep::OAuth,
        oauth_mode: "idc".to_string(),
        idc_region: "us-east-1".to_string(),
        idc_start_url: "https://example.awsapps.com/start".to_string(),
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-add-oauth", cx);
    })
    .unwrap();
    let options = fake.last_start_options.borrow().clone().unwrap_or_default();
    assert_eq!(options.leg.as_deref(), Some("idc"));
    assert_eq!(options.idc_region.as_deref(), Some("us-east-1"));
    assert_eq!(
        options.idc_start_url.as_deref(),
        Some("https://example.awsapps.com/start")
    );
}

#[gpui_kit::test]
fn stale_sweep_skips_fresh_busy_forbidden_and_reauth_rows(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::UsageSnapshot;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut fresh = account("fresh", "codex");
    fresh.usage = Some(UsageSnapshot {
        fetched_at: chrono::Utc::now().timestamp(),
        ..Default::default()
    });
    let mut reauth = account("reauth", "claude");
    reauth.requires_reauth = true;
    let state = AccountsState {
        loading: false,
        accounts: vec![
            account("first", "codex"),
            account("second", "codex"),
            account("busy", "kiro"),
            fresh,
            reauth,
            account("blocked", "claude"),
        ],
        refreshing_ids: vec!["busy".into()],
        ..Default::default()
    };
    let page = cx.new(|_| page_with(state, &fake));
    page.update(cx, |page, cx| {
        page.auto_refresh_scheduler.record_failure(
            "blocked",
            "HTTP 401",
            chrono::Utc::now().timestamp_millis(),
        );
        page.refresh_stale(cx);
    });
    cx.run_until_parked();
    page.update(cx, |page, cx| page.refresh_stale(cx));
    cx.run_until_parked();
    assert_eq!(fake.take_log(), ["refresh:first", "refresh:second"]);
    cx.update(|cx| assert_eq!(page.read(cx).state.refreshing_ids, ["busy"]));
}

#[gpui_kit::test]
fn batch_delete_skips_filtered_out_rows_while_refresh_all_covers_the_agent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = AccountsState {
        loading: false,
        selected: Some("codex".into()),
        accounts: vec![account("visible", "codex"), account("hidden", "codex")],
        selected_ids: vec!["visible".into(), "hidden".into()],
        search_query: "visible".into(),
        ..Default::default()
    };
    let page = page_with(state, &fake);
    let (win, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        // 按钮搬去工具栏后，选择栏只剩已选数，落在 40 pt 的最小高度上。
        assert_eq!(w.find("acct-selection-bar").bounds().size.height, px(40.));
        // 「删除选中」在工具栏里，紧跟刷新全部，不再有「刷新选中」。
        assert!(w.try_find("acct-batch-refresh").is_none());
        let delete = w.find("acct-batch-delete").bounds();
        let refresh = w.find("acct-toolbar-refresh-all").bounds();
        assert!(w.find("acct-toolbar").bounds().contains(&delete.center()));
        assert_eq!(delete.size.height, px(32.));
        assert!(delete.left() >= refresh.right());
        assert!(delete.right() <= w.find("acct-toolbar-privacy").bounds().left());
        // 刷新全部针对当前智能体的所有账号，不看筛选，也不看勾选。
        w.click("acct-toolbar-refresh-all", cx);
        w.render_frame(cx);
        w.click("acct-batch-delete", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), ["refresh:visible", "refresh:hidden"]);
    view.update(cx, |page, cx| {
        page.state.search_query.clear();
        cx.notify();
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), ["refresh:visible", "refresh:hidden"]);
    view.update(cx, |page, cx| {
        page.state.search_query = "visible".into();
        cx.notify();
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-batch-delete", cx);
        w.render_frame(cx);
        w.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        ["refresh:visible", "refresh:hidden", "remove:visible"]
    );
    cx.update(|cx| {
        let state = &view.read(cx).state;
        assert_eq!(state.accounts.len(), 1);
        assert_eq!(state.accounts[0].id, "hidden");
    });
}
