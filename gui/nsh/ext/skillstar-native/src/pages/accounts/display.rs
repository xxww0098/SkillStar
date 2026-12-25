//! 套餐档位/文案、账号显示名、打码、
//! 重置卡与综合配额、在役排序。

use crate::i18n::{Locale, tf};
use crate::pages::accounts::logic::{clamp_percent, in_force_windows};
use crate::pages::accounts::money::reading_rows;
use crate::pages::accounts::order::apply_account_order;
use crate::pages::accounts::types::{AccountView, AgentLive, UsageSnapshot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanKind {
    Ultra,
    UltraLite,
    Pro,
    ProLite,
    Plus,
    Lite,
    Team,
    Enterprise,
    Free,
    #[default]
    None,
}

impl PlanKind {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ultra => "ultra",
            Self::UltraLite => "ultra_lite",
            Self::Pro => "pro",
            Self::ProLite => "pro_lite",
            Self::Plus => "plus",
            Self::Lite => "lite",
            Self::Team => "team",
            Self::Enterprise => "enterprise",
            Self::Free => "free",
            Self::None => "none",
        }
    }
}

fn plan_tokens(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in raw.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '+' {
            cur.push(ch);
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn has_word(tokens: &[String], word: &str) -> bool {
    let plus = format!("{word}+");
    tokens.iter().any(|token| token == word || *token == plus)
}

const PLAN_LEVEL_WORDS: [(&str, &[&str]); 7] = [
    ("enterprise", &["enterprise"]),
    ("team", &["team", "teams", "business"]),
    ("ultra", &["ultra", "max", "heavy", "promax"]),
    ("pro", &["pro", "prolite", "professional", "supergrok"]),
    ("plus", &["plus", "premium"]),
    ("lite", &["lite", "basic", "starter", "standard", "go"]),
    ("free", &["free"]),
];
const LOW_TOP_WORDS: [&str; 2] = ["lite", "5x"];

fn kind_from_str(value: &str) -> PlanKind {
    match value {
        "ultra" => PlanKind::Ultra,
        "team" => PlanKind::Team,
        "enterprise" => PlanKind::Enterprise,
        "pro" => PlanKind::Pro,
        "plus" => PlanKind::Plus,
        "lite" => PlanKind::Lite,
        "free" => PlanKind::Free,
        _ => PlanKind::None,
    }
}

/// 从原始套餐名解析视觉档位（先命中高档关键词再判降配词）。
pub fn plan_kind(plan: Option<&str>) -> PlanKind {
    let key = plan.unwrap_or("").trim();
    if key.is_empty() {
        return PlanKind::None;
    }
    let tokens = plan_tokens(key);
    if tokens.is_empty() {
        return PlanKind::None;
    }
    let word = |words: &[&str]| words.iter().any(|w| has_word(&tokens, w));
    for (kind, words) in PLAN_LEVEL_WORDS {
        if !word(words) {
            continue;
        }
        if kind == "ultra" && word(&LOW_TOP_WORDS) {
            return PlanKind::UltraLite;
        }
        if kind == "pro" && (word(&["pro+"]) || word(&["plus"])) {
            return PlanKind::UltraLite;
        }
        if kind == "pro" && (word(&["prolite"]) || word(&LOW_TOP_WORDS)) {
            return PlanKind::ProLite;
        }
        return kind_from_str(kind);
    }
    PlanKind::None
}

/// 卡片顶部套餐文案：usage.plan 优先，退账号行上的 plan。
pub fn plan_of(account: &AccountView) -> String {
    let live = account
        .usage
        .as_ref()
        .and_then(|u| u.plan.as_deref())
        .unwrap_or("")
        .trim();
    if !live.is_empty() {
        return live.to_string();
    }
    account.plan.as_deref().unwrap_or("").trim().to_string()
}

fn is_tier_code(plan: &str) -> bool {
    let bytes = plan.as_bytes();
    let mut saw_sep = false;
    let mut in_segment = false;
    for (i, b) in bytes.iter().enumerate() {
        let alnum = b.is_ascii_alphanumeric();
        if alnum {
            in_segment = true;
        } else if *b == b'-' || *b == b'_' {
            if !in_segment {
                return false;
            }
            saw_sep = true;
            in_segment = false;
        } else {
            return false;
        }
        if i + 1 == bytes.len() && !in_segment {
            return false;
        }
    }
    saw_sep && in_segment && bytes.iter().next().is_some()
}

/// 套餐徽标文案：Codex 三档 slug / Antigravity tier 代号换成用户认得的那层。
pub fn plan_label(account: &AccountView) -> String {
    let plan = plan_of(account);
    if plan.is_empty() {
        return plan;
    }
    let is_codex = account.agent == "codex";
    let is_antigravity = account.agent == "antigravity";
    if is_codex {
        let upper = plan.to_uppercase();
        let mapped = match upper.as_str() {
            "PROLITE" => Some("PRO 5X"),
            "PRO" => Some("PRO 20X"),
            "PROMAX" => Some("PRO 50X"),
            _ => None,
        };
        if let Some(mapped) = mapped {
            return mapped.to_string();
        }
    } else if is_antigravity {
        let upper = plan.to_uppercase();
        if upper == "G1-ULTRA-TIER" {
            return "ULTRA 20X".to_string();
        }
        if upper == "G1-ULTRA-LITE-TIER" {
            return "ULTRA 5X".to_string();
        }
        if is_tier_code(&plan) {
            let words: Vec<String> = plan
                .split(['-', '_', ' '])
                .filter(|w| !w.is_empty())
                .enumerate()
                .filter(|(index, word)| {
                    !(*index == 0
                        && word.starts_with('g')
                        && word[1..].chars().all(|c| c.is_ascii_digit())
                        && word.len() > 1)
                        && word.to_lowercase() != "tier"
                })
                .map(|(_, w)| w.to_uppercase())
                .collect();
            if !words.is_empty() {
                return words.join(" ");
            }
        }
    }
    plan
}

fn account_email(account: &AccountView) -> &str {
    account.email.as_deref().unwrap_or("").trim()
}

/// 独立昵称/用户名（排除与客户端名、账号 ID、内部 id、邮箱相同的占位回写）。
pub fn account_username(account: &AccountView) -> String {
    let name = account.display_name.trim();
    if name.is_empty() {
        return String::new();
    }
    let email = account_email(account);
    let name_lower = name.to_lowercase();
    let mut placeholders: Vec<&str> = vec![account.agent.as_str(), account.id.as_str(), email];
    if let Some(account_id) = account.account_id.as_deref() {
        placeholders.push(account_id);
    }
    if placeholders
        .iter()
        .any(|value| value.trim().to_lowercase() == name_lower)
    {
        return String::new();
    }
    name.to_string()
}

/// 单行主标题：邮箱优先 → 用户名 → accountId → 空串。
pub fn account_name(account: &AccountView) -> String {
    let email = account_email(account);
    if !email.is_empty() {
        return email.to_string();
    }
    let username = account_username(account);
    if !username.is_empty() {
        return username;
    }
    let account_id = account.account_id.as_deref().unwrap_or("").trim();
    if !account_id.is_empty() {
        return account_id.to_string();
    }
    String::new()
}

/// 不可切号时的提示文案：点名该 agent，告诉用户去客户端里登录。
pub fn switch_unsupported_tip(locale: Locale, agent: &str) -> String {
    tf(
        locale,
        "accountsPage.switchUnsupported",
        &[("agent", agent)],
    )
}

pub fn account_title_tip(account: &AccountView, masked: bool) -> Option<String> {
    let email = account_email(account);
    let username = account_username(account);
    if !email.is_empty() && !username.is_empty() {
        return Some(mask_account_text(&username, masked));
    }
    let title = account_name(account);
    if title.chars().count() > 26 {
        return Some(mask_account_text(&title, masked));
    }
    None
}

pub fn login_line(account: &AccountView) -> String {
    let email = account_email(account);
    if !email.is_empty() {
        return email.to_string();
    }
    let account_id = account.account_id.as_deref().unwrap_or("").trim();
    if !account_id.is_empty() {
        return account_id.to_string();
    }
    account.id.clone()
}

/// 隐私打码：邮箱本地部分或账号名称/ID 脱敏。
pub fn mask_account_text(value: &str, masked: bool) -> String {
    if !masked {
        return value.to_string();
    }
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return value.to_string();
    }
    if let Some(at) = trimmed.find('@')
        && at > 0
    {
        let local: Vec<char> = trimmed[..at].chars().collect();
        let domain = &trimmed[at..];
        let keep = if local.len() <= 4 { 1 } else { 4 };
        let head: String = local.iter().take(keep).collect();
        return format!("{head}***{domain}");
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 3 {
        format!("{}***", chars.first().copied().unwrap_or_default())
    } else if chars.len() <= 6 {
        let head: String = chars.iter().take(2).collect();
        let tail = chars.last().copied().unwrap_or_default();
        format!("{head}***{tail}")
    } else {
        let head: String = chars.iter().take(3).collect();
        let tail: String = chars[chars.len() - 2..].iter().collect();
        format!("{head}***{tail}")
    }
}

/// 综合配额（在计量窗口 0..100 整数均值；无限 credits 且无窗口 100；无数据 -1）。
pub fn overall_quota(account: &AccountView) -> i64 {
    let windows = in_force_windows(
        account
            .usage
            .as_ref()
            .map(|u| u.windows.as_slice())
            .unwrap_or(&[]),
    );
    if !windows.is_empty() {
        let sum: f64 = windows
            .iter()
            .map(|w| clamp_percent(w.remaining_percent))
            .sum();
        return (sum / windows.len() as f64).round() as i64;
    }
    if account
        .usage
        .as_ref()
        .and_then(|u| u.credits.as_ref())
        .is_some_and(|c| c.unlimited)
    {
        return 100;
    }
    -1
}

pub fn reset_card_count(usage: Option<&UsageSnapshot>) -> Option<u32> {
    usage?.reset_credits
}

pub fn reset_card_expiry(usage: Option<&UsageSnapshot>) -> Option<i64> {
    usage?.reset_credits_expires_at.filter(|at| *at > 0)
}

pub fn has_quota(usage: Option<&UsageSnapshot>) -> bool {
    let Some(usage) = usage else { return false };
    !usage.windows.is_empty()
        || usage.credits.is_some()
        || !reading_rows(Some(usage)).is_empty()
        || reset_card_count(Some(usage)).is_some()
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
pub fn sort_accounts(rows: &[AccountView], serving_id: Option<&str>) -> Vec<AccountView> {
    let mut indexed: Vec<(usize, &AccountView)> = rows.iter().enumerate().collect();
    indexed.sort_by(|(ia, a), (ib, b)| {
        let ra = if serving_id == Some(a.id.as_str()) {
            0
        } else {
            1
        };
        let rb = if serving_id == Some(b.id.as_str()) {
            0
        } else {
            1
        };
        ra.cmp(&rb)
            .then(a.created_at.cmp(&b.created_at))
            .then(ia.cmp(ib))
    });
    indexed.into_iter().map(|(_, row)| row.clone()).collect()
}

pub fn is_serving(account: &AccountView, live: Option<&AgentLive>) -> bool {
    match live {
        None => account.is_active,
        Some(live) => live.account_id.as_deref() == Some(account.id.as_str()),
    }
}

pub fn can_switch(account: &AccountView) -> bool {
    account.supports_switch != Some(false)
}

#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/accounts/display.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
/// 供 filter 模块使用：应用自定义顺序的公开入口。
pub fn order_accounts(rows: &[AccountView], order: &[String]) -> Vec<AccountView> {
    apply_account_order(rows, Some(order))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acct(agent: &str, plan: &str) -> AccountView {
        AccountView {
            agent: agent.into(),
            plan: Some(plan.into()),
            ..Default::default()
        }
    }

    #[test]
    fn plan_kind_matrix() {
        assert_eq!(plan_kind(Some("Claude Team")), PlanKind::Team);
        assert_eq!(plan_kind(Some("GLM Coding Max")), PlanKind::Ultra);
        assert_eq!(plan_kind(Some("KIRO PRO+")), PlanKind::UltraLite);
        assert_eq!(plan_kind(Some("Pro Lite")), PlanKind::ProLite);
        assert_eq!(plan_kind(Some("G1-ULTRA-LITE-TIER")), PlanKind::UltraLite);
        assert_eq!(plan_kind(Some("")), PlanKind::None);
        assert_eq!(plan_kind(None), PlanKind::None);
    }

    #[test]
    fn plan_label_special_cases() {
        assert_eq!(plan_label(&acct("codex", "prolite")), "PRO 5X");
        assert_eq!(plan_label(&acct("codex", "PROMAX")), "PRO 50X");
        assert_eq!(
            plan_label(&acct("antigravity", "G1-ULTRA-TIER")),
            "ULTRA 20X"
        );
        assert_eq!(
            plan_label(&acct("antigravity", "standard-tier")),
            "STANDARD"
        );
        assert_eq!(plan_label(&acct("other", "Claude Team")), "Claude Team");
    }

    #[test]
    fn name_username_and_mask() {
        let mut a = acct("claude", "");
        a.display_name = "alice@example.com".into();
        a.email = Some("alice@example.com".into());
        assert_eq!(account_name(&a), "alice@example.com");
        assert_eq!(account_username(&a), "");
        assert_eq!(
            mask_account_text("alice@example.com", true),
            "alic***@example.com"
        );
        assert_eq!(mask_account_text("abcdef", true), "ab***f");
        assert_eq!(mask_account_text("abc", true), "a***");
        assert_eq!(mask_account_text("abc", false), "abc");
        assert_eq!(login_line(&a), "alice@example.com");
    }

    #[test]
    fn switch_unsupported_tip_names_agent() {
        let tip = switch_unsupported_tip(Locale::En, "Workbuddy CN");
        assert!(tip.contains("Workbuddy CN"));
        assert!(tip.contains("switch accounts"));
    }

    #[test]
    fn account_title_tip_cases() {
        let mut a = acct("codex", "");
        a.display_name = "Google User".into();
        a.email = Some("user@example.com".into());
        assert_eq!(account_name(&a), "user@example.com");
        assert_eq!(account_username(&a), "Google User");
        assert_eq!(account_title_tip(&a, false).as_deref(), Some("Google User"));
        assert_eq!(
            account_title_tip(&a, true),
            Some(mask_account_text("Google User", true))
        );

        let mut kiro = acct("codex", "");
        kiro.display_name = " USER@example.com ".into();
        kiro.email = Some("user@example.com".into());
        assert_eq!(account_name(&kiro), "user@example.com");
        assert_eq!(account_username(&kiro), "");
        assert!(account_title_tip(&kiro, false).is_none());

        let long_email = "very.long.developer.identity@sub.example.com";
        let mut long = acct("codex", "");
        long.display_name = "Codex".into();
        long.email = Some(long_email.into());
        assert_eq!(account_title_tip(&long, false).as_deref(), Some(long_email));
        assert_eq!(
            account_title_tip(&long, true),
            Some(mask_account_text(long_email, true))
        );
    }

    #[test]
    fn quota_and_reset_helpers() {
        use crate::pages::accounts::types::{Credits, UsageWindow};
        let a = AccountView {
            usage: Some(UsageSnapshot {
                windows: vec![UsageWindow {
                    remaining_percent: 50.0,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(overall_quota(&a), 50);
        assert!(has_quota(a.usage.as_ref()));
        assert_eq!(
            sort_accounts(std::slice::from_ref(&a), Some("x"))[0].id,
            a.id
        );
        assert!(can_switch(&a));
        assert_eq!(reset_card_count(a.usage.as_ref()), None);
        let unlimited = AccountView {
            usage: Some(UsageSnapshot {
                credits: Some(Credits {
                    unlimited: true,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(overall_quota(&unlimited), 100);
    }
}
