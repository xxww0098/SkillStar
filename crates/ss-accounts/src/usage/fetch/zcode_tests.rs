//! ZCode 额度读取里两条通道怎么合成的测试（纯函数，不起网络）：`assemble` 挑哪份身份、
//! 两张额度表都画、哪一种失败才报错。解析的测试在 `zcode_parse_tests.rs`。

use super::*;
use crate::oauth::TokenSet;

#[test]
fn a_read_without_a_token_asks_for_a_new_login() {
    let creds = Credentials {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: TokenSet::default(),
        account_id: None,
        provider_state: None,
        needs_identity: false,
        subscription_expires_at: None,
    };
    let error = fetch(&creds).expect_err("no token");
    assert!(
        matches!(error, UsageError::AuthRequired(_)),
        "got {error:?}"
    );
}

#[test]
fn the_device_mid_is_always_a_uuid() {
    let _sandbox = crate::test_support::Sandbox::new();
    let mid = device_mid();
    assert!(uuid::Uuid::parse_str(&mid).is_ok(), "{mid}");
    // 同一进程内稳定复用。
    assert_eq!(mid, device_mid());
}

#[test]
fn parse_body_checks_business_envelope_codes() {
    assert!(parse_body("test", r#"{"code":200,"success":true,"data":{}}"#).is_ok());
    assert!(parse_body("test", r#"{"sub":"u1","name":"alice"}"#).is_ok());
    let auth =
        parse_body("test", r#"{"code":401,"msg":"expired","success":false}"#).expect_err("401");
    assert!(matches!(auth, UsageError::AuthRequired(_)), "got {auth:?}");
    let fail = parse_body("test", r#"{"code":200,"success":false,"msg":"denied"}"#)
        .expect_err("success=false");
    assert!(matches!(fail, UsageError::Unreadable(_)), "got {fail:?}");
}

// -----------------------------------------------------------------------
// 两条通道的合成（纯函数，不起网络）
// -----------------------------------------------------------------------

/// JWT 通道的账号资料：`/api/v1/oauth/profile` 的形状。
fn jwt_profile() -> Value {
    json!({
        "code": 0,
        "data": {
            "user": { "user_id": "u-1", "name": "alice" },
            "bigmodel": { "customer_id": "u-1" }
        }
    })
}

/// 业务通道的用户信息：getCustomerInfo 的形状。
fn business_profile() -> Value {
    json!({ "code": 200, "data": { "customerNumber": "u-1", "customerName": "alice" } })
}

fn billing() -> Value {
    json!({
        "code": 0,
        "data": {
            "plans": [{ "name": "START PLAN DEMO", "status": "active" }],
            "balances": [{ "show_name": "5 小时额度", "total_units": 100, "used_units": 25 }]
        }
    })
}

fn limits() -> Value {
    json!({
        "code": 200,
        "data": {
            "level": "max",
            "limits": [{ "type": "CREDIT_LIMIT", "unit": 3, "number": 5, "percentage": 80 }]
        }
    })
}

/// 重置卡状态：`coding-plan/reset/status` 的形状，`expire_at` 是毫秒。
fn reset_status() -> Value {
    json!({
        "code": 0,
        "data": {
            "available_five_hour_resets": [{ "expire_at": 1_797_955_199_000_i64 }],
            "available_week_resets": [
                { "expire_at": 1_797_955_199_000_i64 },
                { "expire_at": 1_798_387_199_000_i64 },
                { "expire_at": 1_796_000_000_000_i64 }
            ],
            "has_unread_history": false
        }
    })
}

fn rejected(what: &str) -> UsageResult<Value> {
    Err(UsageError::AuthRequired(what.to_string()))
}

#[test]
fn an_expired_business_token_keeps_the_jwt_balance_readable() {
    let (profile, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(rejected("登录状态已过期")),
            billing: Some(billing()),
            limits: Some(rejected("登录状态已过期")),
            resets: None,
        },
        7,
    )
    .expect("the JWT channel still reads");
    // 身份退到 JWT 通道：account_id 仍是业务侧的 customerNumber 口径。
    assert_eq!(profile["customerNumber"], "u-1");
    assert_eq!(snapshot.windows.len(), 1);
    // 基本套餐没读到，徽标才是 Start Plan 的名字。
    assert_eq!(snapshot.plan.as_deref(), Some("START PLAN DEMO"));
    assert_eq!(snapshot.fetched_at, 7);
}

#[test]
fn a_dead_jwt_keeps_the_business_quota_readable() {
    let (profile, snapshot) = assemble(
        Channels {
            identity: Some(rejected("jwt revoked")),
            business: Some(Ok(business_profile())),
            billing: None,
            limits: Some(Ok(limits())),
            resets: None,
        },
        7,
    )
    .expect("the business channel still reads");
    assert_eq!(profile, business_profile());
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.windows[0].key, "five_hour");
    assert_eq!(snapshot.plan.as_deref(), Some("GLM Coding Max"));
}

#[test]
fn a_jwt_only_session_reads_the_balance() {
    let (profile, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: None,
            billing: Some(billing()),
            limits: None,
            resets: None,
        },
        7,
    )
    .expect("a session without a business token");
    assert_eq!(profile["user_id"], "u-1");
    assert_eq!(snapshot.windows.len(), 1);
}

#[test]
fn the_business_profile_wins_when_both_channels_read() {
    let (profile, _) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Ok(business_profile())),
            billing: Some(billing()),
            limits: Some(Ok(limits())),
            resets: None,
        },
        7,
    )
    .expect("both channels");
    assert_eq!(profile, business_profile(), "the established spelling wins");
}

/// 两条通道都读回额度：Coding Plan 的窗口与 Start Plan 的余额行都进快照，前者在前。
#[test]
fn both_subscriptions_reach_the_card_when_both_channels_read() {
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Ok(business_profile())),
            billing: Some(billing()),
            limits: Some(Ok(limits())),
            resets: None,
        },
        7,
    )
    .expect("both channels");
    let keys: Vec<&str> = snapshot
        .windows
        .iter()
        .map(|window| window.key.as_str())
        .collect();
    assert_eq!(keys, ["five_hour", "quota-0"]);
    // 徽标是基本套餐的档位名，不是 Start Plan 那份临时套餐的名字。
    assert_eq!(snapshot.plan.as_deref(), Some("GLM Coding Max"));
    assert_eq!(snapshot.error, None, "nothing was refused");
}

#[test]
fn both_channels_rejected_reports_reauth_first_then_transient() {
    let error = assemble(
        Channels {
            identity: Some(Err(UsageError::Transient("timeout".to_string()))),
            business: Some(rejected("登录状态已过期")),
            billing: None,
            limits: None,
            resets: None,
        },
        7,
    )
    .expect_err("both dead");
    assert!(
        matches!(error, UsageError::AuthRequired(_)),
        "got {error:?}"
    );

    let error = assemble(
        Channels {
            identity: Some(Err(UsageError::Unreadable("shape".to_string()))),
            business: Some(Err(UsageError::Transient("503".to_string()))),
            billing: None,
            limits: None,
            resets: None,
        },
        7,
    )
    .expect_err("both dead");
    assert!(matches!(error, UsageError::Transient(_)), "got {error:?}");
}

/// 身份读回了、两张额度表却都是空的、配额上限又被拒：卡上没数字就是没读成。
#[test]
fn an_identity_with_no_numbers_and_a_rejected_limit_is_still_a_failure() {
    let error = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(rejected("登录状态已过期")),
            billing: Some(json!({ "code": 0, "data": { "balances": [] } })),
            limits: Some(rejected("登录状态已过期")),
            resets: None,
        },
        7,
    )
    .expect_err("nothing to show");
    assert!(
        matches!(error, UsageError::AuthRequired(_)),
        "got {error:?}"
    );
}

/// 读回了余额，只是业务通道被拒：成功，但卡上说明 Coding Plan 的配额没读到。
#[test]
fn a_rejected_business_token_leaves_a_note_next_to_the_jwt_balance() {
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(rejected("登录状态已过期")),
            billing: Some(billing()),
            limits: Some(rejected("登录状态已过期")),
            resets: None,
        },
        7,
    )
    .expect("the balance is still worth showing");
    assert_eq!(snapshot.windows.len(), 1);
    let note = snapshot.error.as_deref().expect("a note");
    assert!(
        note.contains("Coding Plan") && note.contains("登录状态已过期"),
        "{note}"
    );

    // 配额上限只是抖动：不留话。
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Err(UsageError::Transient("503".to_string()))),
            billing: Some(billing()),
            limits: Some(Err(UsageError::Transient("503".to_string()))),
            resets: None,
        },
        7,
    )
    .expect("the balance is still worth showing");
    assert_eq!(snapshot.error, None);
}

#[test]
fn an_empty_quota_for_a_healthy_account_is_not_an_error() {
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Ok(business_profile())),
            billing: Some(json!({ "code": 0, "data": { "balances": [] } })),
            limits: Some(Ok(json!({ "code": 200, "data": { "limits": [] } }))),
            resets: None,
        },
        7,
    )
    .expect("a free account reads fine");
    assert!(snapshot.windows.is_empty());
    assert_eq!(snapshot.plan, None);
}

#[test]
fn the_jwt_profile_is_narrowed_to_the_identity_fields() {
    let narrowed = identity_profile(&jwt_profile());
    assert_eq!(narrowed["user_id"], "u-1");
    assert_eq!(
        narrowed["customerNumber"], "u-1",
        "the business-side spelling"
    );
    // 已经带 customerNumber 的不被 bigmodel.customer_id 覆盖。
    let own = json!({
        "data": {
            "user": { "customerNumber": "c-own", "user_id": "u-9" },
            "bigmodel": { "customer_id": "c-other" }
        }
    });
    assert_eq!(identity_profile(&own)["customerNumber"], "c-own");
    // 没有 user 也没有 customer_id：空对象。
    assert_eq!(identity_profile(&json!({ "code": 0 })), json!({}));
}

/// 重置卡状态跟着额度一起走：读到了就带上合计、最快过期时刻与按类的明细，读不到
/// 就没有那一行。
#[test]
fn the_reset_cards_ride_along_with_the_quota() {
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Ok(business_profile())),
            billing: None,
            limits: Some(Ok(limits())),
            resets: Some(reset_status()),
        },
        1_796_557_336,
    )
    .expect("both channels");
    assert_eq!(snapshot.reset_credits, Some(3));
    assert_eq!(snapshot.reset_credits_expires_at, Some(1_797_955_199));
    // 一类一条，每张卡自己的到期时刻都跟着额度走。
    let split: Vec<(&str, u64, Vec<i64>)> = snapshot
        .reset_credit_kinds
        .iter()
        .flat_map(|kinds| kinds.iter())
        .map(|kind| {
            (
                kind.key.as_str(),
                kind.count,
                kind.expires_at_per_card.clone(),
            )
        })
        .collect();
    assert_eq!(
        split,
        [
            ("five_hour", 1, vec![1_797_955_199]),
            ("week", 2, vec![1_797_955_199, 1_798_387_199]),
        ]
    );

    // 重置卡端点抖动：额度照常交出去，卡上不写数量（不是 0）。
    let (_, snapshot) = assemble(
        Channels {
            identity: Some(Ok(jwt_profile())),
            business: Some(Ok(business_profile())),
            billing: None,
            limits: Some(Ok(limits())),
            resets: None,
        },
        1_796_557_336,
    )
    .expect("a missing reset status is not a failure");
    assert_eq!(snapshot.reset_credits, None);
    assert_eq!(snapshot.reset_credits_expires_at, None);
    assert_eq!(snapshot.reset_credit_kinds, None);
}
