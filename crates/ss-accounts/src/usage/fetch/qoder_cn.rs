//! Qoder CN 额度：账号用量信封 `/sash/api/v2/me/usage`。
//!
//! `GET https://openapi.qoder.com.cn/sash/api/v2/me/usage`，设备令牌鉴权。判读与解析都是
//! 纯函数（[`interpret`] 与 [`super::qoder_cn_parse`]），fixture 驱动，不打网络。形状按官方
//! CLI 的解析器核对，并在真实账号（Pro）上读通过。
//!
//! 请求头照官方客户端的信封带 `Cosy-ClientType: 10`。不覆盖用户代理：无凭据探针里带不带
//! `User-Agent: Qoder` 回答相同（都是 401），没有证据说上游认 UA。
//!
//! 身份有两处：用量信封里的 `userId` 每次都回填账号 id，对账靠它；账号记录还没有名字或
//! 邮箱时再尽力读一次 `/api/v1/userinfo`，读不到不影响额度结果，下次刷新再试。

use serde_json::Value;

use crate::oauth::TokenSet;
use crate::oauth::agents::qoder_cn;
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::snapshot::UsageSnapshot;

use super::parse;
use super::qoder_cn_parse;

const USAGE_LABEL: &str = "qoder cn me/usage";
const USAGE_PATH: &str = "/sash/api/v2/me/usage";
/// 没有设备令牌时的说法：读额度与签到共用。
pub(crate) const NO_TOKEN_MESSAGE: &str = "Qoder CN 没有可用的设备令牌，请重新登录";

/// Read the Qoder CN quota for one account.
pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome> {
    // 设备令牌的刷新是普通的一次换新，读之前可以按统一规则先刷新。
    let reading = super::tokens_for_read(qoder_cn::AGENT_ID, creds)?;
    let now = super::unix_now();
    let access_token = reading.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(NO_TOKEN_MESSAGE.to_string()));
    }
    let answer = super::http_get(USAGE_LABEL, &usage_url(), &headers(access_token))?;
    let snapshot = interpret(answer.status, &answer.body, now)?;
    Ok(UsageOutcome {
        snapshot,
        tokens: reading.tokens.clone(),
        provider_state: reading.provider_state,
        identity: identity_of(creds, &reading.tokens, &answer.body),
    })
}

/// One usage answer into a snapshot. A non-2xx answer goes through the
/// crate's three-way classification; a 2xx one must be a usage envelope that
/// says something (a plan, or at least one pool of credits).
pub(crate) fn interpret(status: u16, body: &str, now: i64) -> UsageResult<UsageSnapshot> {
    if !(200..300).contains(&status) {
        return Err(super::classify_status(USAGE_LABEL, status, body));
    }
    let value: Value = serde_json::from_str(body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{USAGE_LABEL}: cannot parse the response: {error}: {}",
            parse::snippet(body)
        ))
    })?;
    let snapshot = qoder_cn_parse::snapshot_from(&value, now).ok_or_else(|| {
        UsageError::Unreadable(format!(
            "{USAGE_LABEL}: the reply is not a usage envelope: {}",
            parse::snippet(body)
        ))
    })?;
    if snapshot.windows.is_empty() && snapshot.plan.is_none() {
        return Err(UsageError::Unreadable(format!(
            "{USAGE_LABEL}: the reply carries no quota field: {}",
            parse::snippet(body)
        )));
    }
    Ok(snapshot)
}

/// The usage envelope URL.
pub(crate) fn usage_url() -> String {
    format!("{}{}", qoder_cn::OPENAPI_BASE_URL, USAGE_PATH)
}

/// The headers the official client's envelope carries, besides the token.
pub(crate) fn headers(access_token: &str) -> [(&'static str, String); 3] {
    [
        ("Authorization", format!("Bearer {access_token}")),
        ("Accept", "application/json".to_string()),
        ("Cosy-ClientType", "10".to_string()),
    ]
}

fn identity_of(creds: &Credentials, tokens: &TokenSet, body: &str) -> Option<crate::oauth::Identity> {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let from_usage = qoder_cn_parse::identity_of(&value);
    if !creds.needs_identity {
        return from_usage;
    }
    merge_identity(qoder_cn::read_identity(tokens), from_usage)
}

/// The profile identity, with the usage envelope's account id when the profile
/// did not name one.
fn merge_identity(
    profile: Option<crate::oauth::Identity>,
    from_usage: Option<crate::oauth::Identity>,
) -> Option<crate::oauth::Identity> {
    match (profile, from_usage) {
        (Some(mut profile), Some(from_usage)) => {
            if profile
                .account_id
                .as_deref()
                .is_none_or(|account_id| account_id.trim().is_empty())
            {
                profile.account_id = from_usage.account_id;
            }
            Some(profile)
        }
        (profile, from_usage) => profile.or(from_usage),
    }
}

#[cfg(test)]
#[path = "qoder_cn_tests.rs"]
mod qoder_cn_tests;
