//! 百分比、额度窗口的标签和顺序、金额文本、
//! 时长与日期戳、重置三态。

use chrono::{Datelike, Local, TimeZone, Timelike};

use crate::pages::accounts::types::{Credits, UsageUnit, UsageWindow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemainingTone {
    Ok,
    Warn,
    Amber,
    Danger,
}

pub fn remaining_tone(percent: f64) -> RemainingTone {
    if percent >= 80.0 {
        RemainingTone::Ok
    } else if percent >= 40.0 {
        RemainingTone::Warn
    } else if percent >= 10.0 {
        RemainingTone::Amber
    } else {
        RemainingTone::Danger
    }
}

/// 0..=100 夹紧。
pub fn clamp_percent(percent: f64) -> f64 {
    if !percent.is_finite() {
        0.0
    } else {
        percent.clamp(0.0, 100.0)
    }
}

/// 四舍五入到整数百分比。
pub fn percent_text(remaining_percent: f64) -> String {
    format!("{}%", clamp_percent(remaining_percent).round() as i64)
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
/// hex + 两位 alpha：把 palette 的实色降到 x% 底（GPUI rgb().alpha() 对位）。
pub fn with_alpha(hex: &str, alpha: f64) -> String {
    let byte = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    format!("{hex}{byte:02x}")
}

/// 窗口顺序：five_hour → week → 其它（保持域侧顺序）。
pub fn window_order(windows: &[UsageWindow]) -> Vec<UsageWindow> {
    let rank = |key: &str| match key {
        "five_hour" => 0,
        "week" => 1,
        _ => 2,
    };
    let mut indexed: Vec<(usize, &UsageWindow)> = windows.iter().enumerate().collect();
    indexed.sort_by(|(ia, a), (ib, b)| rank(&a.key).cmp(&rank(&b.key)).then(ia.cmp(ib)));
    indexed.into_iter().map(|(_, w)| w.clone()).collect()
}

/// 在计量的窗口：去掉上游停用的那些。
pub fn in_force_windows(windows: &[UsageWindow]) -> Vec<UsageWindow> {
    windows.iter().filter(|w| !w.disabled).cloned().collect()
}

const BUCKET_SUFFIXES: [&str; 4] = [" remaining", " left", " available", " limit"];

fn compact_bucket_segment(segment: &str) -> String {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_lowercase();
    let mut stripped = trimmed.to_string();
    for suffix in BUCKET_SUFFIXES {
        if lower.ends_with(suffix) && trimmed.len() >= suffix.len() {
            stripped = trimmed[..trimmed.len() - suffix.len()].trim().to_string();
            break;
        }
    }
    if stripped.is_empty() {
        return String::new();
    }
    let norm = stripped.to_lowercase();
    if ["five hour", "five-hour", "5 hour", "5-hour", "5 hours"].contains(&norm.as_str()) {
        return "5h".to_string();
    }
    if ["weekly", "week", "7 day", "7-day", "7 days"].contains(&norm.as_str()) {
        return "Weekly".to_string();
    }
    stripped
}

/// 已知窗口 key 的短标签（供应商 label 兜底与旧快照后缀归一）。
pub fn window_label(window: &UsageWindow) -> String {
    if window.key == "five_hour" {
        return "5h".to_string();
    }
    if window.key == "week" {
        return "Weekly".to_string();
    }
    if window.key == "month" {
        return "Monthly".to_string();
    }
    let raw = window.label.trim();
    if raw.is_empty() {
        return window.key.clone();
    }
    if let Some(sep) = raw.rfind(" · ")
        && sep > 0
    {
        let head = raw[..sep].trim();
        let tail = compact_bucket_segment(&raw[sep + " · ".len()..]);
        return if tail.is_empty() {
            head.to_string()
        } else {
            format!("{head} · {tail}")
        };
    }
    let compacted = compact_bucket_segment(raw);
    if compacted.is_empty() {
        raw.to_string()
    } else {
        compacted
    }
}

/// 数值文本：count 最多两位小数（去尾零），percent 带 %，usd-cents 折美元。
pub fn amount_text(value: f64, unit: UsageUnit) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    match unit {
        UsageUnit::UsdCents => {
            let sign = if value < 0.0 { "-" } else { "" };
            format!("{sign}${:.2}", value.abs() / 100.0)
        }
        UsageUnit::Percent => format!("{}%", value.round() as i64),
        UsageUnit::Count => {
            let fixed = format!("{value:.2}");
            let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
            trimmed.to_string()
        }
    }
}

/// 窗口 head 右侧的可选 chip（used 与 total 都有才有）。
pub fn window_chip(window: &UsageWindow) -> Option<String> {
    let (used, total) = (window.used?, window.total?);
    if window.unit == UsageUnit::UsdCents {
        return Some(format!(
            "{}/{}",
            amount_text(used, window.unit),
            amount_text(total, window.unit)
        ));
    }
    if window.unit == UsageUnit::Percent {
        return None;
    }
    Some(format!(
        "{}/{}",
        amount_text(used, UsageUnit::Count),
        amount_text(total, UsageUnit::Count)
    ))
}

pub struct CreditText {
    pub unlimited: bool,
    pub text: String,
}

/// credits 行：unlimited 交给调用方出「无限」，其余给数值文本。
pub fn credit_text(credits: &Credits) -> CreditText {
    if credits.unlimited || credits.remaining.is_none() {
        return CreditText {
            unlimited: credits.unlimited,
            text: if credits.unlimited {
                String::new()
            } else {
                "—".to_string()
            },
        };
    }
    CreditText {
        unlimited: false,
        text: amount_text(credits.remaining.unwrap_or_default(), credits.unit),
    }
}

pub fn format_credit_value(credits: &Credits, unlimited_label: &str) -> String {
    let value = credit_text(credits);
    if value.unlimited {
        unlimited_label.to_string()
    } else {
        value.text
    }
}

/// 剩余时长（"3d 4h" / "11m"）。
pub fn format_span(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0m".to_string();
    }
    let secs = seconds as i64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let minutes = (secs % 3600) / 60;
    if days > 0 {
        if hours > 0 {
            format!("{days}d {hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!("{hours}h {minutes}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{}m", minutes.max(1))
    }
}

/// 重置时刻的日期戳（本地时区）："11/18 09:30"。
pub fn format_stamp(unix_secs: i64) -> String {
    let Some(date) = Local.timestamp_opt(unix_secs, 0).single() else {
        return String::new();
    };
    format!(
        "{:02}/{:02} {:02}:{:02}",
        date.month(),
        date.day(),
        date.hour(),
        date.minute()
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResetState {
    None,
    Done,
    In { span: String, when: String },
}

pub fn reset_state(resets_at: Option<i64>, now_secs: i64) -> ResetState {
    let Some(resets_at) = resets_at else {
        return ResetState::None;
    };
    if resets_at <= 0 {
        return ResetState::None;
    }
    let remaining = resets_at - now_secs;
    if remaining <= 0 {
        return ResetState::Done;
    }
    ResetState::In {
        span: format_span(remaining as f64),
        when: format_stamp(resets_at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(key: &str, label: &str) -> UsageWindow {
        UsageWindow {
            key: key.into(),
            label: label.into(),
            remaining_percent: 50.0,
            ..Default::default()
        }
    }

    #[test]
    fn clamp_and_tone() {
        assert_eq!(clamp_percent(-5.0), 0.0);
        assert_eq!(clamp_percent(150.0), 100.0);
        assert_eq!(percent_text(77.6), "78%");
        assert_eq!(remaining_tone(85.0), RemainingTone::Ok);
        assert_eq!(remaining_tone(5.0), RemainingTone::Danger);
        assert_eq!(with_alpha("#112233", 0.0), "#11223300");
        assert_eq!(with_alpha("#112233", 0.5), "#11223380");
        assert_eq!(with_alpha("#112233", 2.0), "#112233ff");
    }

    #[test]
    fn window_order_puts_five_hour_then_week_then_rest() {
        let ws = vec![
            window("month", "Month"),
            window("week", "Weekly"),
            window("five_hour", "5h"),
        ];
        let ordered = window_order(&ws);
        assert_eq!(ordered[0].key, "five_hour");
        assert_eq!(ordered[1].key, "week");
        assert_eq!(ordered[2].key, "month");
        let mut disabled = window("other", "Other");
        disabled.disabled = true;
        assert_eq!(in_force_windows(&[ws[0].clone(), disabled]).len(), 1);
    }

    #[test]
    fn window_label_normalizes_and_splits() {
        assert_eq!(window_label(&window("five_hour", "whatever")), "5h");
        assert_eq!(window_label(&window("week", "x")), "Weekly");
        let gemini = window("bucket", "Gemini · Weekly");
        assert_eq!(window_label(&gemini), "Gemini · Weekly");
        let suffix = window("bucket", "5 hour remaining");
        assert_eq!(window_label(&suffix), "5h");
        assert_eq!(window_label(&window("bucket", "  ")), "bucket");
    }

    #[test]
    fn amount_and_credit_text() {
        assert_eq!(amount_text(1234.0, UsageUnit::UsdCents), "$12.34");
        assert_eq!(amount_text(3.5, UsageUnit::Count), "3.5");
        assert_eq!(amount_text(3.0, UsageUnit::Count), "3");
        assert_eq!(amount_text(77.6, UsageUnit::Percent), "78%");
        let c = Credits {
            unlimited: true,
            ..Default::default()
        };
        assert_eq!(format_credit_value(&c, "Unlimited"), "Unlimited");
        let c = Credits {
            remaining: Some(5.0),
            unit: UsageUnit::Count,
            ..Default::default()
        };
        assert_eq!(format_credit_value(&c, "Unlimited"), "5");
    }

    #[test]
    fn span_stamp_reset_state() {
        assert_eq!(format_span(0.0), "0m");
        assert_eq!(format_span(59.0), "1m");
        assert_eq!(format_span(125.0), "2m");
        assert_eq!(format_span(3600.0), "1h");
        assert_eq!(format_span(90000.0), "1d 1h");
        assert!(!format_stamp(0).is_empty());
        assert_eq!(reset_state(None, 100), ResetState::None);
        assert_eq!(reset_state(Some(90), 100), ResetState::Done);
        assert!(matches!(
            reset_state(Some(100000), 0),
            ResetState::In { .. }
        ));
    }
}
