//! Qoder CN 签到判读的测试：活动列表与领取回答的读法，纯函数，不打网络。
//!
//! `campaigns.json` 是真实账号（Pro）2026-12-06 的活动列表原样结构，只把账号 `uid` 换掉：
//! 那天签到那一条已经领了，另外两条是 `VIEW_DETAILS` 的运营活动，顶层 `claimable` 为真。
//! 领取的回答**没有实测过**，下面按 magpie 插件的读法合成。

use serde_json::{Value, json};

use super::*;
use crate::usage::error::UsageError;

const CAPTURED: &str = include_str!("../../tests/fixtures/qoder-cn/campaigns.json");

/// 签到活动开场的时刻：2026-12-06 10:00（北京时间）。
const OPENS_AT: i64 = 1_796_522_400;
/// 收场的时刻：次日 09:59。
const ENDS_AT: i64 = 1_796_608_740;
/// 抓取那一刻，活动进行中。
const CAPTURED_AT: i64 = 1_796_567_301;
const DAILY_ID: &str = "01a23205-e9ac-78d6-b420-89f098f790bb";

/// 领取成功的回答：按 magpie 插件的读法合成，没有实测。
const CLAIMED_ANSWER: &str = r#"{"status":"CLAIMED","benefit":{"kind":"CREDITS","amount":100}}"#;

fn captured() -> Vec<Value> {
    serde_json::from_str::<Value>(CAPTURED).expect("fixture parses")["campaigns"]
        .as_array()
        .expect("campaigns")
        .clone()
}

fn daily(campaigns: &[Value]) -> Value {
    campaigns
        .iter()
        .find(|campaign| campaign["actionType"] == "CLAIM_BENEFIT")
        .cloned()
        .expect("the daily campaign")
}

fn the_captured_offer() -> CheckInOffer {
    CheckInOffer {
        id: DAILY_ID.to_string(),
        end_at: Some(ENDS_AT),
        credit: Some(100.0),
        streak: None,
    }
}

#[test]
fn the_captured_listing_reads_as_claimed_for_today() {
    let status = read_status(200, CAPTURED, CAPTURED_AT).expect("a status");
    assert_eq!(status, CheckInStatus::Claimed(the_captured_offer()));
}

#[test]
fn the_other_campaigns_are_not_the_check_in() {
    // 顶层 claimable 为真、两条运营活动也是 CLAIMABLE：没有签到那一条就是没有签到。
    let campaigns = captured()
        .into_iter()
        .filter(|campaign| campaign["actionType"] != "CLAIM_BENEFIT")
        .collect::<Vec<_>>();
    assert_eq!(today(&campaigns, CAPTURED_AT), CheckInStatus::Unavailable);
    assert_eq!(today(&[], CAPTURED_AT), CheckInStatus::Unavailable);
    assert_eq!(
        read_status(200, &json!({ "claimable": true, "campaigns": [] }).to_string(), CAPTURED_AT)
            .expect("a status"),
        CheckInStatus::Unavailable
    );
}

#[test]
fn an_unclaimed_check_in_is_offered() {
    let mut campaign = daily(&captured());
    campaign["claimStatus"] = json!("CLAIMABLE");
    let listing = json!({ "campaigns": [campaign] }).to_string();

    assert_eq!(
        read_status(200, &listing, CAPTURED_AT).expect("a status"),
        CheckInStatus::Claimable(the_captured_offer())
    );
}

#[test]
fn outside_its_window_the_check_in_has_not_opened() {
    let listing = [daily(&captured())];
    assert_eq!(
        today(&listing, OPENS_AT - 1),
        CheckInStatus::NotYet { opens_at: Some(OPENS_AT) }
    );

    // 开场那一刻算进行中；收场那一刻就不算了。
    assert_eq!(today(&listing, OPENS_AT), CheckInStatus::Claimed(the_captured_offer()));
    assert_eq!(today(&listing, ENDS_AT - 1), CheckInStatus::Claimed(the_captured_offer()));
    assert_eq!(today(&listing, ENDS_AT), CheckInStatus::NotYet { opens_at: None });
}

#[test]
fn a_listing_without_bounds_or_in_milliseconds_still_reads() {
    // 缺了起止时刻的活动不设限：什么时候问都算进行中，也没有可等的收场时刻。
    let mut boundless = daily(&captured());
    boundless.as_object_mut().expect("an object").remove("startAt");
    boundless.as_object_mut().expect("an object").remove("endAt");
    let boundless = [boundless];
    let expected = CheckInStatus::Claimed(CheckInOffer {
        end_at: None,
        ..the_captured_offer()
    });
    assert_eq!(today(&boundless, 1), expected);
    assert_eq!(today(&boundless, i64::MAX - 1), expected);

    // 毫秒写的时刻换算成秒。
    let mut milliseconds = daily(&captured());
    milliseconds["startAt"] = json!(OPENS_AT * 1000);
    milliseconds["endAt"] = json!(ENDS_AT * 1000);
    let milliseconds = [milliseconds];
    assert_eq!(
        today(&milliseconds, OPENS_AT - 1),
        CheckInStatus::NotYet { opens_at: Some(OPENS_AT) }
    );
    assert_eq!(
        today(&milliseconds, CAPTURED_AT),
        CheckInStatus::Claimed(the_captured_offer())
    );
    assert_eq!(
        today(&milliseconds, ENDS_AT),
        CheckInStatus::NotYet { opens_at: None }
    );
}

#[test]
fn two_open_allowances_offer_the_one_that_ends_first() {
    let mut late = daily(&captured());
    late["campaignId"] = json!("act-late");
    late["endAt"] = json!(ENDS_AT + 3600);
    late["claimStatus"] = json!("CLAIMABLE");
    let mut early = daily(&captured());
    early["campaignId"] = json!("act-early");
    early["endAt"] = json!(ENDS_AT);
    early["claimStatus"] = json!("CLAIMABLE");

    assert_eq!(
        today(&[late, early], CAPTURED_AT),
        CheckInStatus::Claimable(CheckInOffer {
            id: "act-early".to_string(),
            ..the_captured_offer()
        })
    );
}

#[test]
fn a_campaign_without_an_id_cannot_be_offered() {
    let mut nameless = daily(&captured());
    nameless["claimStatus"] = json!("CLAIMABLE");
    nameless.as_object_mut().expect("an object").remove("campaignId");
    assert_eq!(
        today(std::slice::from_ref(&nameless), CAPTURED_AT),
        CheckInStatus::NotYet { opens_at: None }
    );
}

#[test]
fn a_reply_that_lists_nothing_or_is_not_json_is_unreadable() {
    for body in ["{}", r#"{"campaigns":{}}"#, "not json"] {
        let error = read_status(200, body, CAPTURED_AT).expect_err("no campaigns listed");
        assert!(matches!(error, UsageError::Unreadable(_)), "{body}: {error}");
    }
}

#[test]
fn a_failed_listing_is_classified_the_three_ways() {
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
    // 403 不是登录作废：与读额度同一条规则。
    assert!(matches!(
        read_status(403, "forbidden", CAPTURED_AT),
        Err(UsageError::Unreadable(_))
    ));
}

#[test]
fn a_claim_answer_says_whether_it_was_accepted() {
    assert_eq!(read_claim(200, CLAIMED_ANSWER).expect("accepted"), Some(100.0));
    // 回答可以包在 data 里。
    let wrapped = json!({ "data": serde_json::from_str::<Value>(CLAIMED_ANSWER).expect("json") });
    assert_eq!(
        read_claim(200, &wrapped.to_string()).expect("accepted"),
        Some(100.0)
    );
    // 没说给了多少：留空，编排再去取活动里写的。
    assert_eq!(read_claim(200, r#"{"status":"CLAIMED"}"#).expect("accepted"), None);

    for body in [
        r#"{"status":"CLAIMABLE"}"#,
        r#"{"status":"FAILED"}"#,
        r#"{"code":0}"#,
        r#"{"data":"CLAIMED"}"#,
        "not json",
    ] {
        let error = read_claim(200, body).expect_err("not accepted");
        assert!(matches!(error, UsageError::Unreadable(_)), "{body}: {error}");
    }

    // 上游拒绝的话原样带出来，登录作废与限流照三态分。
    let refused = read_claim(400, r#"{"message":"already claimed"}"#).expect_err("refused");
    assert!(
        matches!(&refused, UsageError::Unreadable(detail) if detail.contains("already claimed")),
        "{refused}"
    );
    assert!(matches!(read_claim(401, ""), Err(UsageError::AuthRequired(_))));
    assert!(matches!(read_claim(429, ""), Err(UsageError::Transient(_))));
}

#[test]
fn an_allowance_id_that_cannot_go_into_a_url_is_refused_before_any_request() {
    let creds = Credentials::default();
    for id in ["", "a/b", "a?x=1", "a b", "../claim"] {
        let offer = CheckInOffer {
            id: id.to_string(),
            end_at: None,
            credit: None,
            streak: None,
        };
        let error = claim(&creds, &offer).expect_err("refused");
        assert!(
            matches!(&error, UsageError::Unreadable(detail) if detail.contains("cannot go into a URL")),
            "{id:?}: {error}"
        );
    }
    // 没有设备令牌：连列表都不去问。
    let error = headers(&creds).expect_err("no token");
    assert!(matches!(error, UsageError::AuthRequired(_)));
}
