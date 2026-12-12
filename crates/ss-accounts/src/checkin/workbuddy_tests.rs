//! WorkBuddy 签到判读的测试，纯函数，不打网络。
//!
//! 两份回答都是 2026-12-07 在真实账号上抓的原样：`checkin_status.json` 是那天已签时的状态
//! （活动进行中，今天 +100），`checkin_already_claimed.json` 是已签那天再领时被回的 400。
//! 领取成功的回答**没有抓到过**，那几条按官方客户端与 magpie 的读法合成。

use serde_json::json;

use super::*;
use crate::checkin::{CheckInOutcome, settle};

const CAPTURED: &str = include_str!("../../tests/fixtures/workbuddy/checkin_status.json");
const ALREADY_ANSWER: &str =
    include_str!("../../tests/fixtures/workbuddy/checkin_already_claimed.json");
/// 领取成功的回答：按官方客户端与 magpie 的读法合成，没有实测。
const ACCEPTED_ANSWER: &str = r#"{"code":0,"msg":"OK","data":{"credit":100,"streak_days":1,"is_streak_day":false}}"#;

/// 抓取那一刻：2026-12-07 09:53:32（北京时间），当天的份已经签了。
const CAPTURED_AT: i64 = 1_796_608_412;
/// 当天的北京时间零点。
const MIDNIGHT: i64 = 1_796_572_800;
const HALF_PAST: i64 = MIDNIGHT + LAG_WINDOW;
const NEXT_MIDNIGHT: i64 = MIDNIGHT + DAY;

fn captured() -> Value {
    serde_json::from_str(CAPTURED).expect("fixture parses")
}

fn saying(data: Value) -> String {
    json!({ "code": 0, "msg": "OK", "data": data }).to_string()
}

/// The status data as captured, with today's check-in in or not.
fn status_body(checked_in: bool) -> String {
    let mut data = captured()["data"].clone();
    data["today_checked_in"] = json!(checked_in);
    saying(data)
}

/// 这一天上游给的 offer：抓到的那份里连签是 0 天，照留。
fn offered(credit: f64, end_at: i64) -> CheckInOffer {
    CheckInOffer {
        id: DAILY.to_string(),
        end_at: Some(end_at),
        credit: Some(credit),
        streak: Some(0),
    }
}

fn creds_with(token: &str, account_id: Option<&str>, provider_state: Option<Value>) -> Credentials {
    Credentials {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: crate::oauth::TokenSet {
            access_token: token.to_string(),
            ..Default::default()
        },
        account_id: account_id.map(str::to_owned),
        provider_state,
        needs_identity: false,
        subscription_expires_at: None,
    }
}

#[test]
fn the_captured_status_reads_as_claimed_for_today() {
    assert_eq!(
        read_status(200, CAPTURED, CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimed(offered(100.0, NEXT_MIDNIGHT))
    );
}

#[test]
fn an_unclaimed_day_is_offered_for_what_the_day_gives() {
    let body = status_body(false);
    assert_eq!(
        read_status(200, &body, CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimable(offered(100.0, NEXT_MIDNIGHT))
    );

    // 没签的那份读 `daily_credit`：加码的日子给的不等于今天的 `today_credit`。
    let mut data = captured()["data"].clone();
    data["today_checked_in"] = json!(false);
    data["daily_credit"] = json!(150);
    assert_eq!(
        read_status(200, &saying(data), CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimable(offered(150.0, NEXT_MIDNIGHT))
    );
}

#[test]
fn a_done_answer_holds_until_the_next_beijing_midnight() {
    // 白天读到的「已签」管到当天的下一个零点：卡上不会半路翻回「未签」，零点才翻。
    let body = status_body(true);
    for now in [HALF_PAST, CAPTURED_AT, NEXT_MIDNIGHT - 1] {
        assert_eq!(
            read_status(200, &body, now).expect("a status"),
            CheckInStatus::Claimed(offered(100.0, NEXT_MIDNIGHT)),
            "at {now}"
        );
    }
    // 次日照此留到第三天的零点。
    assert_eq!(
        read_status(200, &body, NEXT_MIDNIGHT + DAY - 1).expect("a status"),
        CheckInStatus::Claimed(offered(100.0, NEXT_MIDNIGHT + DAY))
    );
}

#[test]
fn a_done_answer_right_after_midnight_is_asked_again_at_the_half_hour() {
    let body = status_body(true);
    // 零点后上游可能还按前一天回答：这期间读到的「已签」不作数，只留到 00:30。
    for now in [MIDNIGHT, MIDNIGHT + 28, HALF_PAST - 1] {
        assert_eq!(
            read_status(200, &body, now).expect("a status"),
            CheckInStatus::Claimed(offered(100.0, HALF_PAST)),
            "at {now}"
        );
    }
    // 半点整起才当今天的答案。
    assert_eq!(
        read_status(200, &body, HALF_PAST).expect("a status"),
        CheckInStatus::Claimed(offered(100.0, NEXT_MIDNIGHT))
    );
}

#[test]
fn an_inactive_event_is_unavailable() {
    let mut data = captured()["data"].clone();
    data["active"] = json!(false);
    assert_eq!(
        read_status(200, &saying(data), CAPTURED_AT).expect("a status"),
        CheckInStatus::Unavailable
    );
}

#[test]
fn a_streak_is_carried_as_the_provider_counts_it() {
    // 真实抓到的那份里 `streak_days` 是 0：照留，不当成「没说」（上面各条钉的就是它）。
    let mut data = captured()["data"].clone();
    data["streak_days"] = json!(52);
    let streaked = CheckInOffer {
        streak: Some(52),
        ..offered(100.0, NEXT_MIDNIGHT)
    };
    assert_eq!(
        read_status(200, &saying(data.clone()), CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimed(streaked.clone())
    );
    data["today_checked_in"] = json!(false);
    assert_eq!(
        read_status(200, &saying(data), CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimable(streaked)
    );

    // 不是天数的写法不留：负数、胡写的字符串、空值、没这个键。
    for said in [json!(-1), json!("soon"), Value::Null] {
        let mut data = captured()["data"].clone();
        data["streak_days"] = said.clone();
        let status = read_status(200, &saying(data), CAPTURED_AT).expect("a status");
        assert!(
            matches!(status, CheckInStatus::Claimed(offer) if offer.streak.is_none()),
            "{said}"
        );
    }
    let mut data = captured()["data"].clone();
    data.as_object_mut()
        .expect("an object")
        .remove("streak_days");
    assert!(matches!(
        read_status(200, &saying(data), CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimed(offer) if offer.streak.is_none()
    ));
}

#[test]
fn a_reply_that_says_neither_way_is_unreadable() {
    // 活动开没开、今天签没签：缺一样或不是真假值都不猜，猜错会盲领。
    for data in [
        json!({}),
        json!({ "active": true }),
        json!({ "active": true, "today_checked_in": "1" }),
        json!({ "active": "true", "today_checked_in": false }),
        Value::Null,
    ] {
        let body = saying(data);
        let error = read_status(200, &body, CAPTURED_AT).expect_err("nothing to read");
        assert!(
            matches!(&error, UsageError::Unreadable(detail) if detail.contains("does not say")),
            "{body}: {error}"
        );
    }
}

#[test]
fn a_failed_status_is_classified_the_three_ways() {
    assert!(matches!(
        read_status(401, "", CAPTURED_AT),
        Err(UsageError::AuthRequired(_))
    ));
    assert!(matches!(
        read_status(429, "", CAPTURED_AT),
        Err(UsageError::Transient(_))
    ));
    assert!(matches!(
        read_status(503, "", CAPTURED_AT),
        Err(UsageError::Transient(_))
    ));
    // 403 是网关拒请求或账号被限制，不是登录作废：与读额度同一条规则。
    assert!(matches!(
        read_status(403, "forbidden", CAPTURED_AT),
        Err(UsageError::Unreadable(_))
    ));
    // HTTP 200 里业务码非 0 也是被拒，带上上游的话。
    let refused = read_status(200, r#"{"code":10085,"msg":"请求不合法"}"#, CAPTURED_AT)
        .expect_err("refused");
    assert!(
        matches!(&refused, UsageError::Unreadable(detail) if detail.contains("10085") && detail.contains("请求不合法")),
        "{refused}"
    );
}

#[test]
fn the_captured_refusal_of_a_claim_counts_as_already_in() {
    // 400 + 10001「今天已签到，请明天再来」：这一天的份有了，不是失败——数额留给随后的
    // 状态读取。
    assert_eq!(read_claim(400, ALREADY_ANSWER).expect("already in"), None);
}

#[test]
fn an_accepted_claim_says_what_it_gave() {
    assert_eq!(
        read_claim(200, ACCEPTED_ANSWER).expect("accepted"),
        Some(100.0)
    );
    // 积分写成字符串的也认；没说给了多少就留空，编排退回状态上写的。
    assert_eq!(
        read_claim(200, r#"{"code":0,"data":{"credit":"100"}}"#).expect("accepted"),
        Some(100.0)
    );
    assert_eq!(
        read_claim(200, r#"{"code":0,"data":{"streak_days":1}}"#).expect("accepted"),
        None
    );
    assert_eq!(
        read_claim(200, r#"{"code":0,"data":null}"#).expect("accepted"),
        None
    );
    // 0 不是领到了东西。
    assert_eq!(
        read_claim(200, r#"{"code":0,"data":{"credit":0}}"#).expect("accepted"),
        None
    );
}

#[test]
fn any_other_refusal_of_a_claim_is_the_providers_words() {
    // 业务码是随手挑的：10001 之外的拒绝一律原样带出来，不替上游解释。
    let refused = read_claim(400, r#"{"code":4999,"msg":"当前账号不参与本次活动"}"#)
        .expect_err("refused");
    assert!(
        matches!(&refused, UsageError::Unreadable(detail) if detail.contains("4999") && detail.contains("不参与")),
        "{refused}"
    );
    assert!(matches!(read_claim(401, ""), Err(UsageError::AuthRequired(_))));
    // 被拒的令牌回的是裸 401 页，没有信封。
    assert!(matches!(
        read_claim(401, "<html>Unauthorized</html>"),
        Err(UsageError::AuthRequired(_))
    ));
    assert!(matches!(read_claim(429, ""), Err(UsageError::Transient(_))));
}

#[test]
fn a_check_in_without_a_token_is_refused_before_any_request() {
    let creds = Credentials::default();
    assert!(matches!(status(&creds), Err(UsageError::AuthRequired(_))));
    assert!(matches!(
        claim(&creds, &offered(100.0, NEXT_MIDNIGHT)),
        Err(UsageError::AuthRequired(_))
    ));
}

#[test]
fn the_request_carries_the_account_like_a_quota_read() {
    // 粘贴进来的裸令牌没有 provider_state：账号记录上的 id 就是 uid。
    let pasted = creds_with(" at ", Some("u-1"), None);
    let pasted_headers = headers(&pasted).expect("headers");
    assert!(pasted_headers.contains(&("Authorization", "Bearer at".to_string())));
    assert!(pasted_headers.contains(&("X-User-Id", "u-1".to_string())));

    let logged_in = creds_with(
        "at",
        Some("u-1"),
        Some(json!({ "uid": "u-9", "domain": "example.cn" })),
    );
    let logged_in_headers = headers(&logged_in).expect("headers");
    assert!(logged_in_headers.contains(&("X-User-Id", "u-9".to_string())));
    assert!(logged_in_headers.contains(&("X-Domain", "example.cn".to_string())));
    assert!(
        logged_in_headers
            .iter()
            .any(|(name, value)| *name == "User-Agent" && value.starts_with("WorkBuddy/")),
        "{logged_in_headers:?}"
    );
}

#[test]
fn a_claim_refused_as_already_in_still_ends_the_day_checked() {
    // 读到「没签」、领的时候别的客户端抢在前面（回 10001）：编排再读一次状态，照「已签」
    // 收场，不留一条失败。
    let mut reads = 0;
    let state = settle(
        None,
        || {
            reads += 1;
            Ok(if reads == 1 {
                CheckInStatus::Claimable(offered(100.0, NEXT_MIDNIGHT))
            } else {
                CheckInStatus::Claimed(offered(100.0, NEXT_MIDNIGHT))
            })
        },
        |_| Ok(None),
        CAPTURED_AT,
    )
    .expect("settled");
    assert_eq!(reads, 2);
    assert_eq!(state.outcome, CheckInOutcome::Claimed);
    assert_eq!(state.credit, Some(100.0));
    assert_eq!(state.ask_again_at, NEXT_MIDNIGHT);
    // 连签跟随后面那一次状态读取：抓到的那天是 0 天，也照留。
    assert_eq!(state.streak, Some(0));
}

#[test]
fn a_refused_401_is_a_dead_login_unless_the_quota_still_reads() {
    let refused = || Err(UsageError::AuthRequired("HTTP 401".to_string()));
    // 额度也读不到：才是登录作废，编排据此置 requires_reauth。
    assert!(matches!(
        checked_401::<CheckInStatus>(refused(), || false),
        Err(UsageError::AuthRequired(message)) if message == "HTTP 401"
    ));
    // 额度还读得到：只有签到不认第三方的请求，说清去哪里签，不置 requires_reauth。
    let own_app = checked_401::<CheckInStatus>(refused(), || true);
    assert!(
        matches!(&own_app, Err(UsageError::Unreadable(message)) if message.contains(OWN_APP_MESSAGE)),
        "{own_app:?}"
    );
    // 别的结论原样过，也不去多问那一次额度。
    let mut asked = false;
    assert_eq!(
        checked_401(Ok(CheckInStatus::Unavailable), || {
            asked = true;
            true
        })
        .expect("passes through"),
        CheckInStatus::Unavailable
    );
    assert!(!asked);
    assert!(matches!(
        checked_401::<CheckInStatus>(
            Err(UsageError::Transient("busy".to_string())),
            || panic!("a busy provider says nothing about the login")
        ),
        Err(UsageError::Transient(_))
    ));
}

#[test]
fn an_inactive_event_is_never_claimed_from() {
    let state = settle(
        None,
        || Ok(CheckInStatus::Unavailable),
        |_| panic!("nothing is offered, so nothing is claimed"),
        CAPTURED_AT,
    )
    .expect("settled");
    assert_eq!(state.outcome, CheckInOutcome::Unavailable);
}
