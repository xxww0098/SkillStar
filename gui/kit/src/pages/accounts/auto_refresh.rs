//! 账号页错峰自动刷新调度器的纯判读切片。

use std::collections::{HashMap, HashSet};

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::types::AccountView;
use crate::pages::accounts::window_pace::subscription_expires_at;

pub const AUTO_REFRESH_OPTIONS: [Option<i64>; 6] = [
    None,
    Some(30_000),
    Some(60_000),
    Some(120_000),
    Some(300_000),
    Some(900_000),
];
pub const DEFAULT_AUTO_REFRESH_MS: i64 = 300_000;
pub const DEFAULT_STALE_MAX_AGE_SECS: i64 = 60;
pub const DEFAULT_MIN_GAP_MS: i64 = 2_000;
pub const DEFAULT_JITTER_RATIO: f64 = 0.15;
pub const DEFAULT_BASE_BACKOFF_MS: i64 = 60_000;
pub const DEFAULT_MAX_BACKOFF_MS: i64 = 600_000;
pub const DEFAULT_TRANSIENT_BACKOFF_MS: i64 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshErrorKind {
    RateLimited,
    AuthRequired,
    Transient,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoRefreshSlot {
    pub last_refreshed_at: Option<i64>,
    pub last_attempted_at: Option<i64>,
    pub cooldown_until: Option<i64>,
    pub consecutive_errors: i32,
    pub is_forbidden: bool,
}

/// 只接受 AUTO_REFRESH_OPTIONS 里的周期：旧值/手改值一律按关闭处理。
pub fn normalize_auto_refresh_ms(raw: Option<i64>) -> Option<i64> {
    raw.filter(|ms| AUTO_REFRESH_OPTIONS.contains(&Some(*ms)))
}

pub fn format_auto_refresh_option(locale: Locale, ms: Option<i64>) -> String {
    let Some(ms) = ms else {
        return t(locale, "accountsPage.autoRefreshMenuOff").to_string();
    };
    if ms < 60_000 {
        tf(
            locale,
            "accountsPage.autoRefreshSec",
            &[("n", &((ms as f64) / 1000.0).round().to_string())],
        )
    } else {
        tf(
            locale,
            "accountsPage.autoRefreshMin",
            &[("n", &((ms as f64) / 60_000.0).round().to_string())],
        )
    }
}

pub fn auto_refresh_trigger_label(locale: Locale, ms: Option<i64>) -> String {
    if ms.is_none() {
        return t(locale, "accountsPage.autoRefreshOff").to_string();
    }
    tf(
        locale,
        "accountsPage.autoRefreshLabel",
        &[("label", &format_auto_refresh_option(locale, ms))],
    )
}

pub fn auto_refresh_step_seconds(cycle_ms: Option<i64>, eligible_count: usize) -> Option<i64> {
    let cycle = cycle_ms?;
    if cycle <= 0 || eligible_count == 0 {
        return None;
    }
    let per_account =
        (cycle as f64 / eligible_count as f64).max(DEFAULT_MIN_GAP_MS as f64) / 1000.0;
    Some((per_account.round() as i64).max(1))
}

pub fn auto_refresh_preview_text(
    locale: Locale,
    cycle_ms: Option<i64>,
    eligible_count: usize,
) -> String {
    match auto_refresh_step_seconds(cycle_ms, eligible_count) {
        Some(step) => tf(
            locale,
            "accountsPage.autoRefreshPreview",
            &[
                ("count", &eligible_count.to_string()),
                ("step", &step.to_string()),
            ],
        ),
        None => t(locale, "accountsPage.autoRefreshNoneEligible").to_string(),
    }
}

pub fn classify_refresh_error(err: &str) -> RefreshErrorKind {
    let msg = err.to_lowercase();
    if msg.contains("429")
        || msg.contains("rate limit")
        || msg.contains("rate_limit")
        || msg.contains("too many requests")
        || msg.contains("quota exceeded")
    {
        return RefreshErrorKind::RateLimited;
    }
    if msg.contains("login required:")
        || msg.contains("credential rejected:")
        || msg.contains("unauthorized")
        || msg.contains("invalid_grant")
        || msg.contains("reauth")
        || has_word_401(&msg)
    {
        return RefreshErrorKind::AuthRequired;
    }
    RefreshErrorKind::Transient
}

fn has_word_401(msg: &str) -> bool {
    msg.split(|c: char| !c.is_ascii_digit())
        .any(|part| part == "401")
}

pub fn compute_backoff_ms(kind: RefreshErrorKind, consecutive_errors: i32) -> i64 {
    let base_ms = if kind == RefreshErrorKind::RateLimited {
        DEFAULT_BASE_BACKOFF_MS
    } else {
        DEFAULT_TRANSIENT_BACKOFF_MS
    };
    let exp = (consecutive_errors - 1).clamp(0, 10) as u32;
    base_ms
        .saturating_mul(1i64 << exp)
        .min(DEFAULT_MAX_BACKOFF_MS)
}

/// An in-flight request skips one pick without changing the length of a full cycle.
pub(super) fn eligible_count(
    accounts: &[AccountView],
    slots: &HashMap<String, AutoRefreshSlot>,
    now_ms: i64,
) -> usize {
    let empty = HashSet::new();
    accounts
        .iter()
        .filter(|row| is_eligible_for_auto_refresh(row, slots.get(&row.id), now_ms, &empty))
        .count()
}

pub fn is_eligible_for_auto_refresh(
    account: &AccountView,
    slot: Option<&AutoRefreshSlot>,
    now_ms: i64,
    in_flight_ids: &HashSet<String>,
) -> bool {
    if account.requires_reauth {
        return false;
    }
    if slot.is_some_and(|slot| slot.is_forbidden) {
        return false;
    }
    if in_flight_ids.contains(&account.id) {
        return false;
    }
    if slot
        .and_then(|slot| slot.cooldown_until)
        .is_some_and(|until| until > now_ms)
    {
        return false;
    }
    true
}

pub fn pick_stale_accounts<'a>(
    candidates: impl IntoIterator<Item = &'a AccountView>,
    slots: &HashMap<String, AutoRefreshSlot>,
    now_ms: i64,
    in_flight_ids: &HashSet<String>,
    max_age_secs: i64,
) -> Vec<String> {
    let cutoff_ms = now_ms - max_age_secs.max(0) * 1000;
    let mut out = Vec::new();
    for account in candidates {
        let slot = slots.get(&account.id);
        if !is_eligible_for_auto_refresh(account, slot, now_ms, in_flight_ids) {
            continue;
        }
        let last_ms = slot.and_then(|slot| slot.last_refreshed_at).or_else(|| {
            let fetched = account
                .usage
                .as_ref()
                .map(|usage| usage.fetched_at)
                .unwrap_or(0);
            (fetched > 0).then_some(fetched * 1000)
        });
        if last_ms.is_none_or(|last| last <= cutoff_ms) {
            out.push(account.id.clone());
        }
    }
    out
}

fn reset_since_fetch_at(account: &AccountView, now_ms: i64) -> Option<i64> {
    let usage = account.usage.as_ref()?;
    if usage.fetched_at <= 0 {
        return None;
    }
    let mut earliest: Option<i64> = None;
    let ends = usage
        .windows
        .iter()
        .filter_map(|window| window.resets_at)
        .chain(subscription_expires_at(account));
    for ends_at in ends {
        if ends_at <= usage.fetched_at || ends_at * 1000 > now_ms {
            continue;
        }
        if earliest.is_none_or(|value| ends_at < value) {
            earliest = Some(ends_at);
        }
    }
    earliest
}

/// 选下一个刷新的账号：窗口/订阅过期插队，其余按 LRU（从未尝试/刷新过优先，其次最早者）。
pub fn pick_next_lru_account<'a>(
    candidates: impl IntoIterator<Item = &'a AccountView>,
    slots: &HashMap<String, AutoRefreshSlot>,
    now_ms: i64,
    in_flight_ids: &HashSet<String>,
) -> Option<String> {
    let mut best_id: Option<String> = None;
    let mut best_overdue = false;
    let mut oldest_at = i64::MAX;
    for account in candidates {
        let slot = slots.get(&account.id);
        if !is_eligible_for_auto_refresh(account, slot, now_ms, in_flight_ids) {
            continue;
        }
        let overdue = reset_since_fetch_at(account, now_ms).is_some();
        let attempted_at = slot.and_then(|slot| slot.last_attempted_at);
        let refreshed_at = slot.and_then(|slot| slot.last_refreshed_at);
        let slot_at = match (attempted_at, refreshed_at) {
            (Some(a), Some(r)) => Some(a.max(r)),
            (a, r) => a.or(r),
        };
        let fetched = account
            .usage
            .as_ref()
            .map(|usage| usage.fetched_at)
            .unwrap_or(0);
        let known_at = slot_at.or_else(|| (fetched > 0).then_some(fetched * 1000));
        let rank = known_at.unwrap_or(-1);
        let overtakes = overdue && !best_overdue;
        let same_class = overdue == best_overdue;
        if best_id.is_none() || overtakes || (same_class && rank < oldest_at) {
            oldest_at = rank;
            best_overdue = overdue;
            best_id = Some(account.id.clone());
        }
    }
    best_id
}

/// 本次步进间隔：Δt = max(T / N, minGap) * (1 ± jitter)。
pub fn compute_staggered_delay_ms(
    cycle_ms: i64,
    eligible_count: usize,
    min_gap_ms: i64,
    jitter_ratio: f64,
    random: f64,
) -> i64 {
    let divisor = eligible_count.max(1) as f64;
    let base_ms = (cycle_ms as f64 / divisor).max(min_gap_ms as f64);
    let factor = if jitter_ratio > 0.0 {
        1.0 + (random * 2.0 - 1.0) * jitter_ratio
    } else {
        1.0
    };
    ((base_ms * factor).round() as i64).max(500)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::{UsageSnapshot, UsageWindow};

    fn account(id: &str, fetched_at: i64, resets_at: Option<i64>) -> AccountView {
        AccountView {
            id: id.into(),
            agent: "codex".into(),
            usage: Some(UsageSnapshot {
                fetched_at,
                windows: vec![UsageWindow {
                    key: "five_hour".into(),
                    resets_at,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn normalize_and_classify() {
        assert_eq!(normalize_auto_refresh_ms(Some(30_000)), Some(30_000));
        assert_eq!(normalize_auto_refresh_ms(Some(12_345)), None);
        assert_eq!(
            classify_refresh_error("HTTP 429 too many requests"),
            RefreshErrorKind::RateLimited
        );
        assert_eq!(
            classify_refresh_error("login required: nope"),
            RefreshErrorKind::AuthRequired
        );
        assert_eq!(classify_refresh_error("boom"), RefreshErrorKind::Transient);
        assert_eq!(compute_backoff_ms(RefreshErrorKind::Transient, 1), 15_000);
        assert_eq!(
            compute_backoff_ms(RefreshErrorKind::RateLimited, 3),
            240_000
        );
    }

    #[test]
    fn auto_refresh_labels() {
        assert_eq!(format_auto_refresh_option(Locale::En, None), "Off");
        assert_eq!(format_auto_refresh_option(Locale::En, Some(30_000)), "30s");
        assert_eq!(format_auto_refresh_option(Locale::En, Some(60_000)), "1m");
        assert_eq!(format_auto_refresh_option(Locale::En, Some(900_000)), "15m");
        assert_eq!(auto_refresh_trigger_label(Locale::En, None), "Auto: Off");
        assert_eq!(
            auto_refresh_trigger_label(Locale::En, Some(60_000)),
            "Auto: 1m"
        );
        assert_eq!(auto_refresh_step_seconds(Some(30_000), 10), Some(3));
        assert_eq!(auto_refresh_step_seconds(Some(30_000), 100), Some(2));
        assert_eq!(auto_refresh_step_seconds(None, 10), None);
        assert_eq!(auto_refresh_step_seconds(Some(30_000), 0), None);
        assert_eq!(
            auto_refresh_preview_text(Locale::En, Some(30_000), 10),
            "10 eligible · ~1 every 3s"
        );
        assert_eq!(
            auto_refresh_preview_text(Locale::En, None, 0),
            "No eligible accounts"
        );
    }

    #[test]
    fn stale_and_lru_skip_ineligible_and_prefer_overdue() {
        let acct_a = account("a", 0, None);
        let slots = HashMap::new();
        let in_flight = HashSet::new();
        assert_eq!(
            pick_stale_accounts(std::slice::from_ref(&acct_a), &slots, 1000, &in_flight, 60),
            vec!["a"]
        );
        let fresh = account("c", 100, None);
        assert!(pick_stale_accounts(&[fresh], &slots, 100_000, &in_flight, 60).is_empty());
        let mut in_flight = HashSet::new();
        in_flight.insert("a".to_string());
        assert!(
            pick_stale_accounts(std::slice::from_ref(&acct_a), &slots, 1000, &in_flight, 60)
                .is_empty()
        );

        let mut overdue = account("b", 100, Some(150));
        overdue.usage.as_mut().unwrap().fetched_at = 100;
        assert_eq!(
            pick_next_lru_account(&[acct_a.clone(), overdue], &slots, 200_000, &HashSet::new()),
            Some("b".to_string())
        );
        assert_eq!(
            pick_next_lru_account(&[acct_a], &slots, 200_000, &HashSet::new()),
            Some("a".to_string())
        );
    }

    #[test]
    fn staggered_delay_respects_min_gap_and_jitter_bounds() {
        assert_eq!(
            compute_staggered_delay_ms(30_000, 10, 2_000, 0.0, 0.5),
            3_000
        );
        assert_eq!(
            compute_staggered_delay_ms(30_000, 100, 2_000, 0.0, 0.5),
            2_000
        );
        assert_eq!(
            compute_staggered_delay_ms(30_000, 10, 2_000, 0.15, 0.5),
            3_000
        );
        assert_eq!(
            compute_staggered_delay_ms(30_000, 10, 2_000, 0.15, 1.0),
            3_450
        );
    }
}
