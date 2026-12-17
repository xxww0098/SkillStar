//! Kiro（CodeWhisperer `getUsageLimits`）响应解析，纯函数驱动。
//!
//! 真实形状（2026-12-06 真机核对，fixture 与只读抓到的返回逐字段一致）：
//! `usageBreakdownList[]` 的每个条目是一份额度，类目在 `resourceType`（积分额度是
//! `CREDIT`），`currentUsageWithPrecision` / `usageLimitWithPrecision` 是已用与上限，
//! `nextDateReset` 是重置时刻（浮点 unix 秒；根上 `nextDateReset` 有同一份，`limits`
//! 是空数组）。条目旁还挂着两种会到期的额度：`freeTrialInfo`（试用期，到期时刻在
//! `freeTrialExpiry`）与 `bonuses[]`（奖励积分，到期时刻在 `expiresAt`、兑换时刻在
//! `redeemedAt`），各带用量与上限。
//!
//! * Credits → 本 crate 的 `month` 窗口：按月重置的积分，单位是"积分"（Count）。
//! * 未过期的奖励额度 → `bonus` 窗口：`expiring`，到期时刻当窗口终点、兑换时刻当起点。
//! * 未过期的试用期 → `trial` 窗口：`expiring`，到期时刻当窗口终点。
//!
//! 时间只认接口给的：到期与兑换时刻照抄上游字段，不按「兑换 + 固定天数」推算。
//! 缺金额就不画那条窗口：快照的 remaining_percent 是必填，编一个 0 或 100 都是假话。
//! 已经过期的试用期与奖励额度不再是额度，同样不画。

use serde_json::Value;

use crate::usage::snapshot::{UsageSnapshot, UsageUnit, UsageWindow};

use super::parse;

/// 积分窗口的标签；界面对 `month` 这个 key 另有短标签。
pub(crate) const LABEL_CREDITS: &str = "Credits";
/// 试用期窗口的标签。
pub(crate) const LABEL_FREE_TRIAL: &str = "Free trial";
/// 奖励额度窗口的标签兜底（上游没给显示名时）。
const LABEL_BONUS: &str = "Bonus credits";
/// 积额度量的类目：条目的 `resourceType`。
const KIND_CREDIT: &str = "credit";
/// 已到期的状态词（试用期与奖励额度通用）。
const STATUS_EXPIRED: &str = "expired";
/// unix 秒与毫秒的分界：13 位的是毫秒。
const MILLISECOND_EPOCH_FLOOR: f64 = 10_000_000_000.0;

/// 用量响应里可能有 kiro.resourceNotifications.usageState 包装，也可能直接是根。
fn usage_root(body: &Value) -> &Value {
    body.get("kiro.resourceNotifications.usageState")
        .or_else(|| body.get("usageState"))
        .unwrap_or(body)
}

/// 节点下的数组：缺了、或不是数组，就是空的。
fn array_of<'a>(node: &'a Value, keys: &[&str]) -> &'a [Value] {
    keys.iter()
        .find_map(|key| node.get(*key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// usageBreakdownList 的条目：每个是一份额度。
fn breakdowns(root: &Value) -> &[Value] {
    array_of(root, &["usageBreakdownList", "usageBreakdowns"])
}

/// 条目的类目，统一小写：`resourceType` 是真实键，`type` 是旧形状。
fn kind_of(item: &Value) -> Option<String> {
    parse::text_in(item, &["resourceType", "type"]).map(|kind| kind.to_ascii_lowercase())
}

/// 承载额度的那一条：积分条目；没有 CREDIT 条目的老形状退回第一条带用量的。
fn quota_item(root: &Value) -> Option<&Value> {
    let items = breakdowns(root);
    items
        .iter()
        .find(|item| kind_of(item).as_deref() == Some(KIND_CREDIT))
        .or_else(|| items.iter().find(|item| amounts(item).is_some()))
}

/// 一个额度节点的 (已用, 上限)：带小数的那对优先，缺了退回整数版。
/// 两边都没有就是这份额度不存在。
fn amounts(node: &Value) -> Option<(f64, f64)> {
    let used = parse::number_in(node, &["currentUsageWithPrecision", "currentUsage"]);
    let total = parse::number_in(node, &["usageLimitWithPrecision", "usageLimit"]);
    match (used, total) {
        (None, None) => None,
        (used, total) => Some((used.unwrap_or(0.0).max(0.0), total.unwrap_or(0.0).max(0.0))),
    }
}

/// 节点里第一个出现的时间戳：unix 秒或毫秒（整数、浮点、数字字符串都认），也认 RFC 3339。
fn timestamp_at(node: &Value, keys: &[&str]) -> Option<i64> {
    let value = keys.iter().find_map(|key| node.get(*key))?;
    let numeric = match value {
        Value::String(text) => match chrono::DateTime::parse_from_rfc3339(text.trim()) {
            Ok(at) => return Some(at.timestamp()),
            Err(_) => parse::number(Some(value))?,
        },
        _ => parse::number(Some(value))?,
    };
    // 毫秒折成秒；小数秒舍去——到期时刻不必精确到毫秒。
    let seconds = if numeric > MILLISECOND_EPOCH_FLOOR {
        numeric / 1000.0
    } else {
        numeric
    };
    (seconds > 0.0).then(|| seconds.floor() as i64)
}

/// 一条窗口。`expiring`：这份额度到期作废、不会重来（奖励额度、试用期），`resets_at`
/// 是上游给的到期时刻；积分周期按月重置，不标。
fn window(
    key: &str,
    label: &str,
    used: f64,
    total: f64,
    resets_at: Option<i64>,
    starts_at: Option<i64>,
    expiring: bool,
) -> UsageWindow {
    UsageWindow {
        key: key.to_string(),
        label: label.to_string(),
        remaining_percent: parse::remaining_from_amounts(used, total),
        used: Some(used),
        total: Some(total),
        unit: UsageUnit::Count,
        resets_at,
        starts_at,
        expiring,
        disabled: false,
    }
}

/// 还没到期的额度才算数：上游说 expired，或到期时刻已经过去，就不再是额度。
fn still_valid(node: &Value, expiry_keys: &[&str], now: i64) -> bool {
    let status = parse::text_in(node, &["status", "freeTrialStatus"])
        .map(|status| status.to_ascii_lowercase());
    if status.as_deref() == Some(STATUS_EXPIRED) {
        return false;
    }
    timestamp_at(node, expiry_keys).is_none_or(|expiry| expiry > now)
}

/// 奖励额度的到期时刻：`bonuses[]` 条目上的键。
const BONUS_EXPIRY_KEYS: [&str; 1] = ["expiresAt"];
/// 奖励额度的兑换时刻：窗口的起点。
const BONUS_REDEEMED_KEYS: [&str; 1] = ["redeemedAt"];

/// 一份奖励额度：到期时刻当窗口终点、兑换时刻当窗口起点；到期作废，不重来。
fn bonus_window(bonus: &Value, index: usize, now: i64) -> Option<UsageWindow> {
    if !still_valid(bonus, &BONUS_EXPIRY_KEYS, now) {
        return None;
    }
    let (used, total) = amounts(bonus).filter(|(_, total)| *total > 0.0)?;
    let expires_at = timestamp_at(bonus, &BONUS_EXPIRY_KEYS);
    let starts_at = timestamp_at(bonus, &BONUS_REDEEMED_KEYS)
        .filter(|redeemed| expires_at.is_none_or(|expires| *redeemed < expires));
    // 第一份就叫 bonus，其余带序号：key 是界面 testID 的一部分，不能重。
    let key = if index == 0 {
        "bonus".to_string()
    } else {
        format!("bonus-{}", index + 1)
    };
    let label = parse::text_in(bonus, &["displayName", "displayNamePlural"])
        .unwrap_or_else(|| LABEL_BONUS.to_string());
    Some(window(&key, &label, used, total, expires_at, starts_at, true))
}

/// 试用期的到期时刻：`freeTrialInfo` 上的键。
const TRIAL_EXPIRY_KEYS: [&str; 1] = ["freeTrialExpiry"];

/// 试用期：到期时刻当窗口终点，到期作废；上游说 expired，或到期时刻已经过去，就不再是额度。
fn trial_window(trial: &Value, now: i64) -> Option<UsageWindow> {
    if !still_valid(trial, &TRIAL_EXPIRY_KEYS, now) {
        return None;
    }
    let (used, total) = amounts(trial).filter(|(_, total)| *total > 0.0)?;
    let expires_at = timestamp_at(trial, &TRIAL_EXPIRY_KEYS);
    Some(window("trial", LABEL_FREE_TRIAL, used, total, expires_at, None, true))
}

/// 一次读取的窗口：Credits、未过期的奖励额度与未过期的试用期。
/// `now` 用来剔除已经到期的试用期与奖励额度。
pub(crate) fn windows(body: &Value, now: i64) -> Vec<UsageWindow> {
    let root = usage_root(body);
    let Some(item) = quota_item(root) else {
        return Vec::new();
    };
    let mut windows = Vec::new();
    if let Some((used, total)) = amounts(item)
        && total > 0.0
    {
        // 条目上的重置时刻为准；根上有同一份。
        let resets_at = timestamp_at(item, &["nextDateReset"])
            .or_else(|| timestamp_at(root, &["nextDateReset"]));
        windows.push(window("month", LABEL_CREDITS, used, total, resets_at, None, false));
    }
    let bonuses = array_of(item, &["bonuses"]);
    for (index, bonus) in bonuses.iter().enumerate() {
        if let Some(window) = bonus_window(bonus, index, now) {
            windows.push(window);
        }
    }
    if let Some(trial) = item.get("freeTrialInfo").or_else(|| item.get("freeTrialUsage"))
        && let Some(window) = trial_window(trial, now)
    {
        windows.push(window);
    }
    windows
}

/// 套餐名：`subscriptionInfo` 的标题（真实键），兼容根上的 planName。
pub(crate) fn plan_name(body: &Value) -> Option<String> {
    let root = usage_root(body);
    parse::text_in(root, &["planName", "currentPlanName"])
        .or_else(|| parse::text_at(Some(root), "/subscriptionInfo/subscriptionTitle"))
        .or_else(|| parse::text_at(Some(root), "/subscriptionInfo/subscriptionName"))
}

/// 响应里的 profileArn（下次读额度要用，缺了就得用户先跑一次 Kiro）。
pub(crate) fn profile_arn(body: &Value) -> Option<String> {
    parse::text_in(usage_root(body), &["profileArn", "profile_arn", "arn"])
}

/// 响应里带回的身份（userInfo.email / userInfo.userId 或根级回退）。
pub(crate) fn identity_of(body: &Value) -> Option<crate::oauth::Identity> {
    let root = usage_root(body);
    let user_info = root.get("userInfo").or_else(|| root.get("user"));
    let email = user_info
        .and_then(|node| parse::text_in(node, &["email", "userEmail"]))
        .or_else(|| parse::text_in(root, &["email", "userEmail"]));
    let account_id = user_info
        .and_then(|node| parse::text_in(node, &["userId", "user_id", "sub", "id"]))
        .or_else(|| parse::text_in(root, &["userId", "user_id", "sub"]));
    if email.is_none() && account_id.is_none() {
        return None;
    }
    Some(crate::oauth::Identity {
        display_name: email.clone(),
        email,
        plan: None,
        account_id,
    })
}

/// 完整快照。
pub(crate) fn snapshot_from(body: &Value, now: i64) -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: now,
        windows: windows(body, now),
        plan: plan_name(body),
        credits: None,
        error: None,
        gcp_tos: None,
        reset_credits: None,
        reset_credits_expires_at: None,
        reset_credit_kinds: None,
        subscription_expires_at: None,
        action: None,
        money_readings: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 真机抓到的形状（身份与奖励码已打码）。
    const USAGE_LIMITS: &str = include_str!("../../../tests/fixtures/kiro/usage_limits.json");
    /// 读取时刻：试用期的到期时刻（2026-02）已过，奖励额度的到期时刻（2027-12）未到。
    const NOW: i64 = 1_796_557_336;

    fn real() -> Value {
        serde_json::from_str(USAGE_LIMITS).expect("fixture parses")
    }

    /// 在真实形状上改一个字段。
    fn patched(pointer: &str, value: Value) -> Value {
        let mut body = real();
        *body.pointer_mut(pointer).expect("pointer exists") = value;
        body
    }

    #[test]
    fn the_credits_window_carries_its_reset_time_so_the_bar_can_be_paced() {
        let windows = windows(&real(), NOW);
        assert_eq!(windows.len(), 2, "credits and the live bonus; the expired trial is gone");
        let credits = &windows[0];
        assert_eq!(credits.key, "month");
        assert_eq!(credits.label, LABEL_CREDITS);
        assert_eq!(credits.used, Some(0.0));
        assert_eq!(credits.total, Some(997.0));
        assert_eq!(credits.remaining_percent, 100.0, "remaining, not used");
        assert_eq!(
            credits.resets_at,
            Some(1_798_761_600),
            "nextDateReset sits on the breakdown item and arrives as float seconds"
        );
        // 上游没给这一期的起点：不编，匀速线退回按月的名义周期。
        assert_eq!(credits.starts_at, None);
        assert!(
            !credits.expiring,
            "credits reset every month; they do not lapse"
        );
    }

    #[test]
    fn a_live_bonus_is_its_own_window_paced_from_its_redemption() {
        let windows = windows(&real(), NOW);
        let bonus = &windows[1];
        assert_eq!(bonus.key, "bonus");
        assert_eq!(bonus.label, "Trial credits");
        assert_eq!(bonus.used, Some(0.0));
        assert_eq!(bonus.total, Some(500.0));
        assert_eq!(bonus.remaining_percent, 100.0);
        assert_eq!(
            bonus.resets_at,
            Some(1_827_627_514),
            "the bonus expires, it does not reset: expiresAt 1827627514.801 floored"
        );
        assert_eq!(
            bonus.starts_at,
            Some(1_796_091_543),
            "redeemedAt opens the window"
        );
        assert!(
            bonus.expiring,
            "the plate reads the window end as an expiry, never as a reset"
        );
    }

    #[test]
    fn the_expiry_is_copied_from_the_reply_never_counted_from_the_redemption() {
        // 兑换时刻离到期只有两天：窗口就按这两天算，不按「奖励额度一年」推。
        let two_days = 2 * 86_400;
        let short = patched(
            "/usageBreakdownList/0/bonuses/0/redeemedAt",
            json!(1_827_627_514 - two_days),
        );
        let bonus = &windows(&short, NOW)[1];
        assert_eq!(bonus.starts_at, Some(1_827_627_514 - two_days));
        assert_eq!(bonus.resets_at, Some(1_827_627_514));
        // 上游没说兑换时刻：起点留空，不拿到期时刻往前推一年。
        let undated = patched("/usageBreakdownList/0/bonuses/0/redeemedAt", Value::Null);
        assert_eq!(windows(&undated, NOW)[1].starts_at, None);
        // 上游没说到期时刻：没说过期就还在，但没有可读的到期日。
        let undated_expiry = patched("/usageBreakdownList/0/bonuses/0/expiresAt", Value::Null);
        let bonus = &windows(&undated_expiry, NOW)[1];
        assert!(bonus.expiring);
        assert_eq!(bonus.resets_at, None);
    }

    #[test]
    fn the_fixture_keeps_the_root_the_way_the_reply_shapes_it() {
        // 手抄 fixture 时容易把根上的字段抄进别的节点。真实返回的根上是
        // nextDateReset / overageConfiguration，limits 是空数组。
        let root = real();
        assert!(root["limits"].is_array(), "limits is an empty array");
        assert_eq!(root["limits"], json!([]));
        assert_eq!(root["nextDateReset"], json!(1_798_761_600.0));
        assert!(root.get("overageConfiguration").is_some());
    }

    #[test]
    fn an_expired_trial_or_bonus_is_not_a_quota_any_more() {
        // 真实形状：试用期上游说 EXPIRED，到期时刻也早过去了。
        assert!(
            windows(&real(), NOW).iter().all(|window| window.key != "trial"),
            "the expired free trial must not show up as 100% left"
        );
        // 只说过期、到期时刻还没到：同样不算。
        let flagged = patched("/usageBreakdownList/0/bonuses/0/status", json!("EXPIRED"));
        assert_eq!(windows(&flagged, NOW).len(), 1);
        // 没说状态、但到期时刻已过：不算。
        let lapsed = patched("/usageBreakdownList/0/bonuses/0/expiresAt", json!(NOW - 1));
        assert_eq!(windows(&lapsed, NOW).len(), 1);
        // 试用期还活着：到期时刻当重置时刻画出来。
        let live_trial = patched(
            "/usageBreakdownList/0/freeTrialInfo",
            json!({
                "currentUsageWithPrecision": 10.0,
                "usageLimitWithPrecision": 50.0,
                "freeTrialExpiry": 1_827_627_514.801,
                "freeTrialStatus": "ACTIVE"
            }),
        );
        let windows = windows(&live_trial, NOW);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[2].key, "trial");
        assert_eq!(windows[2].label, LABEL_FREE_TRIAL);
        assert_eq!(windows[2].remaining_percent, 80.0);
        assert_eq!(windows[2].resets_at, Some(1_827_627_514));
        assert_eq!(windows[2].starts_at, None, "a trial says when it ends, never when it began");
        assert!(windows[2].expiring, "a trial lapses; it does not start over");
    }

    #[test]
    fn several_bonuses_get_their_own_keys_and_a_fallback_label() {
        let second = json!({
            "currentUsage": 25,
            "usageLimit": 100,
            "expiresAt": 1_827_627_514.0,
            "status": "ACTIVE"
        });
        let first = real()["usageBreakdownList"][0]["bonuses"][0].clone();
        let two = patched("/usageBreakdownList/0/bonuses", json!([first, second]));
        let windows = windows(&two, NOW);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[1].key, "bonus");
        assert_eq!(windows[1].label, "Trial credits");
        assert_eq!(windows[2].key, "bonus-2");
        assert_eq!(windows[2].label, LABEL_BONUS);
        assert_eq!(windows[2].remaining_percent, 75.0);
        assert_eq!(windows[2].starts_at, None, "no redemption time is not a zero");
    }

    #[test]
    fn timestamps_arrive_as_float_or_integer_seconds_or_millis() {
        let node = |value: Value| json!({ "nextDateReset": value });
        assert_eq!(
            timestamp_at(&node(json!(1_798_761_600.0)), &["nextDateReset"]),
            Some(1_798_761_600)
        );
        assert_eq!(
            timestamp_at(&node(json!(1_798_761_600)), &["nextDateReset"]),
            Some(1_798_761_600)
        );
        assert_eq!(
            timestamp_at(&node(json!(1_798_761_600_000_i64)), &["nextDateReset"]),
            Some(1_798_761_600)
        );
        assert_eq!(
            timestamp_at(&node(json!("2027-01-01T00:00:00Z")), &["nextDateReset"]),
            Some(1_798_761_600)
        );
        assert_eq!(timestamp_at(&node(json!(0)), &["nextDateReset"]), None);
        assert_eq!(timestamp_at(&node(json!(null)), &["nextDateReset"]), None);
        assert_eq!(timestamp_at(&json!({}), &["nextDateReset"]), None);
    }

    #[test]
    fn the_reset_time_falls_back_to_the_root_copy() {
        let without_item_reset = patched("/usageBreakdownList/0/nextDateReset", Value::Null);
        let from_root = windows(&without_item_reset, NOW);
        assert_eq!(
            from_root[0].resets_at,
            Some(1_798_761_600),
            "the root nextDateReset says the same thing"
        );
        let mut neither = without_item_reset;
        *neither.pointer_mut("/nextDateReset").expect("root reset time") = Value::Null;
        let undated = windows(&neither, NOW);
        assert_eq!(undated[0].resets_at, None, "nothing to say is None, not an invented date");
    }

    #[test]
    fn a_missing_amount_omits_the_window_instead_of_inventing_a_zero() {
        let only_used = json!({
            "usageBreakdownList": [{ "resourceType": "CREDIT", "currentUsageWithPrecision": 5 }]
        });
        assert!(windows(&only_used, NOW).is_empty());

        let zero_limit = json!({
            "usageBreakdownList": [{
                "resourceType": "CREDIT",
                "currentUsageWithPrecision": 0,
                "usageLimitWithPrecision": 0
            }]
        });
        assert!(windows(&zero_limit, NOW).is_empty(), "a zero allowance is not a window");
    }

    #[test]
    fn an_older_reply_without_a_credit_entry_reads_its_first_priced_item() {
        let older = json!({
            "usageBreakdownList": [{
                "resourceType": "AGENTIC_REQUEST",
                "currentUsage": 20,
                "usageLimit": 50,
                "nextDateReset": 1_798_761_600
            }]
        });
        let windows = windows(&older, NOW);
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].key, "month");
        assert_eq!(windows[0].remaining_percent, 60.0);
        assert_eq!(windows[0].resets_at, Some(1_798_761_600));
    }

    #[test]
    fn the_usage_state_wrapper_is_read_the_same_way() {
        let wrapped = json!({ "kiro.resourceNotifications.usageState": real() });
        assert_eq!(windows(&wrapped, NOW), windows(&real(), NOW));
        assert_eq!(plan_name(&wrapped).as_deref(), Some("KIRO PRO"));
    }

    #[test]
    fn the_plan_name_comes_from_the_subscription_or_the_root() {
        assert_eq!(plan_name(&real()).as_deref(), Some("KIRO PRO"));
        let by_name = json!({ "subscriptionInfo": { "subscriptionName": "Kiro Pro" } });
        assert_eq!(plan_name(&by_name).as_deref(), Some("Kiro Pro"));
        assert_eq!(plan_name(&json!({ "planName": "KIRO PRO+" })).as_deref(), Some("KIRO PRO+"));
        // 条目的显示名是"Credits"这种额度名，不是套餐，不当套餐名用。
        let credit_only = json!({ "usageBreakdownList": [{ "displayName": "Credit" }] });
        assert_eq!(plan_name(&credit_only), None);
    }

    #[test]
    fn the_profile_arn_comes_from_the_usage_reply() {
        assert_eq!(
            profile_arn(&json!({
                "profileArn": "arn:aws:codewhisperer:us-east-1:1:profile/ABC"
            }))
            .as_deref(),
            Some("arn:aws:codewhisperer:us-east-1:1:profile/ABC")
        );
        assert_eq!(
            profile_arn(&json!({
                "kiro.resourceNotifications.usageState": { "arn": "arn:aws:codewhisperer:eu-west-1:1:profile/X" }
            }))
            .as_deref(),
            Some("arn:aws:codewhisperer:eu-west-1:1:profile/X")
        );
        assert_eq!(profile_arn(&json!({})), None);
    }

    #[test]
    fn a_snapshot_carries_the_windows_the_plan_and_the_read_time() {
        let snapshot = snapshot_from(&real(), NOW);
        assert_eq!(snapshot.fetched_at, NOW);
        assert_eq!(snapshot.plan.as_deref(), Some("KIRO PRO"));
        assert_eq!(snapshot.windows.len(), 2);
        assert_eq!(snapshot.credits, None);
        assert_eq!(snapshot.gcp_tos, None);
        assert_eq!(snapshot.reset_credits, None);
    }

    #[test]
    fn identity_is_extracted_from_user_info_with_root_fallback() {
        let nested = json!({
            "userInfo": {
                "email": "kiro@example.com",
                "userId": "kiro-user-1"
            }
        });
        let parsed = identity_of(&nested).expect("nested identity");
        assert_eq!(parsed.email.as_deref(), Some("kiro@example.com"));
        assert_eq!(parsed.display_name.as_deref(), Some("kiro@example.com"));
        assert_eq!(parsed.account_id.as_deref(), Some("kiro-user-1"));

        let root_only = json!({
            "kiro.resourceNotifications.usageState": {
                "email": "wrapped@example.com",
                "userId": "wrapped-user"
            }
        });
        let wrapped = identity_of(&root_only).expect("wrapped identity");
        assert_eq!(wrapped.email.as_deref(), Some("wrapped@example.com"));
        assert_eq!(wrapped.account_id.as_deref(), Some("wrapped-user"));

        assert_eq!(identity_of(&json!({})), None);
    }
}
