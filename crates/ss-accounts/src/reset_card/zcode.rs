//! ZCode：花掉一张重置卡，照官方客户端的 `useCodingPlanReset`（官方 4.2.0，
//! `out/host/index.js`）。
//!
//! POST https://zcode.z.ai/api/v1/coding-plan/reset/use
//! 请求头与读状态表同一套（zcode 的 JWT 放 `Authorization`、上游业务令牌放
//! `X-Bigmodel-Authorization`、`Bigmodel-Target-Type: PERSONAL`），请求体是
//! `{"idempotency_key": <UUID>, "reset_type": "FIVE_HOUR" | "WEEK"}`；成功是
//! `{code: 0, data: {used: true}}`。
//!
//! 处理是异步的。官方客户端发完按 0 / 250 / 750 / 1500 ms 再读状态表，直到那一类的
//! `latest_*_reset_history.used_at` 换了时刻，一直没换就报 `coding_plan_reset_status_not_confirmed`。
//! 这里照做：发之前先记下那个时刻当基线（读不到基线就不花这张卡——花了也没法对账），发完按
//! 同样的节奏读；读到了是花掉了，没读到交回「没等到」。
//!
//! 请求与答复的形状取自官方客户端的代码与它自带的 schema；**真实答复没有抓过**——抓它就要
//! 真花一张卡。状态表的读法用的是真实的 `coding-plan/reset/status` 夹具。

use std::time::Duration;

use serde_json::{Value, json};

use crate::reset_card::{ResetCardWindow, SpendAnswer};
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::fetch::{self, zcode, zcode_parse};

const USE_LABEL: &str = "zcode coding-plan reset/use";
/// 官方客户端的 `${u_}/use`，`u_` 是 `/api/v1/coding-plan/reset`。
pub(crate) const USE_URL: &str = "https://zcode.z.ai/api/v1/coding-plan/reset/use";

/// 发完使用请求到每一次确认读之间的等待：第一次紧接着读，之后累计 0.25 / 0.75 / 1.5 秒，
/// 与官方客户端的 `[0, 250, 750, 1500]` 同一个节奏。
const CONFIRM_WAITS: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_millis(750),
];

/// 花掉一张回满 `window` 的卡。
pub(crate) fn spend(creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    // ZCode 的卡按回满的窗口分两类，接口点明要花哪一类。
    let reset_type = match window {
        ResetCardWindow::FiveHour => "FIVE_HOUR",
        ResetCardWindow::Week => "WEEK",
        ResetCardWindow::Any => {
            return Err(UsageError::Unreadable(format!(
                "{}: a ZCode reset card refills one window; five_hour or week must be picked",
                zcode::RESET_LABEL
            )));
        }
    };
    // 两把令牌缺一把都问不动（与读状态表同一个条件）：这是登录的事，不是上游忙。
    let missing = || UsageError::AuthRequired("ZCode 没有可用的凭据，请重新登录".to_string());
    let jwt = creds
        .tokens
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(missing)?;
    let access_token = creds.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(missing());
    }
    let headers = zcode::reset_headers(jwt, access_token);
    spend_confirmed(
        || last_used(&headers, window),
        || send(&headers, reset_type),
        std::thread::sleep,
    )
}

/// 花卡的那一趟，上游调用由调用方给（测试不碰网络）：先记下「最近一次使用」，发使用请求，
/// 再按官方客户端的节奏读状态表确认。
pub(crate) fn spend_confirmed(
    mut last_used: impl FnMut() -> UsageResult<Option<i64>>,
    send: impl FnOnce() -> UsageResult<()>,
    mut pause: impl FnMut(Duration),
) -> UsageResult<SpendAnswer> {
    // 读不到基线就不花：登录被拒、上游忙都在这里原样报出去，卡没动。
    let before = last_used()?;
    send()?;
    for wait in CONFIRM_WAITS {
        if !wait.is_zero() {
            pause(wait);
        }
        // 确认读失败不算花卡失败：还有下一读；最后一读也没读到就是没等到。
        if let Ok(Some(after)) = last_used()
            && Some(after) != before
        {
            return Ok(SpendAnswer::Spent);
        }
    }
    Ok(SpendAnswer::Unconfirmed)
}

/// 状态表里这一类卡「最近一次使用」的时刻：上游给的毫秒原值，只拿来比「换没换」。
/// 还没用过、或读不到那一刻，都是 None。
pub(crate) fn used_at(status: &Value, window: ResetCardWindow) -> Option<i64> {
    let history = match window {
        ResetCardWindow::FiveHour => "latest_five_hour_reset_history",
        ResetCardWindow::Week => "latest_week_reset_history",
        ResetCardWindow::Any => return None,
    };
    zcode_parse::document(status)
        .get(history)?
        .get("used_at")
        .and_then(Value::as_f64)
        .filter(|stamp| stamp.is_finite() && *stamp > 0.0)
        .map(|stamp| stamp as i64)
}

fn last_used(headers: &[(&str, String)], window: ResetCardWindow) -> UsageResult<Option<i64>> {
    let answer = fetch::http_get(zcode::RESET_LABEL, zcode::RESET_STATUS_URL, headers)?;
    if !(200..300).contains(&answer.status) {
        return Err(fetch::classify_status(
            zcode::RESET_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    let value: Value = serde_json::from_str(&answer.body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{}: cannot parse the response: {error}: {}",
            zcode::RESET_LABEL,
            fetch::parse::snippet(&answer.body)
        ))
    })?;
    zcode::check_envelope(zcode::RESET_LABEL, &value)?;
    Ok(used_at(&value, window))
}

fn send(headers: &[(&str, String)], reset_type: &str) -> UsageResult<()> {
    let answer = fetch::http_post_json(
        USE_LABEL,
        USE_URL,
        headers,
        &use_request(&uuid::Uuid::new_v4().to_string(), reset_type),
    )?;
    accepted(answer.status, &answer.body)
}

/// 花卡请求的请求体：幂等键（一次尝试一个，重试同一次尝试就复用它）与回满哪个窗口。
pub(crate) fn use_request(idempotency_key: &str, reset_type: &str) -> Value {
    json!({
        "idempotency_key": idempotency_key,
        "reset_type": reset_type,
    })
}

/// What one use reply means: HTTP 要 2xx，业务码要 0，`data.used` 要是 true。
pub(crate) fn accepted(status: u16, body: &str) -> UsageResult<()> {
    if !(200..300).contains(&status) {
        return Err(fetch::classify_status(USE_LABEL, status, body));
    }
    let value: Value = serde_json::from_str(body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{USE_LABEL}: cannot parse the response: {error}: {}",
            fetch::parse::snippet(body)
        ))
    })?;
    zcode::check_envelope(USE_LABEL, &value)?;
    if zcode_parse::document(&value)
        .get("used")
        .and_then(Value::as_bool)
        == Some(true)
    {
        return Ok(());
    }
    Err(UsageError::Unreadable(format!(
        "{USE_LABEL}: the reply does not say the card was used: {}",
        fetch::parse::snippet(body)
    )))
}

#[cfg(test)]
#[path = "zcode_tests.rs"]
mod zcode_tests;
