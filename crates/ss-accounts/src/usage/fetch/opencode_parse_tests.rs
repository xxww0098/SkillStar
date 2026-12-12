//! OpenCode 额度答复解析的测试。
//!
//! fixture 有三类。`go_usage.json` 与 `me_service_key.json` 是 2026-12-12 用本机一枚
//! service-account API key 读到的**原样答复**（Go 200、`/api/v2/me` 200），后者把每一个标识符
//! 换成了同样长度的编造值。`go_status_live.json` 同日用本机一枚 OAuth 登录读到的
//! `/api/go/status` **原样答复**，两个标识符同样换成编造值。另两份**不是抓包**：
//! `go_usage_limited.json` 与 `billing_status_synthetic.json` 按官方 `UsageLimits` 的答复
//! schema 与 Console 网页端的 `BillingStatus` schema 合成——真实账号没读到过限流的那条，
//! 余额端点对 API key 只回 403。

use serde_json::json;

use super::*;

const GO: &str = include_str!("../../../tests/fixtures/opencode/go_usage.json");
const GO_LIMITED: &str =
    include_str!("../../../tests/fixtures/opencode/go_usage_limited.json");
const ME: &str = include_str!("../../../tests/fixtures/opencode/me_service_key.json");
const BILLING: &str =
    include_str!("../../../tests/fixtures/opencode/billing_status_synthetic.json");
const GO_STATUS: &str = include_str!("../../../tests/fixtures/opencode/go_status_live.json");

/// 本机 API key 读余额时真实的三种回答。
const FORBIDDEN: &str = r#"{"_tag":"Forbidden"}"#;
const UNAUTHORIZED: &str = r#"{"_tag":"Unauthorized"}"#;

fn remaining(window: &UsageWindow) -> f32 {
    window.remaining_percent
}

#[test]
fn the_real_go_answer_reads_three_windows_that_count_down_from_used() {
    let windows = read_go(200, GO)
        .expect("a Go answer")
        .expect("this key has Go")
        .windows();
    assert_eq!(
        windows.iter().map(|window| window.key.as_str()).collect::<Vec<_>>(),
        ["five_hour", "week", "month"]
    );
    assert_eq!(windows.iter().map(remaining).collect::<Vec<_>>(), [90.0, 96.0, 98.0]);

    // `percent` 是已用：剩下的是它的补数。重置时刻照抄 `resetsAt`。
    let (five_hour, week, month) = (&windows[0], &windows[1], &windows[2]);
    assert_eq!(five_hour.label, "5-hour");
    assert_eq!(five_hour.resets_at, Some(1_797_055_338));
    assert_eq!(week.resets_at, Some(1_797_206_400));
    assert_eq!(month.resets_at, Some(1_799_661_185));
    for window in &windows {
        assert_eq!(window.unit, UsageUnit::Percent);
        assert_eq!((window.used, window.total), (None, None));
        // 上游只说什么时候重置，不说这一窗从什么时候起算。
        assert_eq!(window.starts_at, None, "{}", window.key);
        assert!(!window.expiring, "{}", window.key);
    }
}

#[test]
fn a_limited_window_is_spent_whatever_its_number_says() {
    let usage = read_go(200, GO_LIMITED).expect("a Go answer").expect("Go");
    assert!(usage.monthly.is_none(), "the answer has no monthly window, so there is none");
    let windows = usage.windows();
    assert_eq!(
        windows.iter().map(|window| window.key.as_str()).collect::<Vec<_>>(),
        ["five_hour", "week"]
    );
    assert_eq!(remaining(&windows[0]), 0.0, "rate-limited reads as nothing left");
    assert_eq!(windows[0].resets_at, Some(1_797_062_400));
    // 超出 0..100 的数夹在两头，不画出负的或溢出的条。
    assert_eq!(remaining(&windows[1]), 0.0);
}

#[test]
fn no_go_subscription_is_not_a_failure() {
    // 官方 `UsageLimits` 的读法：403 就是这枚凭据没有 Go，不是出错。
    for body in [FORBIDDEN, "", "<html></html>"] {
        assert!(
            read_go(403, body).expect("no Go is fine").is_none(),
            "{body}"
        );
    }
}

#[test]
fn a_go_answer_that_is_not_a_quota_answer_says_so() {
    assert!(matches!(
        read_go(401, UNAUTHORIZED),
        Err(UsageError::AuthRequired(_))
    ));
    for status in [429, 500, 503] {
        assert!(
            matches!(read_go(status, ""), Err(UsageError::Transient(_))),
            "{status} must stay transient"
        );
    }
    for (status, body) in [
        (404, "{}"),
        (400, ""),
        (200, "not json"),
        // 答了 200 却不是用量信封。
        (200, "{}"),
        (200, r#"{"usage":[]}"#),
        // 有一条窗口却没有可读的 percent：形状变了，要让人看见，不能悄悄少一条。
        (200, r#"{"usage":{"rolling":{"status":"ok","resetsAt":"2026-12-12T06:02:18.000Z"}}}"#),
        (200, r#"{"usage":{"rolling":{"percent":"ten"}}}"#),
    ] {
        let error = read_go(status, body).expect_err("not a quota answer");
        assert!(
            matches!(error, UsageError::Unreadable(_)),
            "{status} {body}: got {error:?}"
        );
    }
}

#[test]
fn a_window_that_cannot_be_dated_still_shows_its_bar() {
    let windows = read_go(
        200,
        r#"{"usage":{"rolling":{"status":"ok","percent":25,"resetsAt":"not a date"}}}"#,
    )
    .expect("a Go answer")
    .expect("Go")
    .windows();
    assert_eq!(remaining(&windows[0]), 75.0);
    // 时刻读不出来就没有时刻：光杆进度条，不去推算一个。
    assert_eq!(windows[0].resets_at, None);
}

#[test]
fn the_balance_reads_in_cents() {
    // `balanceMicroCents` 是 micro-cent 的十进制字符串：1234000000 是 12.34 美元。
    let ZenReading::Balance(credits) = read_zen(200, BILLING) else {
        panic!("a balance answer reads as a balance");
    };
    assert_eq!(credits.label, "Zen");
    assert_eq!(credits.unit, UsageUnit::UsdCents);
    assert_eq!(credits.remaining, Some(1234.0));
    assert!(!credits.unlimited);

    // 同一个数写成 JSON 数字也读；负余额照实读，不替上游改成零（-5000000 是欠 5 美分）。
    assert_eq!(
        match read_zen(200, r#"{"balanceMicroCents":-5000000}"#) {
            ZenReading::Balance(credits) => credits.remaining,
            other => panic!("a balance: {other:?}"),
        },
        Some(-5.0)
    );
}

#[test]
fn a_refused_balance_is_remembered_not_raised() {
    // 本机那枚 API key 真实读到的两种回答：余额读不到，但凭据是好的。
    for (status, body) in [
        (403, FORBIDDEN),
        (401, UNAUTHORIZED),
        (404, "{}"),
        // 答了 200 却没有余额字段，或者不是 JSON。
        (200, r#"{"payLater":true}"#),
        (200, r#"{"balanceMicroCents":"soon"}"#),
        (200, "<html>"),
    ] {
        assert_eq!(
            read_zen(status, body),
            ZenReading::Refused,
            "{status} {body}"
        );
    }
    for status in [429, 500, 503] {
        assert_eq!(
            read_zen(status, ""),
            ZenReading::Unavailable,
            "{status} is the provider being busy"
        );
    }
}

#[test]
fn the_real_me_answer_names_the_service_account() {
    let identity = identity_from_me(&serde_json::from_str(ME).expect("fixture parses"), "unused");
    assert_eq!(identity.display_name.as_deref(), Some("Legacy: service@example.com"));
    assert_eq!(
        identity.account_id.as_deref(),
        Some("svc_01EXAMPLE000000000000000000000000000000000000000000000000")
    );
    assert_eq!(identity.email, None, "a service account has no mailbox of its own");
}

#[test]
fn a_key_without_a_service_account_is_its_own_identity() {
    // 官方客户端给没有组织的 key 凭据派的工作区键：`key-` 加 key 的 SHA-256 前 12 位。
    let bare = json!({"workspace": {"id": "wrk_1", "name": "Default"}, "credential": {"kind": "personal_key"}});
    let first = identity_from_me(&bare, "oc_sk_test_key_0001");
    assert_eq!(first.display_name, None);
    assert_eq!(first.account_id.as_deref(), Some("key-a0d6e72b1507"));
    // 同一枚 key 永远是同一个 id，换一枚就是另一行。
    assert_eq!(identity_from_me(&bare, " oc_sk_test_key_0001 ").account_id, first.account_id);
    assert_eq!(
        identity_from_me(&bare, "another-key").account_id.as_deref(),
        Some("key-dfc42b516926")
    );
}

#[test]
fn a_login_is_identified_by_its_user_id() {
    let identity = identity_from_user(&json!({"id": "usr_1", "email": "dev@example.com"}))
        .expect("a user");
    assert_eq!(identity.account_id.as_deref(), Some("usr_1"));
    assert_eq!(identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(identity.display_name, None, "the title is the email");
    // 没有 id 就没法和对账的「当前」对上：不算读到了身份。
    assert!(identity_from_user(&json!({"email": "dev@example.com"})).is_none());
}

#[test]
fn the_organisation_is_the_first_one_by_name_then_id() {
    // 官方客户端在令牌答复没点明组织时取的第一个：先比名字，再比 id。
    assert_eq!(
        org_from_orgs(&json!([
            {"id": "org_b", "name": "Zeta"},
            {"id": "org_c", "name": "Alpha"},
            {"id": "org_a", "name": "Alpha"}
        ])),
        Some(("org_a".to_string(), Some("Alpha".to_string())))
    );
    // 没有 id 的条目不算一个组织；名字可以没有。
    assert_eq!(
        org_from_orgs(&json!([{"name": "Ghost"}, {"id": "org_a"}])),
        Some(("org_a".to_string(), None))
    );
    assert_eq!(org_from_orgs(&json!([])), None);
    assert_eq!(org_from_orgs(&json!({"id": "org_a"})), None);
}

/// The real status reply as a value, to take keys away from.
fn status_row() -> serde_json::Value {
    serde_json::from_str(GO_STATUS).expect("the fixture is JSON")
}

#[test]
fn the_real_subscription_status_reads_the_tier_and_the_paid_through_date() {
    let status = read_go_status(200, GO_STATUS).expect("the real answer names a product");
    assert_eq!(status.plan, "Go");
    // `termEndsAt` 照抄。它与月窗口的 `resetsAt` 是同一刻，但只有它说的是「付到何时」。
    assert_eq!(status.term_ends_at, Some(1_799_661_185));
}

#[test]
fn a_missing_term_reads_the_access_end_instead() {
    // Console 网页端自己的规则是 `termEndsAt ?? access.endsAt`：没有期限、期限是 null，
    // 都读使用期的终点。
    let mut without = status_row();
    without.as_object_mut().expect("an object").remove("termEndsAt");
    assert_eq!(
        go_status(&without).expect("still a subscription").term_ends_at,
        Some(1_799_661_185)
    );

    let mut nulled = status_row();
    nulled["termEndsAt"] = serde_json::Value::Null;
    assert_eq!(
        go_status(&nulled).expect("still a subscription").term_ends_at,
        Some(1_799_661_185)
    );
}

#[test]
fn an_ended_subscription_keeps_its_tier_and_carries_no_date() {
    // 两处都不给期限：档位照读，到期日空着（界面上那格就空着，不拿别的日子顶替）。
    for access in [
        serde_json::Value::Null,
        json!({"startsAt": "2026-12-11T09:53:05.000Z"}),
        json!({"endsAt": "not a date"}),
    ] {
        let mut row = status_row();
        row.as_object_mut().expect("an object").remove("termEndsAt");
        row["access"] = access;
        let status = go_status(&row).expect("the tier is still named");
        assert_eq!(status.plan, "Go");
        assert_eq!(status.term_ends_at, None, "{:?}", row["access"]);
    }
}

#[test]
fn the_tier_is_named_the_way_the_console_names_it() {
    for (product, label) in [
        ("go", "Go"),
        ("go-plus", "Go Plus"),
        ("go-teams", "Go Teams"),
        // 三个之外的新档位照它来的样子显示，不丢掉读数。
        ("go-pro", "go-pro"),
        (" Go ", "Go"),
    ] {
        let status = go_status(&json!({"product": product}))
            .unwrap_or_else(|| panic!("a tier is read for {product}"));
        assert_eq!(status.plan, label);
        assert_eq!(status.term_ends_at, None);
    }
    // 没有 `product`、或者它不是字符串，就没有档位可读：不编一个。
    for row in [
        json!({}),
        json!({"product": ""}),
        json!({"product": "  "}),
        json!({"product": 3}),
        json!({"product": null}),
        json!({"product": null, "termEndsAt": "2027-01-11T09:53:05.000Z"}),
    ] {
        assert!(go_status(&row).is_none(), "{row}");
    }
}

#[test]
fn a_refused_or_unreadable_status_is_simply_nothing() {
    // API key 在这一族接口上真实被拒的答复，以及根本没登录的那一种。
    for (status, body) in [
        (403, FORBIDDEN),
        (401, UNAUTHORIZED),
        (404, ""),
        (429, ""),
        (500, ""),
        (503, GO_STATUS),
    ] {
        assert_eq!(read_go_status(status, body), None, "{status} {body}");
    }
    // 2xx 但不是一行订阅：网页端给团队拿到的数组不问，也不猜。
    for body in ["", "not json", "[]", "null", r#"[{"product":"go"}]"#, "{}"] {
        assert_eq!(read_go_status(200, body), None, "{body}");
    }
}
