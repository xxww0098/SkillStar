//! The credential a quota read needs: the OAuth tokens plus whatever
//! provider-private context the endpoint wants.

use serde::{Deserialize, Serialize};
use crate::credential::CredentialKind;
use crate::oauth::TokenSet;

/// One account's credentials, as handed to a fetcher.
#[derive(Debug, Clone, Default)]
pub struct Credentials {
    /// The tokens to authenticate the read with.
    pub tokens: TokenSet,
    /// The provider account id stored on the account record, when known.
    pub account_id: Option<String>,
    /// Provider-private state the account layer stores encrypted (an account
    /// id, a machine id, a plan hint). Fetchers read only their own keys.
    pub provider_state: Option<serde_json::Value>,
    /// Whether the account still needs a provider profile to identify it.
    pub needs_identity: bool,
    /// When the account's plan stops being paid for, as the previous read of
    /// this same account reported it (unix seconds). A fetcher that spends a
    /// second request on that date skips it while this is still ahead: the
    /// date is the provider's own and only changes once it has passed. `None`
    /// when no read has dated the plan yet, and on a login or an import being
    /// checked: nothing is carried over from the record it may replace.
    pub subscription_expires_at: Option<i64>,
    /// OAuth 令牌还是 API key。`tokens` 里放的东西一样（key 在 access token 的位置上），
    /// 但同一家两种凭据读的端点可以不同：OpenCode 的 key 读不了余额、身份也从另一处来。
    pub credential_kind: CredentialKind,
}

/// What a read produced, including tokens the read rotated.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageOutcome {
    pub snapshot: crate::usage::UsageSnapshot,
    /// The tokens to persist: the refreshed set when the read refreshed, else
    /// the ones it was given.
    pub tokens: TokenSet,
    /// A rotated provider state, when the refresh changed one.
    #[serde(default)]
    pub provider_state: Option<serde_json::Value>,
    /// Fresh identity learned while reading the profile/quota endpoints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<crate::oauth::Identity>,
}
