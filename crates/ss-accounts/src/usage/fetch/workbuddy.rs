//! WorkBuddy 额度：`billing/meter/get-user-resource-summary` 给出几池积分，资源包接口
//! 给窗口配上时间。
//!
//! ```text
//! POST {ENDPOINT}/billing/meter/get-user-resource-summary         {}
//! POST {ENDPOINT}/billing/meter/get-user-resource-paid-packages   见 paid_body
//! POST {ENDPOINT}/billing/meter/get-user-resource-free-packages   见 free_body
//! GET  {ENDPOINT}/v2/plugin/accounts                                 见 with_client_profile
//! ```
//!
//! 后两个问的是官方客户端算「当前套餐」时查资源包的那两份请求（[`paid_body`] /
//! [`free_body`]）：付费包与免费包各问各的接口，各带官方的全部包代码（官方就是这么问
//! 的，一页 200 份）。它们是尽力而为：失败只是窗口没有时间（光杆进度条），额度本身
//! 照常给出，不往 `error` 里写。窗口怎么从回答里来、时间怎么对上资源包，都在
//! [`workbuddy_parse`]。
//!
//! 最后一个是客户端的账号资料（官方客户端登录后取的也是它，取完写进它的登录文件）。切号
//! 要照它的形状写登录文件，所以读额度时顺手带上（`provider_state.clientProfile`）；只在
//! 手里的资料还不能用时才问，问不到就保持原样。
//!
//! 回答是 `{code, msg, data}` 信封，HTTP 2xx 里业务码非 0 也是失败；三态分法与登录
//! 同一张表。403 在这一家是网关拒请求（没带 `User-Agent`）或账号被限制，不是凭据失效。
//! 共享的 HTTP 客户端不带 UA，而网关拒空 UA，所以请求头由登录模块的 `auth_headers`
//! 给全（含官方客户端写法的 UA）。签到（`checkin::workbuddy`）用同一份请求头、同一张
//! 信封表，所以这里的 [`headers`] / [`account_state`] / [`data_of`] 对它也开着。

use serde_json::{Value, json};

use crate::oauth::agents::workbuddy::{self, WorkbuddyState};
use crate::switch;
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};

use super::workbuddy_parse::{self, FREE_ENDPOINT_CODES, PAID_ENDPOINT_CODES};

const SUMMARY_LABEL: &str = "WorkBuddy get-user-resource-summary";
const SUMMARY_PATH: &str = "/billing/meter/get-user-resource-summary";
const PAID_PACKS_LABEL: &str = "WorkBuddy get-user-resource-paid-packages";
const PAID_PACKS_PATH: &str = "/billing/meter/get-user-resource-paid-packages";
const FREE_PACKS_LABEL: &str = "WorkBuddy get-user-resource-free-packages";
const FREE_PACKS_PATH: &str = "/billing/meter/get-user-resource-free-packages";
const ACCOUNTS_LABEL: &str = "WorkBuddy plugin/accounts";
const ACCOUNTS_PATH: &str = "/v2/plugin/accounts";
/// 官方客户端一页问 200 份、最多翻 10 页（签到包一个月 30 份，一页足够）；这里只问
/// 第一页，翻不下的只是让对应的那一池没有时间。
const PACKS_PAGE_SIZE: u64 = 200;
/// 没有 access token 时对用户说的那一句：签到与额度读取同一个说法。
pub(crate) const NO_TOKEN_MESSAGE: &str = "WorkBuddy 没有可用的 access token，请重新登录";

/// Read the WorkBuddy quota for one account.
pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome> {
    // WorkBuddy 的刷新是一腿普通的 refresh token，读之前可以按统一规则先刷新。
    let reading = super::tokens_for_read(workbuddy::AGENT_ID, creds)?;
    let now = super::unix_now();
    let access_token = reading.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(NO_TOKEN_MESSAGE.to_string()));
    }
    let state = account_state(
        reading
            .provider_state
            .as_ref()
            .or(creds.provider_state.as_ref()),
        creds.account_id.as_deref(),
    );
    let headers = headers(access_token, &state);

    let summary = post(SUMMARY_LABEL, SUMMARY_PATH, &headers, &json!({}))?;
    let packs = read_packs(&headers, now);
    let snapshot = workbuddy_parse::snapshot_from(&summary, &packs, now);
    if snapshot.windows.is_empty() {
        return Err(UsageError::Unreadable(format!(
            "{SUMMARY_LABEL}: the reply carries no credits: {}",
            super::parse::snippet(&summary.to_string())
        )));
    }
    Ok(UsageOutcome {
        snapshot,
        tokens: reading.tokens,
        provider_state: with_client_profile(&state, &headers),
        identity: None,
    })
}

/// 把客户端的账号资料带上。手里的已经够切号用（`switch::workbuddy::profile_is_usable`）
/// 就不再问；还不够才问一次 `/v2/plugin/accounts`，取回的清单连同取它时的 uid 一起记
/// （`clientProfile`）。问不到保持原样：这一趟读的是额度，资料只是顺手。
fn with_client_profile(state: &WorkbuddyState, headers: &[(&str, String)]) -> Option<Value> {
    if !needs_a_profile(state) {
        return state.to_value();
    }
    let fetched = match get(ACCOUNTS_LABEL, ACCOUNTS_PATH, headers) {
        Ok(data) => Some(accounts_in(&data)),
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "WorkBuddy account profile is unreadable; a switch will ask for a refresh first"
            );
            None
        }
    };
    profile_after_asking(state, fetched.as_deref()).to_value()
}

/// 手里的账号资料够不够切号用；够用就不再去问上游。
pub(crate) fn needs_a_profile(state: &WorkbuddyState) -> bool {
    !switch::workbuddy::profile_is_usable(state, state.uid.as_deref())
}

/// 问过之后要记下的那一份：拿得到清单就记下它（连同取它时的 uid）；问不到、或清单里
/// 没有这个账号，这一份还不够用，下一次读再问。
pub(crate) fn profile_after_asking(
    state: &WorkbuddyState,
    fetched: Option<&[Value]>,
) -> WorkbuddyState {
    let Some(accounts) = fetched else {
        return state.clone();
    };
    let mut next = state.clone();
    next.client_profile = Some(workbuddy::client_profile(state.uid.as_deref(), accounts));
    next
}

/// 回答 `data` 里的账号清单（`accounts`）：只收对象项，原样，不挑字段。
pub(crate) fn accounts_in(data: &Value) -> Vec<Value> {
    data.get("accounts")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter(|item| item.is_object()).cloned().collect())
        .unwrap_or_default()
}

/// 账号的资源包：付费包与免费包各问一次自己的接口。尽力而为——哪一次失败都只记
/// 一笔，窗口照常给出，只是没有时间。
fn read_packs(headers: &[(&str, String)], now: i64) -> Vec<workbuddy_parse::Pack> {
    let mut packs = Vec::new();
    for (label, path, body) in [
        (PAID_PACKS_LABEL, PAID_PACKS_PATH, paid_body()),
        (FREE_PACKS_LABEL, FREE_PACKS_PATH, free_body(now)),
    ] {
        match post(label, path, headers, &body) {
            Ok(data) => packs.extend(workbuddy_parse::packs(&data)),
            Err(error) => tracing::debug!(
                target: "accounts",
                error = %error,
                "WorkBuddy resource packs are unreadable; the windows carry no dates"
            ),
        }
    }
    packs
}

/// 官方客户端问付费资源包的那份请求体（`getCurrentPlan`）：有效与刚用完的，带官方的
/// 全部付费包代码。纯函数，测试据此核对。
pub(crate) fn paid_body() -> Value {
    json!({
        "PageNumber": 1,
        "PageSize": PACKS_PAGE_SIZE,
        "PackageCodes": PAID_ENDPOINT_CODES,
        "Status": [0, 3],
        "NeedRenewInfo": true,
    })
}

/// 免费资源包：同上，另带今天这一片（北京时间）的起止——按天切片的资源包（体验版
/// 月包）按它回报。
pub(crate) fn free_body(now: i64) -> Value {
    let (start, end) = workbuddy_parse::slice_period(now);
    json!({
        "PageNumber": 1,
        "PageSize": PACKS_PAGE_SIZE,
        "PackageCodes": FREE_ENDPOINT_CODES,
        "Status": [0, 3],
        "SlicePeriodStartTime": start,
        "SlicePeriodEndTime": end,
    })
}

/// 一次请求认的是哪个账号：`provider_state` 里的 uid 与域名。粘贴进来的裸令牌没有
/// `provider_state`：账号记录上的 id 就是 uid（登录时取自账号回答，粘贴时取自 JWT 的
/// `sub`）。签到与额度读取共用。
pub(crate) fn account_state(
    provider_state: Option<&Value>,
    account_id: Option<&str>,
) -> WorkbuddyState {
    let mut state = WorkbuddyState::parse(provider_state);
    if state.uid.is_none() {
        state.uid = account_id.map(str::to_owned);
    }
    state
}

/// 一次带账号的请求头：登录模块给全的那一份（Bearer、`X-User-Id`、`X-Domain`、Accept
/// 与 UA）。签到请求用的也是它。
pub(crate) fn headers(access_token: &str, state: &WorkbuddyState) -> Vec<(&'static str, String)> {
    workbuddy::auth_headers(access_token, state.uid.as_deref(), state.domain.as_deref())
}

/// 这条凭据此刻还读不读得到额度汇总。签到接口回 401 时用它分辨：读得到，就是登录还有
/// 效、只有签到不认第三方的请求；读不到，才是登录作废。
pub(crate) fn summary_readable(headers: &[(&str, String)]) -> bool {
    post(SUMMARY_LABEL, SUMMARY_PATH, headers, &json!({})).is_ok()
}

/// 一次额度请求：信封与三态分法交给登录模块那张表，只把错误换成额度的类型。
fn post(label: &str, path: &str, headers: &[(&str, String)], body: &Value) -> UsageResult<Value> {
    let answer = super::http_post_json(label, &url(path), headers, body)?;
    data_of(label, answer.status, &answer.body)
}

fn url(path: &str) -> String {
    format!("{}{path}", workbuddy::ENDPOINT)
}

fn get(label: &str, path: &str, headers: &[(&str, String)]) -> UsageResult<Value> {
    let answer = super::http_get(label, &url(path), headers)?;
    data_of(label, answer.status, &answer.body)
}

/// 一次回答的 `data`：HTTP 2xx 且业务码为 0，否则按三态分——401 是凭据失效，429 与 5xx
/// 是对端忙，其余（含 403）是这次请求被拒、读不出。
pub(crate) fn data_of(label: &str, status: u16, body: &str) -> UsageResult<Value> {
    workbuddy::data_of(label, &workbuddy::decode(status, body)).map_err(super::provider_error)
}

#[cfg(test)]
#[path = "workbuddy_tests.rs"]
mod workbuddy_tests;
