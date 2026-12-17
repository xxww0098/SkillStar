//! ZCode 配额响应的纯解析（夹具直接驱动）。
//!
//! 三份响应对应三类信息：
//!
//! * 计费余额（zcode.z.ai 的 balance，Start Plan）：plans 里 active 的那条给套餐名
//!   （徽标在没读到基本套餐时才用它），balances 里的每一行给一个额度窗口（总数 / 已用 /
//!   剩余 / 期末）。一行属于套餐里哪一份发放（按 `entitlement_id` 对上 `entitlements[]`）
//!   决定它会不会重来：`period: one_time` 是一次性发放，到期作废，记成到期型窗口
//!   （`UsageWindow::expiring`）。
//! * 上游配额上限（quota/limit，Coding Plan）：`data.limits[]` 里的 `TOKENS_LIMIT` /
//!   `CREDIT_LIMIT` / `TIME_LIMIT`，以及 `data.level`（`lite` / `pro` / `max`，换算成官方的
//!   产品名后是徽标的第一顺位）。
//! * 用户信息（profile）：套餐名的最后兜底。
//!
//! 两张额度表是同一个账号的两份订阅（官方客户端各列一条），都读到就都画，配额上限在前。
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

/// 徽标写哪一份套餐：基本套餐的档位（配额上限，Coding Plan）→ 余额表里 active（或未标
/// status）的 plan（Start Plan）→ 账号资料里的套餐字段。
///
/// 一个账号可以同时有基本套餐和一份临时的 Start Plan（见模块头）。徽标写基本套餐那一份：
/// 它是账号正常在用的订阅，临时发放到期就没了。
pub(crate) fn plan_name(
    profile: Option<&Value>,
    billing: Option<&Value>,
    limits: Option<&Value>,
) -> Option<String> {
    if let Some(limits) = limits
        && let Some(name) = coding_plan_name(limits)
    {
        return Some(name);
    }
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

/// 基本套餐的徽标：档位代号 `level`（真实回答只带它）换成官方的产品名；没有档位代号
/// 时照抄上游写的套餐名。字段顺位沿用原样：`level` → `plan` → `plan_name` → `planName`。
fn coding_plan_name(limits: &Value) -> Option<String> {
    let data = document(limits);
    text_in(data, &[&["level"]])
        .map(|level| coding_plan_product(&level))
        .or_else(|| text_in(data, &[&["plan"], &["plan_name"], &["planName"]]))
}

/// 档位代号 → 官方的产品名。个人订阅只有 `lite` / `pro` / `max` 三档（官方客户端按
/// `max|pro|lite` 认档位），名字与订阅接口的 `productName`、官方界面上的标题是同一句。
/// 真实样本只钉了 `max`；对不上的代号（团队版等）照抄。
fn coding_plan_product(level: &str) -> String {
    match level.to_ascii_lowercase().as_str() {
        "max" => "GLM Coding Max",
        "pro" => "GLM Coding Pro",
        "lite" => "GLM Coding Lite",
        _ => return level.to_string(),
    }
    .to_string()
}

/// 余额行是不是一次性发放：它对上的那份发放写着 `period: one_time`——只有这一期，到期
/// 就没了，不重置。认法与官方客户端 `normalizeZaiStartPlanBalanceLimits` 相同：按
/// `user_plan_id` 认套餐（行或套餐没有它时按 `plan_id`），再按 `entitlement_id` 认套餐
/// `entitlements[]` 里那一份。行对不上任何一份发放、或那一份没说是一次性时是 false。
fn is_one_time_grant(row: &Value, plans: &[Value]) -> bool {
    let id = |node: &Value, key: &str| parse::text(node.get(key));
    let (row_plan, row_user_plan) = (id(row, "plan_id"), id(row, "user_plan_id"));
    let plan = plans.iter().find(|plan| match &row_user_plan {
        Some(row_user_plan) => match id(plan, "user_plan_id") {
            Some(plan_user_plan) => plan_user_plan == *row_user_plan,
            None => id(plan, "plan_id") == row_plan,
        },
        None => id(plan, "plan_id") == row_plan,
    });
    let Some(grant_id) = id(row, "entitlement_id") else {
        return false;
    };
    plan.and_then(|plan| plan.get("entitlements"))
        .and_then(Value::as_array)
        .is_some_and(|grants| {
            grants.iter().any(|grant| {
                id(grant, "entitlement_id").as_deref() == Some(grant_id.as_str())
                    && id(grant, "period").is_some_and(|period| period.eq_ignore_ascii_case("one_time"))
            })
        })
}

/// 一条余额行 → 一个窗口。没有"已用"也没有(total, remaining)时跳过；一次性发放的
/// 到期时刻已经过了，它就不再是额度，同样跳过。
fn balance_window(row: &Value, plans: &[Value], index: usize, now: i64) -> Option<UsageWindow> {
    let total = units(row, &["total_units", "totalUnits"]);
    let remaining = units(
        row,
        &[
            "remaining_units",
            "available_units",
            "remainingUnits",
            "availableUnits",
        ],
    );
    let used = units(row, &["used_units", "usedUnits"]).or_else(|| {
        let total = total?;
        let remaining = remaining?;
        (remaining <= total).then_some(total - remaining)
    })?;
    let label = text_in(
        row,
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
    let resets_at = timestamp(
        row,
        &["period_end", "expires_at", "periodEnd", "expiresAt"],
    );
    let expiring = is_one_time_grant(row, plans);
    if expiring && resets_at.is_some_and(|ends_at| ends_at <= now) {
        return None;
    }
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
        // 到期型窗口的终点是上游给的到期时刻（`expires_at` / `period_end`），不是重置。
        resets_at,
        starts_at: timestamp(row, &["period_start"]),
        expiring,
        disabled: false,
    })
}

/// billing 的 balances：每一行一个窗口。`index` 取行在表里的位置，前头的行到期不画了，
/// 后头的 key 也不跟着挪。
pub(crate) fn billing_windows(billing: &Value, now: i64) -> Vec<UsageWindow> {
    let doc = document(billing);
    let Some(balances) = doc.get("balances").and_then(Value::as_array) else {
        return Vec::new();
    };
    let plans = doc
        .get("plans")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    balances
        .iter()
        .enumerate()
        .filter_map(|(index, row)| balance_window(row, plans, index, now))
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
        disabled: false,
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
        disabled: false,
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

/// 完整快照：两份订阅的额度都画。配额上限（Coding Plan 的 5 小时、周、工具）在前，
/// Start Plan 的余额行跟在后面——卡片按 key 重排，托盘弹窗的备选行与重置卡的默认
/// 选择看的是快照里的次序，基本套餐的窗口要先看到。哪一张没读到、或读回是空的，
/// 就只有另一张。
pub(crate) fn snapshot_from(
    profile: &Value,
    billing: Option<&Value>,
    limits: Option<&Value>,
    resets: Option<&Value>,
    now: i64,
) -> UsageSnapshot {
    let plan = plan_name(Some(profile), billing, limits);
    let mut windows = limits.map(limit_windows).unwrap_or_default();
    windows.extend(billing.map(|billing| billing_windows(billing, now)).unwrap_or_default());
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
        money_readings: Vec::new(),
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
#[path = "zcode_parse_tests.rs"]
mod zcode_parse_tests;
