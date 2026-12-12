//! OpenCode 设备授权与刷新的测试。全是纯函数与请求形状，不打网络。
//!
//! 要码答复的形状**不是抓包**：本机没有走过设备授权，形状按官方 CLI 2.5.1 的解析器
//! （`{device_code, user_code, verification_uri_complete, expires_in, interval}`）合成。

use serde_json::json;

use super::*;

fn map(pairs: &[(String, String)]) -> std::collections::BTreeMap<&str, &str> {
    pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect()
}

const NOW: i64 = 1_800_000_000;

#[test]
fn the_device_code_request_is_the_official_form() {
    let pairs = device_code_form();
    assert_eq!(
        map(&pairs),
        [
            ("client_id", "opencode-cli"),
            ("supports_org_scope", "true"),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn polling_and_refreshing_say_which_grant_they_are() {
    assert_eq!(
        map(&poll_form("dev-1")),
        [
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("device_code", "dev-1"),
            ("client_id", "opencode-cli"),
        ]
        .into_iter()
        .collect()
    );
    assert_eq!(
        map(&refresh_form("refresh-1")),
        [
            ("grant_type", "refresh_token"),
            ("refresh_token", "refresh-1"),
            ("client_id", "opencode-cli"),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn a_device_code_answer_names_the_link_the_code_and_the_waits() {
    let granted = DeviceAuthorization::parse(
        &json!({
            "device_code": "dev-1",
            "user_code": "ABCD-EFGH",
            "verification_uri_complete": "https://opencode.ai/console/device?code=ABCD-EFGH",
            "expires_in": 600,
            "interval": 3,
        })
        .to_string(),
        CONSOLE_URL,
    )
    .expect("a device code answer");
    assert_eq!(granted.device_code, "dev-1");
    assert_eq!(granted.user_code, "ABCD-EFGH");
    assert_eq!(
        granted.verification_url,
        "https://opencode.ai/console/device?code=ABCD-EFGH"
    );
    assert_eq!(granted.lifetime, Duration::from_secs(600));
    assert_eq!(granted.interval, Duration::from_secs(3));

    // 上游不说间隔与有效期：RFC 8628 的缺省间隔，与这里自己的登录期限。
    let bare = DeviceAuthorization::parse(
        &json!({
            "device_code": "dev-2",
            "user_code": "WXYZ",
            "verification_uri_complete": "https://opencode.ai/console/device?code=WXYZ",
        })
        .to_string(),
        CONSOLE_URL,
    )
    .expect("an answer without the waits");
    assert_eq!(bare.interval, DEFAULT_POLL_INTERVAL);
    assert_eq!(bare.lifetime, DEFAULT_LOGIN_LIFETIME);

    // 上游违约给了相对地址：按 Console 地址解，与浏览器解相对链接同一个算法。
    for (given, resolved) in [
        ("/device?code=Q", "https://opencode.ai/device?code=Q"),
        ("device?code=Q", "https://opencode.ai/device?code=Q"),
        (
            "https://opencode.ai/console/device?code=Q",
            "https://opencode.ai/console/device?code=Q",
        ),
    ] {
        let body = json!({"device_code": "dev-3", "user_code": "Q", "verification_uri_complete": given})
            .to_string();
        assert_eq!(
            DeviceAuthorization::parse(&body, CONSOLE_URL)
                .expect("a relative link")
                .verification_url,
            resolved,
            "{given}"
        );
    }
}

#[test]
fn a_device_code_answer_the_user_cannot_act_on_is_refused() {
    for (body, needle) in [
        (
            json!({"user_code": "A", "verification_uri_complete": "https://opencode.ai/x"})
                .to_string(),
            "device_code",
        ),
        (
            json!({"device_code": "d", "verification_uri_complete": "https://opencode.ai/x"})
                .to_string(),
            "user_code",
        ),
        (
            json!({"device_code": "d", "user_code": "A"}).to_string(),
            "verification_uri_complete",
        ),
        // 这个链接要在用户的浏览器里打开：只收 HTTP(S)。
        (
            json!({"device_code": "d", "user_code": "A", "verification_uri_complete": "file:///etc/passwd"})
                .to_string(),
            "HTTP(S)",
        ),
    ] {
        let error = DeviceAuthorization::parse(&body, CONSOLE_URL)
            .expect_err("an answer the user cannot act on");
        assert!(
            matches!(error, OAuthError::Rejected(_)),
            "{body}: got {error:?}"
        );
        assert!(error.to_string().contains(needle), "{body}: {error}");
    }
    assert!(DeviceAuthorization::parse("not json", CONSOLE_URL).is_err());
}

#[test]
fn a_pending_poll_goes_on_and_slow_down_waits_longer() {
    assert!(matches!(
        read_poll(400, r#"{"error":"authorization_pending"}"#, NOW),
        PollAnswer::Pending { slow_down: false }
    ));
    assert!(matches!(
        read_poll(400, r#"{"error":"slow_down"}"#, NOW),
        PollAnswer::Pending { slow_down: true }
    ));
    // 忙与故障也是还没好，不把一次抖动报成登录失败。
    for status in [429, 500, 503] {
        assert!(
            matches!(
                read_poll(status, "<html>busy</html>", NOW),
                PollAnswer::Pending { slow_down: false }
            ),
            "{status}"
        );
    }
}

#[test]
fn a_finished_poll_hands_over_the_tokens_and_the_organisation() {
    let PollAnswer::Tokens { tokens, org_id } = read_poll(
        200,
        r#"{"access_token":"at-1","refresh_token":"rt-1","expires_in":3600,"org_id":"org-9"}"#,
        NOW,
    ) else {
        panic!("a finished poll hands over tokens");
    };
    assert_eq!(tokens.access_token, "at-1");
    assert_eq!(tokens.refresh_token.as_deref(), Some("rt-1"));
    assert_eq!(tokens.expires_at, Some(NOW + 3600));
    assert_eq!(tokens.token_type, "Bearer");
    assert_eq!(org_id.as_deref(), Some("org-9"));

    // 没选组织就没有 `org_id`：组织由后面的额度读取去问。
    let PollAnswer::Tokens { org_id, .. } =
        read_poll(200, r#"{"access_token":"at-2","refresh_token":"rt-2","expires_in":60}"#, NOW)
    else {
        panic!("a finished poll without an organisation");
    };
    assert_eq!(org_id, None);

    // 官方解析器把不带 refresh_token 的答复当成坏答复，不当成登录。
    assert!(matches!(
        read_poll(200, r#"{"access_token":"at-3","expires_in":60}"#, NOW),
        PollAnswer::Refused(OAuthError::Rejected(_))
    ));
}

#[test]
fn a_refused_poll_says_why_and_stops() {
    for (status, body, needle) in [
        (400, r#"{"error":"expired_token"}"#, "expired_token"),
        (400, r#"{"error":"access_denied"}"#, "access_denied"),
        (200, "not json", "JSON"),
        // 既没有令牌也没有 error：官方轮询把这种答复当失败，不当成还没好。
        (200, r#"{}"#, "access_token"),
    ] {
        let PollAnswer::Refused(error) = read_poll(status, body, NOW) else {
            panic!("{body}: a refused poll stops");
        };
        assert!(
            matches!(error, OAuthError::Rejected(_)),
            "{body}: got {error:?}"
        );
        assert!(error.to_string().contains(needle), "{body}: {error}");
    }
    // 令牌端点自己说凭据作废：那是 AuthRequired，不是这一次请求被拒。
    assert!(matches!(
        read_poll(401, r#"{"error":"invalid_grant"}"#, NOW),
        PollAnswer::Refused(OAuthError::AuthRequired(_))
    ));
}

#[test]
fn a_refresh_rotates_or_keeps_the_refresh_token() {
    let rotated = refreshed_tokens(
        &json!({"access_token": "at-new", "refresh_token": "rt-new", "expires_in": 900}),
        "rt-old",
        NOW,
    )
    .expect("a refresh answer");
    assert_eq!(rotated.access_token, "at-new");
    assert_eq!(rotated.refresh_token.as_deref(), Some("rt-new"));
    assert_eq!(rotated.expires_at, Some(NOW + 900));

    let kept = refreshed_tokens(&json!({"access_token": "at-new", "expires_in": 900}), "rt-old", NOW)
        .expect("a refresh answer that does not rotate");
    assert_eq!(kept.refresh_token.as_deref(), Some("rt-old"));

    assert!(refreshed_tokens(&json!({"refresh_token": "rt"}), "rt-old", NOW).is_err());
}

#[test]
fn the_private_state_round_trips_and_reads_an_absent_one_as_empty() {
    let state = OpencodeState {
        org_id: Some("org-1".to_string()),
        org_name: Some("Default".to_string()),
        zen_denied_at: Some(NOW),
    };
    assert_eq!(OpencodeState::from_value(Some(&state.to_value())), state);
    assert_eq!(OpencodeState::from_value(None), OpencodeState::default());
    // 别的形状读不出来按没有处理，不报错：下一次读取会把组织补回来。
    assert_eq!(
        OpencodeState::from_value(Some(&json!({"onboard": true}))),
        OpencodeState::default()
    );
}

#[test]
fn the_console_address_is_normalized_and_only_http() {
    assert_eq!(
        normalize_server("https://opencode.ai/console/").expect("the console"),
        "https://opencode.ai/console"
    );
    assert_eq!(
        normalize_server("https://console.example/").expect("a bare origin"),
        "https://console.example"
    );
    assert!(normalize_server("ftp://opencode.ai/console").is_err());
    assert!(normalize_server("not a url").is_err());

    assert_eq!(server_of(None), CONSOLE_URL);
    assert_eq!(
        server_of(Some(&json!({"server": "https://console.example/open/"}))),
        "https://console.example/open"
    );
    // 登录记下的地址不合法时退回公共 Console。
    assert_eq!(server_of(Some(&json!({"server": "file:///tmp"}))), CONSOLE_URL);
}
