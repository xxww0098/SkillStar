//! 账号页通过 [`AccountsBridge`] 调用账号操作，测试可注入替身。
//! [`attach_accounts_bridge`] 为产品窗口安装 [`RealAccountsBridge`]。

use std::rc::Rc;

use crate::pages::accounts::real_data;
use crate::pages::accounts::types::{
    AccountView, ActivateOutcome, LoginStart, RestartOutcome, StartLoginOptions,
    UseResetCardOutcome,
};
use crate::pages::accounts::view::AccountsPage;

/// 账号页的全部真实动作。同步签名（与 marketplace / my_skills 的桥同款：
/// `cx.listener` 里直接调，落盘完成才回渲染）。
pub trait AccountsBridge {
    fn worker(&self) -> Option<Box<dyn AccountsBridge + Send>> {
        None
    }
    /// `ss_accounts::refresh`：重读令牌与额度，返回新视图。
    fn refresh(&self, id: &str) -> Result<AccountView, String>;
    /// `ss_accounts::activate`：让客户端切到这个账号。
    fn activate(&self, id: &str) -> Result<ActivateOutcome, String>;
    /// `ss_accounts::remove`：删账号，客户端保持原样。
    fn remove(&self, id: &str) -> Result<(), String>;
    /// `ss_accounts::check_in`：现在问一遍并领今天的签到。
    fn check_in(&self, id: &str) -> Result<AccountView, String>;
    /// `ss_accounts::set_auto_check_in`：开或关自动签到。
    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String>;
    /// `ss_accounts::start_login`：开一次 OAuth 登录，返回待办会话。
    fn start_login(&self, agent: &str, options: &StartLoginOptions) -> Result<LoginStart, String>;
    /// `ss_accounts::submit_login_callback`：喂入粘贴的回调链接/授权码。
    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String>;
    /// `ss_accounts::finish_login`：等到登录完成并落库，返回新账号。
    fn finish_login(&self, login_id: &str) -> Result<AccountView, String>;
    /// `ss_accounts::cancel_login`：丢弃待办登录。
    fn cancel_login(&self, login_id: &str);
    /// `ss_accounts::add_from_token`：粘贴令牌/凭据 JSON 导入。
    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String>;
    /// `ss_accounts::add_from_local`：把本机客户端已有的登录收编成账号。
    fn add_from_local(&self, agent: &str) -> Result<AccountView, String>;
    /// `ss_accounts::restart_client`：重启这个账号的桌面端（D-131）。
    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String>;
    /// `ss_accounts::use_reset_card`：花掉一张重置卡，`window` 是 ResetCardKind.key。
    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String>;
    /// `gui_prefs.json` 的 `accounts_auto_refresh_ms`：写自动刷新周期（None = 显式关闭）。
    /// 默认空实现：只增不破，旧的测试假桥不用动。
    fn save_order(
        &self,
        _agents: &[String],
        _accounts: &super::state::AccountOrderMap,
    ) -> Result<(), String> {
        Ok(())
    }
    fn save_auto_refresh(&self, _ms: Option<i64>) -> Result<(), String> {
        Ok(())
    }
}

/// 真桥：直接调 ss-accounts 的 facade，把域类型换成页面 DTO。
pub struct RealAccountsBridge;

impl AccountsBridge for RealAccountsBridge {
    fn worker(&self) -> Option<Box<dyn AccountsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        ss_accounts::refresh(id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        ss_accounts::activate(id)
            .map(|outcome| real_data::activate_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        ss_accounts::remove(id).map_err(|error| error.to_string())
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        ss_accounts::check_in(id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        ss_accounts::set_auto_check_in(id, enabled)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn start_login(&self, agent: &str, options: &StartLoginOptions) -> Result<LoginStart, String> {
        ss_accounts::start_login(agent, &start_options(options))
            .map(|start| real_data::login_start(&start))
            .map_err(|error| error.to_string())
    }

    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
        ss_accounts::submit_login_callback(login_id, text).map_err(|error| error.to_string())
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        ss_accounts::finish_login(login_id)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn cancel_login(&self, login_id: &str) {
        ss_accounts::cancel_login(login_id);
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        ss_accounts::add_from_token(agent, payload)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        ss_accounts::add_from_local(agent)
            .map(|view| real_data::account_view(&view))
            .map_err(|error| error.to_string())
    }

    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
        ss_accounts::restart_client(id)
            .map(|outcome| real_data::restart_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
        let Some(window) = ss_accounts::ResetCardWindow::from_key(window) else {
            return Err(format!("unknown reset card window: {window}"));
        };
        ss_accounts::use_reset_card(id, window)
            .map(|outcome| real_data::use_reset_card_outcome(&outcome))
            .map_err(|error| error.to_string())
    }

    fn save_order(
        &self,
        agents: &[String],
        accounts: &super::state::AccountOrderMap,
    ) -> Result<(), String> {
        super::prefs::save_order(agents, accounts)
    }
    fn save_auto_refresh(&self, ms: Option<i64>) -> Result<(), String> {
        crate::pages::accounts::prefs::save_auto_refresh_ms(ms)
    }
}

/// 页面登录选项 → 域层 StartOptions。
///
/// 页面组装登录参数：多路 OAuth 的 leg 走 `leg`
/// （Kiro 的 portal/idc），ZCode 的 provider 走 `provider`；IdC 的 region 与 start URL
/// 只在对应选项的 fields 里出现。域层只认 `leg` / `region` / `start_url` 三个槽。
pub fn start_options(options: &StartLoginOptions) -> ss_accounts::StartOptions {
    ss_accounts::StartOptions {
        prefer_port: None,
        leg: options.leg.clone(),
        region: options
            .idc_region
            .clone()
            .or_else(|| options.provider.clone())
            .or_else(|| options.region.clone()),
        start_url: options.idc_start_url.clone(),
    }
}

/// 真桥构造（与其它页 `bridge::real_bridge()` 同款）。
pub fn real_bridge() -> Rc<dyn AccountsBridge> {
    Rc::new(RealAccountsBridge)
}

pub fn attach_accounts_bridge(page: &mut AccountsPage) {
    page.set_bridge(real_bridge());
}

pub(super) fn dispatch<V: 'static, T: Send + 'static>(
    view: &mut V,
    bridge: &dyn AccountsBridge,
    cx: &mut gpui_kit::Context<V>,
    work: impl FnOnce(&dyn AccountsBridge) -> Result<T, String> + Send + 'static,
    apply: impl FnOnce(&mut V, Result<T, String>, &mut gpui_kit::Context<V>) + 'static,
) {
    if let Some(worker) = bridge.worker() {
        crate::domain_task::run(cx, move || work(worker.as_ref()), apply);
    } else {
        apply(view, work(bridge), cx);
        cx.notify();
    }
}
