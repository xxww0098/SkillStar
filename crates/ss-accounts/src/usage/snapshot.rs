//! What one quota read produced: a plain data model the cards render.

use serde::{Deserialize, Serialize};

/// How a window's numbers are meant to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UsageUnit {
    /// Only a percentage is known.
    Percent,
    /// A count (requests, points, credits) with `used` / `total`.
    Count,
    /// Money in cents (the provider's own unit), rendered as dollars.
    UsdCents,
}

/// One quota window: the 5-hour rule, the weekly cap, a monthly allowance, or
/// a per-model bucket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    /// Stable key the UI and the account layer branch on
    /// (`five_hour`, `week`, `month`, or the provider's model id).
    pub key: String,
    /// What the provider calls this window; the UI may localise known keys.
    pub label: String,
    /// Remaining share, 0..=100. Always remaining, never used.
    pub remaining_percent: f32,
    #[serde(default)]
    pub used: Option<f64>,
    #[serde(default)]
    pub total: Option<f64>,
    pub unit: UsageUnit,
    /// Unix seconds when the window ends: a reset, or the expiry when
    /// `expiring`.
    #[serde(default)]
    pub resets_at: Option<i64>,
    /// Unix seconds when the window opened, when the provider says so (the
    /// start of a billing period). With `resets_at` it is the window's real
    /// length: a billing month is 28..31 days, not a nominal 30.
    #[serde(default)]
    pub starts_at: Option<i64>,
    /// The allowance does not start over when the window ends: a trial, a
    /// bonus grant, a prepaid package. `resets_at` is then the expiry the
    /// provider reported — never counted forward from anything — and the UI
    /// reads the plate as the expiry date. A window that resets leaves it out.
    #[serde(default, skip_serializing_if = "is_false")]
    pub expiring: bool,
    /// 上游把这一窗口停用了，它此刻不计量：Antigravity 的周额度用尽后，5 小时那一桶
    /// 带 `disabled: true`（"the 5-hour limit does not currently apply"）。这时
    /// `remaining_percent` 是上游照给的占位份额（真机是 100），不是说还能用多少：界面
    /// 不画条、匀速线与牌，只留一行「暂不适用」，综合配额也不算它。在计量的窗口不带
    /// 这个字段（不序列化，旧快照读作 `false`）。
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
}

/// Keeps `expiring` and `disabled` out of the JSON for the windows they do not describe:
/// the ones that reset, and the ones that are in force.
fn is_false(value: &bool) -> bool {
    !*value
}

/// Points or credits that are not a window (Codex credits, Grok reset cards).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub label: String,
    /// `None` means unlimited.
    #[serde(default)]
    pub remaining: Option<f64>,
    #[serde(default)]
    pub unlimited: bool,
    pub unit: UsageUnit,
}

/// One amount of money, in its currency's main unit (CNY yuan, USD dollars).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyAmount {
    pub amount: f64,
    /// ISO 4217 code: `CNY`, `USD`.
    pub currency: String,
}

/// One line of money the account holds or has spent, where the provider keeps a wallet
/// instead of quota windows (DeepSeek). Not a window: nothing here starts over, so there is
/// no percentage and no reset to draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyReading {
    /// Stable key the page localises: `wallets`, `total_spend`, `recent_spend`.
    pub key: String,
    /// What the line reads; the page localises known keys.
    pub label: String,
    /// The amounts on the line, as many as the key names: the wallet line carries the
    /// topped-up balance, then the bonus balance.
    pub amounts: Vec<MoneyAmount>,
    /// The requests behind a period's spend, when the provider counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
}

/// One kind of banked reset card: the quota window it resets, how many are
/// still usable, and when each of them lapses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetCardKind {
    /// The window these cards reset, spelled like `UsageWindow::key`
    /// (`five_hour`, `week`). Empty for cards the provider does not sort into
    /// windows, it granting a single kind of card (Codex). Antigravity names
    /// what a card refills by every window it covers: one refilling both is
    /// `five_hour+week`, and one whose buckets cannot be read back to a
    /// window is `unknown`.
    pub key: String,
    /// Cards of this kind still usable.
    pub count: u64,
    /// Unix seconds when the soonest of them expires. Absent when the provider
    /// does not date its cards.
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// When each dated card of this kind expires, unix seconds, soonest first
    /// and one entry per card: cards lapsing together repeat the same second.
    /// Shorter than `count` only when the provider dates some of its cards and
    /// not others. Empty for a kind stored before this existed or one the
    /// provider does not date: `expires_at` then speaks for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expires_at_per_card: Vec<i64>,
}

/// What the card offers to do about [`UsageSnapshot::error`]: the provider's
/// own name for the step it asked for, and the link that does it. Antigravity's
/// "Verify your account" is the first case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAction {
    pub label: String,
    pub url: String,
}

/// One quota read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    /// Unix seconds when the read happened.
    pub fetched_at: i64,
    #[serde(default)]
    pub windows: Vec<UsageWindow>,
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub credits: Option<Credits>,
    /// Why the numbers are stale: set while the last read failed in a way
    /// that does not heal by itself (`Unreadable`, `ActionRequired`).
    #[serde(default)]
    pub error: Option<String>,
    /// Antigravity only: the account holds a Google Cloud ToS tier, which is
    /// what decides between the daily and the production Cloud Code endpoint.
    /// Kept on the snapshot so the card can show it and the next read can route
    /// without asking the provider again. Absent for every other agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gcp_tos: Option<bool>,
    /// Available banked reset cards: Codex's `rate_limit_reset_credits.available_count`,
    /// ZCode's unexpired `coding-plan/reset/status` opportunities, Antigravity's
    /// unexpired `bankedResets` counts. Absent for every other agent, and when
    /// the provider's reset endpoint could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_credits: Option<u64>,
    /// When the available reset cards expire, unix seconds: the soonest of them,
    /// which is the one that decides how long the row is worth anything. Absent
    /// when the provider does not date its cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_credits_expires_at: Option<i64>,
    /// The same cards split by the window they reset, each of them dated on its
    /// own: one entry per kind that still has a usable card. It is the
    /// breakdown behind the two numbers above: the counts add up to
    /// `reset_credits` and the earliest `expires_at` is
    /// `reset_credits_expires_at`. A provider that banks separate kinds lists
    /// each (ZCode's five-hour and weekly resets); one that grants a single
    /// kind lists it under an empty key (Codex); one whose cards each refill
    /// a set of limits keys them by every window they refill (Antigravity).
    /// Absent when the cards were not read, or came only as a bare count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_credit_kinds: Option<Vec<ResetCardKind>>,
    /// When the account's paid plan stops being paid for, unix seconds: the
    /// end of the period the provider was paid for, copied from the
    /// provider's own field and never counted forward from anything. A plan
    /// that renews itself renews at this moment, so it doubles as the renewal
    /// date; one that does not ends here. Absent when the provider does not
    /// date its plans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_expires_at: Option<i64>,
    /// Where the user acts on `error`, when the provider linked to the step it
    /// asked for first (verify the account). Absent for every other failure,
    /// and gone as soon as a read no longer ends in that step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<UsageAction>,
    /// Money the account holds or has spent, where the provider keeps a wallet instead of
    /// quota windows: DeepSeek's topped-up and bonus balance, what it has spent in all, and
    /// its spend over the recent month with the requests behind it. Empty for every other
    /// agent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub money_readings: Vec<MoneyReading>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_written_before_gcp_tos_existed_still_loads() {
        let stored = r#"{"fetchedAt":1,"windows":[{"key":"month","label":"Monthly","remainingPercent":50,"unit":"percent","resetsAt":10}],"plan":"PRO"}"#;
        let snapshot: UsageSnapshot = serde_json::from_str(stored).expect("an old snapshot");
        assert_eq!(snapshot.plan.as_deref(), Some("PRO"));
        assert_eq!(snapshot.gcp_tos, None);
        assert_eq!(snapshot.reset_credits, None);
        assert_eq!(snapshot.reset_credits_expires_at, None);
        assert_eq!(snapshot.reset_credit_kinds, None);
        assert_eq!(
            snapshot.windows[0].starts_at, None,
            "a window stored before starts_at existed still loads"
        );
        assert!(
            !snapshot.windows[0].expiring,
            "a window stored before expiring existed reads as one that resets"
        );
        assert!(
            !snapshot.windows[0].disabled,
            "a window stored before disabled existed reads as one that is in force"
        );
    }

    #[test]
    fn a_window_start_serialises_as_camel_case() {
        let window = UsageWindow {
            key: "auto".to_string(),
            label: "Auto + Composer".to_string(),
            remaining_percent: 99.0,
            used: None,
            total: None,
            unit: UsageUnit::Percent,
            resets_at: Some(20),
            starts_at: Some(10),
            expiring: false,
            disabled: false,
        };
        let json = serde_json::to_string(&window).expect("json");
        assert!(json.contains("\"resetsAt\":20"), "{json}");
        assert!(json.contains("\"startsAt\":10"), "{json}");
        assert!(
            !json.contains("\"expiring\""),
            "a window that resets reads the same as before the flag existed: {json}"
        );
        assert!(
            !json.contains("\"disabled\""),
            "a window in force reads the same as before the flag existed: {json}"
        );
        let decoded: UsageWindow = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded, window);
    }

    #[test]
    fn an_expiring_window_says_so_and_keeps_its_expiry_as_the_window_end() {
        let window = UsageWindow {
            key: "bonus".to_string(),
            label: "Trial credits".to_string(),
            remaining_percent: 100.0,
            used: Some(0.0),
            total: Some(500.0),
            unit: UsageUnit::Count,
            resets_at: Some(1_827_627_514),
            starts_at: Some(1_796_091_543),
            expiring: true,
            disabled: false,
        };
        let json = serde_json::to_string(&window).expect("json");
        assert!(
            json.contains("\"resetsAt\":1827627514,\"startsAt\":1796091543,\"expiring\":true"),
            "{json}"
        );
        let decoded: UsageWindow = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded, window);
    }

    #[test]
    fn a_disabled_window_says_so_and_keeps_the_share_the_provider_gave() {
        // 真机 2026-12-13（Ultra，周额度用尽）：上游照给 `remainingFraction: 1`，另加
        // `disabled: true`。份额原样留着，由读的人看那一位决定画不画。
        let window = UsageWindow {
            key: "gemini-5h".to_string(),
            label: "Gemini Models · 5h".to_string(),
            remaining_percent: 100.0,
            used: Some(0.0),
            total: Some(100.0),
            unit: UsageUnit::Percent,
            resets_at: Some(1_797_134_259),
            starts_at: None,
            expiring: false,
            disabled: true,
        };
        let json = serde_json::to_string(&window).expect("json");
        assert!(json.contains("\"disabled\":true"), "{json}");
        assert!(
            !json.contains("\"expiring\""),
            "being out of force is not expiring: {json}"
        );
        let decoded: UsageWindow = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded, window);
    }

    #[test]
    fn gcp_tos_serialises_as_camel_case_and_stays_out_when_unknown() {
        let known = UsageSnapshot {
            fetched_at: 1,
            gcp_tos: Some(true),
            reset_credits: Some(2),
            reset_credits_expires_at: Some(1_797_955_199),
            reset_credit_kinds: Some(vec![ResetCardKind {
                key: "five_hour".to_string(),
                count: 1,
                expires_at: Some(1_797_955_199),
                expires_at_per_card: vec![1_797_955_199],
            }]),
            ..UsageSnapshot::default()
        };
        let json = serde_json::to_string(&known).expect("json");
        assert!(json.contains("\"gcpTos\":true"), "{json}");
        assert!(json.contains("\"resetCredits\":2"), "{json}");
        assert!(
            json.contains("\"resetCreditsExpiresAt\":1797955199"),
            "{json}"
        );
        assert!(
            json.contains(
                "\"resetCreditKinds\":[{\"key\":\"five_hour\",\"count\":1,\"expiresAt\":1797955199,\"expiresAtPerCard\":[1797955199]}]"
            ),
            "{json}"
        );
        let decoded: UsageSnapshot = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded.gcp_tos, Some(true));
        assert_eq!(decoded.reset_credits, Some(2));
        assert_eq!(decoded.reset_credits_expires_at, Some(1_797_955_199));
        assert_eq!(decoded.reset_credit_kinds, known.reset_credit_kinds);

        // A kind the provider does not date still loads without its expiry, and
        // one stored before the cards were dated one by one loads without them:
        // its soonest `expires_at` then speaks for every card of the kind.
        for (stored, expires_at) in [
            (
                r#"{"fetchedAt":1,"resetCreditKinds":[{"key":"week","count":4}]}"#,
                None,
            ),
            (
                r#"{"fetchedAt":1,"resetCreditKinds":[{"key":"week","count":4,"expiresAt":1797955199}]}"#,
                Some(1_797_955_199),
            ),
        ] {
            let snapshot: UsageSnapshot =
                serde_json::from_str(stored).expect("a kind without per-card dates");
            let kind = &snapshot.reset_credit_kinds.as_deref().expect("a kind")[0];
            assert_eq!((kind.key.as_str(), kind.count), ("week", 4));
            assert_eq!(kind.expires_at, expires_at);
            assert!(kind.expires_at_per_card.is_empty());
        }

        let unknown = serde_json::to_string(&UsageSnapshot::default()).expect("json");
        assert!(!unknown.contains("gcpTos"), "{unknown}");
        assert!(!unknown.contains("resetCredits"), "{unknown}");
        assert!(!unknown.contains("resetCreditKinds"), "{unknown}");
    }

    #[test]
    fn each_dated_card_keeps_its_own_expiry() {
        // 同一秒到期的几张各记一条：ZCode 的周卡真机上就是 3 张同一秒、1 张晚 5 天。
        let kind = ResetCardKind {
            key: "week".to_string(),
            count: 4,
            expires_at: Some(100),
            expires_at_per_card: vec![100, 100, 100, 500],
        };
        let json = serde_json::to_string(&kind).expect("json");
        assert!(
            json.contains("\"expiresAtPerCard\":[100,100,100,500]"),
            "{json}"
        );
        assert_eq!(
            serde_json::from_str::<ResetCardKind>(&json).expect("round trip"),
            kind
        );

        // 不分窗口的卡（Codex）记在空 key 下。
        let codex = ResetCardKind {
            key: String::new(),
            count: 2,
            expires_at: Some(10),
            expires_at_per_card: vec![10, 20],
        };
        let json = serde_json::to_string(&codex).expect("json");
        assert!(json.contains(r#""key":"","count":2"#), "{json}");

        // 没有逐张时刻的一类不写这一项：存下来的和这一项出现之前一样。
        let bare = ResetCardKind {
            key: "week".to_string(),
            count: 4,
            expires_at: None,
            expires_at_per_card: Vec::new(),
        };
        let json = serde_json::to_string(&bare).expect("json");
        assert!(!json.contains("expiresAtPerCard"), "{json}");
    }

    #[test]
    fn the_subscription_end_serialises_as_camel_case_and_stays_out_when_undated() {
        let known = UsageSnapshot {
            fetched_at: 1,
            subscription_expires_at: Some(1_797_955_199),
            ..UsageSnapshot::default()
        };
        let json = serde_json::to_string(&known).expect("json");
        assert!(
            json.contains("\"subscriptionExpiresAt\":1797955199"),
            "{json}"
        );
        let decoded: UsageSnapshot = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded.subscription_expires_at, Some(1_797_955_199));

        // A snapshot stored before the field existed loads as undated, and an
        // undated one does not carry the key.
        let stored = r#"{"fetchedAt":1,"windows":[]}"#;
        let old: UsageSnapshot = serde_json::from_str(stored).expect("an old snapshot");
        assert_eq!(old.subscription_expires_at, None);
        let undated = serde_json::to_string(&UsageSnapshot::default()).expect("json");
        assert!(!undated.contains("subscriptionExpiresAt"), "{undated}");
    }

    #[test]
    fn an_action_serialises_as_camel_case_and_stays_out_when_there_is_none() {
        let action = UsageAction {
            label: "Verify your account".to_string(),
            url: "https://accounts.google.com/v3/signin/continue?plt=REDACTED".to_string(),
        };
        let known = UsageSnapshot {
            fetched_at: 1,
            error: Some("usage unavailable: antigravity: VALIDATION_REQUIRED".to_string()),
            action: Some(action.clone()),
            ..UsageSnapshot::default()
        };
        let json = serde_json::to_string(&known).expect("json");
        assert!(
            json.contains(
                r#""action":{"label":"Verify your account","url":"https://accounts.google.com/v3/signin/continue?plt=REDACTED"}"#
            ),
            "{json}"
        );
        let decoded: UsageSnapshot = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded, known);

        // A snapshot stored before the field existed loads without one, and a
        // failure the provider gave no link for does not carry the key.
        let old: UsageSnapshot =
            serde_json::from_str(r#"{"fetchedAt":1,"error":"boom"}"#).expect("an old snapshot");
        assert_eq!(old.action, None);
        let unlinked = serde_json::to_string(&UsageSnapshot::default()).expect("json");
        assert!(!unlinked.contains("action"), "{unlinked}");
    }

    #[test]
    fn money_readings_serialise_as_camel_case_and_stay_out_when_there_are_none() {
        let wallet = MoneyReading {
            key: "wallets".to_string(),
            label: "Top-up / bonus balance".to_string(),
            amounts: vec![
                MoneyAmount {
                    amount: 1.660_845_16,
                    currency: "CNY".to_string(),
                },
                MoneyAmount {
                    amount: 0.015_803,
                    currency: "CNY".to_string(),
                },
            ],
            count: None,
        };
        let recent = MoneyReading {
            key: "recent_spend".to_string(),
            label: "Spent / requests, last 30 days".to_string(),
            amounts: vec![MoneyAmount {
                amount: 0.135,
                currency: "CNY".to_string(),
            }],
            count: Some(27),
        };
        let known = UsageSnapshot {
            fetched_at: 1,
            money_readings: vec![wallet.clone(), recent.clone()],
            ..UsageSnapshot::default()
        };
        let json = serde_json::to_string(&known).expect("json");
        assert!(
            json.contains(r#""moneyReadings":[{"key":"wallets","label":"Top-up / bonus balance","amounts":[{"amount":1.66084516,"currency":"CNY"},{"amount":0.015803,"currency":"CNY"}]}"#),
            "{json}"
        );
        assert!(
            json.contains(r#"{"key":"recent_spend","label":"Spent / requests, last 30 days","amounts":[{"amount":0.135,"currency":"CNY"}],"count":27}"#),
            "{json}"
        );
        let decoded: UsageSnapshot = serde_json::from_str(&json).expect("round trip");
        assert_eq!(decoded, known);

        // A snapshot stored before the lines existed loads without any, and one without
        // them does not carry the key. A line that counts nothing does not carry it either.
        let old: UsageSnapshot = serde_json::from_str(r#"{"fetchedAt":1,"windows":[]}"#).expect("an old snapshot");
        assert!(old.money_readings.is_empty());
        let none = serde_json::to_string(&UsageSnapshot::default()).expect("json");
        assert!(!none.contains("moneyReadings"), "{none}");
        let wallet = serde_json::to_string(&wallet).expect("json");
        assert!(!wallet.contains("count"), "{wallet}");
    }
}
