//! 账号页 DTO 形状（camelCase 收窄）。

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuthModeOption {
    pub id: String,
    pub label: String,
    pub option_key: Option<String>,
    pub fields: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartLoginOptions {
    pub leg: Option<String>,
    pub provider: Option<String>,
    pub idc_region: Option<String>,
    pub idc_start_url: Option<String>,
    pub region: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CredentialKind {
    #[default]
    Oauth,
    ApiKey,
}

impl CredentialKind {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Oauth => "oauth",
            Self::ApiKey => "api-key",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentRow {
    pub id: String,
    pub display_name: String,
    pub supports_oauth: Option<bool>,
    pub supports_api_key: Option<bool>,
    pub local_source: Option<String>,
    pub oauth_modes: Option<Vec<OAuthModeOption>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageUnit {
    #[default]
    Percent,
    Count,
    UsdCents,
}

impl UsageUnit {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Count => "count",
            Self::UsdCents => "usd-cents",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageWindow {
    pub key: String,
    pub label: String,
    pub remaining_percent: f64,
    pub used: Option<f64>,
    pub total: Option<f64>,
    pub unit: UsageUnit,
    pub resets_at: Option<i64>,
    pub starts_at: Option<i64>,
    pub expiring: bool,
    pub disabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Credits {
    pub label: String,
    pub remaining: Option<f64>,
    pub unlimited: bool,
    pub unit: UsageUnit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoneyAmount {
    pub amount: f64,
    pub currency: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoneyReading {
    pub key: String,
    pub label: String,
    pub amounts: Vec<MoneyAmount>,
    pub count: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetCardKind {
    pub key: String,
    pub count: u32,
    pub expires_at: Option<i64>,
    pub expires_at_per_card: Option<Vec<i64>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageAction {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResetCardResult {
    #[default]
    Spent,
    Unconfirmed,
    NothingToReset,
    NoCredit,
    AlreadyRedeemed,
}

impl ResetCardResult {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spent => "spent",
            Self::Unconfirmed => "unconfirmed",
            Self::NothingToReset => "nothing_to_reset",
            Self::NoCredit => "no_credit",
            Self::AlreadyRedeemed => "already_redeemed",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UseResetCardOutcome {
    pub account: AccountView,
    pub result: ResetCardResult,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageSnapshot {
    pub fetched_at: i64,
    pub windows: Vec<UsageWindow>,
    pub plan: Option<String>,
    pub credits: Option<Credits>,
    pub reset_credits: Option<u32>,
    pub reset_credits_expires_at: Option<i64>,
    pub reset_credit_kinds: Option<Vec<ResetCardKind>>,
    pub error: Option<String>,
    pub action: Option<UsageAction>,
    pub subscription_expires_at: Option<i64>,
    pub money_readings: Option<Vec<MoneyReading>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckInOutcome {
    #[default]
    Claimed,
    Done,
    NotYet,
    Unavailable,
    Failed,
}

impl CheckInOutcome {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claimed => "claimed",
            Self::Done => "done",
            Self::NotYet => "not_yet",
            Self::Unavailable => "unavailable",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckInState {
    pub outcome: CheckInOutcome,
    pub at: i64,
    pub credit: Option<f64>,
    pub ask_again_at: i64,
    pub message: Option<String>,
    pub streak: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccountView {
    pub id: String,
    pub agent: String,
    pub display_name: String,
    pub email: Option<String>,
    pub account_id: Option<String>,
    pub plan: Option<String>,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub requires_reauth: bool,
    pub is_active: bool,
    pub supports_switch: Option<bool>,
    pub usage: Option<UsageSnapshot>,
    pub supports_check_in: Option<bool>,
    pub supports_reset_card: Option<bool>,
    pub auto_check_in: Option<bool>,
    pub check_in: Option<CheckInState>,
    pub credential_kind: Option<CredentialKind>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentLive {
    pub agent: String,
    pub identity: Option<String>,
    pub display_name: Option<String>,
    pub account_id: Option<String>,
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestartOffer {
    pub agent: String,
    pub client: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestartOutcome {
    pub restarted: bool,
    pub reapplied: bool,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivateOutcome {
    pub account: AccountView,
    pub previous: Option<String>,
    pub target: String,
    pub client_restart: Option<RestartOffer>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoginFlow {
    #[default]
    LocalCallback,
    RemotePoll,
    SchemePaste,
    Immediate,
}

impl LoginFlow {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCallback => "local-callback",
            Self::RemotePoll => "remote-poll",
            Self::SchemePaste => "scheme-paste",
            Self::Immediate => "immediate",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginStart {
    pub login_id: String,
    pub flow: LoginFlow,
    pub auth_url: String,
    pub user_code: Option<String>,
    pub verification_uri: Option<String>,
    pub interval_secs: Option<u64>,
    pub expires_at: Option<i64>,
}

impl LoginStart {
    /// The authorization URL may embed pairing information. Keep it intact for copying.
    pub(super) fn link_for_copy(&self) -> Option<&str> {
        [
            Some(self.auth_url.as_str()),
            self.verification_uri.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
    }

    pub(super) fn browser_link(&self) -> Option<&str> {
        self.verification_uri
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| self.link_for_copy())
    }
}

/// `flowTakesPaste`：local-callback / scheme-paste 接受粘贴回调。
pub fn flow_takes_paste(flow: LoginFlow) -> bool {
    matches!(flow, LoginFlow::LocalCallback | LoginFlow::SchemePaste)
}

/// 一个凭据池（D-143）。桥上以 [`PoolSource::as_str`] 的拼写过界。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PoolSource {
    #[default]
    CliProxyApi,
    Sub2Api,
}

impl PoolSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CliProxyApi => "cli-proxy-api",
            Self::Sub2Api => "sub2api",
        }
    }
}

/// 「从其它工具导入」清单里的一行。没有令牌：它能整个交给界面；`key` 是带回给
/// 导入的句柄，只在同一份输入下有意义。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolCandidate {
    pub key: String,
    pub source: PoolSource,
    pub agent: String,
    pub label: String,
    pub plan: Option<String>,
    pub credential_kind: CredentialKind,
    /// 账号库里已经有同一个登录了。
    pub already_imported: bool,
    pub origin: String,
}

/// 池子里一条带不进来的：只数得清，不逐个列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolSkipped {
    pub origin: String,
    pub reason: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolScan {
    pub source: PoolSource,
    pub candidates: Vec<PoolCandidate>,
    pub skipped: Vec<PoolSkipped>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_links_use_the_available_address_and_preserve_pairing_parameters() {
        let mut login = LoginStart::default();
        assert_eq!(login.browser_link(), None);
        assert_eq!(login.link_for_copy(), None);
        let base = "https://example.invalid/verify";
        let paired = "https://example.invalid/verify?pair=demo";
        login.verification_uri = Some(format!(" {base} "));
        assert_eq!(login.browser_link(), Some(base));
        assert_eq!(login.link_for_copy(), Some(base));
        login.auth_url = paired.into();
        assert_eq!(login.link_for_copy(), Some(paired));
        assert_eq!(login.browser_link(), Some(base));
        login.verification_uri = Some("  ".into());
        assert_eq!(login.browser_link(), Some(paired));
    }

    #[test]
    fn flow_takes_paste_matches_two_flows() {
        assert!(flow_takes_paste(LoginFlow::LocalCallback));
        assert!(flow_takes_paste(LoginFlow::SchemePaste));
        assert!(!flow_takes_paste(LoginFlow::RemotePoll));
        assert!(!flow_takes_paste(LoginFlow::Immediate));
        assert_eq!(LoginFlow::RemotePoll.as_str(), "remote-poll");
    }

    #[test]
    fn enum_wire_strings() {
        assert_eq!(CredentialKind::ApiKey.as_str(), "api-key");
        assert_eq!(UsageUnit::UsdCents.as_str(), "usd-cents");
        assert_eq!(ResetCardResult::NothingToReset.as_str(), "nothing_to_reset");
        assert_eq!(CheckInOutcome::NotYet.as_str(), "not_yet");
        let view = AccountView {
            id: "1".into(),
            agent: "codex".into(),
            ..Default::default()
        };
        assert_eq!(view.display_name, "");
    }
}
