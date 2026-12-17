//! Qoder CN（`/sash/api/v2/me/usage`）响应解析，纯函数。
//!
//! 形状按官方 CLI（`@qodercn-ai/qoderclicn` 1.1.106）内置的解析器核对（外层信封的校验器
//! `k6s` / `QBr`，各积分池的归一函数 `D6s` / `Lsd` / `Hsd` / `Jsd`），并与 magpie 插件的
//! 读法比对一致；2026-12-06 起另有一个真实账号（Pro）的回答原样钉在 fixture 里。外层是
//! `{displayMode, qoderUsage | enterpriseUsage}`：
//!
//! * `displayMode: "qoder"`：`qoderUsage` 里 `userId` 是账号 id，`userType` 是套餐代号
//!   （读作档位名：`personal_standard` → `Free`、`personal_professional` → `Pro`），
//!   `expiresAt` 是套餐到期时刻（0 = 没有；真实线路写的是毫秒），同时记在快照的
//!   `subscription_expires_at` 上（卡片左下角的到期日读它）。下面几个
//!   积分池依次消耗：`userQuota` 套餐积分、`addOnQuota` 加购积分、`orgResourcePackage`
//!   团队共享（上限写作 `cap`）。每个池给 `total` / `used` / `remaining`，另带 0..1 的已用
//!   比例 `percentage`；缺的按官方口径补：`used` 缺省是 0。`dedicatedResourcePackages[]`
//!   是专属积分包，各有自己的 `expiresAt`，只对特定模型或 agent 先耗，用完不影响别的。
//! * `displayMode: "enterprise"`：企业账号的用量在自己的页面上看，这里只有套餐。
//!
//! 键名 camelCase 与 snake_case 两套都认，顺序同官方解析器；真实线路是 camelCase。
//!
//! 套餐积分随套餐到期刷新，所以那一条带 `resets_at`；上游不说周期的起点，匀速线不画。
//! 上游另给一个合计比例 `totalUsagePercentage`（连专属包一起算），它是派生值，不当窗口。

use serde_json::Value;

use crate::oauth::Identity;
use crate::usage::snapshot::{UsageSnapshot, UsageUnit, UsageWindow};

use super::parse;

/// 套餐积分窗口的 key（随套餐到期刷新的那一条）。
pub(crate) const PLAN_WINDOW_KEY: &str = "credits";
/// 加购积分窗口的 key。
pub(crate) const ADDON_WINDOW_KEY: &str = "addon";
/// 团队共享积分窗口的 key。
pub(crate) const SHARED_WINDOW_KEY: &str = "shared";
/// 专属积分包窗口的 key：第一个是它，多包依次 `dedicated-2` …。
pub(crate) const DEDICATED_WINDOW_KEY: &str = "dedicated";

const FREE_PLAN: &str = "Free";
const PRO_PLAN: &str = "Pro";
/// 套餐代号 → 徽标上的名字。用量信封只给代号（`userType`），名字在官方「套餐」接口
/// （`/api/v2/user/plan`）的 `plan_tier_name` 里：真实账号实测 `personal_professional` 是
/// `Pro`，官方 CLI 的界面显示的就是它。试用（`personal_professional_trial`）是同一档的
/// 试用期；免费版的 `Free` 是官方与插件共同的叫法。
const PLAN_NAMES: &[(&str, &str)] = &[
    ("personal_standard", FREE_PLAN),
    ("personal_professional", PRO_PLAN),
    ("personal_professional_trial", PRO_PLAN),
];
/// 个人版代号的命名空间：前缀之后就是档位名（`personal_ultimate`）。
const PERSONAL_PLAN_PREFIX: &str = "personal_";
const ENTERPRISE_PLAN: &str = "Enterprise";

/// The usage envelope into a snapshot. `None` when the reply is not a usage
/// envelope at all: no `displayMode`, an unknown one, or a `qoder` one without
/// its `qoderUsage`.
pub(crate) fn snapshot_from(body: &Value, now: i64) -> Option<UsageSnapshot> {
    let mut snapshot = UsageSnapshot {
        fetched_at: now,
        ..UsageSnapshot::default()
    };
    match body.get("displayMode").and_then(Value::as_str)? {
        "enterprise" => snapshot.plan = Some(ENTERPRISE_PLAN.to_string()),
        "qoder" => {
            let usage = object(field(body, &["qoderUsage"]))?;
            snapshot.plan = plan_of(usage);
            snapshot.windows = windows_of(usage, now);
            snapshot.subscription_expires_at = plan_expires_at(usage);
        }
        _ => return None,
    }
    Some(snapshot)
}

/// The account a usage envelope names (`qoderUsage.userId`), for a record that
/// has no account id yet.
pub(crate) fn identity_of(body: &Value) -> Option<Identity> {
    let usage = object(field(body, &["qoderUsage"]))?;
    Some(Identity {
        account_id: Some(parse::text_in(usage, &["user_id", "userId"])?),
        ..Identity::default()
    })
}

fn plan_of(usage: &Value) -> Option<String> {
    let code = parse::text_in(usage, &["user_type", "userType"])?;
    Some(
        PLAN_NAMES
            .iter()
            .find(|(known, _)| *known == code)
            .map_or_else(|| readable_plan_code(&code), |(_, name)| (*name).to_string()),
    )
}

/// 表里没有的代号：去掉个人版前缀，按分隔符切开、每段首字母大写
/// （`personal_ultimate` → `Ultimate`、`team_pro` → `Team Pro`）。徽标要的是人话，不是
/// 下划线代号；切完什么都不剩的，原样交回。
fn readable_plan_code(code: &str) -> String {
    let words: Vec<String> = code
        .strip_prefix(PERSONAL_PLAN_PREFIX)
        .unwrap_or(code)
        .split(['_', '-'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            match letters.next() {
                Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        code.to_string()
    } else {
        words.join(" ")
    }
}

/// 套餐到期时刻：`qoderUsage.expiresAt`（真实线路写的是毫秒；0 是没有期限，免费版就是
/// 这样）。官方「套餐」接口（`/api/v2/user/plan`）的 `end_date` 是同一个值（2026-12-07
/// 真机核对），所以不必为它另发请求。
fn plan_expires_at(usage: &Value) -> Option<i64> {
    parse::epoch_seconds(field(usage, &["expires_at", "expiresAt"]))
}

/// The credit windows of a `qoderUsage` node, in the order they are spent.
pub(crate) fn windows_of(usage: &Value, now: i64) -> Vec<UsageWindow> {
    let plan_resets_at = plan_expires_at(usage);
    let plan = Pool::read(field(usage, &["user_quota", "userQuota"]));
    let add_on = Pool::read(field(usage, &["add_on_quota", "addOnQuota"]));
    let shared = Pool::read(field(
        usage,
        &[
            "org_resource_package",
            "orgResourcePackage",
            "shared_quota",
            "sharedQuota",
        ],
    ));

    let mut windows = Vec::new();
    if let Some(window) = pool_window(plan.as_ref(), PLAN_WINDOW_KEY, "Credits") {
        windows.push(UsageWindow {
            resets_at: plan_resets_at,
            ..window
        });
    }
    if let Some(window) = pool_window(add_on.as_ref(), ADDON_WINDOW_KEY, "Add-on credits") {
        windows.push(window);
    }
    if let Some(window) = pool_window(shared.as_ref(), SHARED_WINDOW_KEY, "Shared credits") {
        windows.push(window);
    }
    // 免费账号：几个池都是 0。官方客户端把套餐池画成 0/0 并当作没额度了，这里照画，
    // 免得卡片上什么都没有。
    let spent_in_turn = [&plan, &add_on, &shared];
    if windows.is_empty()
        && spent_in_turn
            .into_iter()
            .any(|pool| pool.as_ref().is_some_and(Pool::is_empty))
    {
        windows.push(UsageWindow {
            key: PLAN_WINDOW_KEY.to_string(),
            label: "Credits".to_string(),
            remaining_percent: 0.0,
            used: Some(0.0),
            total: Some(0.0),
            unit: UsageUnit::Count,
            resets_at: plan_resets_at,
            starts_at: None,
            expiring: false,
            disabled: false,
        });
    }
    windows.extend(dedicated_windows(
        field(
            usage,
            &["dedicated_resource_packages", "dedicatedResourcePackages"],
        ),
        now,
    ));
    windows
}

/// 一个积分池，按官方口径归一：上限取 `cap` 再 `total`，已用取 `used`；缺省（或写作
/// `null`）都是 0。写了一个数却不是可用的数（负数、不是数字）的节点不是积分池。
struct Pool {
    total: f64,
    used: f64,
}

impl Pool {
    fn read(node: Option<&Value>) -> Option<Self> {
        let node = object(node)?;
        Some(Self {
            total: amount(node, &["cap", "total"])?,
            used: amount(node, &["used"])?,
        })
    }

    fn is_empty(&self) -> bool {
        self.total == 0.0
    }
}

/// A pool's amount under the first of the keys that is present: 0 when it is
/// absent (the official default), `None` when it is there but is not a
/// finite, non-negative number (then the node is not a pool).
fn amount(node: &Value, keys: &[&str]) -> Option<f64> {
    field(node, keys).map_or(Some(0.0), |value| {
        parse::number(Some(value)).filter(|amount| *amount >= 0.0)
    })
}

fn pool_window(pool: Option<&Pool>, key: &str, label: &str) -> Option<UsageWindow> {
    let pool = pool?;
    if pool.total <= 0.0 {
        return None;
    }
    Some(UsageWindow {
        key: key.to_string(),
        label: label.to_string(),
        remaining_percent: parse::remaining_from_amounts(pool.used, pool.total),
        used: Some(pool.used),
        total: Some(pool.total),
        unit: UsageUnit::Count,
        resets_at: None,
        starts_at: None,
        expiring: false,
        disabled: false,
    })
}

/// The dedicated packages, each its own window. A package whose expiry has
/// passed holds no quota any more, so it is not drawn. They are grants that
/// expire rather than allowances that renew: the window is `expiring`, and its
/// end is the package's own expiry.
fn dedicated_windows(packages: Option<&Value>, now: i64) -> Vec<UsageWindow> {
    let mut windows = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for item in packages.and_then(Value::as_array).into_iter().flatten() {
        let Some(item) = object(Some(item)) else {
            continue;
        };
        // 三个数一个都没有：不是一份额度。
        if ["total", "used", "remaining"]
            .iter()
            .all(|key| parse::number(item.get(*key)).is_none())
        {
            continue;
        }
        let Some(pool) = Pool::read(Some(item)) else {
            continue;
        };
        let Some(mut window) = pool_window(Some(&pool), DEDICATED_WINDOW_KEY, "") else {
            continue;
        };
        let expires_at = parse::epoch_seconds(field(item, &["expires_at", "expiresAt"]));
        if expires_at.is_some_and(|at| at <= now) {
            continue;
        }
        window.resets_at = expires_at;
        window.expiring = true;
        window.label = unique_label(
            &package_title(item)
                .or_else(|| parse::text_in(item, &["name"]))
                .unwrap_or_else(|| "Dedicated credits".to_string()),
            &labels,
        );
        labels.push(window.label.clone());
        // 第一个包就是 `dedicated`，后面的依次 `dedicated-2` …：key 要各不相同。
        if !windows.is_empty() {
            window.key = format!("{DEDICATED_WINDOW_KEY}-{}", windows.len() + 1);
        }
        windows.push(window);
    }
    windows
}

/// 专属包的标题：`displayLabels` 里 `dimension` 为 `title` 的那条，先看它的 `valueI18n`
/// （`en-US` 优先，其次任意 `en`，最后按键名排序的第一项），没有可用的就叫它自己的
/// `value`。
fn package_title(item: &Value) -> Option<String> {
    let labels = field(item, &["display_labels", "displayLabels"])?.as_array()?;
    let title = labels.iter().find(|label| {
        parse::text_in(label, &["dimension"])
            .is_some_and(|dimension| dimension.eq_ignore_ascii_case("title"))
    })?;
    let english = field(title, &["value_i18n", "valueI18n"])
        .and_then(Value::as_object)
        .and_then(|names| {
            names
                .iter()
                .filter_map(|(key, value)| {
                    let text = parse::text(Some(value))?;
                    let locale = key.trim().to_ascii_lowercase();
                    let priority = match locale.as_str() {
                        "en-us" => 0,
                        lang if lang.starts_with("en") => 1,
                        _ => 2,
                    };
                    Some(((priority, key), text))
                })
                .min_by_key(|(rank, _)| *rank)
                .map(|(_, text)| text)
        });
    english.or_else(|| parse::text_in(title, &["value"]))
}

/// 同名的两个包各留一条：第一条用原名，后面的加序号。
#[expect(clippy::expect_used, reason = "`taken` is finite, so the unbounded `2..` always reaches a number it does not hold")]
fn unique_label(title: &str, taken: &[String]) -> String {
    if !taken.iter().any(|label| label == title) {
        return title.to_string();
    }
    (2..)
        .map(|count| format!("{title} {count}"))
        .find(|candidate| !taken.contains(candidate))
        .expect("a free number exists")
}

/// The first of the keys that is present and not null.
fn field<'a>(node: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|key| node.get(*key))
        .filter(|value| !value.is_null())
}

fn object(value: Option<&Value>) -> Option<&Value> {
    value.filter(|value| value.is_object())
}

#[cfg(test)]
#[path = "qoder_cn_parse_tests.rs"]
mod qoder_cn_parse_tests;
