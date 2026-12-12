//! WorkBuddy 额度切片的测试：地址与请求体、请求头、信封的三态分法与早退分支。
//!
//! 不打网络：地址、请求体与分法是纯函数，早退分支在发请求之前返回。回答怎么变成
//! 窗口在 `workbuddy_parse.rs` 自己的测试里。

use super::*;
use crate::oauth::TokenSet;
use crate::usage::credentials::Credentials;
use serde_json::json;

#[test]
fn the_summary_is_a_bare_post_and_the_pack_queries_carry_the_official_bodies() {
    assert_eq!(
        url(SUMMARY_PATH),
        "https://www.workbuddy.cn/billing/meter/get-user-resource-summary"
    );
    assert_eq!(
        url(FREE_PACKS_PATH),
        "https://www.workbuddy.cn/billing/meter/get-user-resource-free-packages"
    );
    // 官方客户端算「当前套餐」时查付费资源包的那份请求体：有效与刚用完的、官方的
    // 全部付费包代码、第一页 200 份、带续期信息。
    assert_eq!(
        paid_body(),
        json!({
            "PageNumber": 1,
            "PageSize": 200,
            "PackageCodes": PAID_ENDPOINT_CODES,
            "Status": [0, 3],
            "NeedRenewInfo": true
        })
    );
    // 免费资源包：同一份，另带今天这一片（北京时间）的起止。
    assert_eq!(
        free_body(1_796_558_400),
        json!({
            "PageNumber": 1,
            "PageSize": 200,
            "PackageCodes": FREE_ENDPOINT_CODES,
            "Status": [0, 3],
            "SlicePeriodStartTime": "2026-12-06 00:00:00",
            "SlicePeriodEndTime": "2026-12-06 23:59:59"
        })
    );
    // 两份请求带的是官方产品枚举的全部代码，各问各的接口。
    let paid = paid_body()["PackageCodes"]
        .as_array()
        .expect("codes")
        .clone();
    let free = free_body(0)["PackageCodes"]
        .as_array()
        .expect("codes")
        .clone();
    assert_eq!((paid.len(), free.len()), (10, 11));
    assert!(
        paid.iter().all(|code| !free.contains(code)),
        "a code is asked on exactly one endpoint"
    );
}

#[test]
fn the_headers_carry_the_token_the_account_and_the_gateway_user_agent() {
    let state = WorkbuddyState {
        uid: Some("uid-1".to_string()),
        domain: Some("www.workbuddy.cn".to_string()),
        client_profile: None,
    };
    let sent = headers(" access-1 ", &state);
    for wanted in [
        ("Authorization", "Bearer access-1"),
        ("User-Agent", "WorkBuddy/5.12.3"),
        ("Accept", "application/json"),
        ("X-User-Id", "uid-1"),
        ("X-Domain", "www.workbuddy.cn"),
    ] {
        assert!(
            sent.contains(&(wanted.0, wanted.1.to_string())),
            "missing {wanted:?}: {sent:?}"
        );
    }
    // 粘贴进来的裸令牌不知道 uid：不发那个头，域名退回端点的。
    let bare = headers("access-1", &WorkbuddyState::default());
    assert!(!bare.iter().any(|(name, _)| *name == "X-User-Id"));
    assert!(bare.contains(&("X-Domain", "www.workbuddy.cn".to_string())));
}

#[test]
fn a_reply_keeps_the_three_way_split_and_403_is_not_a_dead_login() {
    let real = include_str!("../../../tests/fixtures/workbuddy/resource_summary.json");
    let summary = data_of(SUMMARY_LABEL, 200, real).expect("the real shape reads");
    assert_eq!(summary["SubscriptionPackageName"], "高级版");

    // 被拒的令牌是裸 401 的页：没有信封，仍是凭据失效。
    assert!(matches!(
        data_of("l", 401, "<html>Unauthorized</html>"),
        Err(UsageError::AuthRequired(_))
    ));
    for status in [429u16, 500, 503] {
        let error = data_of("l", status, "").expect_err("busy");
        assert!(
            matches!(error, UsageError::Transient(_)),
            "{status}: {error:?}"
        );
    }
    // 这一家额度接口上的 403 是网关拒请求（10085）或账号被限制（11140），重新登录
    // 解决不了：读不出，不置重新授权。
    for status in [400u16, 403, 404] {
        let error = data_of("l", status, "").expect_err("refused");
        assert!(
            matches!(error, UsageError::Unreadable(_)),
            "{status}: {error:?}"
        );
    }
    // 2xx 里业务码非 0 也是失败，码与话都留在原因里。
    let error = data_of(
        "l",
        200,
        r#"{"code":10085,"msg":"请求不合法，如有疑问请联系客服"}"#,
    )
    .expect_err("the gateway refused");
    assert!(matches!(error, UsageError::Unreadable(_)), "{error:?}");
    assert!(error.to_string().contains("10085"), "{error}");
    assert!(error.to_string().contains("请求不合法"), "{error}");
    // 畸形：不是信封的 2xx 是形状变了。
    assert!(matches!(
        data_of("l", 200, "ok"),
        Err(UsageError::Unreadable(_))
    ));
    // 业务码为 0 而没有 data：读成空，由调用方报「没有额度」。
    assert_eq!(
        data_of("l", 200, r#"{"code":0,"msg":"OK"}"#).expect("ok"),
        Value::Null
    );
}

#[test]
fn the_account_list_upstream_gives_is_kept_as_it_is() {
    assert_eq!(
        url(ACCOUNTS_PATH),
        "https://www.workbuddy.cn/v2/plugin/accounts"
    );
    // 客户端登录后取账号资料的真实回答（脱敏原样落盘）：信封照同一张表读，清单原样交出。
    let captured = include_str!("../../../tests/fixtures/workbuddy/accounts.json");
    let data = data_of(ACCOUNTS_LABEL, 200, captured).expect("the real shape reads");
    let raw: Value = serde_json::from_str(captured).expect("json");
    let accounts = accounts_in(&data);
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0], raw["data"]["accounts"][0]);
    assert_eq!(accounts[0]["type"], "personal");
    assert_eq!(accounts[0]["pluginEnabled"], true);
    // 清单里的非对象项不收；没有清单就是空的。
    assert_eq!(
        accounts_in(&json!({"accounts": [{"uid": "u"}, "junk", 3]})),
        vec![json!({"uid": "u"})]
    );
    assert!(accounts_in(&Value::Null).is_empty());
}

#[test]
fn the_account_profile_is_asked_for_only_until_it_is_usable() {
    let captured = include_str!("../../../tests/fixtures/workbuddy/accounts.json");
    let data = data_of(ACCOUNTS_LABEL, 200, captured).expect("envelope");
    let accounts = accounts_in(&data);
    let uid = accounts[0]["uid"].as_str().expect("uid");
    let bare = WorkbuddyState {
        uid: Some(uid.to_string()),
        domain: Some("www.workbuddy.cn".to_string()),
        client_profile: None,
    };

    // 还没有能用的资料：问；问回来了就记下，之后不再问。
    assert!(needs_a_profile(&bare));
    let kept = profile_after_asking(&bare, Some(&accounts));
    assert!(kept.client_profile.is_some());
    assert!(!needs_a_profile(&kept), "the captured list makes it usable");
    assert_eq!(kept.uid.as_deref(), Some(uid));

    // 问不到：这一份原样，下一次读再问。清单里没有这个账号也一样。
    assert_eq!(profile_after_asking(&bare, None).to_value(), bare.to_value());
    assert!(needs_a_profile(&profile_after_asking(&bare, Some(&[]))));
    let other = [json!({"uid": "uid-9", "type": "personal"})];
    assert!(needs_a_profile(&profile_after_asking(&bare, Some(&other))));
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
    assert!(
        matches!(error, UsageError::AuthRequired(_)),
        "got {error:?}"
    );
}
