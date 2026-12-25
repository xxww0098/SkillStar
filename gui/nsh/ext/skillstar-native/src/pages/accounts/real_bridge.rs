//! Accounts 页的真实域桥：把 [`AccountsBridge`] 接到 ss-accounts 的 facade
//! （从 Kit 的 `bridge.rs::RealAccountsBridge` 原样搬来，只换模块位置）。

use std::rc::Rc;

use ss_accounts as domain;

use crate::pages::accounts::bridge::{AccountsBridge, start_options};
use crate::pages::accounts::view::AccountsPage;
use crate::pages::accounts::real_data;
use crate::pages::accounts::types::{
    AccountView, ActivateOutcome, LoginStart, PoolScan, PoolSource, RestartOutcome,
    StartLoginOptions, UseResetCardOutcome,
};
/// 真桥：直接调 ss-accounts 的 facade，把域类型换成页面 DTO。
pub struct RealAccountsBridge;

/// 真桥构造（与其它页 `bridge::real_bridge()` 同款）。
pub fn real_bridge() -> Rc<dyn AccountsBridge> {
    Rc::new(RealAccountsBridge)
}

impl AccountsBridge for RealAccountsBridge {
    fn worker(&self) -> Option<Box<dyn AccountsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        domain::refresh(id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        domain::activate(id)
            .map(|outcome| real_data::activate_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        domain::remove(id).map_err(|error| error.to_string())
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        domain::check_in(id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        domain::set_auto_check_in(id, enabled)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn start_login(&self, agent: &str, options: &StartLoginOptions) -> Result<LoginStart, String> {
        domain::start_login(agent, &start_options(options))
            .map(|start| real_data::login_start(&start))
            .map_err(|error| error.to_string())
    }

    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
        domain::submit_login_callback(login_id, text).map_err(|error| error.to_string())
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        domain::finish_login(login_id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn cancel_login(&self, login_id: &str) {
        domain::cancel_login(login_id);
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        domain::add_from_token(agent, payload)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        domain::add_from_local(agent)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
        domain::restart_client(id)
            .map(|outcome| real_data::restart_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
        let Some(window) = domain::ResetCardWindow::from_key(window) else {
            return Err(format!("unknown reset card window: {window}"));
        };
        domain::use_reset_card(id, window)
            .map(|outcome| real_data::use_reset_card_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn save_order(
        &self,
        agents: &[String],
        accounts: &crate::pages::accounts::state::AccountOrderMap,
    ) -> Result<(), String> {
        crate::pages::accounts::prefs::save_order(agents, accounts)
    }
    fn save_auto_refresh(&self, ms: Option<i64>) -> Result<(), String> {
        crate::pages::accounts::prefs::save_auto_refresh_ms(ms)
    }

    fn scan_pool(&self, source: PoolSource, input: &str) -> Result<PoolScan, String> {
        domain::scan_pool(real_data::pool_source(source), input)
            .map(|scan| real_data::pool_scan(&scan))
            .map_err(|error| error.to_string())
    }

    fn import_pool(&self, source: PoolSource, input: &str, key: &str) -> Result<AccountView, String> {
        domain::import_pool(real_data::pool_source(source), input, key)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }
}

/// 给一个 `AccountsPage` 装上真实账号域桥（Kit 的 `attach_accounts_bridge`）。
pub fn install_accounts_bridge(page: &mut AccountsPage) {
    if page.bridge.is_none() {
        page.set_bridge(real_bridge());
    }
}
