//! ZCode 配额解析的测试：夹具与合成答复驱动，不起网络。解析在 `zcode_parse.rs`。
//!
//! `tests/fixtures/zcode/*_live.json` 是本机真实账号读到的**原样答复**（只把标识符换成
//! `REDACTED`）：`billing_balance_live.json` 与 `quota_limit_live.json` 是 2026-12-12 同一账号
//! 同一轮读到的两张额度表——一个账号同时有基本套餐（GLM Coding Max）与一份临时的
//! Start Plan（ZCODE WEEKEND BUILD，一次性发放）。

use super::*;
use serde_json::json;

/// 那一轮读取的上游时钟：两张真实夹具各带一份 `server_time`，同一秒。
const LIVE_NOW: i64 = 1_797_056_659;

fn billing() -> Value {
    json!({
        "code": 0,
        "data": {
            "plans": [{ "name": "START PLAN DEMO", "status": "active" }],
            "balances": [
                {
                    "show_name": "5 小时额度",
                    "total_units": 100,
                    "used_units": 25,
                    "period_end": 1_796_083_200
                },
                {
                    "show_name": "周额度",
                    "total_units": 1000,
                    "remaining_units": 800
                }
            ]
        }
    })
}

#[test]
fn the_balance_rows_become_remaining_windows() {
    let windows = billing_windows(&billing(), LIVE_NOW);
    assert_eq!(windows.len(), 2);
    assert_eq!(windows[0].key, "quota-0");
    assert_eq!(windows[0].label, "5 小时额度");
    assert_eq!(windows[0].used, Some(25.0));
    assert_eq!(windows[0].total, Some(100.0));
    assert_eq!(windows[0].remaining_percent, 75.0, "remaining, not used");
    assert_eq!(windows[0].resets_at, Some(1_796_083_200));
    // 对不上一次性发放的行照旧是会重置的窗口：这一份回答里没有 `period_start`。
    assert!(!windows[0].expiring);
    assert_eq!(windows[0].starts_at, None);
    // 只给了 total + remaining 的那一行，used 由两者相减得出。
    assert_eq!(windows[1].used, Some(200.0));
    assert_eq!(windows[1].remaining_percent, 80.0);
}

#[test]
fn the_badge_names_the_coding_plan_before_the_start_plan() {
    let start_plan = billing();
    let limits = |level: &str| json!({ "data": { "level": level, "limits": [] } });

    // 基本套餐在前：同一个账号另有 active 的 Start Plan，徽标仍写基本套餐，档位代号换成
    // 官方的产品名。
    assert_eq!(
        plan_name(Some(&json!({})), Some(&start_plan), Some(&limits("max"))).as_deref(),
        Some("GLM Coding Max")
    );
    // 只读到基本套餐：同一句。
    assert_eq!(
        plan_name(None, None, Some(&limits("max"))).as_deref(),
        Some("GLM Coding Max")
    );
    // 没读到基本套餐：才轮到余额表里 active 的 plan。
    assert_eq!(
        plan_name(Some(&json!({})), Some(&start_plan), None).as_deref(),
        Some("START PLAN DEMO")
    );
    // 配额上限读回了却没说档位（这个账号没有基本套餐）：同样轮到 Start Plan。
    assert_eq!(
        plan_name(
            Some(&json!({})),
            Some(&start_plan),
            Some(&json!({ "data": { "limits": [] } }))
        )
        .as_deref(),
        Some("START PLAN DEMO")
    );
    // 没有档位代号、只有上游自己写的套餐名：照抄。顺位与改动前一样，`level` 在前。
    assert_eq!(
        plan_name(None, None, Some(&json!({ "data": { "plan_name": "Coding 周年庆" } }))).as_deref(),
        Some("Coding 周年庆")
    );
    // 全部 expired 的 Start Plan 不压过账号资料里的套餐字段。
    assert_eq!(
        plan_name(
            Some(&json!({ "data": { "plan_type": "lite" } })),
            Some(&json!({ "data": { "plans": [{ "name": "Expired", "status": "expired" }] } })),
            None
        )
        .as_deref(),
        Some("lite")
    );
    assert_eq!(plan_name(None, None, None), None);
}

#[test]
fn a_coding_plan_tier_code_becomes_the_official_product_name() {
    // 个人订阅的三档；大小写不影响。
    assert_eq!(coding_plan_product("max"), "GLM Coding Max");
    assert_eq!(coding_plan_product("PRO"), "GLM Coding Pro");
    assert_eq!(coding_plan_product("Lite"), "GLM Coding Lite");
    // 对不上的代号照抄，不编一个名字。
    assert_eq!(coding_plan_product("team_max"), "team_max");
}

#[test]
fn both_tables_are_drawn_when_both_were_read() {
    let limits = json!({ "data": { "used": 30, "total": 120, "reset_at": 1_796_083_200 } });
    assert_eq!(limit_windows(&limits).len(), 1);
    assert_eq!(limit_windows(&limits)[0].remaining_percent, 75.0);

    // 两张表都读到了就都画：配额上限在前，余额行跟在后面。
    let snapshot = snapshot_from(&json!({}), Some(&billing()), Some(&limits), None, 7);
    let keys: Vec<&str> = snapshot.windows.iter().map(|window| window.key.as_str()).collect();
    assert_eq!(keys, ["limit", "quota-0", "quota-1"], "the quota limit leads");
    assert_eq!(snapshot.windows[0].remaining_percent, 75.0);
    assert_eq!(snapshot.windows[1].remaining_percent, 75.0);
    assert_eq!(snapshot.fetched_at, 7);

    // 只读到一张：就只有那一张。
    let only_limits = snapshot_from(&json!({}), None, Some(&limits), None, 7);
    assert_eq!(only_limits.windows.len(), 1);
    assert_eq!(only_limits.windows[0].key, "limit");
    let only_billing = snapshot_from(&json!({}), Some(&billing()), None, None, 7);
    assert_eq!(only_billing.windows.len(), 2);
    assert_eq!(only_billing.windows[0].key, "quota-0");
    assert!(snapshot_from(&json!({}), None, None, None, 7).windows.is_empty());
}

#[test]
fn coding_plan_credit_limit_and_time_limit_arrays_parse_cleanly() {
    let empty_billing = json!({ "code": 0, "data": { "plans": [], "balances": [] } });
    let limits = json!({
        "code": 200,
        "data": {
            "limits": [
                {
                    "type": "CREDIT_LIMIT",
                    "unit": 3,
                    "number": 5,
                    "usage": 28000,
                    "currentValue": 0,
                    "remaining": 28000,
                    "percentage": 0
                },
                {
                    "type": "CREDIT_LIMIT",
                    "unit": 6,
                    "number": 1,
                    "usage": 140000,
                    "currentValue": 68508,
                    "remaining": 71491,
                    "percentage": 48,
                    "nextResetTime": 1_794_899_592_954_i64
                },
                {
                    "type": "TIME_LIMIT",
                    "unit": 5,
                    "number": 1,
                    "usage": 100,
                    "currentValue": 15,
                    "remaining": 85,
                    "percentage": 15
                }
            ],
            "level": "max"
        },
        "success": true
    });
    let snapshot = snapshot_from(&json!({}), Some(&empty_billing), Some(&limits), None, 10);
    assert_eq!(snapshot.plan.as_deref(), Some("GLM Coding Max"));
    assert_eq!(snapshot.windows.len(), 3);

    assert_eq!(snapshot.windows[0].key, "five_hour");
    assert_eq!(snapshot.windows[0].label, "5h");
    assert_eq!(snapshot.windows[0].remaining_percent, 100.0);
    assert_eq!(snapshot.windows[0].unit, UsageUnit::Percent);
    assert_eq!(snapshot.windows[0].used, None);
    assert_eq!(snapshot.windows[0].total, None);

    assert_eq!(snapshot.windows[1].key, "week");
    assert_eq!(snapshot.windows[1].label, "Weekly");
    assert_eq!(snapshot.windows[1].remaining_percent, 52.0);
    assert_eq!(snapshot.windows[1].resets_at, Some(1_794_899_592));

    assert_eq!(snapshot.windows[2].key, "mcp");
    assert_eq!(snapshot.windows[2].label, "MCP");
    assert_eq!(snapshot.windows[2].remaining_percent, 85.0);
    assert_eq!(snapshot.windows[2].unit, UsageUnit::Count);
    assert_eq!(snapshot.windows[2].used, Some(15.0));
    assert_eq!(snapshot.windows[2].total, Some(100.0));
}

const LIVE_BILLING: &str = include_str!("../../../tests/fixtures/zcode/billing_balance_live.json");
const LIVE_LIMITS: &str = include_str!("../../../tests/fixtures/zcode/quota_limit_live.json");
const LIVE_SUBSCRIPTIONS: &str =
    include_str!("../../../tests/fixtures/zcode/subscription_list_live.json");

fn live_table(raw: &str) -> Value {
    serde_json::from_str(raw).expect("the fixture parses")
}

/// 真机形状（2026-12-12）：同一个账号既有基本套餐（GLM Coding Max），又领了一份临时的
/// Start Plan（ZCODE WEEKEND BUILD）。两张表是两份订阅、各读各的接口，都画，合并之前
/// 余额表一有窗口就把配额上限整张丢掉，卡上只剩那一份临时套餐。
#[test]
fn the_live_account_shows_the_coding_plan_next_to_the_start_plan() {
    let billing = live_table(LIVE_BILLING);
    let limits = live_table(LIVE_LIMITS);
    assert_eq!(billing["data"]["server_time"].as_i64(), Some(LIVE_NOW));

    let snapshot = snapshot_from(&json!({}), Some(&billing), Some(&limits), None, LIVE_NOW);
    let keys: Vec<&str> = snapshot
        .windows
        .iter()
        .map(|window| window.key.as_str())
        .collect();
    assert_eq!(keys, ["five_hour", "week", "quota-0"], "the coding plan leads");

    // 基本套餐：`percentage` 是已用，剩 40% 与 30%；重置时刻照抄 `nextResetTime`（毫秒）。
    // 与官方客户端同一时刻的显示一致（40% 15:31、30% 12月15日）。
    let five_hour = &snapshot.windows[0];
    assert_eq!(five_hour.remaining_percent, 40.0);
    assert_eq!(five_hour.resets_at, Some(1_797_060_681));
    assert!(!five_hour.expiring);
    let week = &snapshot.windows[1];
    assert_eq!(week.remaining_percent, 30.0);
    assert_eq!(week.resets_at, Some(1_797_318_792));

    // 临时套餐那一份是一次性发放：到期作废、不重来。终点照抄 `expires_at`，起点照抄
    // `period_start`，牌上读的是到期日。
    let grant = &snapshot.windows[2];
    assert_eq!(grant.label, "GLM-5.4");
    assert_eq!(grant.used, Some(5_744_668.0));
    assert_eq!(grant.total, Some(100_000_000.0));
    assert!(
        (grant.remaining_percent - 94.255_33).abs() < 0.001,
        "{}",
        grant.remaining_percent
    );
    assert!(grant.expiring);
    assert_eq!(grant.resets_at, Some(1_797_210_000));
    assert_eq!(grant.starts_at, Some(1_796_995_383));
    assert_eq!(grant.unit, UsageUnit::Count);

    // 徽标写基本套餐：配额上限的档位 `max` 换成官方的产品名，临时套餐的名字不上徽标。
    assert_eq!(snapshot.plan.as_deref(), Some("GLM Coding Max"));
    let only_limits = snapshot_from(&json!({}), None, Some(&limits), None, LIVE_NOW);
    assert_eq!(only_limits.plan.as_deref(), Some("GLM Coding Max"));
    assert_eq!(only_limits.windows.len(), 2);
    let only_billing = snapshot_from(&json!({}), Some(&billing), None, None, LIVE_NOW);
    // 没读到基本套餐时，徽标才是余额表里 active 的那份套餐。
    assert_eq!(only_billing.plan.as_deref(), Some("ZCODE WEEKEND BUILD"));
    assert_eq!(only_billing.windows.len(), 1);
    assert_eq!(only_billing.windows[0].key, "quota-0");
}

/// 真实样本钉得住的那一档：本机账号的档位是 `max`，订阅接口给这份订阅写的
/// `productName` 就是 `GLM Coding Max`——按档位换出来的名字与上游自己写的名字是同一句。
#[test]
fn the_max_tier_reads_the_same_name_the_subscription_list_reports() {
    let quota = live_table(LIVE_LIMITS);
    let level = quota["data"]["level"]
        .as_str()
        .expect("the quota fixture carries a level");
    let subscriptions = live_table(LIVE_SUBSCRIPTIONS);
    let product = valid_subscription(&subscriptions)
        .expect("the account has a valid subscription")
        .get("productName")
        .and_then(Value::as_str)
        .expect("the subscription names its product");
    assert_eq!(coding_plan_product(level), product);
}

/// 把 `patch` 的键并进 `base`；值为 null 的键是「上游没给这个字段」，删掉。
fn merge(base: &mut Value, patch: Value) {
    for (key, value) in patch.as_object().expect("a patch object") {
        if value.is_null() {
            base.as_object_mut().expect("an object").remove(key);
        } else {
            base[key] = value.clone();
        }
    }
}

/// 一行余额（真机形状的缩写）与它所属的那份发放。
fn balance_row(patch: Value) -> Value {
    let mut row = json!({
        "plan_id": "plan-1",
        "user_plan_id": "upl-1",
        "entitlement_id": "ent-1",
        "show_name": "GLM-5.4",
        "total_units": 100,
        "used_units": 10,
        "period_start": 1_000,
        "period_end": 2_000,
        "expires_at": 2_000
    });
    merge(&mut row, patch);
    row
}

fn entitlement(patch: Value) -> Value {
    let mut grant = json!({ "entitlement_id": "ent-1", "period": "one_time" });
    merge(&mut grant, patch);
    grant
}

fn balance_table(row: Value, entitlements: Value) -> Value {
    json!({
        "data": {
            "plans": [{
                "plan_id": "plan-1",
                "user_plan_id": "upl-1",
                "status": "active",
                "entitlements": entitlements
            }],
            "balances": [row]
        }
    })
}

/// 一次性发放（`period: one_time`）是到期型窗口；别的周期、对不上发放的行照旧是会重置
/// 的窗口。下面几份是在真机形状上改出来的；`daily` 这个周期值取自官方客户端的文案表
/// （`chat.quota.startPlan.bucketDailyLow`），本机没读到过这样的回答。
#[test]
fn a_one_time_grant_expires_instead_of_resetting() {
    let now = 1_500;
    let the_window = |table: &Value| {
        let mut windows = billing_windows(table, now);
        assert_eq!(windows.len(), 1, "{table}");
        windows.pop().expect("one window")
    };

    // 真机的认法：行与套餐都带 `user_plan_id`，按它认套餐，再按 `entitlement_id` 认发放。
    let window = the_window(&balance_table(balance_row(json!({})), json!([entitlement(json!({}))])));
    assert!(window.expiring);
    assert_eq!(
        (window.resets_at, window.starts_at),
        (Some(2_000), Some(1_000)),
        "the grant's own start and end"
    );

    // 行或套餐缺 `user_plan_id`：按 `plan_id` 认，一样认得出。
    let no_row_user_plan = balance_table(balance_row(json!({ "user_plan_id": null })), json!([entitlement(json!({}))]));
    assert!(the_window(&no_row_user_plan).expiring);
    let mut no_plan_user_plan = balance_table(balance_row(json!({})), json!([entitlement(json!({}))]));
    no_plan_user_plan["data"]["plans"][0]
        .as_object_mut()
        .expect("a plan")
        .remove("user_plan_id");
    assert!(the_window(&no_plan_user_plan).expiring);

    // 别的周期、行对不上任何一份发放、上游没给套餐表：不知道它不重来，照旧会重置，
    // 起点与终点照带。
    for still_resets in [
        balance_table(balance_row(json!({})), json!([{ "entitlement_id": "ent-1", "period": "daily" }])),
        balance_table(balance_row(json!({ "entitlement_id": "ent-other" })), json!([entitlement(json!({}))])),
        json!({ "data": { "balances": [balance_row(json!({}))] } }),
    ] {
        let window = the_window(&still_resets);
        assert!(!window.expiring, "{still_resets}");
        assert_eq!((window.resets_at, window.starts_at), (Some(2_000), Some(1_000)));
    }

    // 到期时刻已过（到期那一刻算过了）：一次性发放不再是额度，不画。同一张表里会重置的
    // 那一行不因为期末过了就不画；它的 key 跟着自己在表里的位置，不往前挪。
    let lapsed = json!({
        "data": {
            "plans": [{
                "plan_id": "plan-1",
                "user_plan_id": "upl-1",
                "status": "active",
                "entitlements": [
                    { "entitlement_id": "ent-1", "period": "one_time" },
                    { "entitlement_id": "ent-2", "period": "daily" }
                ]
            }],
            "balances": [
                balance_row(json!({ "period_end": now, "expires_at": now })),
                balance_row(json!({ "entitlement_id": "ent-2", "show_name": "GLM-5.6", "period_end": now }))
            ]
        }
    });
    let windows = billing_windows(&lapsed, now);
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].key, "quota-1");
    assert_eq!(windows[0].label, "GLM-5.6");
    assert!(!windows[0].expiring);

    // 一次性发放没给到期时刻：无从判断过没过，照画，只是没有牌。
    let undated = balance_table(
        balance_row(json!({ "period_end": null, "expires_at": null })),
        json!([entitlement(json!({}))]),
    );
    let window = the_window(&undated);
    assert!(window.expiring);
    assert_eq!(window.resets_at, None);
}

/// 上游 `coding-plan/reset/status` 的形状：两类可用重置，各带毫秒的 `expire_at`。
/// 5 小时那张先过期、周的两张晚得多（真机上两类就差着这个量级），断言才分得清
/// 哪张属于哪类。
fn reset_status() -> Value {
    json!({
        "code": 0,
        "data": {
            "available_five_hour_resets": [{ "expire_at": 1_797_955_199_000_i64 }],
            "available_week_resets": [
                { "expire_at": 1_798_387_199_000_i64 },
                { "expire_at": 1_798_555_199_000_i64 },
                { "expire_at": 1_796_000_000_000_i64 }
            ],
            "latest_five_hour_reset_history": { "used_at": 1_795_792_675_000_i64 },
            "has_unread_history": false
        }
    })
}

#[test]
fn the_reset_cards_count_the_unexpired_ones_and_date_the_soonest() {
    // 过期的那张（早于 now）不算；毫秒的 expire_at 落成秒。
    let cards = reset_cards(&reset_status(), 1_796_557_336).expect("a dated status");
    assert_eq!(cards.count, 3);
    assert_eq!(cards.expires_at, Some(1_797_955_199));

    // 全部过期：数量是 0，没有过期时刻可提示，也没有哪一类可列。
    let spent = reset_cards(&reset_status(), 1_799_000_000).expect("still a dated status");
    assert_eq!(spent.count, 0);
    assert_eq!(spent.expires_at, None);
    assert!(spent.kinds.is_empty());

    // 上游没给这两类数组：数量未知，不当成 0。
    assert!(reset_cards(&json!({ "code": 0, "data": {} }), 1).is_none());
    assert!(reset_cards(&json!({ "code": 0 }), 1).is_none());
}

#[test]
fn the_reset_cards_split_by_the_window_they_reset() {
    // 一类一条，各自记数量与每张卡自己的时刻（最早的在前）；过期的那张不在里面。
    let cards = reset_cards(&reset_status(), 1_796_557_336).expect("a dated status");
    assert_eq!(
        cards.kinds,
        vec![
            ResetCardKind {
                key: "five_hour".to_string(),
                count: 1,
                expires_at: Some(1_797_955_199),
                expires_at_per_card: vec![1_797_955_199],
            },
            ResetCardKind {
                key: "week".to_string(),
                count: 2,
                expires_at: Some(1_798_387_199),
                expires_at_per_card: vec![1_798_387_199, 1_798_555_199],
            },
        ]
    );

    // 5 小时那张过期了：这一类不再列，合计与最早跟着明细走。
    let later = reset_cards(&reset_status(), 1_798_000_000).expect("still a dated status");
    assert_eq!(later.kinds.len(), 1);
    assert_eq!(later.kinds[0].key, "week");
    assert_eq!(later.count, 2);
    assert_eq!(later.expires_at, Some(1_798_387_199));

    // 上游把晚到期的那张排在前面：明细按时刻排，不照抄上游的顺序。
    let shuffled = json!({
        "code": 0,
        "data": {
            "available_week_resets": [
                { "expire_at": 1_798_555_199_000_i64 },
                { "expire_at": 1_798_387_199_000_i64 }
            ]
        }
    });
    let cards = reset_cards(&shuffled, 1_796_557_336).expect("a dated status");
    assert_eq!(cards.kinds[0].expires_at_per_card, vec![1_798_387_199, 1_798_555_199]);
}

/// 真机形状（2026-12-07）：4 张周卡里 3 张同一秒到期、1 张晚 5 天，5 小时表是空的。
#[test]
fn the_live_status_dates_each_weekly_card() {
    let status: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/zcode/reset_status_live.json"))
            .expect("the fixture parses");
    let server_time = status["data"]["server_time"]
        .as_i64()
        .expect("the upstream's own clock");
    let cards = reset_cards(&status, server_time).expect("a dated status");
    assert_eq!(cards.count, 4);
    assert_eq!(cards.expires_at, Some(1_797_955_199));
    assert_eq!(
        cards.kinds,
        vec![ResetCardKind {
            key: "week".to_string(),
            count: 4,
            expires_at: Some(1_797_955_199),
            expires_at_per_card: vec![
                1_797_955_199,
                1_797_955_199,
                1_797_955_199,
                1_798_387_199
            ],
        }],
        "the three cards lapsing together each keep their own entry"
    );
}

#[test]
fn the_snapshot_carries_the_reset_cards_when_the_status_was_read() {
    let with_cards = snapshot_from(&json!({}), None, None, Some(&reset_status()), 1_796_557_336);
    assert_eq!(with_cards.reset_credits, Some(3));
    assert_eq!(with_cards.reset_credits_expires_at, Some(1_797_955_199));
    let kinds = with_cards.reset_credit_kinds.as_deref().expect("the split");
    let split: Vec<(&str, u64)> = kinds
        .iter()
        .map(|kind| (kind.key.as_str(), kind.count))
        .collect();
    assert_eq!(split, [("five_hour", 1), ("week", 2)]);

    // 读到了、只是一张能用的都没有：数量是 0，明细是空表（不是「未知」）。
    let spent = snapshot_from(&json!({}), None, None, Some(&reset_status()), 1_799_000_000);
    assert_eq!(spent.reset_credits, Some(0));
    assert_eq!(spent.reset_credit_kinds, Some(Vec::new()));

    let without = snapshot_from(&json!({}), None, None, None, 1_796_557_336);
    assert_eq!(without.reset_credits, None);
    assert_eq!(without.reset_credits_expires_at, None);
    assert_eq!(without.reset_credit_kinds, None);
}

#[test]
fn a_row_without_any_number_is_skipped() {
    let empty = json!({ "data": { "balances": [{ "show_name": "无数据" }] } });
    assert!(billing_windows(&empty, LIVE_NOW).is_empty());
    // 只给了 remaining 没有 total 的行也没有 percent 可算，但窗口仍然存在。
    let remaining_only = json!({ "data": { "balances": [{ "remaining_units": 5 }] } });
    assert!(
        billing_windows(&remaining_only, LIVE_NOW).is_empty(),
        "used is required"
    );
    let empty_limit = json!({ "data": { "limits": [{ "type": "CREDIT_LIMIT", "unit": 3, "number": 5 }] } });
    assert!(limit_windows(&empty_limit).is_empty());
}

/// 订阅到期日是生效订阅的 `nextRenewTime`（北京时间）。真实回答（2026-12-07，
/// GLM Coding Max 年付、`autoRenew: 0`）写的是 `2027-09-21`；`valid` 区间写的是下一期
/// 的起止，不能拿来当本期到期。
#[test]
fn the_subscription_ends_when_the_valid_one_next_renews() {
    const SUBSCRIPTIONS: &str =
        include_str!("../../../tests/fixtures/zcode/subscription_list_live.json");
    let list: Value = serde_json::from_str(SUBSCRIPTIONS).expect("fixture parses");
    // 2027-09-21 00:00:00（北京时间）。
    assert_eq!(subscription_expires_at(&list), Some(1_821_456_000));

    // 写到秒的也认。
    let dated = json!({ "data": [{ "status": "VALID", "nextRenewTime": "2027-09-21 10:00:00" }] });
    assert_eq!(
        subscription_expires_at(&dated),
        Some(1_821_492_000),
        "2027-09-21 10:00:00 Beijing"
    );

    // 只认生效的那一条；它没说何时续费就没有到期日，不拿别的字段推。
    assert_eq!(
        subscription_expires_at(&json!({ "data": [{ "status": "EXPIRED", "nextRenewTime": "2027-09-21" }] })),
        None
    );
    for list in [
        json!({ "data": [] }),
        json!({ "data": [{ "status": "VALID", "valid": "2027-09-21 10:00:00-2028-09-21 10:00:00" }] }),
        json!({ "data": [{ "status": "VALID", "nextRenewTime": "" }] }),
        json!({}),
    ] {
        assert_eq!(subscription_expires_at(&list), None, "{list}");
    }
}
