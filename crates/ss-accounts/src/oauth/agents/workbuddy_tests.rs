//! WorkBuddy 登录切片的测试：登录页地址、`{code, msg, data}` 信封的三态分法、
//! 令牌与身份的读取。
//!
//! 不打网络：`start` 会先向服务端要 state，所以这里只测它用到的纯函数；早退
//! 分支在发请求之前返回。

use super::*;
use serde_json::json;

#[test]
fn the_sign_in_page_must_be_https_and_carries_the_client_version() {
    let url =
        sign_in_url("https://www.workbuddy.cn/login?platform=workbuddy&state=s1").expect("url");
    assert!(url.starts_with("https://www.workbuddy.cn/login?"), "{url}");
    assert!(url.contains("state=s1"), "{url}");
    assert!(url.contains(&format!("version={CLIENT_VERSION}")), "{url}");

    let refused = sign_in_url("http://www.workbuddy.cn/login?state=s1")
        .expect_err("a plain http page would hand the login to anyone on the wire");
    assert!(matches!(refused, OAuthError::Rejected(_)), "{refused:?}");
    assert!(sign_in_url("not a url").is_err());
}

#[test]
fn the_envelope_is_read_and_business_failures_keep_their_code() {
    let reply = decode(200, r#"{"code":0,"msg":"OK","data":{"state":"s1"}}"#);
    assert_eq!(reply.code, Some(0));
    assert_eq!(data_of("label", &reply).expect("ok")["state"], "s1");

    // 被拒的令牌是裸 401 的 HTML 页：没有信封，仍是凭据失效。
    let bare = decode(401, "<html>Unauthorized</html>");
    assert_eq!(bare.code, None);
    assert!(matches!(
        data_of("label", &bare),
        Err(OAuthError::AuthRequired(_))
    ));
    // 不是 JSON 对象的 2xx 是形状变了。
    assert!(matches!(
        data_of("label", &decode(200, "ok")),
        Err(OAuthError::Rejected(_))
    ));
    // 2xx 里业务码非 0 也是失败，码与话都留在原因里。
    let business = decode(200, r#"{"code":10085,"msg":"请求不合法"}"#);
    let error = data_of("label", &business).expect_err("business failure");
    assert!(matches!(error, OAuthError::Rejected(_)), "{error:?}");
    assert!(error.to_string().contains("code 10085"), "{error}");
    assert!(error.to_string().contains("请求不合法"), "{error}");
}

#[test]
fn http_failures_keep_the_three_way_split_and_403_is_not_a_dead_login() {
    assert!(matches!(
        data_of("l", &decode(401, "")),
        Err(OAuthError::AuthRequired(_))
    ));
    for status in [429u16, 500, 503] {
        let error = data_of("l", &decode(status, "")).expect_err("busy");
        assert!(
            matches!(error, OAuthError::Transient(_)),
            "{status}: {error:?}"
        );
    }
    // 这一家额度接口上的 403 是网关拒请求（10085）或账号被限制（11140），
    // 重新登录解决不了：不当凭据失效。
    for status in [400u16, 403, 404] {
        let error = data_of("l", &decode(status, "")).expect_err("refused");
        assert!(
            matches!(error, OAuthError::Rejected(_)),
            "{status}: {error:?}"
        );
    }
}

#[test]
fn tokens_read_the_real_shape_and_prefer_the_dated_expiry() {
    // 登录的真实形状：只有 expiresIn（秒），没有 expiresAt。
    let by_in = tokens_of(
        &json!({
            "accessToken": "access-1",
            "refreshToken": "refresh-1",
            "expiresIn": 2_419_200,
            "refreshExpiresIn": 2_591_999,
            "tokenType": "Bearer",
            "domain": "www.workbuddy.cn"
        }),
        1_000,
    )
    .expect("tokens");
    assert_eq!(by_in.access_token, "access-1");
    assert_eq!(by_in.refresh_token.as_deref(), Some("refresh-1"));
    assert_eq!(by_in.token_type, "Bearer");
    assert_eq!(
        by_in.expires_at,
        Some(1_000 + 2_419_200),
        "expiresIn is seconds, counted from now"
    );

    // 落盘形状带 expiresAt（毫秒）：它说了就算，不再从 now 推。
    let by_at = tokens_of(
        &json!({ "accessToken": "access-2", "expiresAt": 1_823_664_078_000_i64 }),
        1_000,
    )
    .expect("tokens");
    assert_eq!(by_at.expires_at, Some(1_823_664_078));
    assert_eq!(
        by_at.refresh_token, None,
        "an omitted refresh token stays omitted"
    );
    assert_eq!(by_at.token_type, "Bearer");

    assert!(tokens_of(&json!({ "refreshToken": "r" }), 1_000).is_none());
}

#[test]
fn the_account_is_the_identity() {
    let identity = identity_of(&json!({
        "uid": "uid-1",
        "nickname": "小王",
        "phoneNumber": "13800000000"
    }));
    assert_eq!(identity.account_id.as_deref(), Some("uid-1"));
    assert_eq!(identity.display_name.as_deref(), Some("小王"));
    assert_eq!(identity.email, None);

    // 没有昵称时退回手机号；uid 永远是账号 id。
    let phone_only = identity_of(&json!({ "uid": "uid-2", "phoneNumber": "13800000000" }));
    assert_eq!(phone_only.display_name.as_deref(), Some("13800000000"));
    assert_eq!(
        identity_of(&json!({ "uid": "uid-3" })).display_name,
        None,
        "nothing to show is None, not the agent id"
    );
}

#[test]
fn the_state_round_trips_and_the_domain_falls_back_to_the_endpoint() {
    let state = WorkbuddyState::parse(Some(&json!({ "uid": "uid-1", "domain": "" })));
    assert_eq!(state.uid.as_deref(), Some("uid-1"));
    assert_eq!(state.domain, None);
    assert_eq!(state.to_value(), Some(json!({ "uid": "uid-1" })));
    assert_eq!(WorkbuddyState::parse(None).to_value(), None);
    assert_eq!(
        WorkbuddyState::parse(Some(&json!("odd"))),
        WorkbuddyState::default()
    );

    let headers = auth_headers("access-1", Some("uid-1"), None);
    assert!(headers.contains(&("Authorization", "Bearer access-1".to_string())));
    assert!(headers.contains(&("X-User-Id", "uid-1".to_string())));
    assert!(headers.contains(&("X-Domain", "www.workbuddy.cn".to_string())));
    assert!(headers.contains(&("User-Agent", user_agent())));

    // 不知道 uid 就不发那个头；账号自己的域名优先。
    let bare = auth_headers("access-1", Some("  "), Some("www.workbuddy.cn"));
    assert!(!bare.iter().any(|(name, _)| *name == "X-User-Id"));
    assert_eq!(user_agent(), "WorkBuddy/5.12.3");
}

#[test]
fn a_refresh_without_a_refresh_token_asks_for_a_new_login() {
    let error = refresh(&TokenSet::default(), None).expect_err("nothing to refresh");
    assert!(matches!(error, OAuthError::AuthRequired(_)), "{error:?}");
}
