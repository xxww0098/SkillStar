//! ZCode 配额响应的纯解析（夹具直接驱动）。
//!
//! 三份响应对应三类信息：
//!
//! * 计费余额（zcode.z.ai 的 balance，Start Plan）：plans 里 active 的那条给套餐名，
//!   balances 里的每一行给一个额度窗口（总数 / 已用 / 剩余 / 期末）。
//! * 上游配额上限（quota/limit，Coding Plan）：`data.limits[]` 里的 `TOKENS_LIMIT` /
//!   `CREDIT_LIMIT` / `TIME_LIMIT` 与 `data.level`（`lite` / `pro` / `max`）。
//! * 用户信息（profile）：套餐名的最后兜底。
//!
//! 数字语义：快照里的窗口一律记"剩余"，所以 remaining = 1 - used/total 或 100 - percentage。
//! 余额行的 used 可能只给了 total 与 remaining，这时由两者相减得出（别反过来算）。

use serde_json::Value;

use crate::usage::snapshot::{ResetCardKind, UsageSnapshot, UsageUnit, UsageWindow};

use super::parse;

/// 响应可能裹在 data 里。
pub(crate) fn document(body: &Value) -> &Value {
    body.get("data")
        .filter(|value| value.is_object())
        .unwrap_or(body)
}

/// 一条字符串字段（按顺序找第一个非空）。
fn text_in(node: &Value, paths: &[&[&str]]) -> Option<String> {
    for path in paths {
        let mut current = node;
        let mut found = true;
        for key in *path {
            match current.get(*key) {
                Some(next) => current = next,
                None => {
                    found = false;
                    break;
                }
            }
        }
        if found
            && let Some(text) = current
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
        {
            return Some(text.to_string());
        }
    }
    None
}

/// 一条数值字段：数字或数字字符串，非负。
fn units(node: &Value, keys: &[&str]) -> Option<f64> {
    parse::number_in(node, keys).filter(|number| *number >= 0.0)
}

fn timestamp(node: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter()
        .find_map(|key| parse::epoch_seconds(node.get(*key)))
}

/// 套餐名：billing 里 active（或未标 status）的 plan → limits 里的 level/plan → profile 里的 plan 字段。
pub(crate) fn plan_name(
    profile: Option<&Value>,
    billing: Option<&Value>,
    limits: Option<&Value>,
) -> Option<String> {
    if let Some(billing) = billing
        && let Some(plans) = document(billing).get("plans").and_then(Value::as_array)
    {
        let plan = plans
            .iter()
            .find(|plan| {
                plan.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| status.trim().eq_ignore_ascii_case("active"))
            })
            .or_else(|| {
                plans.iter().find(|plan| {
                    plan.get("status")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .is_none_or(str::is_empty)
                })
            });
        if let Some(name) = plan.and_then(|plan| {
            text_in(plan, &[&["name"], &["plan_id"], &["plan_name"]])
        }) {
            return Some(name);
        }
    }
    if let Some(limits) = limits
        && let Some(name) = text_in(
            document(limits),
            &[&["level"], &["plan"], &["plan_name"], &["planName"]],
        )
    {
        return Some(name);
    }
    profile.and_then(|profile| {
        text_in(
            document(profile),
            &[
                &["plan_type"],
                &["planName"],
                &["plan_name"],
                &["plan"],
                &["subscription", "name"],
            ],
        )
    })
}

/// 一条余额行 → 一个窗口。没有"已用"也没有(total, remaining)时跳过。
fn balance_window(item: &Value, index: usize) -> Option<UsageWindow> {
    let total = units(item, &["total_units", "totalUnits"]);
    let remaining = units(
        item,
        &[
            "remaining_units",
            "available_units",
            "remainingUnits",
            "availableUnits",
        ],
    );
    let used = units(item, &["used_units", "usedUnits"]).or_else(|| {
        let total = total?;
        let remaining = remaining?;
        (remaining <= total).then_some(total - remaining)
    })?;
    let label = text_in(
        item,
        &[
            &["show_name"],
            &["showName"],
            &["model"],
            &["model_name"],
            &["modelName"],
            &["name"],
            &["title"],
        ],
    )
    .unwrap_or_else(|| {
        if index == 0 {
            "Quota".to_string()
        } else {
            format!("Quota {}", index + 1)
        }
    });
    Some(UsageWindow {
        key: format!("quota-{index}"),
        label,
        remaining_percent: match total {
            Some(total) => parse::remaining_from_amounts(used, total),
            None => 0.0,
        },
        used: Some(used),
        total,
        unit: UsageUnit::Count,
        resets_at: timestamp(
            item,
            &["period_end", "expires_at", "periodEnd", "expiresAt"],
        ),
        starts_at: None,
        expiring: false,
    })
}

/// billing 的 balances：每一行一个窗口。
pub(crate) fn billing_windows(billing: &Value) -> Vec<UsageWindow> {
    let Some(balances) = document(billing).get("balances").and_then(Value::as_array) else {
        return Vec::new();
    };
    balances
        .iter()
        .enumerate()
        .filter_map(|(index, item)| balance_window(item, index))
        .collect()
}

/// 上游 quota/limit 的窗口：优先解析 Coding Plan 的 `data.limits[]` 数组，
/// 否则退回扁平 `(used, total)` 兼容分支。
pub(crate) fn limit_windows(limits: &Value) -> Vec<UsageWindow> {
    let doc = document(limits);
    if let Some(items) = doc.get("limits").and_then(Value::as_array) {
        return items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| limit_item_window(item, index))
            .collect();
    }
    let used = units(doc, &["used", "used_units", "usedUnits", "currentUsage"]);
    let total = units(doc, &["total", "total_units", "totalUnits", "limit", "quota"]);
    let Some(used) = used else {
        return Vec::new();
    };
    let label = text_in(doc, &[&["name"], &["model"], &["title"]])
        .unwrap_or_else(|| "Quota".to_string());
    vec![UsageWindow {
        key: "limit".to_string(),
        label,
        remaining_percent: match total {
            Some(total) => parse::remaining_from_amounts(used, total),
            None => 0.0,
        },
        used: Some(used),
        total,
        unit: UsageUnit::Count,
        resets_at: timestamp(doc, &["reset_at", "resetAt", "expires_at"]),
        starts_at: None,
        expiring: false,
    }]
}

fn limit_item_window(item: &Value, index: usize) -> Option<UsageWindow> {
    let kind = parse::text_in(item, &["type"]).unwrap_or_default();
    let is_time = kind.eq_ignore_ascii_case("TIME_LIMIT");
    let total = units(item, &["total", "total_units", "totalUnits", "limit", "quota", "usage"]);
    let remaining = units(
        item,
        &[
            "remaining",
            "remaining_units",
            "remainingUnits",
            "available_units",
            "availableUnits",
        ],
    );
    let used = units(
        item,
        &["currentValue", "current_value", "used", "used_units", "usedUnits"],
    )
    .or_else(|| {
        let total = total?;
        let remaining = remaining?;
        (remaining <= total).then_some(total - remaining)
    });
    let remaining_percent = units(item, &["percentage"])
        .map(parse::remaining_from_used)
        .or_else(|| match (used, total) {
            (Some(used), Some(total)) if total > 0.0 => Some(parse::remaining_from_amounts(used, total)),
            _ => None,
        })?;

    let (key, label) = if is_time {
        ("mcp".to_string(), "MCP".to_string())
    } else {
        match (
            parse::integer(item.get("unit")),
            parse::integer(item.get("number")),
        ) {
            (Some(3), Some(5)) => ("five_hour".to_string(), "5h".to_string()),
            (Some(3), Some(n)) if n > 0 => (format!("hour-{n}"), format!("{n}h")),
            (Some(6), _) => ("week".to_string(), "Weekly".to_string()),
            (Some(5), _) => ("month".to_string(), "Monthly".to_string()),
            (Some(4), Some(1)) => ("day".to_string(), "Daily".to_string()),
            (Some(4), Some(n)) if n > 0 => (format!("day-{n}"), format!("{n}d")),
            _ => (
                format!("limit-{index}"),
                text_in(
                    item,
                    &[&["show_name"], &["showName"], &["name"], &["model"], &["title"]],
                )
                .unwrap_or_else(|| "Quota".to_string()),
            ),
        }
    };

    let (unit, win_used, win_total) = if is_time && used.is_some() && total.is_some() {
        (UsageUnit::Count, used, total)
    } else {
        (UsageUnit::Percent, None, None)
    };

    Some(UsageWindow {
        key,
        label,
        remaining_percent,
        used: win_used,
        total: win_total,
        unit,
        resets_at: timestamp(
            item,
            &[
                "nextResetTime",
                "next_reset_time",
                "reset_at",
                "resetAt",
                "expires_at",
                "expiresAt",
            ],
        ),
        starts_at: None,
        expiring: false,
    })
}

/// 重置卡：上游 `coding-plan/reset/status` 的可用重置机会。
///
/// 官方客户端只认还没过期的那些（`expire_at` 晚于此刻）。`kinds` 按上游的两张表分开
/// （5 小时在前、周在后），只列还有可用卡的那一类：两类的过期时刻差着量级，合成一句
/// 「最快」会把周的那几张藏掉。每一类里每张卡自己的过期时刻都记下（最早的在前）：
/// 同一类的几张也可以不同天到期，只留最早的那张会藏掉其余的。`count` 与 `expires_at`
/// 是明细的合计与最早，给不分类的读数用。表里没有这两类数组时返回 None：数量未知，
/// 不画成「0 张」。
pub(crate) struct ResetCards {
    pub(crate) count: u64,
    pub(crate) expires_at: Option<i64>,
    pub(crate) kinds: Vec<ResetCardKind>,
}

/// 可用重置卡：只数带得出过期时刻、且还没过期的那些（上游要求每条都有 `expire_at`）。
pub(crate) fn reset_cards(status: &Value, now: i64) -> Option<ResetCards> {
    /// 上游的两类重置表，键是它们重置的窗口（与 `UsageWindow::key` 同一套拼法）。
    const LISTS: [(&str, [&str; 2]); 2] = [
        (
            "five_hour",
            ["available_five_hour_resets", "availableFiveHourResets"],
        ),
        ("week", ["available_week_resets", "availableWeekResets"]),
    ];
    let doc = document(status);
    let mut dated = false;
    let mut kinds = Vec::new();
    for (window, aliases) in LISTS {
        let mut kind = ResetCardKind {
            key: window.to_string(),
            count: 0,
            expires_at: None,
            expires_at_per_card: Vec::new(),
        };
        for alias in aliases {
            let Some(items) = doc.get(alias).and_then(Value::as_array) else {
                continue;
            };
            dated = true;
            for item in items {
                let Some(expires_at) =
                    timestamp(item, &["expire_at", "expireAt", "expires_at", "expiresAt"])
                else {
                    continue;
                };
                if expires_at <= now {
                    continue;
                }
                kind.count += 1;
                kind.expires_at_per_card.push(expires_at);
            }
        }
        // 这一类一张能用的都没有就不列：明细只讲手里还有的卡。
        if kind.count > 0 {
            // 最早的在前，最早的那张就是这一类的 `expires_at`。
            kind.expires_at_per_card.sort_unstable();
            kind.expires_at = kind.expires_at_per_card.first().copied();
            kinds.push(kind);
        }
    }
    if !dated {
        return None;
    }
    // 合计与最早都从明细折出来，两处读数不会对不上。
    let count = kinds.iter().map(|kind| kind.count).sum();
    let expires_at = kinds.iter().filter_map(|kind| kind.expires_at).min();
    Some(ResetCards {
        count,
        expires_at,
        kinds,
    })
}

/// 完整快照：billing 的窗口优先，limits 只在没有窗口时补位。
pub(crate) fn snapshot_from(
    profile: &Value,
    billing: Option<&Value>,
    limits: Option<&Value>,
    resets: Option<&Value>,
    now: i64,
) -> UsageSnapshot {
    let plan = plan_name(Some(profile), billing, limits);
    let mut windows = billing.map(billing_windows).unwrap_or_default();
    if windows.is_empty()
        && let Some(limits) = limits
    {
        windows = limit_windows(limits);
    }
    let cards = resets.and_then(|status| reset_cards(status, now));
    UsageSnapshot {
        fetched_at: now,
        windows,
        plan,
        credits: None,
        error: None,
        gcp_tos: None,
        reset_credits: cards.as_ref().map(|cards| cards.count),
        reset_credits_expires_at: cards.as_ref().and_then(|cards| cards.expires_at),
        reset_credit_kinds: cards.map(|cards| cards.kinds),
        subscription_expires_at: None,
        action: None,
    }
}

/// 订阅列表（`/api/biz/subscription/list`）里生效的那一条：`data[]` 中 `status` 是
/// `VALID` 的第一条。
fn valid_subscription(list: &Value) -> Option<&Value> {
    list.get("data")?
        .as_array()?
        .iter()
        .find(|subscription| {
            subscription
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| status.trim().eq_ignore_ascii_case("VALID"))
        })
}

/// 本期付到何时：生效订阅的 `nextRenewTime`，自动续费的在这一刻续费，不续的到这里为止。
///
/// 上游给的是北京时间，真实回答写的是 `YYYY-MM-DD`（`2027-09-21`，就是那一天的零点）；
/// 同一份回答里的 `purchaseTime` / `valid` 写到秒，所以也认 `YYYY-MM-DD HH:MM:SS`。
///
/// 不读 `valid` 区间：真实回答里它写的是**下一期**的起止
/// （`2027-09-21 10:00:00-2028-09-21 10:00:00`，那一条 `paymentType` 还是 `WAIT_PAY`），
/// 不是本期。没有生效订阅、或它没说何时续费，就没有到期日。
pub(crate) fn subscription_expires_at(list: &Value) -> Option<i64> {
    let renew = parse::text(valid_subscription(list)?.get("nextRenewTime"))?;
    beijing_seconds(&renew)
}

/// 北京时间的 `YYYY-MM-DD HH:MM:SS` 或 `YYYY-MM-DD`（那一天的零点）→ Unix 秒。
fn beijing_seconds(text: &str) -> Option<i64> {
    let offset = chrono::FixedOffset::east_opt(8 * 3600)?;
    let text = text.trim();
    let naive = chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
        .ok()
        .or_else(|| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0))?;
    Some(naive.and_local_timezone(offset).single()?.timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn billing() -> Value {
        json!({
            "code": 0,
            "data": {
                "plans": [{ "name": "GLM Coding Max", "status": "active" }],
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
        let windows = billing_windows(&billing());
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].key, "quota-0");
        assert_eq!(windows[0].label, "5 小时额度");
        assert_eq!(windows[0].used, Some(25.0));
        assert_eq!(windows[0].total, Some(100.0));
        assert_eq!(windows[0].remaining_percent, 75.0, "remaining, not used");
        assert_eq!(windows[0].resets_at, Some(1_796_083_200));
        // 只给了 total + remaining 的那一行，used 由两者相减得出。
        assert_eq!(windows[1].used, Some(200.0));
        assert_eq!(windows[1].remaining_percent, 80.0);
    }

    #[test]
    fn the_plan_name_is_the_active_plan_then_limits_then_profile() {
        assert_eq!(
            plan_name(Some(&json!({})), Some(&billing()), None).as_deref(),
            Some("GLM Coding Max")
        );
        assert_eq!(
            plan_name(
                Some(&json!({ "data": { "plan_type": "lite" } })),
                None,
                Some(&json!({ "data": { "level": "max" } }))
            )
            .as_deref(),
            Some("max")
        );
        // 全部 expired 的 billing plan 不得压过 limits.level。
        assert_eq!(
            plan_name(
                Some(&json!({})),
                Some(&json!({ "data": { "plans": [{ "name": "Expired", "status": "expired" }] } })),
                Some(&json!({ "data": { "level": "pro" } }))
            )
            .as_deref(),
            Some("pro")
        );
        assert_eq!(
            plan_name(Some(&json!({ "data": { "plan_type": "lite" } })), None, None).as_deref(),
            Some("lite")
        );
        assert_eq!(plan_name(None, None, None), None);
    }

    #[test]
    fn the_limit_view_is_only_the_fallback() {
        let limits = json!({ "data": { "used": 30, "total": 120, "reset_at": 1_796_083_200 } });
        assert_eq!(limit_windows(&limits).len(), 1);
        assert_eq!(limit_windows(&limits)[0].remaining_percent, 75.0);

        let snapshot = snapshot_from(&json!({}), Some(&billing()), Some(&limits), None, 7);
        assert_eq!(snapshot.windows.len(), 2, "billing wins");
        assert_eq!(snapshot.fetched_at, 7);

        let fallback = snapshot_from(&json!({}), None, Some(&limits), None, 7);
        assert_eq!(fallback.windows.len(), 1);
        assert_eq!(fallback.windows[0].key, "limit");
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
        assert_eq!(snapshot.plan.as_deref(), Some("max"));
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
        assert!(billing_windows(&empty).is_empty());
        // 只给了 remaining 没有 total 的行也没有 percent 可算，但窗口仍然存在。
        let remaining_only = json!({ "data": { "balances": [{ "remaining_units": 5 }] } });
        assert!(billing_windows(&remaining_only).is_empty(), "used is required");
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
}
