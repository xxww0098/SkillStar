//! 窗口周期时长、匀速线位置与牌面读数。

use chrono::{Datelike, TimeZone};

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::logic::{clamp_percent, format_span, format_stamp, window_label};
use crate::pages::accounts::types::{AccountView, UsageWindow};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

fn canonical_word(word: &str) -> &str {
    match word {
        "hour" | "hours" => "h",
        "week" | "weekly" => "w",
        "month" | "monthly" => "mo",
        "day" | "days" => "d",
        "five" => "5",
        "seven" => "7",
        "thirty" => "30",
        _ => word,
    }
}

fn tokens_of(raw: &str) -> Vec<String> {
    let lower = raw.to_lowercase();
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in lower.chars() {
        if ch.is_ascii_alphabetic() || ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            tokens.push(canonical_word(&cur).to_string());
            cur.clear();
        }
    }
    if !cur.is_empty() {
        tokens.push(canonical_word(&cur).to_string());
    }
    tokens
}

fn period_at(tokens: &[String]) -> Option<i64> {
    const STATUS_WORDS: [&str; 5] = ["remaining", "left", "available", "limit", "quota"];
    let mut end = tokens.len();
    while end > 0 && STATUS_WORDS.contains(&tokens[end - 1].as_str()) {
        end -= 1;
    }
    // 周期词分开写与连着写都认：Antigravity 的桶把数字和单位连着写（key `gemini-5h`、
    // 名称「Gemini Models · 5h」），只认 `5 h` 的话它的 5 小时窗口就没有匀速线。
    let spans: [(&str, i64); 8] = [
        ("5 h", 5 * HOUR),
        ("5h", 5 * HOUR),
        ("w", 7 * DAY),
        ("7 d", 7 * DAY),
        ("7d", 7 * DAY),
        ("mo", 30 * DAY),
        ("30 d", 30 * DAY),
        ("30d", 30 * DAY),
    ];
    for (name, span) in spans {
        let parts: Vec<&str> = name.split(' ').collect();
        if end >= parts.len()
            && parts
                .iter()
                .enumerate()
                .all(|(i, part)| tokens[end - parts.len() + i] == *part)
        {
            return Some(span);
        }
    }
    None
}

fn exact_span_secs(window: &UsageWindow) -> Option<i64> {
    let (resets_at, starts_at) = (window.resets_at?, window.starts_at?);
    if resets_at <= 0 || starts_at <= 0 || starts_at >= resets_at {
        return None;
    }
    Some(resets_at - starts_at)
}

/// 窗口时长：exact span → key 周期词 → label 周期词；都认不出 None。
pub fn window_span_secs(window: &UsageWindow) -> Option<i64> {
    exact_span_secs(window)
        .or_else(|| period_at(&tokens_of(&window.key)))
        .or_else(|| period_at(&tokens_of(&window_label(window))))
}

pub fn is_expiring(window: &UsageWindow) -> bool {
    window.expiring
}

fn window_ends_at(window: &UsageWindow) -> Option<i64> {
    window.resets_at.filter(|at| *at > 0)
}

/// 匀速线位置（0..=100，自轨道左端量起）：剩余时间占窗口时长比例。
pub fn time_line_percent(window: &UsageWindow, now_secs: i64) -> Option<f64> {
    let span = window_span_secs(window)?;
    let resets_at = window_ends_at(window)?;
    if is_expiring(window) && now_secs >= resets_at {
        return None;
    }
    let next_reset = if now_secs < resets_at {
        resets_at
    } else {
        let cycles = (now_secs - resets_at) / span;
        resets_at + (cycles + 1) * span
    };
    Some(clamp_percent(
        ((next_reset - now_secs) as f64 / span as f64) * 100.0,
    ))
}

pub fn reset_countdown_text(
    locale: Locale,
    resets_at: Option<i64>,
    now_secs: i64,
) -> Option<String> {
    let resets_at = resets_at.filter(|at| *at > 0)?;
    let remaining = resets_at - now_secs;
    Some(if remaining <= 0 {
        t(locale, "accountsPage.resetDone").to_string()
    } else {
        format_span(remaining as f64)
    })
}

/// 到期日的牌面写法：同一年写月-日时分，跨年写年/月/日。
pub fn expiry_stamp(expires_at: i64, now_secs: i64) -> String {
    let Some(expires) = chrono::Local.timestamp_opt(expires_at, 0).single() else {
        return String::new();
    };
    let Some(now) = chrono::Local.timestamp_opt(now_secs, 0).single() else {
        return String::new();
    };
    if expires.year() == now.year() {
        format_stamp(expires_at)
    } else {
        format!(
            "{}/{:02}/{:02}",
            expires.year(),
            expires.month(),
            expires.day()
        )
    }
}

pub fn plate_text(locale: Locale, window: &UsageWindow, now_secs: i64) -> Option<String> {
    let ends_at = window_ends_at(window)?;
    if !is_expiring(window) {
        return reset_countdown_text(locale, Some(ends_at), now_secs);
    }
    Some(if ends_at <= now_secs {
        t(locale, "accountsPage.windowExpired").to_string()
    } else {
        expiry_stamp(ends_at, now_secs)
    })
}

pub fn subscription_expires_at(account: &AccountView) -> Option<i64> {
    account
        .usage
        .as_ref()
        .and_then(|usage| usage.subscription_expires_at)
        .filter(|at| *at > 0)
}

pub fn subscription_text(locale: Locale, expires_at: i64, now_secs: i64) -> String {
    if expires_at <= now_secs {
        return t(locale, "accountsPage.subscriptionExpired").to_string();
    }
    tf(
        locale,
        "accountsPage.subscriptionExpires",
        &[("date", &expiry_stamp(expires_at, now_secs))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(key: &str, label: &str, resets: i64) -> UsageWindow {
        UsageWindow {
            key: key.into(),
            label: label.into(),
            resets_at: Some(resets),
            remaining_percent: 50.0,
            ..Default::default()
        }
    }

    #[test]
    fn window_span_prefers_exact_then_key_then_label() {
        let mut w = window("five_hour", "", 36000);
        assert_eq!(window_span_secs(&w), Some(5 * HOUR));
        w.starts_at = Some(36000 - 3600);
        assert_eq!(window_span_secs(&w), Some(3600));
        let g = window("bucket", "Gemini · Weekly", 1_000_000);
        assert_eq!(window_span_secs(&g), Some(7 * DAY));
        assert_eq!(window_span_secs(&window("x", "y", 10)), None);
    }

    #[test]
    fn a_period_written_together_still_names_the_span() {
        // 真机 2026-12-18（Antigravity Ultra）：key `gemini-5h`、名称「Gemini Models · 5h」，
        // 数字和单位连着写；周窗口的 key `3p-weekly` 照旧认得出。
        let five_hour = window("gemini-5h", "Gemini Models · 5h", 5 * HOUR);
        assert_eq!(window_span_secs(&five_hour), Some(5 * HOUR));
        assert_eq!(time_line_percent(&five_hour, 2 * HOUR), Some(60.0));
        let by_label = window("bucket", "Claude and GPT models · 5h", 5 * HOUR);
        assert_eq!(window_span_secs(&by_label), Some(5 * HOUR));
        let week = window("3p-weekly", "Claude and GPT models · Weekly", 7 * DAY);
        assert_eq!(window_span_secs(&week), Some(7 * DAY));
        // 连写的也不是周期词就不认：光一个数字成不了时长。
        let not_a_period = window("gpt-5", "GPT-5", 10);
        assert_eq!(window_span_secs(&not_a_period), None);
    }

    #[test]
    fn time_line_percent_moves_left_with_time() {
        let w = window("five_hour", "", 36000);
        assert_eq!(time_line_percent(&w, 0), Some(100.0));
        assert_eq!(time_line_percent(&w, 18000), Some(100.0));
        assert_eq!(time_line_percent(&w, 27000), Some(50.0));
        let mut exp = window("five_hour", "", 1000);
        exp.expiring = true;
        assert_eq!(time_line_percent(&exp, 1001), None);
    }

    #[test]
    fn plate_text_covers_reset_and_expiry() {
        let w = window("five_hour", "", 36000);
        assert_eq!(
            reset_countdown_text(Locale::En, Some(36000), 0),
            Some("10h".into())
        );
        assert_eq!(reset_countdown_text(Locale::En, Some(0), 0), None);
        assert_eq!(plate_text(Locale::En, &w, 0), Some("10h".into()));
        let mut exp = window("five_hour", "", 1000);
        exp.expiring = true;
        assert_eq!(plate_text(Locale::En, &exp, 2000), Some("Expired".into()));
        assert!(!expiry_stamp(1_000_000, 0).is_empty());
    }

    #[test]
    fn subscription_helpers() {
        let mut a = AccountView::default();
        assert_eq!(subscription_expires_at(&a), None);
        a.usage = Some(crate::pages::accounts::types::UsageSnapshot {
            subscription_expires_at: Some(100),
            ..Default::default()
        });
        assert_eq!(subscription_expires_at(&a), Some(100));
        assert_eq!(
            subscription_text(Locale::En, 100, 200),
            t(Locale::En, "accountsPage.subscriptionExpired")
        );
        assert!(subscription_text(Locale::En, 100000, 0).contains("Ends"));
    }
}
