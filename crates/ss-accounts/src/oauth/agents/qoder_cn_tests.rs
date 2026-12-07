//! Qoder CN 登录切片的测试：地址形状、轮询判读、过期换算与身份读法。
//!
//! 不打网络：判读与换算是纯函数。404 / 400 的响应体取自无凭据只读探针的真实回答。

use std::collections::BTreeMap;

use serde_json::json;

use super::*;

const NOW: i64 = 1_800_000_000;

fn query_of(url: &str) -> BTreeMap<String, String> {
    Url::parse(url)
        .expect("url parses")
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

#[test]
fn authorize_url_carries_the_device_flow_parameters() {
    let url = authorize_url("challenge-1", "nonce-1", "machine-1");
    let parsed = Url::parse(&url).expect("url");
    assert_eq!(parsed.host_str(), Some("qoder.cn"));
    assert_eq!(parsed.path(), "/device/selectAccounts");

    let query = query_of(&url);
    assert_eq!(
        query.get("challenge").map(String::as_str),
        Some("challenge-1")
    );
    assert_eq!(
        query.get("challenge_method").map(String::as_str),
        Some("S256")
    );
    assert_eq!(query.get("nonce").map(String::as_str), Some("nonce-1"));
    assert_eq!(
        query.get("machine_id").map(String::as_str),
        Some("machine-1")
    );
    assert_eq!(query.get("client_id").map(String::as_str), Some(CLIENT_ID));
    // Qoder CN CLI 的生产 client id，写死以免被顺手改掉。
    assert_eq!(CLIENT_ID, "e883ade2-e6e3-4d6d-adf7-f92ceff5fdcb");
    // 与官方 CLI、magpie 插件一致：不带 sourceType，也不带 redirect_uri。
    assert!(!query.contains_key("sourceType"), "{query:?}");
    assert!(!query.contains_key("redirect_uri"), "{query:?}");
}

#[test]
fn poll_url_carries_the_nonce_and_the_plaintext_verifier() {
    let url = poll_url("nonce-1", "verifier-1");
    let parsed = Url::parse(&url).expect("url");
    assert_eq!(parsed.host_str(), Some("openapi.qoder.com.cn"));
    assert_eq!(parsed.path(), "/api/v1/deviceToken/poll");
    let query = query_of(&url);
    assert_eq!(query.get("nonce").map(String::as_str), Some("nonce-1"));
    assert_eq!(
        query.get("verifier").map(String::as_str),
        Some("verifier-1")
    );
    assert_eq!(
        query.get("challenge_method").map(String::as_str),
        Some("S256")
    );
}

#[test]
fn refresh_body_is_the_bare_refresh_token() {
    assert_eq!(refresh_body("drt-1"), json!({ "refresh_token": "drt-1" }));
    assert_eq!(
        format!("{OPENAPI_BASE_URL}{REFRESH_PATH}"),
        "https://openapi.qoder.com.cn/api/v1/deviceToken/refresh"
    );
    assert_eq!(
        format!("{OPENAPI_BASE_URL}{USERINFO_PATH}"),
        "https://openapi.qoder.com.cn/api/v1/userinfo"
    );
}

#[test]
fn refresh_without_a_refresh_token_requires_a_login() {
    let error = refresh(&TokenSet::default()).expect_err("no refresh token");
    assert!(
        matches!(error, OAuthError::AuthRequired(_)),
        "got {error:?}"
    );
}

#[test]
fn a_refused_refresh_is_a_lost_login_and_a_busy_one_is_retryable() {
    // 真实探针：拿编造的 refresh token 去刷新，端点回 400。
    let refused = r#"{"errorCode":"DeviceRefreshTokenPrefixInvalid","errorMessage":"invalid refresh_token: must start with drt-","rawMessage":"DeviceRefreshTokenPrefixInvalid","requestId":"93d29577-5ec5-4ff7-b006-024af0a7732a"}"#;
    for status in [400, 401] {
        let error = classify_refresh(status, refused);
        assert!(
            matches!(error, OAuthError::AuthRequired(_)),
            "{status}: {error:?}"
        );
    }
    for status in [429, 500, 503] {
        assert!(
            matches!(classify_refresh(status, ""), OAuthError::Transient(_)),
            "{status} must stay retryable"
        );
    }
    assert!(matches!(classify_refresh(403, ""), OAuthError::Rejected(_)));
}

#[test]
fn a_404_poll_is_pending_and_so_is_a_tokenless_success() {
    // 真实探针：还没授权时轮询回 404。
    let not_yet = r#"{"errorCode":"NotFound","errorMessage":"Not found","requestId":"93d29577-5ec5-4ff7-b006-024af0a7732a"}"#;
    assert_pending(404, not_yet);
    assert_pending(200, "{}");
    assert_pending(200, r#"{"refresh_token":"drt-1"}"#);
    // 2xx 里不是对象的体也当作还没好。
    assert_pending(200, "[]");
    // 上游忙：接着问。
    assert_pending(429, "");
    assert_pending(503, "");
}

fn assert_pending(status: u16, body: &str) {
    assert!(
        matches!(read_poll(status, body, NOW), PollAnswer::Pending),
        "{status} {body}"
    );
}

#[test]
fn other_refusals_end_the_login_at_once() {
    // 真实探针：令牌无效时账号端点回这个体。
    let invalid = r#"{"code":"TOKEN_INVALID","message":"missing authorization token","timestamp":"1796563252763"}"#;
    for status in [400, 401, 403, 410] {
        assert!(
            matches!(
                read_poll(status, invalid, NOW),
                PollAnswer::Refused(OAuthError::Rejected(_))
            ),
            "{status} is a refusal"
        );
    }
    assert!(matches!(
        read_poll(200, "not json", NOW),
        PollAnswer::Refused(OAuthError::Rejected(_))
    ));
    // 带了 token 却没有 refresh_token：官方 SDK 当作坏答案，不接着等。
    assert!(matches!(
        read_poll(200, r#"{"token":"dt-1"}"#, NOW),
        PollAnswer::Refused(OAuthError::Rejected(_))
    ));
}

#[test]
fn a_finished_poll_yields_the_device_tokens_and_the_answer() {
    let body = r#"{"token":" dt-1 ","refresh_token":"drt-1","user_id":"u-1","user_name":"Ada","expires_in":7200}"#;
    let PollAnswer::Tokens { tokens, answer } = read_poll(200, body, NOW) else {
        panic!("both tokens finish the login");
    };
    assert_eq!(tokens.access_token, "dt-1");
    assert_eq!(tokens.refresh_token.as_deref(), Some("drt-1"));
    assert_eq!(tokens.id_token, None);
    assert_eq!(tokens.expires_at, Some(NOW + 7200));
    assert_eq!(tokens.token_type, "Bearer");
    assert_eq!(answer["user_id"], "u-1");
}

#[test]
fn a_refresh_answer_keeps_the_old_refresh_token_when_it_is_not_rotated() {
    let kept = refreshed_tokens(
        &json!({ "device_token": "dt-2", "expires_at": 1_800_003_600 }),
        "drt-1",
        NOW,
    )
    .expect("tokens");
    assert_eq!(kept.access_token, "dt-2");
    assert_eq!(kept.refresh_token.as_deref(), Some("drt-1"));
    assert_eq!(kept.expires_at, Some(1_800_003_600));

    // 另外两种拼法与 camelCase 的字段名都认。
    let rotated = refreshed_tokens(
        &json!({ "token": "dt-3", "refreshToken": "drt-3" }),
        "drt-1",
        NOW,
    )
    .expect("tokens");
    assert_eq!(rotated.access_token, "dt-3");
    assert_eq!(rotated.refresh_token.as_deref(), Some("drt-3"));
    let access =
        refreshed_tokens(&json!({ "access_token": "dt-4" }), "drt-1", NOW).expect("tokens");
    assert_eq!(access.access_token, "dt-4");

    assert!(refreshed_tokens(&json!({ "refresh_token": "drt-4" }), "drt-1", NOW).is_err());
}

#[test]
fn expiry_reads_expires_at_then_expires_in_then_falls_back() {
    // expires_at 优先于 expires_in；秒、毫秒、RFC 3339 与 camelCase 都认。
    assert_eq!(
        expiry_of(
            &json!({ "expires_at": 1_800_003_600, "expires_in": 7200 }),
            NOW
        ),
        1_800_003_600
    );
    assert_eq!(
        expiry_of(&json!({ "expires_at": 1_800_003_600_000_i64 }), NOW),
        1_800_003_600
    );
    assert_eq!(
        expiry_of(&json!({ "expiresAt": "2027-01-15T08:00:00Z" }), NOW),
        chrono::DateTime::parse_from_rfc3339("2027-01-15T08:00:00Z")
            .expect("date")
            .timestamp()
    );

    // 其次 expires_in，按秒自 now 起算（官方 SDK 与插件的读法一致）；数字串也认。
    assert_eq!(expiry_of(&json!({ "expires_in": 7200 }), NOW), NOW + 7200);
    assert_eq!(expiry_of(&json!({ "expires_in": "3600" }), NOW), NOW + 3600);

    // 都不说、说了 0 或空串：按保守的口径记一天。
    for silent in [
        json!({}),
        json!({ "expires_at": 0 }),
        json!({ "expires_at": "" }),
        json!({ "expires_at": 7200 }),
        json!({ "expires_in": 0 }),
        json!({ "expires_in": -5 }),
    ] {
        assert_eq!(
            expiry_of(&silent, NOW),
            NOW + DEFAULT_TOKEN_LIFETIME_SECS,
            "{silent}"
        );
    }
    assert_eq!(DEFAULT_TOKEN_LIFETIME_SECS, 24 * 3600);
}

#[test]
fn identity_follows_the_official_name_order() {
    let profile = json!({
        "id": "u-1",
        "name": "ada_login",
        "nick_name": "Ada",
        "email": "ada@example.com"
    });
    let poll = json!({ "user_id": "u-poll", "user_name": "poll-name" });
    let identity = identity_from_userinfo(Some(&profile), Some(&poll));
    assert_eq!(identity.display_name.as_deref(), Some("Ada"));
    assert_eq!(identity.email.as_deref(), Some("ada@example.com"));
    assert_eq!(identity.account_id.as_deref(), Some("u-1"));

    // 没有昵称：资料里的 name，其次轮询给的 user_name，最后才是 uid。
    let name_only = identity_from_userinfo(
        Some(&json!({ "id": "u-1", "name": "ada_login" })),
        Some(&poll),
    );
    assert_eq!(name_only.display_name.as_deref(), Some("ada_login"));
    let poll_only = identity_from_userinfo(Some(&json!({ "id": "u-1" })), Some(&poll));
    assert_eq!(poll_only.display_name.as_deref(), Some("poll-name"));
    let bare = identity_from_userinfo(Some(&json!({ "id": "u-1" })), None);
    assert_eq!(bare.display_name.as_deref(), Some("u-1"));
    assert_eq!(bare.email, None);

    // 资料读不到：身份只剩轮询给的 user_id 与 user_name。
    let offline = identity_from_userinfo(None, Some(&poll));
    assert_eq!(offline.account_id.as_deref(), Some("u-poll"));
    assert_eq!(offline.display_name.as_deref(), Some("poll-name"));
    assert_eq!(offline.email, None);
    assert_eq!(
        identity_from_userinfo(None, None),
        Identity::default(),
        "nothing read is an empty identity"
    );

    // uid 的三种拼法与昵称的两种拼法。
    for key in ["id", "user_id", "uid"] {
        assert_eq!(
            identity_from_userinfo(Some(&json!({ key: "u-9" })), None)
                .account_id
                .as_deref(),
            Some("u-9")
        );
    }
    assert_eq!(
        identity_from_userinfo(Some(&json!({ "id": "u-9", "nickName": "Nick" })), None)
            .display_name
            .as_deref(),
        Some("Nick")
    );
}

#[test]
fn an_empty_token_reads_no_identity() {
    assert_eq!(read_identity(&TokenSet::default()), None);
}

#[test]
fn start_is_a_remote_poll_that_refuses_a_paste() {
    let started = crate::oauth::start(AGENT_ID, &StartOptions::default()).expect("start");
    assert_eq!(started.flow, LoginFlow::RemotePoll);
    assert!(
        started
            .auth_url
            .starts_with("https://qoder.cn/device/selectAccounts?")
    );
    assert_eq!(started.user_code, None);
    assert_eq!(started.verification_uri, None);
    assert_eq!(started.interval_secs, Some(2));
    let expected_end = crate::oauth::now_secs() + LOGIN_TIMEOUT.as_secs() as i64;
    assert!(
        started
            .expires_at
            .is_some_and(|at| (at - expected_end).abs() <= 2),
        "{:?}",
        started.expires_at
    );

    // 没有可粘贴的入口；取消后等在 complete 上的调用拿到错误而不是令牌。
    let error = crate::oauth::submit_callback(&started.login_id, "code-1")
        .expect_err("a poll flow has nothing to paste into");
    assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
    let login_id = started.login_id.clone();
    let waiter = std::thread::spawn(move || crate::oauth::complete(&login_id));
    crate::oauth::cancel(&started.login_id);
    let result = waiter.join().expect("waiter thread");
    assert!(result.is_err(), "a cancelled login never yields tokens");
}
