//! Kiro 登录切片的测试：登录腿选择、区域、门户 URL、门户回调到换票、IdC
//! 轮询与身份。
//!
//! 不打网络：全部驱动纯函数，外加一条本机环回的回调。
use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;

fn query(pairs: &[(&str, &str)]) -> QueryMap {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

/// 一个 URL 的查询参数。
fn params(url: &str) -> BTreeMap<String, String> {
    Url::parse(url)
        .expect("url parses")
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

/// 往环回监听发一条 GET，把回应读到连接关闭为止。
fn get(port: u16, target: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("response");
    response
}

#[test]
fn the_default_leg_is_the_portal_and_idc_needs_an_explicit_choice() {
    assert_eq!(login_leg(None), LoginLeg::Portal);
    assert_eq!(login_leg(Some("portal")), LoginLeg::Portal);
    assert_eq!(login_leg(Some("social")), LoginLeg::Portal);
    assert_eq!(login_leg(Some("builder-id")), LoginLeg::Portal);
    assert_eq!(login_leg(Some("idc")), LoginLeg::Idc { region: None });
    assert_eq!(login_leg(Some("AWS-IDC")), LoginLeg::Idc { region: None });
    assert_eq!(
        login_leg(Some("eu-central-1")),
        LoginLeg::Idc {
            region: Some("eu-central-1".to_string())
        }
    );
}

#[test]
fn an_aws_region_is_geography_then_a_number() {
    for region in [
        "us-east-1",
        "eu-central-1",
        "us-gov-west-1",
        "us-isof-south-1",
    ] {
        assert!(is_aws_region(region), "{region}");
    }
    for not_region in [
        "",
        "builder-id",
        "us-east",
        "U-east-1",
        "useast1",
        "us-east-",
    ] {
        assert!(!is_aws_region(not_region), "{not_region:?}");
    }
}

#[test]
fn the_region_falls_back_through_the_profile_arn() {
    assert_eq!(resolve_region(None, None), "us-east-1");
    assert_eq!(resolve_region(Some("eu-central-1"), None), "eu-central-1");
    assert_eq!(
        resolve_region(
            None,
            Some("arn:aws:codewhisperer:eu-west-1:123456789012:profile/ABC")
        ),
        "eu-west-1"
    );
    assert_eq!(
        profile_arn_region("arn:aws:codewhisperer:us-east-1:1:profile/X").as_deref(),
        Some("us-east-1")
    );
    assert_eq!(profile_arn_region("not-an-arn"), None);
}

#[test]
fn the_runtime_endpoint_follows_the_region_and_unknown_ones_use_us_east_1() {
    assert_eq!(
        runtime_endpoint("eu-central-1"),
        "https://q.eu-central-1.amazonaws.com"
    );
    assert_eq!(
        runtime_endpoint("us-gov-west-1"),
        "https://q-fips.us-gov-west-1.amazonaws.com"
    );
    assert_eq!(
        runtime_endpoint("ap-southeast-2"),
        "https://q.us-east-1.amazonaws.com"
    );
}

#[test]
fn the_portal_authorization_url_is_pkce_on_the_signin_page() {
    let url = portal_auth_url("http://localhost:3128", "state-1", "challenge-1");
    let parsed = Url::parse(&url).expect("url");
    assert_eq!(parsed.host_str(), Some("app.kiro.dev"));
    assert_eq!(parsed.path(), "/signin");
    let query = params(&url);
    assert_eq!(query.get("state").map(String::as_str), Some("state-1"));
    assert_eq!(
        query.get("code_challenge").map(String::as_str),
        Some("challenge-1")
    );
    assert_eq!(
        query.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    // 授权请求只报 origin：落到哪个路径由门户决定。
    assert_eq!(
        query.get("redirect_uri").map(String::as_str),
        Some("http://localhost:3128")
    );
    assert_eq!(
        query.get("redirect_from").map(String::as_str),
        Some("KiroIDE")
    );
}

#[test]
fn the_portal_login_authorizes_the_origin_of_the_port_it_listens_on() {
    // 端口 0 是让 OS 随便分一个，测试就不去占门户的真端口；真实登录只会在
    // CALLBACK_PORTS 之列（见下一个用例）。
    let (server, auth_url) = open_portal(&[0], "state-1", "challenge-1").expect("open");
    let redirect_uri = params(&auth_url)
        .get("redirect_uri")
        .cloned()
        .expect("redirect_uri");
    assert_eq!(redirect_uri, server.origin());
    assert_eq!(
        Url::parse(&redirect_uri).expect("origin").path(),
        "/",
        "the authorize request names no path"
    );
}

#[test]
fn callback_ports_are_the_kiro_ide_ports_and_a_preferred_one_must_be_among_them() {
    assert_eq!(
        CALLBACK_PORTS,
        [
            3128, 4649, 6588, 8008, 9091, 49153, 50153, 51153, 52153, 53153
        ]
    );
    assert_eq!(
        ports(&StartOptions::default()).expect("default"),
        CALLBACK_PORTS.to_vec()
    );
    // 指定门户端口之列的一个 = 把它排到最前，不重复。
    let listed = StartOptions {
        prefer_port: Some(51153),
        ..StartOptions::default()
    };
    assert_eq!(
        ports(&listed).expect("listed"),
        vec![
            51153, 3128, 4649, 6588, 8008, 9091, 49153, 50153, 52153, 53153
        ]
    );
    // 门户回不到别的端口：指定了就拒绝，不悄悄换一个。
    let elsewhere = StartOptions {
        prefer_port: Some(43001),
        ..StartOptions::default()
    };
    let error = ports(&elsewhere).expect_err("a port the portal cannot reach");
    assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
    let message = error.to_string();
    assert!(message.contains("43001"), "got {message}");
    assert!(message.contains("3128"), "got {message}");
}

#[test]
fn a_portal_listener_refuses_when_every_port_it_may_use_is_busy() {
    let held = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("hold a port");
    let held_port = held.local_addr().expect("addr").port();
    let error = bind_portal_listener_on(&[held_port]).expect_err("all busy");
    assert!(matches!(error, OAuthError::Rejected(_)), "got {error:?}");
    let message = error.to_string();
    assert!(message.contains(&held_port.to_string()), "got {message}");
    assert!(message.contains("Kiro IDE"), "got {message}");

    drop(held);
    let server = bind_portal_listener_on(&[held_port]).expect("freed");
    assert_eq!(server.origin(), format!("http://localhost:{held_port}"));
}

#[test]
fn the_exchange_redirect_uri_is_the_address_the_browser_landed_on() {
    assert_eq!(
        exchange_redirect_uri("http://localhost:3128", "/oauth/callback", "github"),
        "http://localhost:3128/oauth/callback?login_option=github"
    );
    // 门户也落到 /signin/callback。
    assert_eq!(
        exchange_redirect_uri("http://localhost:3128", "/signin/callback", "google"),
        "http://localhost:3128/signin/callback?login_option=google"
    );
    // 回调没带路径（只粘贴了授权码）：按门户回调路径算。
    assert_eq!(
        exchange_redirect_uri("http://localhost:3128", "", "github"),
        "http://localhost:3128/oauth/callback?login_option=github"
    );
    // 门户没追加 login_option：落地地址后面就什么都没有。
    assert_eq!(
        exchange_redirect_uri("http://localhost:3128", "/oauth/callback", ""),
        "http://localhost:3128/oauth/callback"
    );
    // 值按查询参数转义。
    assert_eq!(
        exchange_redirect_uri("http://localhost:3128", "/oauth/callback", "a b&c"),
        "http://localhost:3128/oauth/callback?login_option=a+b%26c"
    );
}

#[test]
fn a_portal_callback_code_is_read_unless_the_chosen_way_needs_another_leg() {
    let code = portal_code(
        &query(&[
            ("code", "abc"),
            ("state", "state-1"),
            ("login_option", "github"),
        ]),
        "state-1",
    )
    .expect("code");
    assert_eq!(code, "abc");
    // 两种拼写都认。
    assert_eq!(
        portal_code(
            &query(&[("code", "abc"), ("loginOption", "google")]),
            "state-1"
        )
        .expect("code"),
        "abc"
    );

    // 没带授权码：门户页上选的登录方式说了下一步。
    let refusal = |pairs: &[(&str, &str)]| {
        portal_code(&query(pairs), "state-1")
            .expect_err("no code")
            .to_string()
    };
    let builder = refusal(&[
        ("state", "state-1"),
        ("login_option", "builderid"),
        ("issuer_url", "https://view.awsapps.com/start"),
        ("idc_region", "us-east-1"),
    ]);
    for needle in ["AWS Builder ID", "AWS IdC"] {
        assert!(builder.contains(needle), "{builder}");
    }
    let idc = refusal(&[("login_option", "awsidc")]);
    for needle in ["IAM Identity Center", "Start URL"] {
        assert!(idc.contains(needle), "{idc}");
    }
    let internal = refusal(&[("login_option", "INTERNAL")]);
    assert!(internal.contains("AWS IdC"), "{internal}");
    let external = refusal(&[("login_option", "external_idp")]);
    assert!(external.contains("从本机导入"), "{external}");
    let unknown = refusal(&[("state", "state-1")]);
    assert!(unknown.contains("没有带回授权码"), "{unknown}");

    // 被拒绝与 state 不匹配照旧。
    let denied = portal_code(
        &query(&[("error", "access_denied"), ("state", "state-1")]),
        "state-1",
    );
    assert!(matches!(denied, Err(OAuthError::Rejected(_))));
    let mismatched = portal_code(&query(&[("code", "abc"), ("state", "other")]), "state-1");
    assert!(matches!(mismatched, Err(OAuthError::Rejected(_))));
}

/// 让浏览器落到监听上，同时等流程把回调读出来。
fn land(server: &LoopbackServer, state: &str, target: &str) -> OAuthResult<PortalCode> {
    let origin = server.origin();
    let port = server.port();
    let (_pasted, pasted_rx) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| get(port, target));
        await_portal_code(server, &pasted_rx, state, &origin, &CancelSignal::default())
    })
}

#[test]
fn a_portal_callback_yields_the_code_and_the_address_it_landed_on() {
    let server = LoopbackServer::bind_fixed(&[0], CALLBACK_PATH).expect("bind");
    let origin = server.origin();

    let github = land(
        &server,
        "state-1",
        "/oauth/callback?code=abc&state=state-1&login_option=github",
    )
    .expect("callback");
    assert_eq!(
        github,
        PortalCode {
            code: "abc".to_string(),
            redirect_uri: format!("{origin}/oauth/callback?login_option=github"),
        }
    );

    // 换票地址跟着浏览器实际落地的路径走：门户也落在 /signin/callback。
    let google = land(
        &server,
        "state-1",
        "/signin/callback?code=def&state=state-1&login_option=google",
    )
    .expect("callback");
    assert_eq!(
        google,
        PortalCode {
            code: "def".to_string(),
            redirect_uri: format!("{origin}/signin/callback?login_option=google"),
        }
    );

    // 应答另一次登录的回调照样拒绝。
    let other = land(
        &server,
        "state-1",
        "/oauth/callback?code=abc&state=other&login_option=github",
    );
    assert!(
        matches!(other, Err(OAuthError::Rejected(_))),
        "got {other:?}"
    );
}

#[test]
fn a_pasted_portal_callback_keeps_its_path_and_login_option() {
    let server = LoopbackServer::bind_fixed(&[0], CALLBACK_PATH).expect("bind");
    let origin = server.origin();
    let (pasted, pasted_rx) = mpsc::channel();
    pasted
        .send(
            crate::oauth::loopback::parse_callback(
                "http://localhost:3128/signin/callback?code=abc&state=state-1&login_option=google",
            )
            .expect("parse"),
        )
        .expect("park the paste");
    let portal = await_portal_code(
        &server,
        &pasted_rx,
        "state-1",
        &origin,
        &CancelSignal::default(),
    )
    .expect("callback");
    // 换票地址跟着本次登录的监听 origin；路径与 login_option 取自粘贴的回调。
    assert_eq!(
        portal.redirect_uri,
        format!("{origin}/signin/callback?login_option=google")
    );
}

#[test]
fn the_portal_token_request_carries_the_code_the_verifier_and_the_landed_address() {
    assert_eq!(
        portal_token_body(
            "abc",
            "verifier-1",
            "http://localhost:3128/oauth/callback?login_option=github"
        ),
        json!({
            "code": "abc",
            "code_verifier": "verifier-1",
            "redirect_uri": "http://localhost:3128/oauth/callback?login_option=github"
        })
    );
}

#[test]
fn an_idc_poll_names_the_registered_client_beside_the_device_code() {
    let session = DeviceSession::parse(&json!({
        "deviceCode": "dev",
        "userCode": "ABCD-EFGH",
        "verificationUri": "https://device.example/verify"
    }))
    .expect("session");
    let body = idc_poll_form(&session, "cid", "csec");
    let form: BTreeMap<&str, &str> = body
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        form.get("grant_type"),
        Some(&"urn:ietf:params:oauth:grant-type:device_code")
    );
    assert_eq!(form.get("device_code"), Some(&"dev"));
    assert_eq!(form.get("client_id"), Some(&"cid"));
    assert_eq!(form.get("client_secret"), Some(&"csec"));
    assert_eq!(form.len(), 4);
}

#[test]
fn the_state_round_trips_through_provider_json() {
    let state = KiroState {
        client_id: Some("cid".to_string()),
        client_secret: Some("csec".to_string()),
        region: Some("us-east-1".to_string()),
        start_url: Some(BUILDER_ID_START_URL.to_string()),
        profile_arn: None,
    };
    let value = state.to_value().expect("json");
    assert_eq!(value["clientId"], "cid");
    assert_eq!(value["startUrl"], BUILDER_ID_START_URL);
    assert!(
        value.get("profileArn").is_none(),
        "empty fields are omitted"
    );
    assert_eq!(KiroState::parse(Some(&value)), state);
    assert!(state.has_idc_client());

    // snake_case 也认（老记录的写法）。
    let snake = json!({ "client_id": "cid", "client_secret": "csec", "idc_region": "eu-west-1" });
    let parsed = KiroState::parse(Some(&snake));
    assert!(parsed.has_idc_client());
    assert_eq!(parsed.region.as_deref(), Some("eu-west-1"));

    // 只有一半注册信息 = 没有注册。
    let half = json!({ "clientId": "cid" });
    assert!(!KiroState::parse(Some(&half)).has_idc_client());
    assert_eq!(KiroState::parse(None).to_value(), None);
}

#[test]
fn a_token_body_accepts_camel_case_snake_case_and_the_data_wrapper() {
    let camel = tokens_from_body(&json!({
        "accessToken": "at",
        "refreshToken": "rt",
        "expiresIn": 3600
    }))
    .expect("camel");
    assert_eq!(camel.access_token, "at");
    assert_eq!(camel.refresh_token.as_deref(), Some("rt"));
    assert!(camel.expires_at.is_some());

    let snake = tokens_from_body(&json!({
        "data": { "access_token": "at2", "refresh_token": "rt2" }
    }))
    .expect("wrapped");
    assert_eq!(snake.access_token, "at2");
    assert_eq!(snake.refresh_token.as_deref(), Some("rt2"));
    assert_eq!(snake.expires_at, None);

    let missing = tokens_from_body(&json!({ "refreshToken": "rt" })).expect_err("no access");
    assert!(
        matches!(missing, OAuthError::Rejected(_)),
        "got {missing:?}"
    );
}

#[test]
fn the_idc_poll_waits_slows_down_and_stops_on_a_terminal_error() {
    assert!(matches!(
        interpret_idc_poll(400, r#"{"error":"authorization_pending"}"#, 5).expect("pending"),
        IdcPoll::Pending { interval: 5 }
    ));
    assert!(matches!(
        interpret_idc_poll(400, r#"{"error":"slow_down"}"#, 5).expect("slowed"),
        IdcPoll::Pending { interval: 10 }
    ));
    for (body, needle) in [
        (r#"{"error":"expired_token"}"#, "已过期"),
        (r#"{"error":"access_denied"}"#, "拒绝"),
    ] {
        let error = interpret_idc_poll(400, body, 5).err().expect("terminal");
        assert!(error.to_string().contains(needle), "{body}: got {error}");
    }
    // 403 是拒绝，不是凭据失效。
    let forbidden = interpret_idc_poll(403, "{}", 5).err().expect("rejected");
    assert!(
        matches!(forbidden, OAuthError::Rejected(_)),
        "got {forbidden:?}"
    );
    // 5xx 是暂时不可用。
    let busy = interpret_idc_poll(503, "{}", 5).err().expect("transient");
    assert!(matches!(busy, OAuthError::Transient(_)), "got {busy:?}");
}

#[test]
fn identity_comes_from_the_access_token_claims() {
    let token = crate::test_support::jwt_with_claims(json!({
        "email": "dev@example.com",
        "sub": "user-1"
    }));
    let identity = identity_from_tokens(&TokenSet {
        access_token: token,
        ..TokenSet::default()
    });
    assert_eq!(identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(identity.account_id.as_deref(), Some("user-1"));

    let opaque = identity_from_tokens(&TokenSet {
        access_token: "opaque".to_string(),
        ..TokenSet::default()
    });
    assert_eq!(opaque.email, None);
    assert_eq!(opaque.account_id, None);
}

#[test]
fn refresh_without_a_refresh_token_requires_a_login() {
    let error = refresh(&TokenSet::default(), None).expect_err("no refresh token");
    assert!(
        matches!(error, OAuthError::AuthRequired(_)),
        "got {error:?}"
    );
}

#[test]
fn a_region_that_is_not_a_region_is_refused_by_the_device_leg() {
    assert!(normalize_region(Some("builder-id")).is_err());
    assert_eq!(normalize_region(None).expect("default"), "us-east-1");
    assert_eq!(
        normalize_region(Some(" eu-west-1 ")).expect("region"),
        "eu-west-1"
    );
}

#[test]
fn a_device_session_needs_a_code_and_an_https_verification_page() {
    let session = DeviceSession::parse(&json!({
        "deviceCode": "dev",
        "userCode": "ABCD-EFGH",
        "verificationUri": "https://device.example/verify",
        "expiresIn": 600,
        "interval": 5
    }))
    .expect("session");
    assert_eq!(session.user_code, "ABCD-EFGH");
    assert_eq!(session.interval_secs, 5);
    assert_eq!(session.expires_in, 600);

    let insecure = json!({
        "deviceCode": "dev",
        "userCode": "ABCD",
        "verificationUri": "http://device.example/verify"
    });
    assert!(DeviceSession::parse(&insecure).is_err());
    assert!(DeviceSession::parse(&json!({ "userCode": "X" })).is_err());
}

#[test]
fn resolve_login_leg_handles_explicit_leg_and_rejects_bad_idc_region() {
    assert_eq!(
        resolve_login_leg(None, None).expect("default"),
        LoginLeg::Portal
    );
    assert_eq!(
        resolve_login_leg(Some("portal"), Some("us-east-1")).expect("explicit portal"),
        LoginLeg::Portal
    );
    assert_eq!(
        resolve_login_leg(Some("idc"), None).expect("explicit idc default region"),
        LoginLeg::Idc { region: None }
    );
    assert_eq!(
        resolve_login_leg(Some("idc"), Some(" eu-west-1 ")).expect("explicit idc region"),
        LoginLeg::Idc {
            region: Some("eu-west-1".to_string())
        }
    );
    assert!(resolve_login_leg(Some("idc"), Some("not-a-region")).is_err());
    assert!(resolve_login_leg(Some("enterprise"), None).is_err());
}

#[test]
fn normalize_start_url_defaults_to_builder_id_and_requires_https() {
    assert_eq!(
        normalize_start_url(None).expect("default"),
        BUILDER_ID_START_URL
    );
    assert_eq!(
        normalize_start_url(Some("   ")).expect("blank"),
        BUILDER_ID_START_URL
    );
    assert_eq!(
        normalize_start_url(Some(" https://d-123456.awsapps.com/start ")).expect("custom"),
        "https://d-123456.awsapps.com/start"
    );
    assert!(normalize_start_url(Some("http://d-123456.awsapps.com/start")).is_err());
    assert!(normalize_start_url(Some("not-a-url")).is_err());
    assert!(normalize_start_url(Some("https://")).is_err());
}
