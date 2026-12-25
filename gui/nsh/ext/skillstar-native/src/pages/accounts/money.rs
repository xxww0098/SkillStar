//! 金额读数怎么写成字、怎么比相等。

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::types::{MoneyReading, UsageSnapshot};

fn currency_symbol(currency: &str) -> Option<&'static str> {
    match currency {
        "CNY" => Some("¥"),
        "USD" => Some("$"),
        _ => None,
    }
}

/// 一笔钱写到分、四舍五入：`¥1.66`；负数带负号，读不出是 `—`。
pub fn money_text(amount: f64, currency: &str) -> String {
    if !amount.is_finite() {
        return "—".to_string();
    }
    let body = format!("{:.2}", amount.abs());
    let sign = if amount < 0.0 && body != "0.00" {
        "-"
    } else {
        ""
    };
    match currency_symbol(currency) {
        Some(symbol) => format!("{sign}{symbol}{body}"),
        None => format!("{sign}{currency} {body}"),
    }
}

fn reading_label_key(key: &str) -> Option<&'static str> {
    match key {
        "wallets" => Some("accountsPage.readingWallets"),
        "total_spend" => Some("accountsPage.readingTotalSpend"),
        "recent_spend" => Some("accountsPage.readingRecentSpend"),
        _ => None,
    }
}

/// 一行读数的叫法。
pub fn reading_label(locale: Locale, reading: &MoneyReading) -> String {
    match reading_label_key(&reading.key) {
        Some(key) => t(locale, key).to_string(),
        None => reading.label.clone(),
    }
}

/// 一行读数的值：几笔钱用「 / 」隔开，带请求数接在后面。
pub fn reading_value(locale: Locale, reading: &MoneyReading) -> String {
    let money = reading
        .amounts
        .iter()
        .map(|amount| money_text(amount.amount, &amount.currency))
        .collect::<Vec<_>>()
        .join(" / ");
    match reading.count {
        Some(count) => format!(
            "{money} / {}",
            tf(
                locale,
                "accountsPage.readingRequests",
                &[("count", &count.to_string())]
            )
        ),
        None => money,
    }
}

/// 一行读数写成一句：`叫法: 值`。
pub fn reading_text(locale: Locale, reading: &MoneyReading) -> String {
    format!(
        "{}: {}",
        reading_label(locale, reading),
        reading_value(locale, reading)
    )
}

/// 快照上的金额读数（没有就是空切片）。
pub fn reading_rows(usage: Option<&UsageSnapshot>) -> &[MoneyReading] {
    usage
        .and_then(|usage| usage.money_readings.as_deref())
        .unwrap_or(&[])
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块")]
/// 两份读数是否相同：逐行比 key、叫法、几笔钱、请求数。
pub fn readings_equal(a: Option<&[MoneyReading]>, b: Option<&[MoneyReading]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|(row, other)| {
                    row.key == other.key
                        && row.label == other.label
                        && row.count == other.count
                        && row.amounts.len() == other.amounts.len()
                        && row
                            .amounts
                            .iter()
                            .zip(&other.amounts)
                            .all(|(x, y)| x.amount == y.amount && x.currency == y.currency)
                })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::MoneyAmount;

    fn reading(key: &str, amounts: Vec<MoneyAmount>, count: Option<u64>) -> MoneyReading {
        MoneyReading {
            key: key.into(),
            label: "L".into(),
            amounts,
            count,
        }
    }

    #[test]
    fn money_text_rounds_and_signs() {
        assert_eq!(money_text(1.66, "CNY"), "¥1.66");
        assert_eq!(money_text(1.66, "USD"), "$1.66");
        assert_eq!(money_text(-1.66, "USD"), "-$1.66");
        assert_eq!(money_text(-0.001, "USD"), "$0.00");
        assert_eq!(money_text(2.0, "EUR"), "EUR 2.00");
        assert_eq!(money_text(f64::NAN, "USD"), "—");
    }

    #[test]
    fn reading_text_joins_amounts_and_count() {
        let row = reading(
            "wallets",
            vec![
                MoneyAmount {
                    amount: 1.66,
                    currency: "CNY".into(),
                },
                MoneyAmount {
                    amount: 0.02,
                    currency: "CNY".into(),
                },
            ],
            Some(27),
        );
        let text = reading_text(Locale::En, &row);
        assert!(text.contains("¥1.66 / ¥0.02"), "got {text}");
        assert!(text.contains("27"), "got {text}");
        assert!(reading_label(Locale::En, &row).contains("Top-up"));
    }

    #[test]
    fn readings_equal_compares_shapes() {
        let a = vec![reading(
            "k",
            vec![MoneyAmount {
                amount: 1.0,
                currency: "USD".into(),
            }],
            None,
        )];
        let b = a.clone();
        assert!(readings_equal(Some(&a), Some(&b)));
        let c = vec![reading(
            "k",
            vec![MoneyAmount {
                amount: 2.0,
                currency: "USD".into(),
            }],
            None,
        )];
        assert!(!readings_equal(Some(&a), Some(&c)));
        assert!(readings_equal(None, None));
        assert!(!readings_equal(Some(&a), None));
        assert!(reading_rows(None).is_empty());
    }
}
