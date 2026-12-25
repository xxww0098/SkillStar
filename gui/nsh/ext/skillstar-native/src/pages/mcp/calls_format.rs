//! MCP 调用监控的格式化纯函数。

use chrono::{Datelike, Local, TimeZone, Timelike};

use crate::i18n::Locale;
use crate::pages::mcp::mcp_strings::{ms, msf};
use crate::pages::mcp::types::McpPeriod;

/// `CALLS_REFRESH_MS`
pub(crate) const CALLS_REFRESH_MS: u64 = 20_000;
/// 路由端口窗口（ss-core MIN_PORT … u16::MAX）。
pub(crate) const MIN_PORT: u16 = 1024;
pub(crate) const MAX_PORT: u16 = 65_535;
/// 迷你柱状条轨道高度。
pub(crate) const SERIES_H: f32 = 60.0;

/// 按最短在前列出三个窗口。
pub(crate) const PERIODS: [McpPeriod; 3] = [McpPeriod::Day24h, McpPeriod::Week7d, McpPeriod::Month30d];

/// `periodLabel`
pub(crate) fn period_label(locale: Locale, period: McpPeriod) -> String {
    let key = match period {
        McpPeriod::Day24h => "callsPeriod24h",
        McpPeriod::Week7d => "callsPeriod7d",
        McpPeriod::Month30d => "callsPeriod30d",
    };
    ms(locale, key)
}

/// `rateText` —— 低于 10% 保留一位，以上取整。
pub(crate) fn rate_text(failed: f64, calls: f64) -> String {
    if calls <= 0.0 {
        return "0%".to_string();
    }
    let pct = (failed / calls) * 100.0;
    let rounded = if pct >= 10.0 {
        pct.round()
    } else {
        (pct * 10.0).round() / 10.0
    };
    if rounded.fract() == 0.0 {
        format!("{}%", rounded as i64)
    } else {
        format!("{rounded}%")
    }
}

/// `deltaText` —— 与上一个等长窗口比。
pub(crate) fn delta_text(locale: Locale, cur: f64, prev: f64) -> String {
    if cur == prev {
        return ms(locale, "callsDeltaFlat");
    }
    if prev == 0.0 {
        return format!("+{cur}");
    }
    // Math.round 在负半数处向正无穷取整，例如 -12.5% 显示 -12%。
    let change = (cur - prev) / prev * 100.0;
    let pct = if change.fract() == -0.5 {
        change.ceil()
    } else {
        change.round()
    };
    if pct == 0.0 {
        return ms(locale, "callsDeltaFlat");
    }
    if pct > 0.0 {
        format!("+{}%", pct as i64)
    } else {
        format!("{}%", pct as i64)
    }
}

/// `bucketLabel` —— 24h 用本机小时，其余用日历日月-日。
pub(crate) fn bucket_label(at_ms: f64, bucket: &str) -> String {
    if at_ms <= 0.0 {
        return String::new();
    }
    let Some(date) = Local.timestamp_millis_opt(at_ms as i64).single() else {
        return String::new();
    };
    if bucket == "day" {
        format!("{:02}-{:02}", date.month(), date.day())
    } else {
        format!("{:02}:00", date.hour())
    }
}

/// `relativeLabel` —— 传入 now 便于测试。
pub(crate) fn relative_label(locale: Locale, at_ms: f64, now_ms: f64) -> String {
    if at_ms <= 0.0 {
        return ms(locale, "callsNever");
    }
    let diff = now_ms - at_ms;
    if diff < 60_000.0 {
        return ms(locale, "callsJustNow");
    }
    if diff < 3_600_000.0 {
        return msf(
            locale,
            "callsMinutesAgo",
            &[("n", &(diff / 60_000.0).floor().to_string())],
        );
    }
    if diff < 86_400_000.0 {
        return msf(
            locale,
            "callsHoursAgo",
            &[("n", &(diff / 3_600_000.0).floor().to_string())],
        );
    }
    msf(
        locale,
        "callsDaysAgo",
        &[("n", &(diff / 86_400_000.0).floor().to_string())],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_and_delta_text_match_the_ts_examples() {
        assert_eq!(rate_text(0.0, 0.0), "0%");
        assert_eq!(rate_text(5.0, 100.0), "5%");
        assert_eq!(rate_text(1.0, 3.0), "33%");
        assert_eq!(rate_text(1.0, 1000.0), "0.1%");
        assert_eq!(
            delta_text(Locale::En, 5.0, 5.0),
            ms(Locale::En, "callsDeltaFlat")
        );
        assert_eq!(delta_text(Locale::En, 10.0, 0.0), "+10");
        assert_eq!(delta_text(Locale::En, 15.0, 10.0), "+50%");
        assert_eq!(delta_text(Locale::En, 9.0, 10.0), "-10%");
    }

    #[test]
    fn half_percent_changes_round_toward_the_larger_integer() {
        assert_eq!(delta_text(Locale::En, 7.0, 8.0), "-12%");
        assert_eq!(delta_text(Locale::En, 9.0, 8.0), "+13%");
        assert_eq!(
            delta_text(Locale::ZhCn, 199.0, 200.0),
            ms(Locale::ZhCn, "callsDeltaFlat")
        );
        assert_eq!(delta_text(Locale::En, 198.0, 201.0), "-1%");
    }

    #[test]
    fn labels_and_periods_follow_the_ts_helpers() {
        assert_eq!(period_label(Locale::En, McpPeriod::Day24h), "24h");
        assert_eq!(period_label(Locale::En, McpPeriod::Week7d), "7 days");
        assert_eq!(bucket_label(0.0, "hour"), "");
        assert!(!bucket_label(1_700_000_000_000.0, "day").is_empty());
        assert!(bucket_label(1_700_000_000_000.0, "hour").ends_with(":00"));
        assert_eq!(
            relative_label(Locale::En, 0.0, 1.0),
            ms(Locale::En, "callsNever")
        );
        assert_eq!(
            relative_label(Locale::En, 100_000.0, 100_000.0),
            ms(Locale::En, "callsJustNow")
        );
        assert!(relative_label(Locale::En, 1_000.0, 121_000.0).contains("2"));
        assert!(relative_label(Locale::En, 1_000.0, 7_201_000.0).contains("2"));
        assert!(relative_label(Locale::En, 1_000.0, 2.0 * 86_400_000.0 + 1_000.0).contains("2"));
    }
}
