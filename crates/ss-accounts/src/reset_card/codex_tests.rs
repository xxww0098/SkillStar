//! Codex 花卡答复的判读：纯函数，不打网络。
//!
//! **答复的形状不是抓包。** 花卡的接口真打一次就要真花一张卡，所以这里的答复照官方 CLI
//! （rust-v0.175.0）里它的 deserializer（`ConsumeRateLimitResetCreditResponse`：
//! `code` 四种取值）与官方自带的测试（`backend-client/src/client/rate_limit_resets_tests.rs`
//! 里的 `{"code":"reset","credit":{…},"windows_reset":2}`）写。哪个账号真花过一张，那一次的
//! 返回就是它的验证：形状有出入，按真实返回改这里。

use serde_json::json;

use super::{CONSUME_URL, answer_of, consume_request, interpret};
use crate::reset_card::SpendAnswer;
use crate::usage::error::UsageError;

/// 判读的结果，错误压成原话：`UsageError` 不比相等，比的是它说了什么。
fn read(status: u16, body: &str) -> Result<SpendAnswer, String> {
    interpret(status, body).map_err(|error| error.to_string())
}

#[test]
fn the_request_is_the_official_path_and_payload() {
    // 官方 CLI 的 `consume_rate_limit_reset_credit_url`（ChatGptApi）与它的请求体
    // （`ConsumeRateLimitResetCreditRequest`，不带 `credit_id` 时只有 `redeem_request_id`）。
    assert_eq!(
        CONSUME_URL,
        "https://chatgpt.com/backend-api/wham/rate-limit-reset-credits/consume"
    );
    assert_eq!(
        consume_request("redeem-123"),
        json!({ "redeem_request_id": "redeem-123" })
    );
}

#[test]
fn the_four_codes_read_as_the_four_answers() {
    // 官方自带测试里的那一条：花掉了，回满了两个限额。
    let reset = r#"{"code":"reset","credit":{"id":"ignored-by-cli"},"windows_reset":2}"#;
    assert_eq!(read(200, reset), Ok(SpendAnswer::Spent));
    assert_eq!(read(200, r#"{"code":"reset"}"#), Ok(SpendAnswer::Spent));
    assert_eq!(
        read(200, r#"{"code":"nothing_to_reset","windows_reset":0}"#),
        Ok(SpendAnswer::NothingToReset)
    );
    assert_eq!(read(200, r#"{"code":"no_credit"}"#), Ok(SpendAnswer::NoCredit));
    assert_eq!(
        read(200, r#"{"code":"already_redeemed"}"#),
        Ok(SpendAnswer::AlreadyRedeemed)
    );
}

#[test]
fn a_code_this_build_does_not_know_is_not_a_spent_card() {
    // 上游添了新的 code：既不能当成花掉了，也不能当成哪一种回绝——原话报出去。
    for body in [
        r#"{"code":"queued"}"#,
        r#"{"code":"RESET"}"#,
        r#"{"code":200}"#,
        r#"{"windows_reset":2}"#,
        "{}",
    ] {
        let error = interpret(200, body).expect_err("an unknown code");
        assert!(
            matches!(&error, UsageError::Unreadable(message) if message.contains("does not say whether a card was used")),
            "{body}: {error:?}"
        );
    }
    assert_eq!(answer_of(&json!({ "code": "queued" })), None);
    assert_eq!(answer_of(&json!({ "code": null })), None);
}

#[test]
fn a_reply_that_is_not_json_cannot_be_read() {
    let error = interpret(200, "<html>Bad gateway</html>").expect_err("not JSON");
    assert!(
        matches!(&error, UsageError::Unreadable(message) if message.contains("cannot parse the response")),
        "{error:?}"
    );
}

#[test]
fn a_non_2xx_status_classifies_the_three_ways() {
    // 状态码的归类与读额度同一条路：登录没了、上游忙、其余认不出。
    assert!(matches!(
        interpret(401, r#"{"detail":"token expired"}"#),
        Err(UsageError::AuthRequired(_))
    ));
    assert!(matches!(interpret(429, ""), Err(UsageError::Transient(_))));
    assert!(matches!(interpret(503, ""), Err(UsageError::Transient(_))));
    let forbidden = interpret(403, r#"{"detail":"forbidden"}"#).expect_err("403");
    assert!(
        matches!(&forbidden, UsageError::Unreadable(message) if message.contains("HTTP 403") && message.contains("forbidden")),
        "{forbidden:?}"
    );
}
