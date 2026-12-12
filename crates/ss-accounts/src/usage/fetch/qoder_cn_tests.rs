//! Qoder CN 额度切片的测试：地址与请求头形状、状态码判读、身份合并与早退分支。
//!
//! 不打网络：判读与合并是纯函数，早退分支在发请求之前返回。401 的响应体取自无凭据
//! 只读探针的真实回答；用量信封是 fixture（一份真实账号的原样结构，其余按官方解析器
//! 形状合成）。

use super::*;
use crate::oauth::Identity;

const NOW: i64 = 1_800_000_000;
const PAID: &str = include_str!("../../../tests/fixtures/qoder-cn/usage_paid.json");

#[test]
fn the_usage_url_is_the_account_usage_envelope() {
    assert_eq!(
        usage_url(),
        "https://openapi.qoder.com.cn/sash/api/v2/me/usage"
    );
}

#[test]
fn the_request_carries_the_device_token_and_the_client_type() {
    let headers = headers("dt-1");
    assert_eq!(
        headers[0],
        ("Authorization", "Bearer dt-1".to_string())
    );
    assert_eq!(headers[1], ("Accept", "application/json".to_string()));
    assert_eq!(headers[2], ("Cosy-ClientType", "10".to_string()));
    // 不覆盖用户代理：UA 由 probe_http_client 按用户配置给。
    assert!(
        !headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("user-agent")),
        "{headers:?}"
    );
}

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
    assert!(matches!(error, UsageError::AuthRequired(_)), "got {error:?}");
}

#[test]
fn a_successful_answer_becomes_the_snapshot() {
    let snapshot = interpret(200, PAID, NOW).expect("a usage envelope");
    assert_eq!(snapshot.fetched_at, NOW);
    assert_eq!(snapshot.plan.as_deref(), Some("Pro"));
    assert_eq!(snapshot.windows.len(), 5, "three pools and two live packages");

    // 只有套餐、没有任何积分池的信封也是一次有效的读：卡片显示套餐与「暂无额度数据」。
    // 徽标拿到的是档位名 Pro，不是代号 personal_professional。
    let plan_only = r#"{"displayMode":"qoder","qoderUsage":{"userId":"u-1","userType":"personal_professional"}}"#;
    let snapshot = interpret(200, plan_only, NOW).expect("a plan is something");
    assert_eq!(snapshot.plan.as_deref(), Some("Pro"));
    assert!(snapshot.windows.is_empty());
}

#[test]
fn a_refused_read_is_a_lost_login_and_a_busy_one_is_transient() {
    // 真实探针：令牌无效时这个端点回 401 与这个体。
    let invalid = r#"{ "code": "TOKEN_EXPIRE", "message": "token is not active", "timestamp": "1796564091593" }"#;
    let error = interpret(401, invalid, NOW).expect_err("a dead token");
    assert!(matches!(error, UsageError::AuthRequired(_)), "got {error:?}");
    assert!(error.to_string().contains("TOKEN_EXPIRE"), "{error}");

    for status in [429, 500, 503] {
        let error = interpret(status, "", NOW).expect_err("the provider is busy");
        assert!(
            matches!(error, UsageError::Transient(_)),
            "{status}: got {error:?}"
        );
    }
    // 403 语义随 provider 而异：不置 reauth。
    assert!(matches!(
        interpret(403, r#"{"code":"FORBIDDEN"}"#, NOW),
        Err(UsageError::Unreadable(_))
    ));
}

#[test]
fn a_reply_that_is_not_a_usage_envelope_is_unreadable() {
    for (status, body) in [
        (200, "not json"),
        (200, "[]"),
        (200, r#"{"displayMode":"team","qoderUsage":{}}"#),
        (200, r#"{"displayMode":"qoder"}"#),
        // 是信封、却什么都没说：没有套餐也没有积分池。
        (200, r#"{"displayMode":"qoder","qoderUsage":{"userId":"u-1"}}"#),
    ] {
        let error = interpret(status, body, NOW).expect_err("not a usage envelope");
        assert!(
            matches!(error, UsageError::Unreadable(_)),
            "{status} {body}: got {error:?}"
        );
    }
}

#[test]
fn the_profile_fills_the_name_and_the_envelope_fills_the_account_id() {
    let profile = Identity {
        display_name: Some("Ada".to_string()),
        email: Some("ada@example.com".to_string()),
        ..Identity::default()
    };
    let from_usage = Identity {
        account_id: Some("u-1".to_string()),
        ..Identity::default()
    };
    let merged =
        merge_identity(Some(profile), Some(from_usage.clone())).expect("an identity");
    assert_eq!(merged.display_name.as_deref(), Some("Ada"));
    assert_eq!(merged.email.as_deref(), Some("ada@example.com"));
    assert_eq!(merged.account_id.as_deref(), Some("u-1"));

    // 资料自己带了 uid：不被信封覆盖。
    let own = Identity {
        account_id: Some("u-profile".to_string()),
        ..Identity::default()
    };
    let merged =
        merge_identity(Some(own.clone()), Some(from_usage.clone())).expect("an identity");
    assert_eq!(merged.account_id.as_deref(), Some("u-profile"));

    // 资料读不到：只剩信封的账号 id；信封没给：只剩资料；两样都没有：没有身份。
    assert_eq!(
        merge_identity(None, Some(from_usage.clone())),
        Some(from_usage.clone())
    );
    assert_eq!(
        merge_identity(Some(own.clone()), None),
        Some(own.clone())
    );
    assert_eq!(merge_identity(None, None), None);
}

#[test]
fn the_profile_is_only_read_when_the_record_lacks_a_name() {
    // 记录已有名字：只回填信封里的账号 id，不发用户资料请求（这里的令牌是编的，
    // 真发了就会读到 None）。
    let tokens = TokenSet {
        access_token: "dt-made-up".to_string(),
        ..TokenSet::default()
    };
    let creds = Credentials {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: tokens.clone(),
        account_id: None,
        provider_state: None,
        needs_identity: false,
        subscription_expires_at: None,
    };
    let body = r#"{"displayMode":"qoder","qoderUsage":{"userId":"u-1"}}"#;
    let identity = identity_of(&creds, &tokens, body).expect("the envelope names the account");
    assert_eq!(identity.account_id.as_deref(), Some("u-1"));
    assert_eq!(identity.display_name, None);

    // 信封没给 userId，或根本不是信封：没有身份。
    assert!(identity_of(&creds, &tokens, r#"{"displayMode":"qoder"}"#).is_none());
    assert!(identity_of(&creds, &tokens, "not json").is_none());
}
