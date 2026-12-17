//! WorkBuddy 额度响应解析，纯函数驱动。
//!
//! 真实形状（2026-12-06 真机核对，WorkBuddy 5.12.3）：
//!
//! * `get-user-resource-summary` 的 `data.CreditGroups[]` 一条是一池积分：`Kind`
//!   （`plan_base` / `plan_bonus` / `addon` / `benefit`）、`Name`（「套餐基础积分」…）、
//!   `CycleTotalCapacity` / `CycleRemainCapacity` / `CycleUsedCapacity`（写成字符串的数）。
//!   总量里含已经用完的资源包——`benefit` 的 3804 是 21 份有效的加 10 份用完的签到包——
//!   剩余里不含。`SubscriptionPackageCode` / `SubscriptionPackageName` 点名套餐本身那个
//!   包，`IsPaidUser` 说是不是付费账号。
//! * 资源包接口（`get-user-resource-paid-packages` / `-free-packages`）的 `data.Accounts[]`
//!   一条是一份资源包：`PackageCode`、`Status`（0 有效、3 已用完、2 过期、1 退款）、本期
//!   起止 `CycleStartTime` / `CycleEndTime` 是**北京时间**的 `YYYY-MM-DD HH:MM:SS`（同一行
//!   的毫秒时间戳 `DeductionStartTime` 换成 UTC+8 与它对得上）。
//!
//! 一池是一个窗口：key 是 `Kind`，标签是上游自己的 `Name`，金额取池上的数。时间只有
//! 资源包接口给，而池本身不带资源包代码，所以哪几份资源包属于哪一池按**官方客户端
//! 自己的那张表**来（[`group_codes`]，照抄 `main/account.js` 的
//! `resolveCreditGroupPackageCodes`）；套餐那一池另有汇总点名的 `SubscriptionPackageCode`。
//! 这一池的时间由哪一份资源包定见 [`the_pack`]：按期刷新的池取本期最早结束的那一份
//! （「下次刷新时间」），按份到期的池取还有余额的资源包里最早到期的那一份（「最近到期
//! 时间」——奖励池里几十份签到包各有各的期限，官方给的就是这个）。按份到期的两池记成
//! 到期型窗口（`expiring`）：终点是到期时刻，过了就没了；按期刷新的两池到点重来。总量
//! 为 0 的池（没买过的「购买积分」）不是额度，不画。
//!
//! 订阅到期时刻（`subscription_expires_at`）另算，不跟窗口走：它是汇总点名的套餐包
//! 「付到何时」，取法照官方 `getCurrentPlan` 的 `expireAt`（见 [`paid_until`]）。

use serde_json::Value;

use crate::usage::snapshot::{UsageSnapshot, UsageUnit, UsageWindow};

use super::parse;
use code::*;

/// 官方客户端的资源包代码（`main/account.js` 的产品枚举，前缀都是 `TCACA_code_`）。
mod code {
    pub(super) const FREE: &str = "TCACA_code_001_PqouKr6QWV";
    pub(super) const PRO_MON: &str = "TCACA_code_002_AkiJS3ZHF5";
    pub(super) const PRO_YEAR: &str = "TCACA_code_003_FAnt7lcmRT";
    pub(super) const PRO_MON_PLUS: &str = "TCACA_code_005_maRGyrHhw1";
    pub(super) const GIFT: &str = "TCACA_code_006_DbXS0lrypC";
    pub(super) const ACTIVITY: &str = "TCACA_code_007_nzdH5h4Nl0";
    pub(super) const FREE_MON: &str = "TCACA_code_008_cfWoLwvjU4";
    pub(super) const EXTRA: &str = "TCACA_code_009_0XmEQc2xOf";
    pub(super) const YOUTH: &str = "TCACA_code_023_4xbGhMrE6q";
    pub(super) const ADVANCED: &str = "TCACA_code_026_BaESVICNoi";
    pub(super) const FLAGSHIP: &str = "TCACA_code_027_0FCGVA6vSa";
    pub(super) const BONUS_28: &str = "TCACA_code_028_NtpWi0jzXs";
    pub(super) const BONUS_29: &str = "TCACA_code_029_6wCGEWquYy";
    pub(super) const BONUS_30: &str = "TCACA_code_030_BjSt89qTvr";
    pub(super) const FREE_MON_INTL: &str = "TCACA_code_035_ArVxJcGDsm";
    pub(super) const EXTRA_INTL: &str = "TCACA_code_036_lupO5WgNdG";
    pub(super) const BONUS_INTL: &str = "TCACA_code_037_WxOD3MpI2o";
    pub(super) const EXTRA_38: &str = "TCACA_code_038_OhvqZtiPKr";
    pub(super) const PRO_TRIAL_MON: &str = "TCACA_code_039_KRcQj7wUat";
    pub(super) const PRO_TRIAL_YEAR: &str = "TCACA_code_040_mi9rCYg46x";
    pub(super) const BUDDY_ONE_VIP: &str = "TCACA_code_043_6oIkxT7Z0S";
}

/// 哪些资源包问付费接口、哪些问免费接口（官方的 `fe` / `pe`）。
pub(crate) const PAID_ENDPOINT_CODES: [&str; 10] = [
    PRO_MON,
    PRO_MON_PLUS,
    PRO_YEAR,
    YOUTH,
    ADVANCED,
    FLAGSHIP,
    BUDDY_ONE_VIP,
    EXTRA,
    EXTRA_38,
    EXTRA_INTL,
];
pub(crate) const FREE_ENDPOINT_CODES: [&str; 11] = [
    FREE,
    FREE_MON,
    FREE_MON_INTL,
    GIFT,
    PRO_TRIAL_MON,
    PRO_TRIAL_YEAR,
    ACTIVITY,
    BONUS_28,
    BONUS_INTL,
    BONUS_29,
    BONUS_30,
];

/// 套餐本身那一池：汇总用 `SubscriptionPackageCode` 点名它的资源包。
const KIND_PLAN_BASE: &str = "plan_base";
const KIND_PLAN_BONUS: &str = "plan_bonus";
const KIND_ADDON: &str = "addon";
const KIND_BENEFIT: &str = "benefit";
/// 资源包状态：有效、已用完（官方查资源包要的就是这两种）。
const STATUS_VALID: i64 = 0;
const STATUS_USED_UP: i64 = 3;
/// 资源包上的时间与按天切片的查询范围都是北京时间。
const BEIJING_OFFSET_SECONDS: i32 = 8 * 3600;

const PLAN_BASE_CODES: [&str; 10] = [
    PRO_MON,
    PRO_MON_PLUS,
    PRO_YEAR,
    YOUTH,
    ADVANCED,
    FLAGSHIP,
    BUDDY_ONE_VIP,
    FREE_MON_INTL,
    PRO_TRIAL_MON,
    PRO_TRIAL_YEAR,
];
const PLAN_BONUS_CODES: [&str; 2] = [BONUS_28, BONUS_INTL];
const ADDON_CODES: [&str; 3] = [EXTRA, EXTRA_38, EXTRA_INTL];
const BENEFIT_CODES: [&str; 3] = [ACTIVITY, BONUS_29, BONUS_30];

/// 某一池由哪些资源包组成。付费账号的体验版月包与赠送包算进奖励池，免费账号的
/// 体验版月包就是套餐本身那一池。官方表里没有的池（上游新加的）给不出资源包。
fn group_codes(kind: &str, is_paid: bool) -> Option<Vec<&'static str>> {
    match kind {
        KIND_PLAN_BASE => Some(if is_paid {
            PLAN_BASE_CODES.to_vec()
        } else {
            [PLAN_BASE_CODES.as_slice(), &[FREE_MON]].concat()
        }),
        KIND_PLAN_BONUS => Some(PLAN_BONUS_CODES.to_vec()),
        KIND_ADDON => Some(ADDON_CODES.to_vec()),
        KIND_BENEFIT => Some(if is_paid {
            [BENEFIT_CODES.as_slice(), &[FREE_MON, GIFT]].concat()
        } else {
            BENEFIT_CODES.to_vec()
        }),
        _ => None,
    }
}

/// 一份资源包，只取配时间用得上的那几项。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pack {
    pub code: String,
    pub starts_at: Option<i64>,
    pub ends_at: Option<i64>,
    /// 付到何时：官方 `getCurrentPlan` 给一份资源包的 `expireAt`（见 [`paid_until`]）。
    /// 与本期结束的 `ends_at` 不是一回事：按月刷新的套餐一期 30 天，付到何时是一年。
    pub paid_until: Option<i64>,
    status: Option<i64>,
}

impl Pack {
    /// 还在本期里：有效或刚用完，且本期没结束。过期、退款的不是当前这一期的额度。
    fn current(&self, now: i64) -> bool {
        self.status
            .is_none_or(|status| status == STATUS_VALID || status == STATUS_USED_UP)
            && self.ends_at.is_some_and(|end| end > now)
    }

    /// 还有余额：已用完的资源包没有可到期的东西。
    fn has_balance(&self) -> bool {
        self.status != Some(STATUS_USED_UP)
    }
}

/// 资源包接口回答里的每一份资源包。
pub(crate) fn packs(data: &Value) -> Vec<Pack> {
    array_of(data, &["Accounts"])
        .iter()
        .filter_map(|node| {
            Some(Pack {
                code: parse::text_in(node, &["PackageCode"])?,
                starts_at: cycle_seconds(node.get("CycleStartTime")),
                ends_at: cycle_seconds(node.get("CycleEndTime")),
                paid_until: paid_until(node),
                status: parse::integer(node.get("Status")),
            })
        })
        .collect()
}

/// 一份资源包付到何时，照官方 `getCurrentPlan` 的 `expireAt`：先取 `DeductionEndTime`
/// （真实回答里是毫秒时间戳），没有再退 `ExpiredTime`，再退本期结束的 `CycleEndTime`。
/// 官方按真值退，所以空串（真实回答里 `ExpiredTime` 就是空串）等于没有。
fn paid_until(node: &Value) -> Option<i64> {
    cycle_seconds(node.get("DeductionEndTime"))
        .or_else(|| cycle_seconds(node.get("ExpiredTime")))
        .or_else(|| cycle_seconds(node.get("CycleEndTime")))
}

/// 订阅到期时刻：汇总点名的套餐包（`SubscriptionPackageCode`）付到何时。资源包接口只回
/// 有效与刚用完的包，所以套餐过期之后这里就没有时间了。
fn subscription_expires_at(summary: &Value, packs: &[Pack]) -> Option<i64> {
    let code = parse::text_in(summary, &["SubscriptionPackageCode"])?;
    packs.iter().find(|pack| pack.code == code)?.paid_until
}

/// 一次读取的窗口：`CreditGroups[]` 一池一条，保持上游的顺序。
/// `now` 用来剔除本期已经结束的资源包。
pub(crate) fn windows(summary: &Value, packs: &[Pack], now: i64) -> Vec<UsageWindow> {
    let groups = array_of(summary, &["CreditGroups"]);
    if groups.is_empty() {
        return merged_window(summary).into_iter().collect();
    }
    let subscription_code = parse::text_in(summary, &["SubscriptionPackageCode"]);
    let is_paid = summary.get("IsPaidUser").and_then(Value::as_bool) == Some(true);
    let mut windows: Vec<UsageWindow> = Vec::new();
    for group in groups {
        let Some(window) = group_window(group, packs, subscription_code.as_deref(), is_paid, now)
        else {
            continue;
        };
        windows.push(unique_key(window, &windows));
    }
    windows
}

fn group_window(
    group: &Value,
    packs: &[Pack],
    subscription_code: Option<&str>,
    is_paid: bool,
    now: i64,
) -> Option<UsageWindow> {
    let key = parse::text_in(group, &["Kind"])?;
    let total = parse::number_in(group, &["CycleTotalCapacity"]).filter(|total| *total > 0.0)?;
    let remain = parse::number_in(group, &["CycleRemainCapacity"]);
    let used = parse::number_in(group, &["CycleUsedCapacity"]);
    let remaining = match (remain, used) {
        // 上游自己报了剩余：冻结的额度不在里面，不拿「总量减已用」替它。
        (Some(remain), _) => ((remain.max(0.0) / total) * 100.0).clamp(0.0, 100.0) as f32,
        (None, Some(used)) => parse::remaining_from_amounts(used, total),
        (None, None) => return None,
    };
    let used = used.or_else(|| remain.map(|remain| (total - remain).max(0.0)));
    let pack = the_pack(&key, packs, subscription_code, is_paid, now);
    let resets_at = pack.and_then(|pack| pack.ends_at);
    // 是不是到期型只看池的种类，不看这一刻配没配得上时间：到期了就是没有了。
    let expiring = expires_by_pack(&key);
    Some(UsageWindow {
        // 没有显示名的池拿 Kind 当标签，不留空。
        label: parse::text_in(group, &["Name"]).unwrap_or_else(|| key.clone()),
        key,
        remaining_percent: remaining,
        used,
        total: Some(total),
        unit: UsageUnit::Count,
        resets_at,
        starts_at: pack
            .and_then(|pack| pack.starts_at)
            .filter(|start| resets_at.is_none_or(|reset| *start < reset)),
        expiring,
        disabled: false,
    })
}

/// 这一池的时间由哪一份还在本期里的资源包定。
///
/// * 套餐那一池先认汇总点名的 `SubscriptionPackageCode`（上游明说的联系）：它的本期
///   结束就是「下次刷新时间」。
/// * 其余在官方表里属于这一池的资源包里挑，按池分两种：
///   * 按期刷新的池（套餐、赠送）取**本期最早结束**的那一份，已用完的也算——它到点
///     会刷新；
///   * 按份到期的池（加购包、奖励）取**还有余额的资源包里最早到期**的那一份——已用完
///     的没有余额可到期，不算。官方客户端同此（2026-12-06 真机核对：一份次日到期的
///     已用完签到包没有被当成「最近到期」）。
///
/// 一份都没有，这一池就没有时间。
fn the_pack<'a>(
    kind: &str,
    packs: &'a [Pack],
    subscription_code: Option<&str>,
    is_paid: bool,
    now: i64,
) -> Option<&'a Pack> {
    if kind == KIND_PLAN_BASE
        && let Some(pack) = subscription_code
            .and_then(|code| earliest(packs, std::slice::from_ref(&code), false, now))
    {
        return Some(pack);
    }
    let codes = group_codes(kind, is_paid)?;
    earliest(packs, &codes, expires_by_pack(kind), now)
}

/// 按份到期的池：加购包与奖励积分到期就没了，不会刷新。
fn expires_by_pack(kind: &str) -> bool {
    kind == KIND_ADDON || kind == KIND_BENEFIT
}

/// `codes` 里那些还在本期里的资源包当中本期最早结束的一份；`only_with_balance` 时只看
/// 还有余额的。
fn earliest<'a>(
    packs: &'a [Pack],
    codes: &[&str],
    only_with_balance: bool,
    now: i64,
) -> Option<&'a Pack> {
    packs
        .iter()
        .filter(|pack| {
            pack.current(now)
                && codes.contains(&pack.code.as_str())
                && (!only_with_balance || pack.has_balance())
        })
        .min_by_key(|pack| pack.ends_at)
}

/// key 是界面 testID 的一部分，不能重：同一 `Kind` 出现第二次起带序号。
fn unique_key(mut window: UsageWindow, taken: &[UsageWindow]) -> UsageWindow {
    if taken.iter().any(|other| other.key == window.key) {
        let base = window.key.clone();
        let mut index = 2;
        while taken
            .iter()
            .any(|other| other.key == format!("{base}-{index}"))
        {
            index += 1;
        }
        window.key = format!("{base}-{index}");
    }
    window
}

/// 没有 `CreditGroups` 的老回答：`Packages[]` 并成一条总额度，不分池，也没有时间。
/// 哪一份缺了数就不并：总数里少一包比没有总数更糟。
fn merged_window(summary: &Value) -> Option<UsageWindow> {
    let packages = array_of(summary, &["Packages"]);
    let sum_all = |key: &str| {
        packages.iter().try_fold(0.0, |sum, package| {
            Some(sum + parse::number_in(package, &[key])?)
        })
    };
    let total = sum_all("CycleTotalCapacity").filter(|total| *total > 0.0)?;
    let remain = sum_all("CycleRemainCapacity");
    let used =
        sum_all("CycleUsedCapacity").or_else(|| remain.map(|remain| (total - remain).max(0.0)));
    let remaining = match (remain, used) {
        (Some(remain), _) => ((remain.max(0.0) / total) * 100.0).clamp(0.0, 100.0) as f32,
        (None, Some(used)) => parse::remaining_from_amounts(used, total),
        (None, None) => return None,
    };
    Some(UsageWindow {
        key: "credits".to_string(),
        label: "Credits".to_string(),
        remaining_percent: remaining,
        used,
        total: Some(total),
        unit: UsageUnit::Count,
        resets_at: None,
        starts_at: None,
        expiring: false,
        disabled: false,
    })
}

/// 套餐名：汇总的 `SubscriptionPackageName`（「高级版」）。上游没给就是没有，不编。
pub(crate) fn plan_name(summary: &Value) -> Option<String> {
    parse::text_in(summary, &["SubscriptionPackageName"])
}

/// 完整快照。
pub(crate) fn snapshot_from(summary: &Value, packs: &[Pack], now: i64) -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: now,
        windows: windows(summary, packs, now),
        plan: plan_name(summary),
        credits: None,
        error: None,
        gcp_tos: None,
        reset_credits: None,
        reset_credits_expires_at: None,
        reset_credit_kinds: None,
        subscription_expires_at: subscription_expires_at(summary, packs),
        action: None,
        money_readings: Vec::new(),
    }
}

/// 免费资源包接口按天切片的查询范围：`now` 在北京时间里那一天的起止（官方
/// `buildSlicePeriodRange` 取的是本机时区的当天；这里的服务端时间是北京时间）。
pub(crate) fn slice_period(now: i64) -> (String, String) {
    let today = beijing(now).date_naive().format("%Y-%m-%d").to_string();
    (format!("{today} 00:00:00"), format!("{today} 23:59:59"))
}

fn beijing(unix_seconds: i64) -> chrono::DateTime<chrono::FixedOffset> {
    chrono::DateTime::from_timestamp(unix_seconds, 0)
        .unwrap_or_default()
        .with_timezone(&beijing_offset())
}

#[expect(clippy::expect_used, reason = "`BEIJING_OFFSET_SECONDS` is a constant well inside the ±24 h range `east_opt` accepts, so the `None` arm cannot run")]
fn beijing_offset() -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(BEIJING_OFFSET_SECONDS).expect("eight hours is a valid offset")
}

/// 本期起止：北京时间的 `YYYY-MM-DD HH:MM:SS`；也认毫秒时间戳与 RFC 3339
/// （官方 `parseBillingTime` 同样两样都收）。
fn cycle_seconds(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    value
        .as_str()
        .and_then(beijing_seconds)
        .or_else(|| parse::epoch_seconds(Some(value)))
}

fn beijing_seconds(text: &str) -> Option<i64> {
    let naive = chrono::NaiveDateTime::parse_from_str(text.trim(), "%Y-%m-%d %H:%M:%S").ok()?;
    let wall_clock = naive.and_local_timezone(beijing_offset()).single()?;
    Some(wall_clock.timestamp())
}

fn array_of<'a>(node: &'a Value, keys: &[&str]) -> &'a [Value] {
    keys.iter()
        .find_map(|key| node.get(*key))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 真机抓到的一份付费账号回答（身份无关：包代码是官方的产品代码）。
    const SUMMARY: &str = include_str!("../../../tests/fixtures/workbuddy/resource_summary.json");
    const PAID_PACKAGES: &str =
        include_str!("../../../tests/fixtures/workbuddy/paid_packages.json");
    /// 真实回答有 33 份资源包，这里留了 4 份：用完的签到包、有效的签到包、版本赠送包、
    /// 一年期的补偿包。
    const FREE_PACKAGES: &str =
        include_str!("../../../tests/fixtures/workbuddy/free_packages.json");
    /// 抓取当天：2026-12-06 20:00（北京时间），套餐本期（11-16 → 12-16）的中间。
    const NOW: i64 = 1_796_558_400;
    const CYCLE_START: i64 = 1_794_806_479;
    const CYCLE_END: i64 = 1_797_398_478;
    /// 奖励池里还有余额的签到包的本期：2026-11-17 00:00:43 → 2026-12-17 00:00:42（北京时间）。
    const DAY_PACK_START: i64 = 1_794_844_843;
    const DAY_PACK_END: i64 = 1_797_436_842;

    fn data_of(fixture: &str) -> Value {
        serde_json::from_str::<Value>(fixture).expect("fixture parses")["data"].clone()
    }

    fn real_packs() -> Vec<Pack> {
        let mut all = packs(&data_of(PAID_PACKAGES));
        all.extend(packs(&data_of(FREE_PACKAGES)));
        all
    }

    fn close(actual: f32, expected: f64) -> bool {
        (f64::from(actual) - expected).abs() < 0.001
    }

    #[test]
    fn every_pool_is_a_window_named_by_the_upstream_and_zero_pools_are_skipped() {
        let windows = windows(&data_of(SUMMARY), &real_packs(), NOW);
        let keys: Vec<&str> = windows.iter().map(|window| window.key.as_str()).collect();
        assert_eq!(
            keys,
            ["plan_base", "plan_bonus", "benefit"],
            "upstream order; addon has no allowance"
        );
        assert_eq!(windows[0].label, "套餐基础积分");
        assert_eq!(windows[1].label, "套餐赠送积分");
        assert_eq!(windows[2].label, "平台奖励积分");

        assert_eq!(windows[0].total, Some(4000.0));
        assert_eq!(windows[0].used, Some(525.55999978));
        assert!(
            close(windows[0].remaining_percent, 86.861),
            "{}",
            windows[0].remaining_percent
        );
        assert!(close(windows[1].remaining_percent, 100.0));
        // 奖励池的总量含已用完的签到包，剩余不含：73.7% 是 2804 / 3804。
        assert_eq!(windows[2].total, Some(3804.0));
        assert_eq!(windows[2].used, Some(1000.0));
        assert!(close(windows[2].remaining_percent, 2804.0 / 3804.0 * 100.0));
        assert!(windows.iter().all(|window| window.unit == UsageUnit::Count));
    }

    #[test]
    fn a_refreshing_pool_is_dated_by_its_soonest_reset_and_an_expiring_one_by_its_soonest_expiry() {
        let windows = windows(&data_of(SUMMARY), &real_packs(), NOW);
        // 套餐池：汇总点名的那份资源包，本期起止是北京时间。
        assert_eq!(windows[0].starts_at, Some(CYCLE_START));
        assert_eq!(windows[0].resets_at, Some(CYCLE_END));
        assert_eq!(CYCLE_END - CYCLE_START, 30 * 86_400 - 1, "a 30-day cycle");
        // 赠送池：官方表里属于它的版本赠送包，与套餐同一个周期。
        assert_eq!(windows[1].starts_at, Some(CYCLE_START));
        assert_eq!(windows[1].resets_at, Some(CYCLE_END));
        // 奖励池：还有余额的签到包里最早到期的那一份，就是官方的「最近到期时间」。池里
        // 另有一份次日到期、此刻还没过期的已用完签到包（夹具第一份）：没有余额可到期，
        // 不算——2026-12-06 真机截图里官方显示的正是 12-17 这一份。
        assert_eq!(windows[2].starts_at, Some(DAY_PACK_START));
        assert_eq!(windows[2].resets_at, Some(DAY_PACK_END));
        // 到点是刷新还是作废，跟着池的种类走：界面据此把牌读成倒计时或到期日。
        assert!(!windows[0].expiring && !windows[1].expiring);
        assert!(windows[2].expiring);
    }

    #[test]
    fn without_the_packs_the_windows_stand_without_dates() {
        let bare = windows(&data_of(SUMMARY), &[], NOW);
        assert_eq!(
            bare.len(),
            3,
            "the amounts never depended on the second call"
        );
        assert!(
            bare.iter()
                .all(|window| window.resets_at.is_none() && window.starts_at.is_none())
        );
        assert!(bare[2].expiring, "the kind alone decides");
    }

    #[test]
    fn the_plan_pack_is_recognised_by_its_code_even_if_the_table_would_miss_it() {
        // 汇总点名的套餐包不在官方表里（上游新加的套餐）：套餐池仍按代码认得它；
        // 别的池只认官方表，表里没有就不给时间。
        let summary = json!({
            "SubscriptionPackageCode": "TCACA_code_777_brandNewPlan",
            "IsPaidUser": true,
            "CreditGroups": [
                { "Kind": "plan_base", "Name": "套餐基础积分", "CycleTotalCapacity": "1", "CycleRemainCapacity": "1" },
                { "Kind": "new_kind", "Name": "新池", "CycleTotalCapacity": "5", "CycleRemainCapacity": "5" }
            ]
        });
        let new_pack = Pack {
            code: "TCACA_code_777_brandNewPlan".to_string(),
            starts_at: Some(CYCLE_START),
            ends_at: Some(CYCLE_END),
            paid_until: None,
            status: Some(0),
        };
        let same_code_other_kind = Pack {
            code: "TCACA_code_777_anotherOne".to_string(),
            starts_at: Some(CYCLE_START),
            ends_at: Some(CYCLE_END),
            paid_until: None,
            status: Some(0),
        };
        let seen = windows(&summary, &[new_pack, same_code_other_kind], NOW);
        assert_eq!(
            seen[0].resets_at,
            Some(CYCLE_END),
            "the code names the pack"
        );
        assert_eq!(
            seen[1].resets_at, None,
            "a kind outside the table has no packs to date it"
        );
    }

    #[test]
    fn a_free_accounts_trial_month_pack_is_the_plan_and_never_also_a_benefit() {
        // 官方表：免费账号的体验版月包（008）属于套餐池，付费账号的属于奖励池。
        let trial = Pack {
            code: FREE_MON.to_string(),
            starts_at: Some(NOW - 86_400),
            ends_at: Some(NOW + 30 * 86_400),
            paid_until: None,
            status: Some(0),
        };
        let groups = |is_paid: bool| {
            json!({
                "IsPaidUser": is_paid,
                "CreditGroups": [
                    { "Kind": "plan_base", "Name": "体验版", "CycleTotalCapacity": "500", "CycleRemainCapacity": "500" },
                    { "Kind": "benefit", "Name": "奖励", "CycleTotalCapacity": "500", "CycleRemainCapacity": "500" }
                ]
            })
        };
        let free = windows(&groups(false), std::slice::from_ref(&trial), NOW);
        assert_eq!(
            free[0].resets_at,
            Some(trial.ends_at.expect("end")),
            "the free plan's own pack"
        );
        assert_eq!(free[1].resets_at, None, "not a benefit for a free account");
        let paid = windows(&groups(true), std::slice::from_ref(&trial), NOW);
        assert_eq!(paid[0].resets_at, None, "not the plan for a paid account");
        assert_eq!(paid[1].resets_at, Some(trial.ends_at.expect("end")));
    }

    #[test]
    fn packs_that_are_expired_refunded_or_over_are_not_the_current_cycle() {
        let summary = data_of(SUMMARY);
        let base = real_packs().remove(0);
        let cycle = |status: i64, ends_at: i64| Pack {
            status: Some(status),
            ends_at: Some(ends_at),
            ..base.clone()
        };
        let dated = |pack| windows(&summary, std::slice::from_ref(&pack), NOW)[0].resets_at;
        assert_eq!(dated(cycle(0, CYCLE_END)), Some(CYCLE_END));
        // 刚用完的也在本期里：额度见底的那一池最需要知道还有几天重置。
        assert_eq!(dated(cycle(3, CYCLE_END)), Some(CYCLE_END));
        assert_eq!(dated(cycle(2, CYCLE_END)), None, "expired");
        assert_eq!(dated(cycle(1, CYCLE_END)), None, "refunded");
        assert_eq!(dated(cycle(0, NOW)), None, "the cycle is over");
    }

    #[test]
    fn an_expiring_pool_is_dated_by_the_soonest_pack_that_still_has_a_balance() {
        let summary = json!({
            "IsPaidUser": true,
            "CreditGroups": [{ "Kind": "addon", "Name": "购买积分", "CycleTotalCapacity": "300", "CycleRemainCapacity": "200" }]
        });
        let pack = |code: &'static str, status: i64, ends_at: i64| Pack {
            code: code.to_string(),
            starts_at: Some(CYCLE_START),
            ends_at: Some(ends_at),
            paid_until: None,
            status: Some(status),
        };
        let soonest = CYCLE_END - 86_400;
        let later = CYCLE_END + 86_400;
        // 两份都有余额：先到期的那一份。
        let two = [pack(EXTRA, 0, soonest), pack(EXTRA_38, 0, later)];
        let seen = windows(&summary, &two, NOW);
        assert_eq!(
            (seen[0].starts_at, seen[0].resets_at),
            (Some(CYCLE_START), Some(soonest))
        );
        // 先到期的那份已经用完：没有余额可到期，轮到下一份。
        let used_up = [pack(EXTRA, 3, soonest), pack(EXTRA_38, 0, later)];
        assert_eq!(windows(&summary, &used_up, NOW)[0].resets_at, Some(later));
        // 池里只剩用完的：没有可到期的东西，也就没有时间。
        let exhausted = [pack(EXTRA, 3, soonest), pack(EXTRA_38, 3, later)];
        assert_eq!(windows(&summary, &exhausted, NOW)[0].resets_at, None);
        // 没配上时间也还是到期型：它不会到点重来。
        assert!(windows(&summary, &exhausted, NOW)[0].expiring);
    }

    #[test]
    fn a_refreshing_pool_takes_the_soonest_reset_even_of_a_used_up_pack() {
        let summary = json!({
            "IsPaidUser": true,
            "CreditGroups": [{ "Kind": "plan_bonus", "Name": "套餐赠送积分", "CycleTotalCapacity": "600", "CycleRemainCapacity": "500" }]
        });
        let pack = |code: &'static str, status: i64, ends_at: i64| Pack {
            code: code.to_string(),
            starts_at: Some(CYCLE_START),
            ends_at: Some(ends_at),
            paid_until: None,
            status: Some(status),
        };
        let sooner = CYCLE_END - 86_400;
        let packs = [pack(BONUS_28, 0, CYCLE_END), pack(BONUS_INTL, 3, sooner)];
        // 已用完的那份到点会刷新：它的本期结束就是这一池的「下次刷新时间」。
        assert_eq!(windows(&summary, &packs, NOW)[0].resets_at, Some(sooner));
        // 过了那一刻它就不再是本期的，换成另一份。
        assert_eq!(
            windows(&summary, &packs, sooner + 1)[0].resets_at,
            Some(CYCLE_END)
        );
    }

    #[test]
    fn a_missing_remain_falls_back_to_used_and_a_missing_used_to_the_difference() {
        let groups = |remain: Value, used: Value| {
            json!({ "CreditGroups": [{
                "Kind": "plan_base",
                "Name": "套餐基础积分",
                "CycleTotalCapacity": "400",
                "CycleRemainCapacity": remain,
                "CycleUsedCapacity": used
            }] })
        };
        let window = |summary: &Value| windows(summary, &[], NOW)[0].clone();
        let no_remain = window(&groups(Value::Null, json!("100")));
        assert!(close(no_remain.remaining_percent, 75.0));
        assert_eq!(
            (no_remain.used, no_remain.total),
            (Some(100.0), Some(400.0))
        );
        let no_used = window(&groups(json!("300"), Value::Null));
        assert!(close(no_used.remaining_percent, 75.0));
        assert_eq!(no_used.used, Some(100.0), "used is the difference");
        assert!(windows(&groups(Value::Null, Value::Null), &[], NOW).is_empty());
    }

    #[test]
    fn a_zero_or_amountless_pool_is_not_a_quota() {
        let windows = windows(
            &json!({ "CreditGroups": [
                { "Kind": "addon", "Name": "购买积分", "CycleTotalCapacity": "0", "CycleRemainCapacity": "0" },
                { "Kind": "odd", "Name": "没有数字", "CycleRemainCapacity": "5" },
                { "Name": "没有 Kind", "CycleTotalCapacity": "5", "CycleRemainCapacity": "5" }
            ] }),
            &[],
            NOW,
        );
        assert!(
            windows.is_empty(),
            "a zero allowance or a nameless pool is not a window"
        );
    }

    #[test]
    fn a_kind_seen_twice_gets_a_numbered_key_and_an_unknown_kind_still_shows() {
        let seen = windows(
            &json!({ "CreditGroups": [
                { "Kind": "bonus", "Name": "签到包", "CycleTotalCapacity": "100", "CycleRemainCapacity": "100" },
                { "Kind": "bonus", "Name": "补偿包", "CycleTotalCapacity": "804", "CycleRemainCapacity": "804" },
                { "Kind": "new_kind", "Name": "新池", "CycleTotalCapacity": "10", "CycleRemainCapacity": "4" }
            ] }),
            &[],
            NOW,
        );
        let keys: Vec<&str> = seen.iter().map(|window| window.key.as_str()).collect();
        assert_eq!(keys, ["bonus", "bonus-2", "new_kind"]);
        assert_eq!(seen[2].label, "新池");
        assert!(close(seen[2].remaining_percent, 40.0));
        // 没有显示名的池拿 Kind 当标签，不留空。
        let nameless = windows(
            &json!({ "CreditGroups": [{ "Kind": "x", "CycleTotalCapacity": 1, "CycleRemainCapacity": 1 }] }),
            &[],
            NOW,
        );
        assert_eq!(nameless[0].label, "x");
    }

    #[test]
    fn an_older_reply_without_credit_groups_reads_one_merged_credits_window() {
        let mut older = data_of(SUMMARY);
        older
            .as_object_mut()
            .expect("object")
            .remove("CreditGroups");
        let merged = windows(&older, &real_packs(), NOW);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].key, "credits");
        assert_eq!(merged[0].label, "Credits");
        assert_eq!(merged[0].total, Some(12_804.0), "3804 + 4000 + 5000");
        assert!(
            (merged[0].used.expect("used") - 1_525.55999978).abs() < 1e-6,
            "{}",
            merged[0].used.expect("used")
        );
        assert!(close(
            merged[0].remaining_percent,
            11_278.44000022 / 12_804.0 * 100.0
        ));
        assert_eq!((merged[0].resets_at, merged[0].starts_at), (None, None));
        assert!(windows(&json!({ "Packages": [] }), &[], NOW).is_empty());
        assert!(windows(&json!({}), &[], NOW).is_empty());
    }

    #[test]
    fn packs_read_the_real_shape_and_cycle_times_are_beijing_time() {
        let pack = real_packs().remove(0);
        assert_eq!(pack.code, ADVANCED);
        assert_eq!(pack.starts_at, Some(CYCLE_START));
        assert_eq!(pack.ends_at, Some(CYCLE_END));
        assert_eq!(pack.status, Some(0));

        // 同一行的 DeductionStartTime 是 2026-10-16 05:21:19 UTC：周期字符串的钟点
        // 与它差整整 8 小时，所以字符串是北京时间，不是 UTC，也不是本机时区。
        assert_eq!(
            beijing_seconds("2026-10-16 13:21:19"),
            Some(1_792_128_079),
            "13:21:19 in Beijing is 05:21:19 UTC"
        );
        assert_eq!(
            cycle_seconds(Some(&json!(1_794_806_479_000_i64))),
            Some(CYCLE_START)
        );
        assert_eq!(
            cycle_seconds(Some(&json!("2026-11-16T05:21:19Z"))),
            Some(CYCLE_START)
        );
        assert_eq!(cycle_seconds(Some(&json!(""))), None);
        assert_eq!(cycle_seconds(Some(&json!("2026-13-40 99:99:99"))), None);
    }

    #[test]
    fn a_pack_without_a_code_is_no_pack() {
        assert!(
            packs(&json!({ "Accounts": [{ "Status": 0, "CycleEndTime": "2026-12-16 13:21:18" }] }))
                .is_empty()
        );
        assert!(packs(&json!({})).is_empty());
    }

    #[test]
    fn the_official_tables_agree_with_the_official_client() {
        // 两张接口表合起来是官方产品枚举的全部 21 个代码，互不重叠。
        let mut all: Vec<&str> = PAID_ENDPOINT_CODES
            .iter()
            .chain(FREE_ENDPOINT_CODES.iter())
            .copied()
            .collect();
        all.sort_unstable();
        assert_eq!(all.len(), 21);
        assert_eq!(
            all.iter().collect::<std::collections::HashSet<_>>().len(),
            21,
            "a code is asked on exactly one endpoint"
        );
        // 套餐池按官方的 U；`free`（001）不属于任何池。
        let mut grouped: Vec<&str> = PLAN_BASE_CODES
            .iter()
            .chain(PLAN_BONUS_CODES.iter())
            .chain(ADDON_CODES.iter())
            .chain(BENEFIT_CODES.iter())
            .chain([FREE_MON, GIFT].iter())
            .copied()
            .collect();
        grouped.sort_unstable();
        let without_free: Vec<&str> = all.iter().copied().filter(|code| *code != FREE).collect();
        assert_eq!(grouped, without_free);
        assert_eq!(
            group_codes(KIND_PLAN_BASE, false),
            Some([PLAN_BASE_CODES.as_slice(), &[FREE_MON]].concat())
        );
        assert_eq!(
            group_codes(KIND_PLAN_BASE, true),
            Some(PLAN_BASE_CODES.to_vec())
        );
        assert_eq!(
            group_codes(KIND_PLAN_BONUS, false),
            Some(PLAN_BONUS_CODES.to_vec())
        );
        assert_eq!(group_codes("addon", true), Some(ADDON_CODES.to_vec()));
        assert_eq!(
            group_codes("benefit", true),
            Some([BENEFIT_CODES.as_slice(), &[FREE_MON, GIFT]].concat())
        );
        assert_eq!(group_codes("benefit", false), Some(BENEFIT_CODES.to_vec()));
        assert_eq!(group_codes("new_kind", true), None);
    }

    #[test]
    fn the_slice_period_is_the_beijing_day_of_the_read() {
        // 2026-12-06 20:00 北京时间。
        assert_eq!(
            slice_period(NOW),
            (
                "2026-12-06 00:00:00".to_string(),
                "2026-12-06 23:59:59".to_string()
            )
        );
        // 2026-12-06 23:30 UTC 已经是北京的 12-07 07:30。
        let late = beijing_seconds("2026-12-07 07:30:00").expect("time");
        assert_eq!(slice_period(late).0, "2026-12-07 00:00:00");
    }

    #[test]
    fn the_plan_is_the_subscription_package_name() {
        assert_eq!(plan_name(&data_of(SUMMARY)).as_deref(), Some("高级版"));
        assert_eq!(plan_name(&json!({ "SubscriptionPackageName": " " })), None);
        assert_eq!(
            plan_name(&json!({ "IsPaidUser": true })),
            None,
            "nothing invented from a flag"
        );
    }

    /// 订阅到期日是套餐包「付到何时」，照官方 `getCurrentPlan`：先取 `DeductionEndTime`，
    /// 没有再退 `ExpiredTime`，再退本期结束。真实回答里套餐包的 `DeductionEndTime` 是
    /// 1823664078000 = 2027-10-16 13:21:18（北京时间）：2026-10-16 买的一年，本期
    /// （11-16 → 12-16）之后还剩 10 个周期，与回答里的 `RemainCycles: 10` 对得上。
    #[test]
    fn the_subscription_ends_where_the_plan_pack_is_paid_until() {
        let snapshot = snapshot_from(&data_of(SUMMARY), &real_packs(), NOW);
        assert_eq!(snapshot.subscription_expires_at, Some(1_823_664_078));
        assert_eq!(
            snapshot.windows[0].resets_at,
            Some(CYCLE_END),
            "the cycle's end stays the window's reset; it is not the plan's end"
        );

        // 官方的退法。
        let pack = |fields: Value| {
            let mut node = json!({ "PackageCode": ADVANCED, "CycleEndTime": "2026-12-16 13:21:18" });
            for (key, value) in fields.as_object().expect("an object") {
                node.as_object_mut()
                    .expect("an object")
                    .insert(key.clone(), value.clone());
            }
            packs(&json!({ "Accounts": [node] })).remove(0).paid_until
        };
        assert_eq!(
            pack(json!({ "DeductionEndTime": 1_823_664_078_000_i64, "ExpiredTime": "2027-01-01 00:00:00" })),
            Some(1_823_664_078),
            "DeductionEndTime first"
        );
        assert_eq!(
            pack(json!({ "ExpiredTime": "2027-01-01 00:00:00" })),
            Some(beijing_seconds("2027-01-01 00:00:00").expect("a date")),
            "then ExpiredTime"
        );
        assert_eq!(
            pack(json!({ "ExpiredTime": "" })),
            Some(CYCLE_END),
            "an empty ExpiredTime is nothing: the cycle's end dates it"
        );
        assert_eq!(pack(json!({})), Some(CYCLE_END));

        // 汇总没点名套餐包，或点名的那份不在回答里：没有到期日，不拿别的包顶。
        assert_eq!(
            subscription_expires_at(
                &json!({ "SubscriptionPackageCode": "TCACA_code_777_missing" }),
                &real_packs()
            ),
            None
        );
        assert_eq!(subscription_expires_at(&json!({}), &real_packs()), None);
    }

    #[test]
    fn a_snapshot_carries_the_windows_the_plan_and_the_read_time() {
        let snapshot = snapshot_from(&data_of(SUMMARY), &real_packs(), NOW);
        assert_eq!(snapshot.fetched_at, NOW);
        assert_eq!(snapshot.plan.as_deref(), Some("高级版"));
        assert_eq!(snapshot.windows.len(), 3);
        assert_eq!(
            snapshot.credits, None,
            "the pools are the windows; their sum is not a second row"
        );
        assert_eq!(snapshot.error, None);
        assert_eq!(snapshot.reset_credits, None);
    }
}
