//! 账号页测试用的假桥：`worker()` 把克隆派到阻塞线程（页面动作都经
//! [`super::bridge::dispatch`]），每一次调用记进 `calls`（「方法名:参数」），每类
//! 结果可以由用例覆盖（`set_*`；装进页面之后改也生效——克隆共享同一份容器）。

use std::sync::{Arc, Mutex, MutexGuard};

use super::bridge::AccountsBridge;
use super::types::{
    AccountView, ActivateOutcome, AgentRow, CheckInOutcome, CheckInState, CredentialKind,
    LoginFlow, LoginStart, PoolCandidate, PoolScan, PoolSkipped, PoolSource, RestartOutcome,
    StartLoginOptions, UseResetCardOutcome,
};

type Slot<T> = Arc<Mutex<Option<T>>>;

fn lock<T>(cell: &Mutex<T>) -> MutexGuard<'_, T> {
    cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 每个池子扫描回什么；没给的那个池子报「扫不到」。
type Scans = Arc<Mutex<Vec<(PoolSource, PoolScan)>>>;
/// 句柄 → 结果；不在表里的导入成功，行 id 是 `row-<句柄>`。
type Imports = Arc<Mutex<Vec<(String, Result<AccountView, String>)>>>;

#[derive(Clone, Default)]
pub(crate) struct FakeBridge {
    /// 带不带后台 worker（默认带，和真桥同一条路）。
    pub threaded: bool,
    /// 每一次调用：「方法名:参数」。
    pub calls: Arc<Mutex<Vec<String>>>,
    refresh_result: Slot<Result<AccountView, String>>,
    /// `refresh` 先睡这一拍再回（角卡在批刷新在飞时才挂着，慢一拍无头引擎才抓得到）。
    refresh_delay: Arc<Mutex<Option<std::time::Duration>>>,
    activate_result: Slot<Result<ActivateOutcome, String>>,
    remove_result: Slot<Result<(), String>>,
    check_in_result: Slot<Result<AccountView, String>>,
    auto_check_in_result: Slot<Result<AccountView, String>>,
    start_login_result: Slot<Result<LoginStart, String>>,
    submit_callback_result: Slot<Result<(), String>>,
    finish_login_result: Slot<Result<AccountView, String>>,
    add_from_token_result: Slot<Result<AccountView, String>>,
    add_from_local_result: Slot<Result<AccountView, String>>,
    restart_result: Slot<Result<RestartOutcome, String>>,
    use_reset_card_result: Slot<Result<UseResetCardOutcome, String>>,
    last_start_options: Arc<Mutex<Option<StartLoginOptions>>>,
    scans: Scans,
    imports: Imports,
}

impl FakeBridge {
    /// 带后台 worker 的假桥（批刷新真的在飞：角卡用例用）。
    pub(crate) fn threaded() -> Self {
        Self {
            threaded: true,
            ..Default::default()
        }
    }

    pub(crate) fn record(&self, line: impl Into<String>) {
        lock(&self.calls).push(line.into());
    }

    /// 取走全部调用记录（下一段断言从空表开始）。
    pub(crate) fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.calls))
    }

    pub(crate) fn calls(&self) -> Vec<String> {
        lock(&self.calls).clone()
    }

    pub(crate) fn set_refresh(&self, result: Result<AccountView, String>) {
        *lock(&self.refresh_result) = Some(result);
    }

    /// [`Self::set_refresh`] 的返回慢一拍（角卡用例的夹具）。
    pub(crate) fn set_refresh_delay(&self, delay: std::time::Duration) {
        *lock(&self.refresh_delay) = Some(delay);
    }

    /// 签到回什么（不设就回一条光杆账号）。
    pub(crate) fn set_check_in(&self, result: Result<AccountView, String>) {
        *lock(&self.check_in_result) = Some(result);
    }

    pub(crate) fn set_start_login(&self, result: Result<LoginStart, String>) {
        *lock(&self.start_login_result) = Some(result);
    }

    pub(crate) fn set_imports(&self, imports: Vec<(String, Result<AccountView, String>)>) {
        *lock(&self.imports) = imports;
    }

    pub(crate) fn set_scans(&self, scans: Vec<(PoolSource, PoolScan)>) {
        *lock(&self.scans) = scans;
    }

    /// start_login 记下的 options（断言 OAuth 模式怎么进 options 用）。
    #[allow(dead_code, reason = "只有单测在用；断言 build_start_login_options 的落点")]
    pub(crate) fn start_options(&self) -> Option<StartLoginOptions> {
        lock(&self.last_start_options).clone()
    }
}

fn account_of(id: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: "codex".to_string(),
        display_name: format!("Account {id}"),
        ..Default::default()
    }
}

/// 一份常见快照：codex 名册 + 两个账号 + 一个 agent 行。
pub(crate) fn base_state() -> super::state::AccountsState {
    super::state::AccountsState {
        loading: false,
        selected: Some("codex".into()),
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            supports_oauth: Some(true),
            ..Default::default()
        }],
        accounts: vec![account_of("a"), account_of("b")],
        ..Default::default()
    }
}

/// CLIProxyAPI 的 auth-dir：三行能导（Claude 那行库里已经有了），另有一个 gemini 文件带不进来。
pub(crate) fn cli_proxy_api_pool() -> PoolScan {
    PoolScan {
        source: PoolSource::CliProxyApi,
        candidates: vec![
            candidate("codex-a", "codex", false),
            candidate("claude-b", "claude-code", true),
            candidate("xai-c", "grok", false),
        ],
        skipped: vec![PoolSkipped {
            origin: "gemini.json".into(),
            reason: "unsupported-agent".into(),
            detail: "gemini".into(),
        }],
    }
}

/// sub2api 的导出：两条 OAuth 账号 + 一条 OpenCode 的 API key。
pub(crate) fn sub2api_export() -> PoolScan {
    PoolScan {
        source: PoolSource::Sub2Api,
        candidates: vec![
            PoolCandidate {
                key: "0:ops".into(),
                source: PoolSource::Sub2Api,
                agent: "codex".into(),
                label: "ops@example.com".into(),
                ..Default::default()
            },
            PoolCandidate {
                key: "1:team".into(),
                source: PoolSource::Sub2Api,
                agent: "codex".into(),
                label: "team@example.com".into(),
                ..Default::default()
            },
            PoolCandidate {
                key: "2:console".into(),
                source: PoolSource::Sub2Api,
                agent: "opencode".into(),
                credential_kind: CredentialKind::ApiKey,
                ..Default::default()
            },
        ],
        skipped: Vec::new(),
    }
}

fn candidate(key: &str, agent: &str, already_imported: bool) -> PoolCandidate {
    PoolCandidate {
        key: key.to_string(),
        source: PoolSource::CliProxyApi,
        agent: agent.to_string(),
        label: format!("{key}@example.com"),
        already_imported,
        ..Default::default()
    }
}

/// 一条「已领取」的签到记录（ask_again_at 推到远期）。
pub(crate) fn claimed_check_in() -> CheckInState {
    CheckInState {
        outcome: CheckInOutcome::Claimed,
        at: 1,
        credit: Some(100.0),
        ask_again_at: i64::MAX,
        ..Default::default()
    }
}

/// LocalCallback 的一次待办登录。
pub(crate) fn local_login() -> LoginStart {
    LoginStart {
        login_id: "login-1".to_string(),
        flow: LoginFlow::LocalCallback,
        auth_url: "https://example.test/login".to_string(),
        ..Default::default()
    }
}

/// RemotePoll 的一次待办登录（带用户码和验证地址）。
pub(crate) fn device_login() -> LoginStart {
    LoginStart {
        login_id: "device".into(),
        flow: LoginFlow::RemotePoll,
        auth_url: "https://example.test/device?pair=sample".into(),
        verification_uri: Some("https://example.test/device".into()),
        user_code: Some("SAMPLE".into()),
        ..Default::default()
    }
}

impl AccountsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn AccountsBridge + Send>> {
        self.threaded.then(|| Box::new(self.clone()) as _)
    }

    fn refresh(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("refresh:{id}"));
        if let Some(delay) = *lock(&self.refresh_delay) {
            std::thread::sleep(delay);
        }
        lock(&self.refresh_result)
            .clone()
            .unwrap_or_else(|| Ok(account_of(id)))
    }

    fn activate(&self, id: &str) -> Result<ActivateOutcome, String> {
        self.record(format!("activate:{id}"));
        lock(&self.activate_result).clone().unwrap_or_else(|| {
            Ok(ActivateOutcome {
                account: AccountView {
                    id: id.to_string(),
                    is_active: true,
                    ..Default::default()
                },
                target: id.to_string(),
                ..Default::default()
            })
        })
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.record(format!("remove:{id}"));
        lock(&self.remove_result).clone().unwrap_or(Ok(()))
    }

    fn check_in(&self, id: &str) -> Result<AccountView, String> {
        self.record(format!("check_in:{id}"));
        lock(&self.check_in_result)
            .clone()
            .unwrap_or_else(|| Ok(account_of(id)))
    }

    fn set_auto_check_in(&self, id: &str, enabled: bool) -> Result<AccountView, String> {
        self.record(format!("set_auto_check_in:{id}:{enabled}"));
        lock(&self.auto_check_in_result).clone().unwrap_or_else(|| {
            Ok(AccountView {
                auto_check_in: Some(enabled),
                ..account_of(id)
            })
        })
    }

    fn start_login(&self, agent: &str, options: &StartLoginOptions) -> Result<LoginStart, String> {
        self.record(format!("start_login:{agent}"));
        *lock(&self.last_start_options) = Some(options.clone());
        lock(&self.start_login_result)
            .clone()
            .unwrap_or_else(|| Ok(local_login()))
    }

    fn submit_login_callback(&self, login_id: &str, text: &str) -> Result<(), String> {
        self.record(format!("submit_callback:{login_id}:{text}"));
        lock(&self.submit_callback_result).clone().unwrap_or(Ok(()))
    }

    fn finish_login(&self, login_id: &str) -> Result<AccountView, String> {
        self.record(format!("finish_login:{login_id}"));
        lock(&self.finish_login_result).clone().unwrap_or_else(|| {
            Ok(AccountView {
                id: "new-account".to_string(),
                agent: "codex".to_string(),
                display_name: "New Account".to_string(),
                ..Default::default()
            })
        })
    }

    fn cancel_login(&self, login_id: &str) {
        self.record(format!("cancel_login:{login_id}"));
    }

    fn add_from_token(&self, agent: &str, payload: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_token:{agent}:{payload}"));
        lock(&self.add_from_token_result).clone().unwrap_or_else(|| {
            Ok(AccountView {
                id: "token-account".to_string(),
                agent: agent.to_string(),
                ..Default::default()
            })
        })
    }

    fn add_from_local(&self, agent: &str) -> Result<AccountView, String> {
        self.record(format!("add_from_local:{agent}"));
        lock(&self.add_from_local_result).clone().unwrap_or_else(|| {
            Ok(AccountView {
                id: "local-account".to_string(),
                agent: agent.to_string(),
                ..Default::default()
            })
        })
    }

    fn restart_client(&self, id: &str) -> Result<RestartOutcome, String> {
        self.record(format!("restart_client:{id}"));
        lock(&self.restart_result).clone().unwrap_or(Ok(RestartOutcome {
            restarted: true,
            reapplied: false,
            warning: None,
        }))
    }

    fn use_reset_card(&self, id: &str, window: &str) -> Result<UseResetCardOutcome, String> {
        self.record(format!("use_reset_card:{id}:{window}"));
        lock(&self.use_reset_card_result)
            .clone()
            .unwrap_or_else(|| Ok(UseResetCardOutcome::default()))
    }

    fn save_auto_refresh(&self, ms: Option<i64>) -> Result<(), String> {
        self.record(format!(
            "save_auto_refresh:{}",
            ms.map_or_else(|| "off".to_string(), |value| value.to_string())
        ));
        Ok(())
    }

    fn scan_pool(&self, source: PoolSource, input: &str) -> Result<PoolScan, String> {
        self.record(format!("scan:{}:{input}", source.as_str()));
        lock(&self.scans)
            .iter()
            .find(|(wanted, _)| *wanted == source)
            .map(|(_, scan)| scan.clone())
            .ok_or_else(|| format!("no {} pool", source.as_str()))
    }

    fn import_pool(
        &self,
        source: PoolSource,
        input: &str,
        key: &str,
    ) -> Result<AccountView, String> {
        self.record(format!("import:{}:{input}:{key}", source.as_str()));
        match lock(&self.imports)
            .iter()
            .find(|(wanted, _)| wanted == key)
            .map(|(_, result)| result.clone())
        {
            Some(result) => result,
            None => Ok(AccountView {
                id: format!("row-{key}"),
                agent: "codex".to_string(),
                display_name: key.to_string(),
                ..Default::default()
            }),
        }
    }
}
