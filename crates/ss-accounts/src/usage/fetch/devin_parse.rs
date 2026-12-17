//! Devin Desktop（Windsurf）额度响应的纯解析。
//!
//! 座位服务的回答是 Connect/JSON（也可能是一段 planStatus protobuf，本 crate
//! 只读 JSON——解不开就当 Unreadable，不猜）。两个量：
//!
//! * 提示额度（User Prompt credits）：availablePromptCredits / usedPromptCredits /
//!   monthlyPromptCredits，重置于套餐周期。
//! * 附加额度（Add-on prompt credits）：*flex* / *add_on* / *top_up* 三组别名。
//!
//! 快照里的窗口一律记"剩余"：remaining = 1 - used/total。

use serde_json::Value;

use crate::oauth::Identity;
use crate::usage::snapshot::{UsageSnapshot, UsageUnit, UsageWindow};

use super::parse;

/// 座位服务的默认地址。`devin auth login` 没另给服务器时写这一份。
pub(crate) const DEFAULT_API_SERVER: &str = "https://server.codeium.com";
/// CLI 凭据里的网页主机，没有单独返回时用它。
pub(crate) const DEFAULT_WEBAPP_HOST: &str = "app.devin.ai";
/// CLI 凭据里的 API 根，没有单独返回时用它。缺了 CLI 会报 `no devin_api_url`。
pub(crate) const DEFAULT_API_URL: &str = "https://api.devin.ai";

/// 两条窗口的标签，UI 直接显示。
pub(crate) const PROMPT_LABEL: &str = "User Prompt credits";
pub(crate) const ADD_ON_LABEL: &str = "Add-on prompt credits";

fn number_in(node: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| parse::number(node.get(*key)))
}

fn text_in(node: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| parse::text(node.get(*key)))
}

/// 额度可能挂在 planStatus 里，也可能在新版响应的 planInfo 里。
fn plan_info<'a>(root: &'a Value, status: Option<&'a Value>) -> Option<&'a Value> {
    status
        .and_then(|status| status.get("planInfo").or_else(|| status.get("plan_info")))
        .filter(|value| value.is_object())
        .or_else(|| root.get("planInfo").or_else(|| root.get("plan_info")))
        .filter(|value| value.is_object())
}

/// 套餐名：planInfo 的 planName → status 的 planName → 根上的。
pub(crate) fn plan_name(root: &Value, status: Option<&Value>) -> Option<String> {
    let info = plan_info(root, status);
    info.and_then(|info| text_in(info, &["planName", "plan_name", "teamsTier", "teams_tier"]))
        .or_else(|| status.and_then(|status| text_in(status, &["planName", "plan_name"])))
        .or_else(|| text_in(root, &["planName", "plan_name"]))
}

/// 一组 (used, total)。used 缺失但 total 与 available 都在时由两者相减得出。
fn amounts(
    root: &Value,
    info: Option<&Value>,
    used_keys: &[&str],
    available_keys: &[&str],
    total_keys: &[&str],
) -> Option<(f64, Option<f64>)> {
    let lookup = |keys: &[&str]| {
        info.and_then(|info| number_in(info, keys))
            .or_else(|| number_in(root, keys))
    };
    let total = lookup(total_keys);
    let available = lookup(available_keys);
    let used = lookup(used_keys).or(match (total, available) {
        (Some(total), Some(available)) if available <= total => Some(total - available),
        _ => None,
    })?;
    Some((used, total))
}

/// 一条窗口。
fn window(
    key: &str,
    label: &str,
    used: f64,
    total: f64,
    resets_at: Option<i64>,
) -> UsageWindow {
    UsageWindow {
        key: key.to_string(),
        label: label.to_string(),
        remaining_percent: parse::remaining_from_amounts(used, total),
        used: Some(used),
        total: Some(total),
        unit: UsageUnit::Count,
        resets_at,
        starts_at: None,
        expiring: false,
        disabled: false,
    }
}

/// 重置时间：planInfo 上的优先，其次根上的。
fn reset_at(root: &Value, info: Option<&Value>) -> Option<i64> {
    const KEYS: [&str; 4] = ["planEnd", "plan_end", "subscriptionEnd", "nextResetAt"];
    KEYS.iter()
        .find_map(|key| info.and_then(|info| parse::epoch_seconds(info.get(*key))))
        .or_else(|| {
            KEYS.iter()
                .find_map(|key| parse::epoch_seconds(root.get(*key)))
        })
}

/// 一次读取的窗口。
pub(crate) fn windows(root: &Value, status: Option<&Value>) -> Vec<UsageWindow> {
    let info = plan_info(root, status);
    let reset = reset_at(root, info);
    let mut windows = Vec::new();
    if let Some((used, total)) = amounts(
        root,
        info,
        &["usedPromptCredits", "used_prompt_credits"],
        &["availablePromptCredits", "available_prompt_credits"],
        &["monthlyPromptCredits", "monthly_prompt_credits"],
    ) && let Some(total) = total.filter(|total| *total > 0.0)
    {
        windows.push(window("prompt", PROMPT_LABEL, used, total, reset));
    }
    if let Some((used, total)) = amounts(
        root,
        info,
        &[
            "used_flex_credits",
            "usedFlexCredits",
            "used_add_on_credits",
            "usedAddOnCredits",
            "used_top_up_credits",
            "usedTopUpCredits",
        ],
        &[
            "available_flex_credits",
            "availableFlexCredits",
            "available_add_on_credits",
            "availableAddOnCredits",
            "available_top_up_credits",
            "availableTopUpCredits",
        ],
        &[
            "monthly_add_on_credits",
            "monthlyAddOnCredits",
            "monthly_top_up_credits",
            "monthlyTopUpCredits",
            "monthly_flex_credits",
            "monthlyFlexCredits",
        ],
    ) && let Some(total) = total.filter(|total| *total > 0.0)
    {
        windows.push(window("add_on", ADD_ON_LABEL, used, total, reset));
    }
    windows
}

/// 响应里的 email（对账用；导入路径也会读它）。
pub(crate) fn email_of(root: &Value) -> Option<String> {
    text_in(root, &["email", "emailAddress", "email_address"])
}

/// GetUserStatus 描述的账号。
///
/// 嵌套的 `userStatus` 优先，没有再读根。显示名是用户名，上游没给就用邮箱。
/// 席位所属的组织不进名字：每个 Devin 账号都在一个组织里，个人账号的那个是上游
/// 自建的（实测叫 `My Team`），它不是身份的一部分，拼上去只会把用户名挤掉。
/// 组织只以 `orgId` 记进 `account_id`。套餐把 `TEAMS_TIER_*` 收成
/// `devin auth status` 的说法。
pub(crate) fn account_identity(payload: &Value) -> Identity {
    let status = status_object(payload);
    let email = text_in(status, &["email", "emailAddress", "email_address"])
        .or_else(|| email_of(payload));
    let name = text_in(status, &["name", "displayName", "username"])
        .or_else(|| text_in(payload, &["name", "displayName", "username"]));
    let info = object_in(status, &["planStatus", "plan_status"])
        .and_then(|plan| object_in(plan, &["planInfo", "plan_info"]));
    let devin = info.and_then(|info| object_in(info, &["devinInfo", "devin_info"]));
    let account_id = devin
        .and_then(|devin| text_in(devin, &["orgId", "org_id"]))
        .or_else(|| text_in(status, &["teamId", "team_id"]));
    let plan = text_in(status, &["teamsTier", "teams_tier"])
        .or_else(|| info.and_then(|info| text_in(info, &["teamsTier", "teams_tier"])))
        .and_then(|tier| tier_label(&tier))
        .or_else(|| info.and_then(|info| text_in(info, &["planName", "plan_name"])));
    Identity {
        display_name: name.or(email.clone()),
        email,
        plan,
        account_id,
    }
}

/// 读不出身份时的稳定显示名。同一把钥匙、同一台服务器永远落到同一格，两把
/// 读不懂的钥匙不会都叫「Devin」然后互相覆盖。不包含钥匙本身。
pub(crate) fn unnamed_label(server: &str, key: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(server.as_bytes());
    hasher.update([0_u8]);
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("Devin · {hex}")
}

/// `TEAMS_TIER_DEVIN_PRO` → `Devin Pro`，`TEAMS_TIER_DEVIN_TEAMS_V2` → `Devin Teams`。
/// 已经是人话的名字（含小写或空格）原样返回。
pub(crate) fn tier_label(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains(' ') || raw.chars().any(|ch| ch.is_ascii_lowercase()) {
        return Some(raw.to_string());
    }
    let stripped = raw.strip_prefix("TEAMS_TIER_").unwrap_or(raw);
    let words: Vec<String> = stripped
        .split('_')
        .filter(|word| !word.is_empty() && *word != "UNSPECIFIED" && !is_version_word(word))
        .map(title_word)
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        None
    } else {
        Some(words.join(" "))
    }
}

fn status_object(payload: &Value) -> &Value {
    object_in(payload, &["userStatus", "user_status"]).unwrap_or(payload)
}

fn object_in<'a>(node: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|key| node.get(*key))
        .filter(|value| value.is_object())
}

fn is_version_word(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(chars.next(), Some('V' | 'v'))
        && chars.next().is_some_and(|ch| ch.is_ascii_digit())
        && chars.all(|ch| ch.is_ascii_digit())
}

fn title_word(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut titled: String = first.to_uppercase().collect();
    titled.push_str(&chars.as_str().to_lowercase());
    titled
}

/// 完整快照。
pub(crate) fn snapshot_from(root: &Value, status: Option<&Value>, now: i64) -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: now,
        windows: windows(root, status),
        plan: plan_name(root, status),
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

    fn status() -> Value {
        json!({
            "planInfo": {
                "planName": "Pro",
                "monthlyPromptCredits": 500,
                "availablePromptCredits": 380,
                "usedPromptCredits": 120,
                "planEnd": "2026-12-01T00:00:00Z"
            }
        })
    }

    #[test]
    fn the_prompt_credits_become_a_remaining_window() {
        let windows = windows(&status(), Some(&status()));
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].key, "prompt");
        assert_eq!(windows[0].label, PROMPT_LABEL);
        assert_eq!(windows[0].used, Some(120.0));
        assert_eq!(windows[0].total, Some(500.0));
        assert_eq!(windows[0].remaining_percent, 76.0, "remaining, not used");
        assert_eq!(windows[0].resets_at, Some(1_796_083_200));
        assert_eq!(plan_name(&status(), Some(&status())).as_deref(), Some("Pro"));
    }

    #[test]
    fn available_credits_are_also_accepted_and_used_is_derived() {
        let body = json!({
            "planInfo": {
                "monthlyPromptCredits": 100,
                "availablePromptCredits": 80
            }
        });
        let windows = windows(&body, None);
        assert_eq!(windows[0].used, Some(20.0), "used = total - available");
        assert_eq!(windows[0].remaining_percent, 80.0);
    }

    #[test]
    fn the_add_on_credits_are_a_second_window_with_their_aliases() {
        let body = json!({
            "planInfo": {
                "monthly_add_on_credits": 50,
                "used_add_on_credits": 10
            }
        });
        let windows = windows(&body, None);
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].key, "add_on");
        assert_eq!(windows[0].remaining_percent, 80.0);
    }

    #[test]
    fn a_reply_without_numbers_yields_no_window() {
        assert!(windows(&json!({ "planInfo": { "planName": "Free" } }), None).is_empty());
        // total 为 0 不是"满了"，是没有额度。
        assert!(
            windows(
                &json!({ "planInfo": { "monthlyPromptCredits": 0, "usedPromptCredits": 0 } }),
                None
            )
            .is_empty()
        );
        assert_eq!(email_of(&json!({ "email": "dev@example.com" })).as_deref(), Some("dev@example.com"));
    }

    #[test]
    fn a_name_and_email_without_an_org_keeps_the_name() {
        let identity = account_identity(&json!({
            "name": "Example User",
            "email": "user@example.com"
        }));
        assert_eq!(identity.display_name.as_deref(), Some("Example User"));
        assert_eq!(identity.email.as_deref(), Some("user@example.com"));
        assert_eq!(identity.plan, None);
        assert_eq!(account_identity(&json!({})).email, None);
    }

    /// 本机免费席位的真实回答（2026-12-07 只读抓取；邮箱、姓名与 id 打码）。
    const CAPTURED_FREE_SEAT: &str =
        include_str!("../../../tests/fixtures/devin-desktop/get_user_status.json");

    #[test]
    fn the_captured_free_seat_is_named_by_its_user_and_not_by_its_team() {
        let payload: Value = serde_json::from_str(CAPTURED_FREE_SEAT).expect("fixture parses");
        let identity = account_identity(&payload);
        // 上游给了用户名。`My Team` 是个人账号自建的组织，不是身份，不进名字。
        assert_eq!(identity.display_name.as_deref(), Some("Example User"));
        assert_eq!(identity.email.as_deref(), Some("user1@example.com"));
        assert_eq!(identity.plan.as_deref(), Some("Devin Free"));
        assert_eq!(identity.account_id.as_deref(), Some("REDACTED"));
    }

    #[test]
    fn a_captured_seat_without_a_user_name_is_named_by_its_email_alone() {
        let mut payload: Value = serde_json::from_str(CAPTURED_FREE_SEAT).expect("fixture parses");
        payload["userStatus"]
            .as_object_mut()
            .expect("userStatus object")
            .remove("name");
        let identity = account_identity(&payload);
        assert_eq!(identity.display_name.as_deref(), Some("user1@example.com"));
        assert!(
            !identity.display_name.clone().unwrap_or_default().contains("My Team"),
            "the team leaked into the name: {:?}",
            identity.display_name
        );
        // 组织没有丢：它记在账号 id 上。
        assert_eq!(identity.account_id.as_deref(), Some("REDACTED"));
    }

    #[test]
    fn a_nested_seat_keeps_its_user_name_and_records_only_the_org_id() {
        let identity = account_identity(&json!({
            "userStatus": {
                "email": "dev@example.com",
                "name": "Dev Example",
                "planStatus": {
                    "planInfo": {
                        "planName": "Pro",
                        "teamsTier": "TEAMS_TIER_DEVIN_PRO",
                        "devinInfo": {
                            "accountDisplayName": "Acme",
                            "orgId": "org-1"
                        }
                    }
                }
            }
        }));
        assert_eq!(identity.display_name.as_deref(), Some("Dev Example"));
        assert_eq!(identity.email.as_deref(), Some("dev@example.com"));
        assert_eq!(identity.plan.as_deref(), Some("Devin Pro"));
        assert_eq!(identity.account_id.as_deref(), Some("org-1"));
        assert_eq!(
            tier_label("TEAMS_TIER_DEVIN_TEAMS_V2").as_deref(),
            Some("Devin Teams")
        );
        assert_eq!(tier_label("Pro").as_deref(), Some("Pro"));
    }

    #[test]
    fn an_unnamed_account_is_stable_and_does_not_contain_the_key() {
        let server = "https://server.codeium.com";
        let first = unnamed_label(server, "key-a");
        assert_eq!(first, unnamed_label(server, "key-a"));
        assert_ne!(first, unnamed_label(server, "key-b"));
        assert_ne!(first, unnamed_label("https://other.example", "key-a"));
        assert!(first.starts_with("Devin · "));
        assert_eq!(first.len(), "Devin · ".len() + 12);
        assert!(!first.contains("key-a"));
    }
}
