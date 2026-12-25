//! 重置卡的纯判读切片：能花的卡、默认选哪种、确认卡正文。

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::display::{reset_card_count, reset_card_expiry};
use crate::pages::accounts::logic::{ResetState, reset_state};
use crate::pages::accounts::types::{AccountView, UsageSnapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsableResetCard {
    pub key: String,
    pub label: String,
    pub count: u32,
}

/// 这一类卡的叫法（提示和确认卡共用）。
pub fn reset_card_kind_label(locale: Locale, key: &str) -> &'static str {
    if key == "five_hour" {
        t(locale, "accountsPage.resetCardKindFiveHour")
    } else if key == "week" || key.is_empty() {
        t(locale, "accountsPage.resetCardKindWeek")
    } else {
        t(locale, "accountsPage.resetCardKindAny")
    }
}

/// 能花的几种卡，按域层给的次序（5 小时在前、周在后）。
pub fn usable_reset_cards(locale: Locale, account: Option<&AccountView>) -> Vec<UsableResetCard> {
    let Some(account) = account else {
        return Vec::new();
    };
    if account.supports_reset_card != Some(true) {
        return Vec::new();
    }
    let Some(usage) = account.usage.as_ref() else {
        return Vec::new();
    };
    let mut kinds: Vec<UsableResetCard> = usage
        .reset_credit_kinds
        .as_ref()
        .map(|raw| {
            raw.iter()
                .filter(|kind| kind.count > 0)
                .map(|kind| UsableResetCard {
                    key: kind.key.clone(),
                    label: reset_card_kind_label(locale, &kind.key).to_string(),
                    count: kind.count,
                })
                .collect()
        })
        .unwrap_or_default();
    if kinds.is_empty()
        && let Some(total) = reset_card_count(Some(usage))
        && total > 0
    {
        kinds.push(UsableResetCard {
            key: String::new(),
            label: reset_card_kind_label(locale, "").to_string(),
            count: total,
        });
    }
    kinds
}

/// 两种都能花时先选中哪一种：它回满的那个窗口剩得最少的那种；对不上窗口就按次序。
pub fn default_reset_card(account: Option<&AccountView>, cards: &[UsableResetCard]) -> String {
    let windows = account
        .and_then(|account| account.usage.as_ref())
        .map(|usage| usage.windows.as_slice())
        .unwrap_or(&[]);
    let left = |card: &UsableResetCard| -> f64 {
        windows
            .iter()
            .find(|window| window.key == card.key)
            .map_or(f64::INFINITY, |window| window.remaining_percent)
    };
    let mut best = cards.first();
    for card in cards.iter().skip(1) {
        if let Some(current) = best
            && left(card) < left(current)
        {
            best = Some(card);
        }
    }
    best.map(|card| card.key.clone()).unwrap_or_default()
}

/// 确认卡正文：花哪一种，回满哪个额度。
pub fn use_reset_card_body(locale: Locale, card: &UsableResetCard) -> String {
    let key = match card.key.as_str() {
        "five_hour" => "accountsPage.resetCardUseBodyFiveHour",
        "week" => "accountsPage.resetCardUseBodyWeek",
        _ => "accountsPage.resetCardUseBodyAny",
    };
    tf(
        locale,
        key,
        &[
            ("kind", card.label.as_str()),
            ("count", &card.count.to_string()),
        ],
    )
}

/// 重置卡提示的各行；没有可提示的过期时刻时为 None。
pub fn reset_card_tip(
    locale: Locale,
    usage: Option<&UsageSnapshot>,
    now_secs: i64,
) -> Option<Vec<String>> {
    let groups = reset_card_groups(locale, usage);
    let mut tips = Vec::new();
    for (label, expires_at_per_card) in &groups {
        for (expires_at, share) in card_runs(expires_at_per_card) {
            let ResetState::In { span, when } = reset_state(Some(expires_at), now_secs) else {
                continue;
            };
            let line = if share > 1 {
                tf(
                    locale,
                    "accountsPage.resetCardExpiresShared",
                    &[
                        ("kind", label.as_str()),
                        ("count", &share.to_string()),
                        ("when", when.as_str()),
                        ("span", span.as_str()),
                    ],
                )
            } else {
                tf(
                    locale,
                    "accountsPage.resetCardExpires",
                    &[
                        ("kind", label.as_str()),
                        ("when", when.as_str()),
                        ("span", span.as_str()),
                    ],
                )
            };
            tips.push(line);
        }
    }
    if tips.is_empty() { None } else { Some(tips) }
}

fn reset_card_groups(locale: Locale, usage: Option<&UsageSnapshot>) -> Vec<(String, Vec<i64>)> {
    let raw = usage.and_then(|usage| usage.reset_credit_kinds.as_ref());
    let Some(raw) = raw else {
        let soonest = reset_card_expiry(usage);
        let mut list = Vec::new();
        if let Some(stamp) = soonest {
            list.push(stamp);
        }
        return vec![(reset_card_kind_label(locale, "").to_string(), list)];
    };
    let mut groups = Vec::new();
    for kind in raw {
        if kind.count == 0 {
            continue;
        }
        let mut each: Vec<i64> = kind
            .expires_at_per_card
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|stamp| *stamp > 0)
            .collect();
        each.sort_unstable();
        if each.is_empty()
            && let Some(stamp) = kind.expires_at.filter(|stamp| *stamp > 0)
        {
            each.push(stamp);
        }
        groups.push((reset_card_kind_label(locale, &kind.key).to_string(), each));
    }
    groups
}

fn card_runs(expires_at_per_card: &[i64]) -> Vec<(i64, u32)> {
    let mut runs: Vec<(i64, u32)> = Vec::new();
    for expires_at in expires_at_per_card {
        match runs.last_mut() {
            Some(last) if last.0 == *expires_at => last.1 += 1,
            _ => runs.push((*expires_at, 1)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::{ResetCardKind, UsageSnapshot};

    fn account(
        reset_credit_kinds: Option<Vec<ResetCardKind>>,
        reset_credits: Option<u32>,
    ) -> AccountView {
        AccountView {
            supports_reset_card: Some(true),
            usage: Some(UsageSnapshot {
                reset_credit_kinds,
                reset_credits,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn usable_reset_cards_uses_kinds_then_total_fallback() {
        let kinds = account(
            Some(vec![
                ResetCardKind {
                    key: "five_hour".into(),
                    count: 2,
                    ..Default::default()
                },
                ResetCardKind {
                    key: "week".into(),
                    count: 0,
                    ..Default::default()
                },
            ]),
            None,
        );
        let cards = usable_reset_cards(Locale::En, Some(&kinds));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].key, "five_hour");
        assert_eq!(cards[0].count, 2);

        let total_only = account(None, Some(3));
        let cards = usable_reset_cards(Locale::En, Some(&total_only));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].key, "");
        assert_eq!(cards[0].count, 3);

        let mut not_supported = total_only.clone();
        not_supported.supports_reset_card = Some(false);
        assert!(usable_reset_cards(Locale::En, Some(&not_supported)).is_empty());
    }

    #[test]
    fn default_reset_card_picks_window_with_least_remaining() {
        let mut account = account(
            Some(vec![ResetCardKind {
                key: "five_hour".into(),
                count: 1,
                ..Default::default()
            }]),
            None,
        );
        account.usage.as_mut().unwrap().windows = vec![
            crate::pages::accounts::types::UsageWindow {
                key: "five_hour".into(),
                remaining_percent: 20.0,
                ..Default::default()
            },
            crate::pages::accounts::types::UsageWindow {
                key: "week".into(),
                remaining_percent: 80.0,
                ..Default::default()
            },
        ];
        let cards = vec![
            UsableResetCard {
                key: "five_hour".into(),
                label: "5h".into(),
                count: 1,
            },
            UsableResetCard {
                key: "week".into(),
                label: "7d".into(),
                count: 1,
            },
        ];
        assert_eq!(default_reset_card(Some(&account), &cards), "five_hour");
        assert!(use_reset_card_body(Locale::En, &cards[0]).contains("5h"));
    }

    #[test]
    fn reset_card_tip_groups_shared_stamps_and_skips_expired() {
        let usage = UsageSnapshot {
            reset_credit_kinds: Some(vec![ResetCardKind {
                key: "week".into(),
                count: 3,
                expires_at_per_card: Some(vec![100_000, 100_000, 200_000]),
                ..Default::default()
            }]),
            ..Default::default()
        };
        let tips = reset_card_tip(Locale::En, Some(&usage), 50_000).unwrap();
        assert_eq!(tips.len(), 2);
        assert!(tips[0].contains("x2"), "got {:?}", tips[0]);
        assert!(reset_card_tip(Locale::En, Some(&usage), 500_000).is_none());
    }
}
