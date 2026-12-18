//! Antigravity 的响应解析（纯函数，夹具直接驱动）。
//!
//! Cloud Code Assist 的语义和别家相反：`remainingFraction` 是**剩余**份额，
//! 而这张卡的窗口按"已用百分比"记 used，所以这里统一换算成
//! `remaining = round(frac*100)`、`used = 100 - remaining`。

use serde_json::Value;

use crate::usage::error::UsageError;
use crate::usage::snapshot::{Credits, ResetCardKind, UsageAction, UsageUnit, UsageWindow};

use super::parse;

/// 项目 id 里唯一要排除的值：它是 Google 内部占位项目，不是用户的资源项目。
/// 不缓存、不拿它选端点、也不因为它在场就不建项；额度端点却要按它问
/// （见 `serving_project`）。
const EXCLUDED_PROJECT_ID: &str = "aicode-consumers";

/// 我们曾经在响应没给档位时写进快照的占位字样。它不是 provider 确认过的套餐。
const INVENTED_FREE_PLAN: &str = "FREE";

/// 一个额度窗口：组/桶或单个模型。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BucketWindow {
    pub(crate) key: String,
    pub(crate) label: String,
    /// 剩余份额，0..=100（已四舍五入）。
    pub(crate) remaining_percent: f32,
    pub(crate) resets_at: Option<i64>,
    /// 上游停用了这一桶，它此刻不计量（周额度用尽后的 5 小时那一桶）。
    pub(crate) disabled: bool,
}

/// loadCodeAssist 一次响应里能读到的全部信息。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlanInfo {
    /// `None` 表示这次响应没有档位，调用方沿用上次确认的套餐。
    pub(crate) plan: Option<String>,
    pub(crate) gcp_tos: Option<bool>,
    pub(crate) credits: Option<Credits>,
    pub(crate) project: Option<String>,
    /// 没有项目时用来发起 onboardUser 的 tier。
    pub(crate) onboard_tier: Option<String>,
    /// 额度端点要按它问的项目：`loadCodeAssist` 点名的那个，占位项目也算。
    pub(crate) serving_project: Option<String>,
    /// 这个账号一档都用不了，上游说了原因。
    pub(crate) blocked: Option<Blocked>,
}

/// 这个账号一档都用不了，上游在 `ineligibleTiers` 里说了原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Blocked {
    pub(crate) reason_code: String,
    /// 上游给用户看的那段话。
    pub(crate) message: String,
    /// 上游给的处理入口：按钮上的字与链接，两样都有才算。
    pub(crate) action: Option<UsageAction>,
}

impl Blocked {
    /// 卡上读到的拒绝原因；有处理入口时一并带上。
    pub(crate) fn refusal(&self) -> UsageError {
        UsageError::ActionRequired {
            message: format!("antigravity: {}: {}", self.reason_code, self.message),
            action: self.action.clone(),
        }
    }
}

/// 一次 onboardUser 响应：还要轮询，或者已经给出项目 id。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OnboardStep {
    /// 还没完成，拿这个名字去轮询 operation。
    Pending(String),
    /// 完成了，可能带项目 id。
    Done(Option<String>),
}

/// 把一次 loadCodeAssist 响应拆成上面那些字段。
pub(crate) fn plan_info(value: &Value) -> PlanInfo {
    PlanInfo {
        plan: plan_name(value),
        gcp_tos: gcp_tos(value),
        credits: credits(value),
        project: response_project(value),
        onboard_tier: onboard_tier(value),
        serving_project: serving_project(value),
        blocked: blocked_reason(value),
    }
}

// ---------------------------------------------------------------------------
// 项目 id
// ---------------------------------------------------------------------------

/// 一个项目字段的值：字符串，或 `{id|projectId|project_id|name}` 对象。
fn named_project(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        }
        Value::Object(_) => ["id", "projectId", "project_id", "name"]
            .iter()
            .find_map(|key| value.get(*key).and_then(named_project)),
        _ => None,
    }
}

/// 这个账号自己的资源项目：`loadCodeAssist` 点名的项目里不含占位项目时才是。
pub(crate) fn response_project(value: &Value) -> Option<String> {
    project_in(value).filter(|project| *project != EXCLUDED_PROJECT_ID)
}

/// `loadCodeAssist` 点名的项目：三个可能的位置，按优先级取第一个可用的。
fn project_in(value: &Value) -> Option<String> {
    ["cloudaicompanionProject", "project", "cloudaicompanionProjectId"]
        .iter()
        .find_map(|key| value.get(*key).and_then(named_project))
}

/// 额度端点要按它问的项目：`loadCodeAssist` 点名的那个，占位项目也算。
/// 纯免费账号不带它去问，汇总会被按「没有 license」拒（403，#3501）；
/// 付费账号带不带都一样。
pub(crate) fn serving_project(value: &Value) -> Option<String> {
    project_in(value)
}

/// 这个账号一档都用不了：既没有 `currentTier` 也没有 `paidTier`，上游还在
/// `ineligibleTiers` 里给了原因（待验证的账号就是这一种）。原因取第一条带
/// `reasonCode` 的。账号手里有哪一档就不算：那时的 `ineligibleTiers` 只是在说
/// 别的档为什么用不了。
pub(crate) fn blocked_reason(value: &Value) -> Option<Blocked> {
    let holds_a_tier = |key: &str| value.get(key).is_some_and(|tier| !tier.is_null());
    if holds_a_tier("currentTier") || holds_a_tier("paidTier") {
        return None;
    }
    let tiers = value.get("ineligibleTiers")?.as_array()?;
    let tier = tiers
        .iter()
        .find(|tier| parse::text(tier.get("reasonCode")).is_some())?;
    let reason_code = parse::text(tier.get("reasonCode"))?;
    let message = parse::text(tier.get("reasonMessage"))
        .or_else(|| parse::text(tier.get("validationErrorMessage")))
        .unwrap_or_else(|| reason_code.clone());
    let action = match (
        parse::text(tier.get("validationUrlLinkText")),
        parse::text(tier.get("validationUrl")),
    ) {
        (Some(label), Some(url)) => Some(UsageAction { label, url }),
        _ => None,
    };
    Some(Blocked {
        reason_code,
        message,
        action,
    })
}

// ---------------------------------------------------------------------------
// 套餐 / ToS / 积分
// ---------------------------------------------------------------------------

/// 套餐名：`paidTier.id` → `currentTier.id` → 默认 allowedTier。
/// 三者都缺时返回 `None`，不发明 `FREE`。原样保留 provider 的大小写。
pub(crate) fn plan_name(value: &Value) -> Option<String> {
    tier_id(value.get("paidTier"))
        .or_else(|| tier_id(value.get("currentTier")))
        .or_else(|| default_tier_id(value))
}

/// 这次没读到档位时沿用上次确认的套餐。占位 `FREE` 不算确认过。
pub(crate) fn confirmed_plan(reported: Option<String>, previous: Option<&str>) -> Option<String> {
    if let Some(reported) = reported.filter(|plan| !plan.trim().is_empty()) {
        return Some(reported);
    }
    previous
        .map(str::trim)
        .filter(|plan| !plan.is_empty() && *plan != INVENTED_FREE_PLAN)
        .map(str::to_string)
}

fn tier_id(tier: Option<&Value>) -> Option<String> {
    parse::text_at(tier, "/id")
}

fn default_tier(value: &Value) -> Option<&Value> {
    let tiers = value.get("allowedTiers")?.as_array()?;
    tiers
        .iter()
        .find(|tier| {
            tier.get("isDefault")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .or_else(|| tiers.first())
}

fn default_tier_id(value: &Value) -> Option<String> {
    parse::text(default_tier(value)?.get("id"))
}

/// GCP ToS 账号：`currentTier.usesGcpTos`，其次默认 allowedTier 的同名字段。
/// 它决定额度读走生产端点还是 daily 端点。
pub(crate) fn gcp_tos(value: &Value) -> Option<bool> {
    bool_at(value.get("currentTier"))
        .or_else(|| bool_at(default_tier(value)))
}

fn bool_at(tier: Option<&Value>) -> Option<bool> {
    tier?.get("usesGcpTos")?.as_bool()
}

/// 发起 onboardUser 时选的 tier：默认档优先，其次第一个带 id 的档。
pub(crate) fn onboard_tier(value: &Value) -> Option<String> {
    let tiers = value.get("allowedTiers")?.as_array()?;
    tiers
        .iter()
        .find(|tier| {
            tier.get("isDefault")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .and_then(|tier| parse::text(tier.get("id")))
        .or_else(|| tiers.iter().find_map(|tier| parse::text(tier.get("id"))))
        .or_else(|| (!tiers.is_empty()).then(|| "LEGACY".to_string()))
}

/// `paidTier.availableCredits` 里只留 `creditAmount` 非空的项。
///
/// 快照只有一个 credits 槽位，所以这里把条目合计成一行：只有一种积分类型时用
/// 它的名字，多种时用「积分」。缺 creditAmount 的条目是"有这种积分但没到账"，
/// 不能当成 0 参与合计。
pub(crate) fn credits(value: &Value) -> Option<Credits> {
    let entries = value.pointer("/paidTier/availableCredits")?.as_array()?;
    let mut total = 0.0;
    let mut types: Vec<String> = Vec::new();
    let mut counted = false;
    for entry in entries {
        let Some(amount) = parse::number(entry.get("creditAmount")) else {
            continue;
        };
        counted = true;
        total += amount;
        if let Some(credit_type) = parse::text(entry.get("creditType"))
            && !types.contains(&credit_type)
        {
            types.push(credit_type);
        }
    }
    if !counted {
        return None;
    }
    let label = match types.as_slice() {
        [only] => only.clone(),
        _ => "积分".to_string(),
    };
    Some(Credits {
        label,
        remaining: Some(total),
        unlimited: false,
        unit: UsageUnit::Count,
    })
}

// ---------------------------------------------------------------------------
// 组 / 桶窗口
// ---------------------------------------------------------------------------

/// 汇总的正文：`groups` 所在的那个对象——顶层，或 operation 式回答的 `response` 里。
/// 重置卡（`bankedResets`）与 `groups` 在同一层。
fn summary_doc(summary: &Value) -> &Value {
    summary
        .get("response")
        .filter(|response| response.get("groups").is_some())
        .unwrap_or(summary)
}

/// `retrieveUserQuotaSummary` 的组与桶：5h / weekly 这类窗口。
pub(crate) fn summary_windows(summary: &Value) -> Vec<BucketWindow> {
    let Some(groups) = summary_doc(summary).get("groups").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut windows = Vec::new();
    for group in groups {
        let group_label = parse::text_in(group, &["displayName", "display_name"])
            .unwrap_or_else(|| "Antigravity".to_string());
        let Some(buckets) = group.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        for bucket in buckets {
            let Some(fraction) = fraction_in(bucket) else {
                continue;
            };
            let bucket_name = parse::text_in(bucket, &["displayName", "display_name"])
                .as_deref()
                .and_then(bucket_label)
                .or_else(|| window_name(bucket));
            let label = match &bucket_name {
                Some(name) => format!("{group_label} · {name}"),
                None => group_label.clone(),
            };
            let key = bucket_id(bucket).unwrap_or_else(|| label.clone());
            windows.push(BucketWindow {
                key,
                label,
                remaining_percent: remaining_percent(fraction),
                resets_at: reset_time(bucket.get("resetTime").or_else(|| bucket.get("reset_time"))),
                disabled: is_disabled(bucket),
            });
        }
    }
    windows
}

/// 桶被上游停用：`disabled: true`（真机 2026-12-13，周额度用尽的 Ultra：5 小时那一桶带它，
/// `remainingFraction` 照给 1；12-18 同一情形的本机快照里份额是 99%）。只认布尔 `true`：
/// 别的写法没见过，当它在计量。
fn is_disabled(bucket: &Value) -> bool {
    matches!(bucket.get("disabled"), Some(Value::Bool(true)))
}

/// 桶的 id：重置卡靠它点名自己回满的是哪几个桶。
fn bucket_id(bucket: &Value) -> Option<String> {
    parse::text_in(bucket, &["bucketId", "bucket_id"])
}

/// 桶声明的窗口：`5h` / `weekly` 这类。
fn window_name(bucket: &Value) -> Option<String> {
    parse::text_in(bucket, &["window", "windowName", "window_name"])
}

/// 桶名去掉末尾冗余状态词并归一常见周期短名：`Gemini Models remaining` → `Gemini Models`、
/// `Five Hour Limit` → `5h`、`Weekly Limit Remaining` → `Weekly`。
///
/// 状态词会叠着出现（真机响应是 `Weekly Limit Remaining`），剥到不再以状态词结尾为止。
fn bucket_label(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut stripped = trimmed;
    loop {
        let next = trim_status_suffix(stripped);
        if next.len() == stripped.len() {
            break;
        }
        stripped = next;
    }
    Some(match stripped.to_ascii_lowercase().as_str() {
        "five hour" | "five-hour" | "5 hour" | "5-hour" | "5 hours" => "5h".to_string(),
        "weekly" | "week" | "7 day" | "7-day" | "7 days" => "Weekly".to_string(),
        _ => stripped.to_string(),
    })
}

/// 剥掉**一个**末尾状态词；没有可剥的原样返回。
fn trim_status_suffix(value: &str) -> &str {
    let lower = value.to_ascii_lowercase();
    [" remaining", " left", " available", " limit"]
        .into_iter()
        .find_map(|suffix| {
    lower
        .ends_with(suffix)
        .then(|| value[..value.len() - suffix.len()].trim())
        })
        .unwrap_or(value)
}

// ---------------------------------------------------------------------------
// 重置卡
// ---------------------------------------------------------------------------

/// 汇总里的重置卡：可用张数、最快过期的一张、按覆盖的窗口拆开的明细。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BankedResets {
    pub(crate) count: u64,
    pub(crate) expires_at: Option<i64>,
    pub(crate) kinds: Vec<ResetCardKind>,
}

/// 重置卡覆盖的窗口。变体的次序就是明细的次序：5 小时在前、周在后（与 ZCode 的明细
/// 同序），其后是两种只能统称的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coverage {
    /// 只回满 5 小时限额。
    FiveHour,
    /// 只回满周限额。
    Week,
    /// 两个都回满。
    FiveHourAndWeek,
    /// 归不了类：查得到的桶里有认不得的窗口，或 `bucketIds` 一个都对不上。
    Unknown,
}

impl Coverage {
    /// 明细里的 `key`：前两个与 `UsageWindow.key` 同一套拼法，界面据此叫「5h重置卡」
    /// 「7d重置卡」；后两个界面认不得，统称「重置卡」。
    fn key(self) -> &'static str {
        match self {
            Self::FiveHour => "five_hour",
            Self::Week => "week",
            Self::FiveHourAndWeek => "five_hour+week",
            Self::Unknown => "unknown",
        }
    }
}

/// `retrieveUserQuotaSummary` 的 `bankedResets[]`：账号存着的重置卡，只读。
///
/// 一条是一批同时到期、回满同一组限额的卡：`remainingCount` 是张数，`expireTime` 是
/// 到期时刻（RFC3339，照抄不推算），`bucketIds` 是它回满的那几个桶。官方界面只列
/// `remainingCount > 0` 的条目，标题上的「N available」是各条张数之和，不看
/// `claimable`——那一位说的是**此刻**用不用得上（限额都还是 100% 时用不上），不是卡
/// 没了。这里照这个口径数，再照 ZCode 的口径去掉已经过了 `expireTime` 的；没给到期
/// 时刻的卡照数（官方也算它可用），只是没有时刻可列。
///
/// 明细按卡覆盖的窗口拆，所以每张卡只归一类、各类相加就是合计。汇总读到了却没有
/// `bankedResets` 是一张也没有：它是重复字段，proto JSON 不写空列表。
pub(crate) fn banked_resets(summary: &Value, now: i64) -> BankedResets {
    /// 明细的次序；下标就是 `Coverage` 的变体序号。
    const ORDER: [Coverage; 4] = [
        Coverage::FiveHour,
        Coverage::Week,
        Coverage::FiveHourAndWeek,
        Coverage::Unknown,
    ];
    /// 一条至多往逐张的时刻里记这么多张：再多就不是张数了，只是别照着它去撑大列表。
    const MAX_DATED_PER_ENTRY: u64 = 1_000;

    let doc = summary_doc(summary);
    let mut kinds: Vec<ResetCardKind> = ORDER
        .iter()
        .map(|coverage| ResetCardKind {
            key: coverage.key().to_string(),
            count: 0,
            expires_at: None,
            expires_at_per_card: Vec::new(),
        })
        .collect();
    let mut count = 0u64;
    for entry in doc
        .get("bankedResets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let remaining = remaining_count(entry);
        let expires_at = reset_time(entry.get("expireTime"));
        // 过了到期时刻的不算可用（照 ZCode 的口径）。张数是 0 的条目不用单拦：
        // 它给合计添 0、给逐张的时刻添 0 条，那一类随后照样被筛掉。
        if expires_at.is_some_and(|at| at <= now) {
            continue;
        }
        let kind = &mut kinds[coverage(doc, entry) as usize];
        count = count.saturating_add(remaining);
        kind.count = kind.count.saturating_add(remaining);
        if let Some(at) = expires_at {
            let dated = remaining.min(MAX_DATED_PER_ENTRY) as usize;
            kind.expires_at_per_card.extend(std::iter::repeat_n(at, dated));
        }
    }
    // 这一类一张能用的都没有就不列：明细只讲手里还有的卡。
    kinds.retain(|kind| kind.count > 0);
    for kind in &mut kinds {
        // 最早的在前，最早的那张就是这一类的 `expires_at`。
        kind.expires_at_per_card.sort_unstable();
        kind.expires_at = kind.expires_at_per_card.first().copied();
    }
    let expires_at = kinds.iter().filter_map(|kind| kind.expires_at).min();
    BankedResets {
        count,
        expires_at,
        kinds,
    }
}

/// 一条的张数：数字，或数字串（proto JSON 把 64 位整数写成字符串）。缺了、不是数、或
/// 不是正数都是 0——官方界面也只列 `remainingCount > 0` 的条目，用完的那条不是卡。
fn remaining_count(entry: &Value) -> u64 {
    parse::number(entry.get("remainingCount"))
        .filter(|count| *count > 0.0)
        .map(|count| count.floor() as u64)
        .unwrap_or(0)
}

/// 这张卡覆盖的窗口：拿它的 `bucketIds` 回汇总里查桶的 `window`。
///
/// 照官方界面的读法，只看查得到的桶，查不到的 id 不参与归类；查得到的里面有认不得的
/// 窗口，或者一个都查不到，这张卡就归不了类。
fn coverage(doc: &Value, entry: &Value) -> Coverage {
    let (mut five_hour, mut week, mut unmapped) = (false, false, false);
    for id in bucket_ids(entry) {
        // 官方解析窗口时先去空白、转小写。
        match bucket_window(doc, id)
            .as_deref()
            .map(|window| window.trim().to_ascii_lowercase())
        {
            Some(window) if window == "5h" => five_hour = true,
            Some(window) if window == "weekly" => week = true,
            Some(_) => unmapped = true,
            None => {}
        }
    }
    match (five_hour, week, unmapped) {
        (true, false, false) => Coverage::FiveHour,
        (false, true, false) => Coverage::Week,
        (true, true, false) => Coverage::FiveHourAndWeek,
        _ => Coverage::Unknown,
    }
}

/// 一条回满的桶：`bucketIds` 里的非空字符串。
fn bucket_ids(entry: &Value) -> Vec<&str> {
    entry
        .get("bucketIds")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// 汇总里这个 id 的桶声明的窗口；没有这个桶，或桶没写窗口时为空。
fn bucket_window(doc: &Value, id: &str) -> Option<String> {
    doc.get("groups")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|group| group.get("buckets").and_then(Value::as_array))
        .flatten()
        .find(|bucket| bucket_id(bucket).is_some_and(|found| found == id))
        .and_then(window_name)
}

// ---------------------------------------------------------------------------
// 模型明细
// ---------------------------------------------------------------------------

/// `fetchAvailableModels` 的 per-model 额度。
///
/// 只收名字像模型的条目：这张卡上出现 `chat_editor` 之类内部模型只会让人困惑。
/// 只有 `resetTime` 没有 `remainingFraction` 的条目是"重置时间上下文"，不是额度，
/// 不能画成 100% 已用。
pub(crate) fn model_windows(models: &Value) -> Vec<BucketWindow> {
    let entries = models
        .get("models")
        .and_then(Value::as_object)
        .or_else(|| models.as_object());
    let Some(entries) = entries else {
        return Vec::new();
    };
    let mut windows = Vec::new();
    for (id, entry) in entries {
        if !is_model_entry(id, entry) {
            continue;
        }
        let Some(quota) = model_quota(entry) else {
            continue;
        };
        let Some(fraction) = fraction_in(quota) else {
            continue;
        };
        let label = parse::text_in(entry, &["displayName", "display_name"])
            .unwrap_or_else(|| id.clone());
        windows.push(BucketWindow {
            key: id.clone(),
            label,
            remaining_percent: remaining_percent(fraction),
            resets_at: reset_time(quota.get("resetTime").or_else(|| quota.get("reset_time"))),
            disabled: false,
        });
    }
    windows.sort_by(|a, b| a.key.cmp(&b.key));
    windows
}

/// 模型条目上可能出现的名字字段，任一命中就算模型。
fn is_model_entry(id: &str, entry: &Value) -> bool {
    const MODEL_MARKERS: [&str; 4] = ["gemini", "claude", "gpt", "imagen"];
    let candidates = [
        Some(id),
        entry.get("model").and_then(Value::as_str),
        entry.get("modelId").and_then(Value::as_str),
        entry.get("model_id").and_then(Value::as_str),
        entry.get("name").and_then(Value::as_str),
        entry.get("displayName").and_then(Value::as_str),
    ];
    candidates.into_iter().flatten().any(|candidate| {
        let normalized = candidate.to_ascii_lowercase();
        MODEL_MARKERS
            .iter()
            .any(|marker| normalized.contains(marker))
    })
}

fn model_quota(entry: &Value) -> Option<&Value> {
    entry
        .get("quotaInfo")
        .or_else(|| entry.get("quota_info"))
        .filter(|value| value.is_object())
}

// ---------------------------------------------------------------------------
// 数值与时间
// ---------------------------------------------------------------------------

/// 剩余份额：数字、数字字符串、或带 `%` 的字符串。
fn fraction_in(node: &Value) -> Option<f64> {
    let remaining = node
        .get("remainingFraction")
        .or_else(|| node.get("remaining_fraction"))
        .or_else(|| node.get("remaining"))?;
    if let Some(number) = parse::number(Some(remaining)) {
        return Some(number);
    }
    let text = remaining.as_str()?.trim();
    let percent = text.strip_suffix('%')?.trim();
    percent.parse::<f64>().ok().map(|value| value / 100.0)
}

/// 剩余份额换算成百分数（0..=100，四舍五入）。
fn remaining_percent(fraction: f64) -> f32 {
    if !fraction.is_finite() {
        return 0.0;
    }
    (fraction * 100.0).round().clamp(0.0, 100.0) as f32
}

/// 重置时间只认 RFC3339：provider 偶尔回一个本地化字符串，那不是时间点。
fn reset_time(value: Option<&Value>) -> Option<i64> {
    let text = value?.as_str()?.trim();
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|at| at.timestamp())
}

/// 一个窗口从桶/模型换算成快照里的窗口：remaining 与 used 互补。
/// 被停用的桶份额照抄（上游照给多少是多少，不恒为满额），带上 `disabled` 交给界面画成禁用的行。
pub(crate) fn usage_window(window: &BucketWindow) -> UsageWindow {
    let remaining = window.remaining_percent;
    UsageWindow {
        key: window.key.clone(),
        label: window.label.clone(),
        remaining_percent: remaining,
        used: Some(f64::from(100.0 - remaining)),
        total: Some(100.0),
        unit: UsageUnit::Percent,
        resets_at: window.resets_at,
        starts_at: None,
        expiring: false,
        disabled: window.disabled,
    }
}

/// 把一批桶/模型窗口换算成快照里的窗口。
pub(crate) fn usage_windows(windows: &[BucketWindow]) -> Vec<UsageWindow> {
    windows.iter().map(usage_window).collect()
}
