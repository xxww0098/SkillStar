//! 账号页通过 [`AccountsBridge`] 调用账号操作，测试可注入替身。
//! [`crate::pages::accounts::real_bridge`] 为产品窗口安装 [`RealAccountsBridge`]。


use crate::pages::accounts::types::{
    AccountView, ActivateOutcome, LoginStart, PoolScan, PoolSource, RestartOutcome,
    StartLoginOptions, UseResetCardOutcome,
};

/// 账号页的全部真实动作。同步签名（与 projects / skill_cards 的桥同款：
/// 监听器里经 [`dispatch`] 发起，落盘完成才回渲染）。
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
    /// `ss_accounts::scan_pool`：扫一个凭据池（D-143），清单不带令牌。
    /// 默认 `Err`：没接这一条的替身点了「扫描」会明说，不假装扫到了。
    fn scan_pool(&self, _source: PoolSource, _input: &str) -> Result<PoolScan, String> {
        Err("scan_pool is not wired for this bridge".to_string())
    }
    /// `ss_accounts::import_pool`：按句柄导入清单里的一条，与粘贴令牌同一条路。
    fn import_pool(
        &self,
        _source: PoolSource,
        _input: &str,
        _key: &str,
    ) -> Result<AccountView, String> {
        Err("import_pool is not wired for this bridge".to_string())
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

/// 给一个 `AccountsPage` 装上真实账号域桥（Kit 的 `attach_accounts_bridge`）。
/// 视图搬完即接上（`real_bridge::install_accounts_bridge`）。
///
/// 一笔账号动作的发起：带后台 worker 的桥把阻塞调用交给 [`crate::domain_task`]，
/// 无 worker 的替身当场做完（同步签名，测试不用等）。
///
/// 页面由调用方借出：这个函数总在监听器（页面已被独占借用）里跑，同步分支直接
/// 把结果应用到借出的 `page` 上，不能再 `cx.update` 套一层。
pub(super) fn dispatch<P: 'static, T: Send + 'static>(
    page: &mut P,
    bridge: &dyn AccountsBridge,
    cx: &crate::page::Cx<P>,
    work: impl FnOnce(&dyn AccountsBridge) -> Result<T, String> + Send + 'static,
    apply: impl FnOnce(&mut P, Result<T, String>, &crate::page::Cx<P>) + 'static,
) {
    if let Some(worker) = bridge.worker() {
        crate::domain_task::run(cx, move || work(worker.as_ref()), apply);
    } else {
        apply(page, work(bridge), cx);
        cx.notify();
    }
}

/// 页面状态的共享句柄与动作（`actions` 在页面上跑用例的公共入口）。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_options_fills_domain_slots_from_page_fields() {
        let portal = StartLoginOptions {
            leg: Some("portal".into()),
            ..Default::default()
        };
        let mapped = start_options(&portal);
        assert_eq!(mapped.leg.as_deref(), Some("portal"));
        assert_eq!(mapped.region, None);
        let idc = StartLoginOptions {
            idc_region: Some("us-east-1".into()),
            idc_start_url: Some("https://start".into()),
            ..Default::default()
        };
        let mapped = start_options(&idc);
        assert_eq!(mapped.region.as_deref(), Some("us-east-1"));
        assert_eq!(mapped.start_url.as_deref(), Some("https://start"));
        let provider = StartLoginOptions {
            provider: Some("google".into()),
            ..Default::default()
        };
        assert_eq!(start_options(&provider).region.as_deref(), Some("google"));
    }
}
