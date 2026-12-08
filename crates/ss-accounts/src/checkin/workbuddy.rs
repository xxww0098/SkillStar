//! WorkBuddy 的签到：「Buddy 加油站」每天送一份积分（`daily_credit`，眼下是 100）。
//!
//! ```text
//! POST {ENDPOINT}/v2/billing/meter/checkin-activity-status   {}
//! POST {ENDPOINT}/v2/billing/meter/daily-checkin             {}
//! ```
//!
//! 请求头同额度读取。官方客户端只在这两个路径上另带一枚设备令牌（图灵 SDK；出不来时带
//! `X-Device-Token-Error` 照发）。不带它的请求 2026-12-06 / 12-07 在真实账号上照样进了业务
//! 逻辑（状态 200，领取回了业务码），所以不去造它。真遇上只拒签到、不拒登录的账号
//! （magpie 见过免费版如此），读一次额度汇总分辨：额度还读得到，就只记一次失败并说清去
//! 哪里签，不把账号标成要重新登录。
//!
//! 状态回答说今天的份领了没有（`today_checked_in`）、领到多少（`today_credit` /
//! `daily_credit`）、活动开没开（`active`），以及连签几天（`streak_days`，随「已签」的答案
//! 留在账号上，卡上写在读数后面）。「今天」是上游的今天，这里不另判。领取被回
//! `10001`「今天已签到，请明天再来」是这一天的份已经有了（别的客户端抢在了前面），不是
//! 失败：编排随后那一次状态读取会把它读成「已签」。
//!
//! 上游不说今天的签到到几点为止（`end_time` 是整期活动的结束），而一份「已签」的答案只该
//! 管到今天。所以它留到**下一个北京时间零点**——只用来定何时再问，今天领没领仍由上游
//! 说。零点后的头半小时里上游可能还按前一天回答（magpie 的 #3326），这期间读到的「已签」
//! 只留到半小时整，再问一遍。
//!
//! 两份回答都是 2026-12-07 在真实账号上抓的原样：[`checkin_status.json`] 是那天已签时的
//! 状态，[`checkin_already_claimed.json`] 是已签那天再领时被回的 400。**领取成功那一帧没有
//! 抓到过**，读法照官方客户端与 magpie：`data.credit`。
//!
//! [`checkin_status.json`]: ../../tests/fixtures/workbuddy/checkin_status.json
//! [`checkin_already_claimed.json`]: ../../tests/fixtures/workbuddy/checkin_already_claimed.json

use serde_json::{Value, json};

use crate::oauth::agents::workbuddy;
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::fetch::{self, parse};

use super::{CheckInOffer, CheckInStatus};

const STATUS_LABEL: &str = "WorkBuddy checkin-activity-status";
const STATUS_PATH: &str = "/v2/billing/meter/checkin-activity-status";
const CLAIM_LABEL: &str = "WorkBuddy daily-checkin";
const CLAIM_PATH: &str = "/v2/billing/meter/daily-checkin";
/// 领取接口对「今天已经有过了」回的业务码（真实回答，2026-12-07）。别照抄官方客户端与
/// magpie 里的 `1001`：那是旧版口的码，照它判会把「已签到」当成失败重试一整天。
const ALREADY_CLAIMED: i64 = 10001;
/// 每天的签到没有活动号：领取不按号，这一个只是 offer 的名字。
const DAILY: &str = "daily";
/// 签到按北京时间翻日：固定 UTC+8，与读资源包起止用的是同一个偏移。
const BEIJING_OFFSET_SECONDS: i32 = 8 * 3600;
const DAY: i64 = 86_400;
/// 零点后这么久里读到的「已签」不作数：上游这时还可能按前一天回答。
const LAG_WINDOW: i64 = 30 * 60;
/// 登录还有效、只有签到被拒时对用户说的那一句（卡上「签到失败」的悬停提示里原样出现）。
const OWN_APP_MESSAGE: &str = "WorkBuddy 只认它自己客户端发出的签到，请在 WorkBuddy 客户端里签到";

/// Read where today's check-in stands.
pub(crate) fn status(creds: &Credentials) -> UsageResult<CheckInStatus> {
    let answer = fetch::http_post_json(
        STATUS_LABEL,
        &url(STATUS_PATH),
        &headers(creds)?,
        &json!({}),
    )?;
    checked_401(
        read_status(answer.status, &answer.body, fetch::unix_now()),
        || signed_in(creds),
    )
}

/// Claim today's check-in, and return what the claim says it gave.
pub(crate) fn claim(creds: &Credentials, _offer: &CheckInOffer) -> UsageResult<Option<f64>> {
    // 每天的签到没有号可领：请求体是空的，`offer` 只用来认出是这一份。
    let answer = fetch::http_post_json(
        CLAIM_LABEL,
        &url(CLAIM_PATH),
        &headers(creds)?,
        &json!({}),
    )?;
    checked_401(read_claim(answer.status, &answer.body), || signed_in(creds))
}

fn url(path: &str) -> String {
    format!("{}{path}", workbuddy::ENDPOINT)
}

/// The same headers a quota read sends.
fn headers(creds: &Credentials) -> UsageResult<Vec<(&'static str, String)>> {
    let access_token = creds.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(UsageError::AuthRequired(
            fetch::workbuddy::NO_TOKEN_MESSAGE.to_string(),
        ));
    }
    let state = fetch::workbuddy::account_state(
        creds.provider_state.as_ref(),
        creds.account_id.as_deref(),
    );
    Ok(fetch::workbuddy::headers(access_token, &state))
}

/// 这条凭据此刻还读不读得到额度：登录还作不作数。
fn signed_in(creds: &Credentials) -> bool {
    headers(creds).is_ok_and(|headers| fetch::workbuddy::summary_readable(&headers))
}

/// 签到被拒成 401 时，看登录还作不作数：同一份请求头还读得到额度汇总，就只是签到不认
/// 第三方的请求（官方客户端的签到带设备令牌）。这时不置 `requires_reauth`——额度明明读
/// 得到，标成要重新登录是误报，下一次额度刷新又会把它清掉。别的结论原样过，也不去多问
/// 那一次额度。
fn checked_401<T>(answer: UsageResult<T>, signed_in: impl FnOnce() -> bool) -> UsageResult<T> {
    match answer {
        Err(UsageError::AuthRequired(refused)) => Err(if signed_in() {
            UsageError::Unreadable(OWN_APP_MESSAGE.to_string())
        } else {
            UsageError::AuthRequired(refused)
        }),
        other => other,
    }
}

/// One status answer into today's status. The envelope goes through the same
/// table a quota read uses: 401 is the login gone, 429 and 5xx the provider
/// busy, anything else (403 included) this request refused.
pub(crate) fn read_status(status: u16, body: &str, now: i64) -> UsageResult<CheckInStatus> {
    let data = fetch::workbuddy::data_of(STATUS_LABEL, status, body)?;
    read_data(&data, now).ok_or_else(|| unreadable(body))
}

/// The day's check-in as the status data tells it: no event running, already
/// in, or there for the taking. The reply has to say both whether the event is
/// on and whether today's is in; guessing either would claim blind.
fn read_data(data: &Value, now: i64) -> Option<CheckInStatus> {
    if !data.get("active")?.as_bool()? {
        return Some(CheckInStatus::Unavailable);
    }
    let checked_in = data.get("today_checked_in")?.as_bool()?;
    // 已签的那份读今天领到的；没签的读这一份给多少。
    let credit = parse::number(data.get(if checked_in {
        "today_credit"
    } else {
        "daily_credit"
    }))
    .filter(|credit| *credit >= 0.0);
    let offer = CheckInOffer {
        id: DAILY.to_string(),
        end_at: Some(hold_until(now)),
        credit,
        streak: streak_days(data),
    };
    Some(if checked_in {
        CheckInStatus::Claimed(offer)
    } else {
        CheckInStatus::Claimable(offer)
    })
}

/// 连签几天：`streak_days` 照上游说的留，0 也留（卡上不写出来）。真实抓到的那份里它是 0，
/// 算不算当天没有第二份样本可证，这里不替上游解释，只把数带出去。
fn streak_days(data: &Value) -> Option<u64> {
    parse::integer(data.get("streak_days")).and_then(|days| u64::try_from(days).ok())
}

/// A claimed or already-claimed answer holds until the next Beijing midnight:
/// the provider does not say when its check-in day ends, and yesterday's
/// answer must not stand for today. Right after midnight it holds only until
/// the half hour: the provider may still be answering for the day before, and
/// trusting it then would lose the day.
fn hold_until(now: i64) -> i64 {
    let midnight = beijing_midnight_of(now);
    if now < midnight + LAG_WINDOW {
        midnight + LAG_WINDOW
    } else {
        midnight + DAY
    }
}

/// The Beijing midnight that `now` falls after.
#[expect(clippy::expect_used, reason = "`BEIJING_OFFSET_SECONDS` is a constant well inside the ±24 h range `east_opt` accepts, so the `None` arm cannot run")]
fn beijing_midnight_of(now: i64) -> i64 {
    let offset = chrono::FixedOffset::east_opt(BEIJING_OFFSET_SECONDS)
        .expect("eight hours is a valid offset");
    let date = chrono::DateTime::from_timestamp(now, 0)
        .unwrap_or_default()
        .with_timezone(&offset)
        .date_naive();
    date.and_hms_opt(0, 0, 0)
        .and_then(|midnight| midnight.and_local_timezone(offset).single())
        .map_or(now, |midnight| midnight.timestamp())
}

/// One claim answer. `10001` is today's already in — taken elsewhere since the
/// read — and counts as taken, leaving the credit to the status read that
/// follows. Any other refusal goes through the quota read's table with the
/// provider's words; a successful one says what it gave, when it says.
pub(crate) fn read_claim(status: u16, body: &str) -> UsageResult<Option<f64>> {
    if workbuddy::decode(status, body).code == Some(ALREADY_CLAIMED) {
        return Ok(None);
    }
    let data = fetch::workbuddy::data_of(CLAIM_LABEL, status, body)?;
    Ok(parse::number(data.get("credit")).filter(|credit| *credit > 0.0))
}

fn unreadable(body: &str) -> UsageError {
    UsageError::Unreadable(format!(
        "{STATUS_LABEL}: the reply does not say whether the check-in is on and today's is in: {}",
        parse::snippet(body)
    ))
}

#[cfg(test)]
#[path = "workbuddy_tests.rs"]
mod workbuddy_tests;
