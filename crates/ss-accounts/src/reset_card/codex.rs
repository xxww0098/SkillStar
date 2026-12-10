//! Codex：花掉一张重置卡，照官方 CLI 的 `consume_rate_limit_reset_credit`
//! （rust-v0.175.0，`codex-rs/backend-client/src/client/rate_limit_resets.rs`）。
//!
//! POST https://chatgpt.com/backend-api/wham/rate-limit-reset-credits/consume
//! 请求头与读额度同一套（`Authorization` + `ChatGPT-Account-Id`），请求体只有
//! `redeem_request_id`：一次尝试一个 UUID，重试同一次尝试就复用它。不带 `credit_id`，由后端
//! 挑下一张——官方 TUI 也是这么发的。答复的 `code` 有四种：`reset`（花掉了，回满了
//! `windows_reset` 个限额）、`nothing_to_reset`（此刻没有可重置的限额，卡没花）、`no_credit`、
//! `already_redeemed`（同一个 `redeem_request_id` 已经花过一张）。
//!
//! 答复的形状取自官方源码里它的 deserializer（`ConsumeRateLimitResetCreditResponse`）与官方
//! 自带的测试；**真实答复没有抓过**——抓它就要真花一张卡。

use serde_json::{Value, json};

use crate::reset_card::{ResetCardWindow, SpendAnswer};
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::fetch::{self, codex};

const CONSUME_LABEL: &str = "codex wham/rate-limit-reset-credits/consume";
/// 官方 CLI 的 `consume_rate_limit_reset_credit_url`（ChatGptApi 那一支）。
pub(crate) const CONSUME_URL: &str = "https://chatgpt.com/backend-api/wham/rate-limit-reset-credits/consume";

/// 花掉一张：后端挑下一张可用的卡，回满它能回满的全部限额。
pub(crate) fn spend(creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    // Codex 只发一种卡，回满的是全部限额：没有「回满哪个窗口」可挑。
    if window != ResetCardWindow::Any {
        return Err(UsageError::Unreadable(format!(
            "{CONSUME_LABEL}: a Codex reset card refills every limit; there is no window to pick"
        )));
    }
    let headers = codex::request_headers(creds, &creds.tokens, creds.provider_state.as_ref());
    let answer = fetch::http_post_json(
        CONSUME_LABEL,
        CONSUME_URL,
        &headers,
        &consume_request(&uuid::Uuid::new_v4().to_string()),
    )?;
    interpret(answer.status, &answer.body)
}

/// 花卡请求的请求体：只有这次尝试的 `redeem_request_id`（重试同一次尝试就复用它）。
/// 不带 `credit_id`：后端挑下一张可用的卡。
pub(crate) fn consume_request(redeem_request_id: &str) -> Value {
    json!({ "redeem_request_id": redeem_request_id })
}

/// What one consume reply means: status and body in, the answer out.
pub(crate) fn interpret(status: u16, body: &str) -> UsageResult<SpendAnswer> {
    if !(200..300).contains(&status) {
        return Err(fetch::classify_status(CONSUME_LABEL, status, body));
    }
    let root: Value = serde_json::from_str(body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{CONSUME_LABEL}: cannot parse the response: {error}: {}",
            fetch::parse::snippet(body)
        ))
    })?;
    answer_of(&root).ok_or_else(|| {
        UsageError::Unreadable(format!(
            "{CONSUME_LABEL}: the reply does not say whether a card was used: {}",
            fetch::parse::snippet(body)
        ))
    })
}

/// 答复的 `code` 说的是哪一种；认不出的 `code` 不是「花掉了」也不是任何一种回绝。
pub(crate) fn answer_of(root: &Value) -> Option<SpendAnswer> {
    match root.get("code").and_then(Value::as_str) {
        Some("reset") => Some(SpendAnswer::Spent),
        Some("nothing_to_reset") => Some(SpendAnswer::NothingToReset),
        Some("no_credit") => Some(SpendAnswer::NoCredit),
        Some("already_redeemed") => Some(SpendAnswer::AlreadyRedeemed),
        _ => None,
    }
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod codex_tests;
