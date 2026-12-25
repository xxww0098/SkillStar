//! ss-accounts - the accounts workbench capability: records, encrypted storage,
//! login flows, quota reads, daily check-ins, spending banked reset cards, and
//! switching what a client is actually serving.
//!
//! Owns the account record and its on-disk layout, OAuth login and token
//! refresh (`oauth`), quota reads (`usage`), the daily check-in (`checkin`),
//! spending a reset card (`reset_card`), importing accounts a third-party
//! credential pool already holds (`pool`, D-143), add/remove, the refresh
//! orchestration, the per-agent switch writers, and the reconcile read.
//!
//! Credentials never leave this crate: the UI only ever sees [AccountView] and
//! the token-free [PoolCandidate], and no type here prints a plaintext token
//! through Debug or Serialize.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

mod agents;
mod checkin;
mod credential;
mod identity;
pub(crate) mod live_tokens;
pub(crate) mod oauth;
mod pool;
mod reset_card;
mod service;
mod token_import;
mod token_keeper;
pub(crate) mod usage;

pub mod crypto;
pub mod error;
pub mod reconcile;
pub mod record;
pub mod store;
pub mod switch;

pub use checkin::{CheckInOutcome, CheckInState};
pub use credential::CredentialKind;
pub use error::{AccountError, AccountResult};
pub use oauth::{LoginFlow, LoginStart, StartOptions};
pub use pool::{PoolCandidate, PoolScan, PoolSkipReason, PoolSkipped, PoolSource};
pub use reconcile::AgentLive;
pub use reset_card::{ResetCardResult, ResetCardWindow, UseResetCardOutcome};
pub use switch::{RestartOffer, RestartOutcome, SwitchOutcome};
pub use token_keeper::TokenKeeperOutcome;
pub use usage::{
    Credits, MoneyAmount, MoneyReading, ResetCardKind, UsageSnapshot, UsageUnit, UsageWindow,
};

/// The agents this crate manages accounts for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Agent {
    Codex,
    ClaudeCode,
    Cursor,
    Antigravity,
    Grok,
    Kiro,
    Zcode,
    DevinDesktop,
    Workbuddy,
    QoderCn,
    /// OpenCode：同一个 integration 既收 OAuth 设备授权，也收 API key（[CredentialKind]）。
    Opencode,
    /// DeepSeek 开放平台的账号（官方客户端 DeepSeek Harness 登录的那一个）：浏览器 PKCE
    /// 登录换一枚不过期的令牌，额度是钱包余额与花费（金额读数 [`MoneyReading`]）。
    Deepseek,
}

impl Agent {
    /// Every supported agent.
    pub fn supported() -> &'static [Agent] {
        &[
            Self::Codex,
            Self::ClaudeCode,
            Self::Cursor,
            Self::Antigravity,
            Self::Grok,
            Self::Kiro,
            Self::Zcode,
            Self::DevinDesktop,
            Self::Workbuddy,
            Self::QoderCn,
            Self::Opencode,
            Self::Deepseek,
        ]
    }

    /// The ss-skills agent id (the account's agent field).
    pub fn id(self) -> &'static str {
        agents::spec(self).id
    }

    /// 面向 UI 展示的品牌名称。
    pub fn display_name(self) -> &'static str {
        agents::spec(self).display_name
    }

    /// 是否支持标准 OAuth 登录链路（`false` 时 UI 默认引导本地导入或粘贴令牌）。
    pub fn supports_oauth(self) -> bool {
        agents::spec(self).oauth.supported
    }

    /// 这一家有没有「API key」这一种凭据：有的话添加弹窗除了登录再给一条粘贴 key 的路，
    /// 添加出来的账号是 [`CredentialKind::ApiKey`]，不刷新、不过期。
    pub fn supports_api_key(self) -> bool {
        agents::spec(self).api_key
    }

    /// 本机登录凭据的存储位置提示，供添加弹窗「本地导入」引导使用。
    pub fn local_source(self) -> &'static str {
        agents::spec(self).local_source
    }

    /// 有没有每日签到：没有的 agent 不出签到行，也不能被打开自动签到。
    pub fn supports_check_in(self) -> bool {
        agents::spec(self).check_in.is_some()
    }

    /// 能不能花掉一张重置卡：不能的 agent 只读展示卡的数量与到期时刻，界面不出花卡的入口。
    pub fn supports_reset_card(self) -> bool {
        agents::spec(self).reset_card.is_some()
    }

    /// 切号写回做不做：客户端的登录不由 SkillStar 写的 agent 为 `false`，它的账号只能登录
    /// 与读额度，`activate` 一律拒绝。目前每一家都能切（WorkBuddy 自 D-130 起也是）；这一位
    /// 与它派生出的界面入口留作机制。
    pub fn supports_switch(self) -> bool {
        agents::spec(self).switch.supported
    }

    /// Parse an agent id; unknown ids are an error, not a default.
    pub fn from_id(agent: &str) -> AccountResult<Self> {
        Self::supported()
            .iter()
            .copied()
            .find(|candidate| candidate.id() == agent)
            .ok_or_else(|| AccountError::UnsupportedAgent(agent.to_string()))
    }
}

/// What the UI may see of an account.
///
/// No credential, no ciphertext, no fingerprint: this is the whole of what
/// leaves the crate, and it serialises to JSON the UI renders as-is.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub agent: String,
    pub display_name: String,
    #[serde(default)]
    pub email: Option<String>,
    /// Provider-side account identifier, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    pub created_at: i64,
    #[serde(default)]
    pub last_used_at: Option<i64>,
    pub requires_reauth: bool,
    /// The client currently serves this account (disk truth).
    pub is_active: bool,
    #[serde(default)]
    pub usage: Option<UsageSnapshot>,
    /// Whether the wake checks this account in by itself. Off until the user
    /// turns it on.
    pub auto_check_in: bool,
    /// The last check-in answer, when the provider was ever asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_in: Option<CheckInState>,
    /// Whether the account's agent has a daily check-in at all: the card
    /// shows its check-in row only then.
    #[serde(default)]
    pub supports_check_in: bool,
    /// Whether the account's agent can be switched into its client at all:
    /// derived from the agent registry, never stored. `false` means the
    /// client keeps its own login and `activate` refuses, so the page offers
    /// no switch for it. No agent is in that state today; the bit stays as
    /// the mechanism (D-130 made WorkBuddy switchable).
    #[serde(default)]
    pub supports_switch: bool,
    /// Whether the account's agent can spend a banked reset card at all: derived
    /// from the agent registry, never stored. `false` means the card count is
    /// read-only (Antigravity today), so the page offers no way to spend one.
    #[serde(default)]
    pub supports_reset_card: bool,
    /// 这一行拿什么证明自己：OAuth 令牌，还是一枚 API key（OpenCode 两种都有）。卡片
    /// 据此标出种类；「重新登录」对 API key 的行是重新粘贴，不是再走一遍浏览器登录。
    #[serde(default)]
    pub credential_kind: CredentialKind,
}

/// The result of switching a client to one account.
///
/// The switch itself only moves the stored credential and never touches the
/// client process (D-121). `client_restart` only says that a client which
/// needs a restart to notice the switch is running, so the page can offer one
/// (D-131); whether it happens is the user's call.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivateOutcome {
    pub account: AccountView,
    /// The account the client served before the switch, if any.
    #[serde(default)]
    pub previous: Option<String>,
    pub target: String,
    /// The agent's desktop client is running the session it loaded at launch:
    /// it still shows the old account until it is restarted. Left out when the
    /// agent has no such client or it is not running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_restart: Option<RestartOffer>,
}

/// Account rows and the live identities from the same read of the clients.
pub struct AccountSnapshot {
    pub accounts: Vec<AccountView>,
    pub live: Vec<AgentLive>,
}

/// Include untracked local identities alongside the supported accounts.
pub fn list_with_live() -> AccountResult<AccountSnapshot> {
    service::list_with_live()
}

/// Supported stored accounts, oldest first.
pub fn list() -> AccountResult<Vec<AccountView>> {
    service::list()
}

/// Refresh one account's tokens and quota, then return its fresh view.
pub fn refresh(id: &str) -> AccountResult<AccountView> {
    service::refresh(id)
}

/// Make the account's client serve it.
pub fn activate(id: &str) -> AccountResult<ActivateOutcome> {
    service::activate(id)
}

/// Restart the account's desktop client so it loads the switched account
/// (`ss_accounts::switch::restart_client`, D-131).
pub fn restart_client(id: &str) -> AccountResult<RestartOutcome> {
    switch::restart_client(id)
}

/// Forget one account (the client is left as it is).
pub fn remove(id: &str) -> AccountResult<()> {
    service::remove(id)
}

/// Claim the account's daily check-in now and return its fresh view. How it
/// came out is the view's `check_in`: a provider that was reached and refused
/// is a failed check-in, not an error here.
pub fn check_in(id: &str) -> AccountResult<AccountView> {
    checkin::check_in(id)
}

/// Turn the account's automatic check-in on or off. Turning it on checks in at
/// once unless the last answer still holds.
pub fn set_auto_check_in(id: &str, enabled: bool) -> AccountResult<AccountView> {
    checkin::set_auto_check_in(id, enabled)
}

/// Spend one of the account's banked reset cards on `window` and return its
/// fresh view. A provider that answered without spending (nothing to reset, no
/// card left) is the outcome's `result`, not an error here; only a call that
/// could not be made or an unreadable answer is.
pub fn use_reset_card(
    id: &str,
    window: ResetCardWindow,
) -> AccountResult<UseResetCardOutcome> {
    reset_card::use_reset_card(id, window)
}

/// Check in every account whose automatic check-in is on and whose last answer
/// has run out; returns how many were asked. The GUI process's wake calls this
/// once a minute; nothing here notifies.
pub fn run_due_check_ins() -> AccountResult<usize> {
    checkin::run_due_check_ins()
}

/// Refresh the OAuth tokens of every account inside the 15-minute lead window;
/// returns how many accounts got a fresh token set and how many were attempted.
/// The GUI process's adaptive wake calls this. It never reads quota and never notifies.
pub fn run_due_token_refreshes() -> AccountResult<TokenKeeperOutcome> {
    token_keeper::run_due_token_refreshes()
}

/// What each client is serving right now.
pub fn reconcile() -> AccountResult<Vec<AgentLive>> {
    reconcile::live_all()
}

/// Add an account from a pasted token or credential JSON.
pub fn add_from_token(agent: &str, payload: &str) -> AccountResult<AccountView> {
    service::add_from_token(agent, payload)
}

/// Add an account from the machine's own client credential.
pub fn add_from_local(agent: &str) -> AccountResult<AccountView> {
    service::add_from_local(agent)
}

/// Scan a credential pool (D-143) for accounts to import: CLIProxyAPI's
/// `auth-dir`, or a sub2api export. An empty `input` means the pool's default
/// location. The list carries no token; it says which accounts the library
/// already holds.
pub fn scan_pool(source: PoolSource, input: &str) -> AccountResult<PoolScan> {
    let entries = store::index()?;
    pool::scan(&switch::PathRoots::from_env(), source, input, &entries)
}

/// Import one account a scan listed. The pool is read again, so the stored
/// credential is the pool's current one, and the account takes the same path as
/// a pasted token: one quota read first, and an existing row for the same
/// agent + identity is replaced in place.
pub fn import_pool(source: PoolSource, input: &str, key: &str) -> AccountResult<AccountView> {
    pool::import(
        &switch::PathRoots::from_env(),
        source,
        input,
        key,
        usage::read,
    )
}

/// Start an OAuth login for the agent.
pub fn start_login(agent: &str, opts: &StartOptions) -> AccountResult<LoginStart> {
    Agent::from_id(agent)?;
    Ok(oauth::start(agent, opts)?)
}

/// Feed a pasted callback into a pending login.
pub fn submit_login_callback(login_id: &str, text: &str) -> AccountResult<()> {
    Ok(oauth::submit_callback(login_id, text)?)
}

/// Finish a pending login and store the account; an existing row for the same
/// agent + identity is replaced in place.
pub fn finish_login(login_id: &str) -> AccountResult<AccountView> {
    service::finish_login(login_id)
}

/// Drop a pending login.
pub fn cancel_login(login_id: &str) {
    oauth::cancel(login_id);
}

#[cfg(test)]
pub(crate) mod test_support;
