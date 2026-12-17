//! Antigravity 重置卡（`bankedResets`）的读法：纯函数，不打网络。
//!
//! **这里的重置卡没有真实样本。** 2026-12-08 把五个真实账号（Ultra、Pro、两个纯免费、
//! 待验证）的汇总各读了一遍，都没有 `bankedResets`——它是重复字段，一张都没有时整个键
//! 不出现。下面的条目不是抓包：键名取自官方客户端内嵌的服务端定义（`QuotaSummaryBankedReset`：
//! `resetId` / `displayLabel` / `expireTime` / `claimable` / `ineligibleReason` /
//! `remainingCount` / `bucketIds`），取值与用法照官方界面读这份结构的代码合成；桶的部分
//! 是真实汇总的原样夹具。哪个账号真的有了重置卡，就拿那一次的返回核对并换掉这里合成的。

use serde_json::{Value, json};

use super::antigravity_tests::{
    QUOTA_SUMMARY, QUOTA_SUMMARY_STARTER, QUOTA_SUMMARY_TWO_GROUPS, QUOTA_SUMMARY_WEEKLY_EXHAUSTED,
};
use super::*;
use crate::usage::snapshot::ResetCardKind;

/// 读取时刻 2026-01-01T00:00:00Z：夹具里两个用过的桶都还没重置。
const NOW: i64 = 1_767_225_600;

fn json_of(body: &str) -> Value {
    serde_json::from_str(body).expect("fixture must be JSON")
}

/// 真实的汇总（Ultra）加上合成的重置卡。
fn summary_with(banked_resets: Value) -> Value {
    let mut summary = json_of(QUOTA_SUMMARY_TWO_GROUPS);
    summary["bankedResets"] = banked_resets;
    summary
}

fn at(rfc3339: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .expect("a moment")
        .timestamp()
}

fn kind(key: &str, count: u64, expires_at_per_card: &[i64]) -> ResetCardKind {
    ResetCardKind {
        key: key.to_string(),
        count,
        expires_at: expires_at_per_card.first().copied(),
        expires_at_per_card: expires_at_per_card.to_vec(),
    }
}

#[test]
fn cards_are_counted_by_what_they_refill_and_dated_one_by_one() {
    let soon = at("2026-01-02T05:00:00Z");
    let a_minute_later = at("2026-01-02T05:01:00Z");
    let latest = at("2026-01-05T00:00:00Z");
    assert_eq!(latest, 1_767_571_200, "2026-01-05T00:00:00Z");
    let summary = summary_with(json!([
        {
            "resetId": "reset-week",
            "displayLabel": "Gemini quota reset",
            "expireTime": "2026-01-05T00:00:00Z",
            "claimable": false,
            "ineligibleReason": 1,
            "remainingCount": 1,
            "bucketIds": ["gemini-weekly"]
        },
        {
            "resetId": "reset-5h-later",
            "displayLabel": "Gemini quota reset",
            "expireTime": "2026-01-02T05:01:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h"]
        },
        {
            "resetId": "reset-5h-soon",
            "displayLabel": "Gemini quota reset",
            "expireTime": "2026-01-02T05:00:00.123456789Z",
            "claimable": true,
            "remainingCount": 2,
            "bucketIds": ["gemini-5h"]
        }
    ]));

    let cards = parse_ag::banked_resets(&summary, NOW);
    assert_eq!(cards.count, 4, "2 + 1 + 1: the one that cannot be claimed right now is still a card");
    assert_eq!(cards.expires_at, Some(soon));
    assert_eq!(
        cards.kinds,
        vec![
            // 同一条的两张各记一条；纳秒精度照 chrono 的读法截到秒。
            kind("five_hour", 3, &[soon, soon, a_minute_later]),
            kind("week", 1, &[latest]),
        ]
    );
}

#[test]
fn a_read_summary_without_banked_resets_says_there_are_none() {
    // 四个真实账号的汇总：键不出现就是一张都没有，不是没读到。
    for body in [
        QUOTA_SUMMARY_TWO_GROUPS,
        QUOTA_SUMMARY_STARTER,
        QUOTA_SUMMARY,
        QUOTA_SUMMARY_WEEKLY_EXHAUSTED,
    ] {
        let cards = parse_ag::banked_resets(&json_of(body), NOW);
        assert_eq!(cards.count, 0, "{body}");
        assert_eq!(cards.expires_at, None, "{body}");
        assert!(cards.kinds.is_empty(), "{body}");
    }
}

#[test]
fn lapsed_and_spent_cards_are_left_out_and_undated_ones_still_count() {
    let summary = summary_with(json!([
        {
            "resetId": "spent",
            "expireTime": "2026-01-09T00:00:00Z",
            "claimable": false,
            "ineligibleReason": 1,
            "remainingCount": 0,
            "bucketIds": ["gemini-5h"]
        },
        {
            "resetId": "lapsed",
            "expireTime": "2025-12-31T23:59:59Z",
            "claimable": true,
            "remainingCount": 3,
            "bucketIds": ["gemini-5h"]
        },
        {
            "resetId": "on_the_tick",
            "expireTime": "2026-01-01T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h"]
        },
        // 到期时刻不是时间点：那这张卡就没有时刻可列，不替它编一个。
        {
            "resetId": "undated-text",
            "expireTime": "in 3 days",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h"]
        },
        // 没给到期时刻、张数是数字串（proto JSON 的 64 位整数）：官方也算它可用。
        {
            "resetId": "undated",
            "remainingCount": "2",
            "claimable": true,
            "bucketIds": ["gemini-weekly"]
        },
        // 张数认不出来的条目不算。
        {
            "resetId": "junk-count",
            "expireTime": "2026-01-09T00:00:00Z",
            "claimable": true,
            "remainingCount": "several",
            "bucketIds": ["gemini-weekly"]
        },
        { "resetId": "negative", "remainingCount": -1, "bucketIds": ["gemini-weekly"] },
        { "resetId": "no-count", "expireTime": "2026-01-09T00:00:00Z", "bucketIds": ["gemini-weekly"] },
        7,
        "reset",
        null
    ]));

    // 三张都还有，只是一张都没有时刻可列：合计有数，最快过期的那张留空。
    assert_eq!(
        parse_ag::banked_resets(&summary, NOW),
        parse_ag::BankedResets {
            count: 3,
            expires_at: None,
            kinds: vec![kind("five_hour", 1, &[]), kind("week", 2, &[])],
        }
    );
}

#[test]
fn undated_cards_count_but_only_dated_ones_get_a_time() {
    let soon = at("2026-01-02T00:00:00Z");
    let summary = summary_with(json!([
        {
            "resetId": "dated",
            "expireTime": "2026-01-02T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h"]
        },
        {
            "resetId": "undated",
            "claimable": true,
            "remainingCount": 2,
            "bucketIds": ["gemini-5h"]
        }
    ]));
    let cards = parse_ag::banked_resets(&summary, NOW);
    // 逐张的时刻比张数短：没给时刻的那两张只在张数里。
    assert_eq!(cards.count, 3);
    assert_eq!(cards.expires_at, Some(soon));
    assert_eq!(cards.kinds, vec![kind("five_hour", 3, &[soon])]);
}

#[test]
fn a_card_is_named_by_every_window_it_refills() {
    let mut summary = summary_with(json!([
        // 归不了类的两种排在后面：条目的次序不决定明细的次序。
        {
            "resetId": "nowhere",
            "expireTime": "2026-01-02T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["no-such-bucket"]
        },
        { "resetId": "unlisted", "expireTime": "2026-01-02T00:00:00Z", "remainingCount": 1 },
        {
            "resetId": "both",
            "expireTime": "2026-01-03T00:00:00Z",
            "claimable": true,
            "remainingCount": 2,
            "bucketIds": ["gemini-weekly", "gemini-5h"]
        },
        {
            "resetId": "week",
            "expireTime": "2026-01-04T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["3p-weekly", "gemini-weekly"]
        },
        // 查不到的桶不参与归类（官方界面的读法）：查得到的那一个说了算。
        {
            "resetId": "five",
            "expireTime": "2026-01-06T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h", "no-such-bucket"]
        },
        {
            "resetId": "daily",
            "expireTime": "2026-01-07T00:00:00Z",
            "claimable": true,
            "remainingCount": 1,
            "bucketIds": ["gemini-5h", "odd-window"]
        }
    ]));
    // 一个认不得的窗口（官方界面把它叫 Daily）。
    summary["groups"][0]["buckets"]
        .as_array_mut()
        .expect("buckets")
        .push(json!({ "bucketId": "odd-window", "window": "daily", "remainingFraction": 1 }));

    let cards = parse_ag::banked_resets(&summary, NOW);
    assert_eq!(cards.count, 7);
    assert_eq!(cards.expires_at, Some(at("2026-01-02T00:00:00Z")));
    assert_eq!(
        cards.kinds,
        vec![
            kind("five_hour", 1, &[at("2026-01-06T00:00:00Z")]),
            kind("week", 1, &[at("2026-01-04T00:00:00Z")]),
            kind("five_hour+week", 2, &[at("2026-01-03T00:00:00Z"); 2]),
            // 认不得的窗口与一个都对不上的归在同一类里：都对不上的两张同时到期，各记一条。
            kind(
                "unknown",
                3,
                &[
                    at("2026-01-02T00:00:00Z"),
                    at("2026-01-02T00:00:00Z"),
                    at("2026-01-07T00:00:00Z"),
                ],
            ),
        ]
    );
}

#[test]
fn cards_are_read_where_the_groups_are() {
    let soon = at("2026-01-02T00:00:00Z");
    let entry = json!({
        "resetId": "reset-5h",
        "expireTime": "2026-01-02T00:00:00Z",
        "claimable": true,
        "remainingCount": 1,
        "bucketIds": ["gemini-5h"]
    });
    let wrapped = json!({ "done": true, "response": summary_with(json!([entry.clone()])) });
    assert_eq!(
        parse_ag::banked_resets(&wrapped, NOW).kinds,
        vec![kind("five_hour", 1, &[soon])]
    );

    // 列表认不出来、或汇总根本不是对象：一张也没有，不慌。
    for body in [
        summary_with(json!("not a list")),
        summary_with(json!({ "resetId": "reset-5h" })),
        json!(null),
        json!([1, 2]),
    ] {
        let cards = parse_ag::banked_resets(&body, NOW);
        assert_eq!(cards.count, 0, "{body}");
        assert!(cards.kinds.is_empty(), "{body}");
    }
}

#[test]
fn an_absurd_count_does_not_blow_up_the_dated_list() {
    let summary = summary_with(json!([{
        "resetId": "absurd",
        "expireTime": "2026-01-02T00:00:00Z",
        "claimable": true,
        "remainingCount": 1e300,
        "bucketIds": ["gemini-5h"]
    }]));
    let cards = parse_ag::banked_resets(&summary, NOW);
    assert_eq!(cards.count, u64::MAX);
    assert_eq!(cards.kinds.len(), 1);
    assert_eq!(cards.kinds[0].count, u64::MAX);
    assert_eq!(cards.kinds[0].expires_at_per_card.len(), 1_000);
}
