//! OpenCode 额度答复的解析：纯函数，fixture 驱动，不打网络。形状的出处见
//! [`super::opencode`]。

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::oauth::Identity;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::snapshot::{Credits, UsageUnit, UsageWindow};

use super::opencode::GO_LABEL;
use super::parse;

/// Go 的三条窗口：答复里有哪条才有哪条。
#[derive(Debug, Default, PartialEq)]
pub(crate) struct GoUsage {
    pub(crate) rolling: Option<UsageWindow>,
    pub(crate) weekly: Option<UsageWindow>,
    pub(crate) monthly: Option<UsageWindow>,
}

impl GoUsage {
    /// The windows in the order the provider lists them.
    pub(crate) fn windows(self) -> Vec<UsageWindow> {
        [self.rolling, self.weekly, self.monthly]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// What the balance endpoint said.
#[derive(Debug, PartialEq)]
pub(crate) enum ZenReading {
    Balance(Credits),
    /// 这枚凭据在这里读不到余额（没有权限，或者根本没有这个端点）。不是失败：凭据是好的，
    /// 记下来别再问。
    Refused,
    /// 一时的故障：不影响额度，下次照常再问。
    Unavailable,
}

/// Read the Go usage answer. 403 is "no Go subscription" (the official client's
/// reading) and yields nothing; any other non-2xx answer goes through the
/// crate's three-way classification.
pub(crate) fn read_go(status: u16, body: &str) -> UsageResult<Option<GoUsage>> {
    if status == 403 {
        return Ok(None);
    }
    if !(200..300).contains(&status) {
        return Err(super::classify_status(GO_LABEL, status, body));
    }
    let value: Value = serde_json::from_str(body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{GO_LABEL}: cannot parse the response: {error}: {}",
            parse::snippet(body)
        ))
    })?;
    let Some(usage) = value.get("usage").filter(|usage| usage.is_object()) else {
        return Err(UsageError::Unreadable(format!(
            "{GO_LABEL}: the reply is not a Go usage envelope: {}",
            parse::snippet(body)
        )));
    };
    Ok(Some(GoUsage {
        rolling: go_window(usage.get("rolling"), "five_hour", "5-hour")?,
        weekly: go_window(usage.get("weekly"), "week", "Weekly")?,
        monthly: go_window(usage.get("monthly"), "month", "Monthly")?,
    }))
}

/// One Go window. `percent` is how much is **used**; `rate-limited` means the
/// window is spent right now whatever the number says. `resetsAt` is copied as
/// the window's end, never counted forward from anything.
fn go_window(entry: Option<&Value>, key: &str, label: &str) -> UsageResult<Option<UsageWindow>> {
    let Some(entry) = entry else {
        return Ok(None);
    };
    let percent = entry
        .get("percent")
        .and_then(Value::as_f64)
        .filter(|percent| percent.is_finite())
        .ok_or_else(|| {
            UsageError::Unreadable(format!(
                "{GO_LABEL}: the {key} window carries no usable percent"
            ))
        })?;
    let limited = entry.get("status").and_then(Value::as_str) == Some("rate-limited");
    let remaining = if limited {
        0.0
    } else {
        (100.0 - percent).clamp(0.0, 100.0)
    };
    Ok(Some(UsageWindow {
        key: key.to_string(),
        label: label.to_string(),
        remaining_percent: remaining as f32,
        used: None,
        total: None,
        unit: UsageUnit::Percent,
        resets_at: entry
            .get("resetsAt")
            .and_then(Value::as_str)
            .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
            .map(|at| at.timestamp()),
        // 上游只说什么时候重置，不说这一窗从什么时候起算：没有起点，匀速线画不出来。
        starts_at: None,
        expiring: false,
        disabled: false,
    }))
}

/// Read the balance answer. Anything but a 2xx that names a balance is a
/// refusal to answer (401 / 403 / 404, or a shape this crate cannot read);
/// 429 and 5xx are the provider being busy.
pub(crate) fn read_zen(status: u16, body: &str) -> ZenReading {
    if status == 429 || (500..600).contains(&status) {
        return ZenReading::Unavailable;
    }
    if !(200..300).contains(&status) {
        return ZenReading::Refused;
    }
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return ZenReading::Refused;
    };
    match balance_cents(&value) {
        Some(remaining) => ZenReading::Balance(Credits {
            label: "Zen".to_string(),
            remaining: Some(remaining),
            unlimited: false,
            unit: UsageUnit::UsdCents,
        }),
        None => ZenReading::Refused,
    }
}

/// `balanceMicroCents` is the balance the console's own pages top up against.
/// It is a decimal string of micro-cents (a dollar is 10^8 of them); the
/// crate's money unit is cents.
fn balance_cents(value: &Value) -> Option<f64> {
    let micro_cents = match value.get("balanceMicroCents")? {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (micro_cents.is_finite()).then(|| micro_cents / 1_000_000.0)
}

/// Go 订阅状态（Console 网页端 Go 页读的那一份）里卡片要的两样：右上角的档位与
/// 左下角的到期日。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct GoStatus {
    /// 套餐名，照 Console 自己的叫法：`Go`、`Go Plus`、`Go Teams`。
    pub(crate) plan: String,
    /// 付到的期限（Unix 秒）。订阅已经结束、上游不再给期限时是 `None`。
    pub(crate) term_ends_at: Option<i64>,
}

/// Read the Go subscription status answer (`/api/go/status`). As best-effort
/// as the balance: anything but a 2xx answer that names a product yields
/// nothing, and nothing is raised. API keys are refused here (403, the same
/// answer as the balance endpoint), so a key's card carries neither reading.
pub(crate) fn read_go_status(status: u16, body: &str) -> Option<GoStatus> {
    if !(200..300).contains(&status) {
        return None;
    }
    let value: Value = serde_json::from_str(body).ok()?;
    go_status(&value)
}

/// One subscription row: its `product` is the plan, and the plan is paid
/// through `termEndsAt`, or through `access.endsAt` when it names no term.
/// That is the date the console's own pages print as "renews on" / "ends on".
/// Only the single-row answer is read: the array the browser client gets for
/// a team (`?teamSummary=true`) is not asked for, so it is not guessed at.
pub(crate) fn go_status(row: &Value) -> Option<GoStatus> {
    if !row.is_object() {
        return None;
    }
    Some(GoStatus {
        plan: product_label(row.get("product")?.as_str()?)?,
        term_ends_at: parse::epoch_seconds(row.get("termEndsAt"))
            .or_else(|| parse::epoch_seconds(row.pointer("/access/endsAt"))),
    })
}

/// `product` as the console's pages name it. A code outside the three plans
/// is shown as it came rather than dropped: it is still what the provider
/// calls the tier.
fn product_label(product: &str) -> Option<String> {
    let product = product.trim();
    if product.is_empty() {
        return None;
    }
    Some(
        match product {
            "go" => "Go",
            "go-plus" => "Go Plus",
            "go-teams" => "Go Teams",
            other => other,
        }
        .to_string(),
    )
}

/// The identity behind an API key, from `/console/api/v2/me`: the service
/// account the key belongs to. A key without one is its own identity, under the
/// workspace key the official client derives for it ([`key_account_id`]).
pub(crate) fn identity_from_me(value: &Value, key: &str) -> Identity {
    let account = value.pointer("/credential/service_account");
    Identity {
        display_name: text_field(account, &["name"]),
        email: None,
        plan: None,
        account_id: Some(
            text_field(account, &["id"]).unwrap_or_else(|| key_account_id(key)),
        ),
    }
}

/// `key-` plus the first 12 hex digits of the key's SHA-256: what the official
/// client derives as the workspace of a key credential that names no
/// organisation. Same key, same id; another key, another row.
pub(crate) fn key_account_id(key: &str) -> String {
    let digest = Sha256::digest(key.trim().as_bytes());
    let hex: String = digest
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("key-{hex}")
}

/// The identity behind an OAuth login, from `/api/user` (`{id, email}`). The
/// id is required: it is what a live client is matched on.
pub(crate) fn identity_from_user(value: &Value) -> Option<Identity> {
    Some(Identity {
        account_id: text_field(Some(value), &["id"]),
        email: text_field(Some(value), &["email"]),
        display_name: None,
        plan: None,
    })
    .filter(|identity| identity.account_id.is_some())
}

/// The organisation a login is for, from `/api/orgs` (`[{id, name}]`): the
/// first by name, then id, the way the official client picks one when the token
/// answer did not name it.
pub(crate) fn org_from_orgs(value: &Value) -> Option<(String, Option<String>)> {
    let mut orgs: Vec<&Value> = value
        .as_array()?
        .iter()
        .filter(|org| org.get("id").and_then(Value::as_str).is_some_and(|id| !id.trim().is_empty()))
        .collect();
    orgs.sort_by(|left, right| {
        text_field(Some(left), &["name"])
            .unwrap_or_default()
            .cmp(&text_field(Some(right), &["name"]).unwrap_or_default())
            .then_with(|| {
                text_field(Some(left), &["id"])
                    .unwrap_or_default()
                    .cmp(&text_field(Some(right), &["id"]).unwrap_or_default())
            })
    });
    let first = orgs.first()?;
    Some((
        text_field(Some(first), &["id"])?,
        text_field(Some(first), &["name"]),
    ))
}

fn text_field(value: Option<&Value>, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.and_then(|value| value.get(*key)))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "opencode_parse_tests.rs"]
mod opencode_parse_tests;
