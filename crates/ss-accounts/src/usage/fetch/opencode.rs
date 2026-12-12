//! OpenCode 额度：OpenCode Go 的三条窗口，加 OpenCode Zen 的余额。
//!
//! 两路各读各的，凭据都是同一个 Bearer：
//!
//! * **Go** `GET https://opencode.ai/zen/go/v1/usage`（官方 `@opencode/UsageLimits` 读的就是
//!   它）。回 `{usage:{rolling, weekly, monthly}}`，每条 `{status, percent, resetsAt}`：
//!   `percent` 是**已用**百分比，`resetsAt` 是 ISO 8601，`status` 为 `rate-limited` 表示这一条
//!   现在用不了。403 是没有 Go（官方的读法），不算失败。
//! * **Zen** `GET {console}/api/billing/status`，`balanceMicroCents` 是余额。这是 OpenCode
//!   Console 网页端的端点，官方 CLI 不读它。**对 API key 回 403**（2026-12-12 用本机一枚
//!   service-account key 实测，带不带组织头都是 `{"_tag":"Forbidden"}`）：读不到就是没有，不
//!   报错、不要求重新登录，只把被拒的时刻记进 [`OpencodeState::zen_denied_at`]，一天内不再
//!   多问。
//! * **Go 订阅状态** `GET {console}/api/go/status`（Console 网页端 Go 页读的那一份，官方
//!   CLI 不读它）：`product` 是档位（卡片右上角的徽标），`termEndsAt`、没有它时
//!   `access.endsAt`，是付到的期限（左下角的到期日）——网页端「Renews on / Ends on」印的就是
//!   这组字段。同样是 Console 网页端的端点，**对 API key 回 403**（2026-12-12 实测），所以
//!   API key 不问；OAuth 登录有 Go 才问，读法在 [`opencode_parse::go_status`]。档位随时
//!   可能升级，所以这一问每次读取都发，不走 [`super::subscription_end_at`] 的「读到就
//!   沿用」，到期日跟着一起带回来。
//!
//! 两种凭据（[`crate::CredentialKind`]）的差别：
//!
//! * OAuth 登录读 Go 时带 `x-opencode-org-id`（组织来自登录的答复，或补读的 `/api/orgs`）；
//!   API key 不带：官方客户端给没有组织的 key 根本不读用量，实测 key 不带组织头是 200。
//! * 身份：OAuth 读 `/api/user`（API key 读它是 401）；API key 读 `/api/v2/me` 里的
//!   service account。
//!
//! 两条路 2026-12-12 都在本机真实账号上只读验过。API key：Go 200、`/api/v2/me` 200，余额
//! 与订阅状态都是 403。OAuth：Go 200、`/api/user` 200、余额 200、订阅状态 200。没见过的
//! 答复有两种：没有 Go 的 OAuth 账号（按官方客户端的读法是 403），以及团队订阅下订阅状态
//! 的数组形状（网页端带 `?teamSummary=true` 才拿数组；个人 Go 账号带不带它是同一个对象）。

use crate::CredentialKind;
use crate::oauth::agents::opencode::{self as login, OpencodeState};
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::snapshot::UsageSnapshot;

use super::opencode_parse::{self, GoUsage, ZenReading};
use super::Answer;

const GATEWAY_ORIGIN: &str = "https://opencode.ai";
const GO_PATH: &str = "/zen/go/v1/usage";
const ZEN_PATH: &str = "/api/billing/status";
const USER_PATH: &str = "/api/user";
const ORGS_PATH: &str = "/api/orgs";
const ME_PATH: &str = "/api/v2/me";
/// Console 网页端 Go 页读的订阅状态：档位与付到的期限。
const GO_STATUS_PATH: &str = "/api/go/status";

pub(super) const GO_LABEL: &str = "opencode zen/go/v1/usage";
pub(super) const ZEN_LABEL: &str = "opencode console billing/status";
pub(super) const GO_STATUS_LABEL: &str = "opencode console go/status";
const USER_LABEL: &str = "opencode console user";
const ORGS_LABEL: &str = "opencode console orgs";
const ME_LABEL: &str = "opencode console v2/me";

/// 网关那一族的请求头带组织，与官方 `UsageLimits` 同名。
const GATEWAY_ORG_HEADER: &str = "x-opencode-org-id";
/// Console 自己那一族的请求头带组织，与官方客户端访问 Console API 时同名。
const CONSOLE_ORG_HEADER: &str = "x-org-id";

/// 余额被拒之后多久才再问一次：权限后来给了，或者端点后来开了，第二天就读得到。
const ZEN_RETRY_SECS: i64 = 24 * 3600;

/// 没有凭据时的说法。
pub(crate) const NO_TOKEN_MESSAGE: &str =
    "OpenCode 没有可用的凭据，请重新登录或重新粘贴 API key";

/// Read the OpenCode quota for one account.
pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome> {
    // OAuth 令牌临近过期先按统一规则刷新；API key 没有过期时刻，这一步什么都不做。
    let reading = super::tokens_for_read(login::AGENT_ID, creds)?;
    let now = super::unix_now();
    let access_token = reading.tokens.access_token.trim().to_string();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(NO_TOKEN_MESSAGE.to_string()));
    }
    let api_key = creds.credential_kind == CredentialKind::ApiKey;
    let server = login::server_of(creds.provider_state.as_ref());
    let previous = OpencodeState::from_value(
        reading
            .provider_state
            .as_ref()
            .or(creds.provider_state.as_ref()),
    );
    let mut state = previous.clone();
    let ask = |label: &str, path: &str, org: Option<&str>| {
        // 共用的 GET 收的是任意生命周期的请求头名；这里起的名字都是字面量，按值交给它。
        let headers: Vec<(&str, String)> = console_headers(&access_token, org);
        console_get(label, &format!("{server}{path}"), &headers)
    };

    // 组织要先补齐，Go 那一问才带得上。API key 不带组织，这一步跳过。
    let org = if api_key {
        None
    } else {
        if state.org_id.is_none()
            && let Some(found) = ask(ORGS_LABEL, ORGS_PATH, None).as_ref().and_then(json_of)
            && let Some((org_id, org_name)) = opencode_parse::org_from_orgs(&found)
        {
            state.org_id = Some(org_id);
            state.org_name = org_name;
        }
        state
            .org_id
            .clone()
            .filter(|org| !org.trim().is_empty())
    };

    // 额度先读：凭据作废或上游忙在这里就定了，下面几问只在它读通之后才花。
    let go = read_go(&access_token, &server, org.as_deref())?;

    // 身份各读各的：读到才带回去，读不到下一次刷新再试。
    let identity = if api_key {
        creds
            .account_id
            .is_none()
            .then(|| ask(ME_LABEL, ME_PATH, None))
            .flatten()
            .as_ref()
            .and_then(json_of)
            .map(|found| opencode_parse::identity_from_me(&found, &access_token))
    } else {
        creds
            .needs_identity
            .then(|| ask(USER_LABEL, USER_PATH, org.as_deref()))
            .flatten()
            .as_ref()
            .and_then(json_of)
            .and_then(|found| opencode_parse::identity_from_user(&found))
    };

    let credits = if zen_is_backed_off(&state, now) {
        None
    } else {
        let answer = ask(ZEN_LABEL, ZEN_PATH, org.as_deref())
            .map(|answer| opencode_parse::read_zen(answer.status, &answer.body))
            .unwrap_or(ZenReading::Unavailable);
        zen_state_after(&mut state, &answer, now);
        match answer {
            ZenReading::Balance(credits) => Some(credits),
            ZenReading::Refused | ZenReading::Unavailable => None,
        }
    };

    // 档位与付到的期限读 Console 的 Go 订阅状态：卡片右上角的徽标与左下角的到期日。
    // 有 Go 才问（没有 Go 的账号这里没有订阅可读）；API key 不问，实测它在这一族接口上
    // 一律被拒。读到才带上，问不到下一次刷新再问，不影响额度。
    let status = if api_key {
        None
    } else {
        go.as_ref()
            .and_then(|_| ask(GO_STATUS_LABEL, GO_STATUS_PATH, org.as_deref()))
            .as_ref()
            .and_then(|answer| opencode_parse::read_go_status(answer.status, &answer.body))
    };

    Ok(UsageOutcome {
        snapshot: UsageSnapshot {
            fetched_at: now,
            windows: go.map(GoUsage::windows).unwrap_or_default(),
            credits,
            plan: status.as_ref().map(|status| status.plan.clone()),
            subscription_expires_at: status.as_ref().and_then(|status| status.term_ends_at),
            ..UsageSnapshot::default()
        },
        tokens: reading.tokens,
        // 只有这一读改动了状态才带回去：补上的组织，或者余额被拒的时刻。
        provider_state: (state != previous)
            .then(|| state.to_value())
            .or(reading.provider_state),
        identity,
    })
}

/// One Go usage read. 403 is "no Go" and comes back as nothing.
fn read_go(access_token: &str, server: &str, org: Option<&str>) -> UsageResult<Option<GoUsage>> {
    let headers: Vec<(&str, String)> = go_headers(access_token, org);
    let answer = super::http_get(
        GO_LABEL,
        &format!("{}{GO_PATH}", gateway_origin(server)),
        &headers,
    )?;
    opencode_parse::read_go(answer.status, &answer.body)
}

/// GET one Console endpoint. Best effort by design: these reads only learn the
/// identity, the organisation, the balance or the subscription status, and a
/// read that does not arrive changes nothing (the next refresh asks again).
/// The quota itself never depends on them.
fn console_get(label: &str, url: &str, headers: &[(&str, String)]) -> Option<Answer> {
    match super::http_get(label, url, headers) {
        Ok(answer) => Some(answer),
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "opencode console read did not arrive"
            );
            None
        }
    }
}

/// The JSON body of an answer that succeeded; anything else carries nothing.
fn json_of(answer: &Answer) -> Option<serde_json::Value> {
    if !(200..300).contains(&answer.status) {
        return None;
    }
    // 不是 JSON 的 2xx 答复等于没说：下一次刷新再问。
    serde_json::from_str(&answer.body).ok()
}

/// Whether to ask the balance endpoint again: not within a day of a refusal.
fn zen_is_backed_off(state: &OpencodeState, now: i64) -> bool {
    state
        .zen_denied_at
        .is_some_and(|at| at <= now && now.saturating_sub(at) < ZEN_RETRY_SECS)
}

/// Remember how the balance read went: a refusal is dated (ask again
/// tomorrow), a balance clears the date, a busy provider changes nothing.
fn zen_state_after(state: &mut OpencodeState, reading: &ZenReading, now: i64) {
    match reading {
        ZenReading::Balance(_) => state.zen_denied_at = None,
        ZenReading::Refused => state.zen_denied_at = Some(now),
        ZenReading::Unavailable => {}
    }
}

/// The headers of the Go usage request: the credential, and the organisation
/// for an OAuth login (the official `UsageLimits` sends the same one).
fn go_headers(access_token: &str, org: Option<&str>) -> Vec<(&'static str, String)> {
    let mut headers = bearer(access_token);
    if let Some(org) = org.filter(|org| !org.trim().is_empty()) {
        headers.push((GATEWAY_ORG_HEADER, org.to_string()));
    }
    headers
}

/// The headers of a Console request: the credential, and the organisation when
/// it is known (the official client sends the same one to Console endpoints).
fn console_headers(access_token: &str, org: Option<&str>) -> Vec<(&'static str, String)> {
    let mut headers = bearer(access_token);
    if let Some(org) = org.filter(|org| !org.trim().is_empty()) {
        headers.push((CONSOLE_ORG_HEADER, org.to_string()));
    }
    headers
}

fn bearer(access_token: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Authorization", format!("Bearer {access_token}")),
        ("Accept", "application/json".to_string()),
    ]
}

/// Where the Go usage endpoint lives: the origin of the console the credential
/// belongs to, the way the official client builds the URL.
fn gateway_origin(server: &str) -> String {
    url::Url::parse(server)
        .ok()
        .map(|url| url.origin().ascii_serialization())
        .filter(|origin| origin != "null")
        .unwrap_or_else(|| GATEWAY_ORIGIN.to_string())
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod opencode_tests;
