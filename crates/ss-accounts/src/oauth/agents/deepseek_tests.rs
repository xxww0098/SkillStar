//! DeepSeek 登录腿的离线测试：平台是一份假的，回调由测试线程打进真的环回监听。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;

use super::*;

/// 测试用的令牌：不是任何真实令牌。
const TOKEN: &str = "token-for-tests-000000000000000000000000000000000000000000000000000000";
const LOGIN: &str = "login-1";
const AUTHORIZE: &str = "https://platform.deepseek.com/dsh/authorize?authorize_id=attempt-1";

/// 测试给平台的剧本：每一步怎么答。`Err(说明)` 是一次被拒。
#[derive(Clone)]
struct Script {
    init: Result<Initialization, String>,
    exchange: Result<Exchanged, String>,
    /// `users/current` 的回答（`biz_data`）。
    profile: Result<Value, String>,
}

/// 平台被问过的每一步。
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    redirect_uri: String,
    challenge: String,
    state: String,
    /// 换票时的（授权码、`redirect_uri`、校验串、设备身份）。
    exchanged: Option<(String, String, String, Device)>,
    profile_token: Option<String>,
    revoked: Option<(String, String)>,
}

struct FakePlatform {
    script: Script,
    seen: Mutex<Seen>,
}

impl Platform for FakePlatform {
    fn initialize(
        &self,
        redirect_uri: &str,
        challenge: &str,
        state: &str,
    ) -> OAuthResult<Initialization> {
        {
            let mut seen = self.seen.lock().expect("the fake platform's log");
            seen.redirect_uri = redirect_uri.to_string();
            seen.challenge = challenge.to_string();
            seen.state = state.to_string();
        }
        self.script
            .init
            .clone()
            .map_err(OAuthError::Rejected)
    }

    fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
        device: &Device,
    ) -> OAuthResult<Exchanged> {
        self.seen.lock().expect("log").exchanged = Some((
            code.to_string(),
            redirect_uri.to_string(),
            verifier.to_string(),
            device.clone(),
        ));
        self.script
            .exchange
            .clone()
            .map_err(OAuthError::Rejected)
    }

    fn profile(&self, token: &str) -> OAuthResult<Value> {
        self.seen.lock().expect("log").profile_token = Some(token.to_string());
        self.script
            .profile
            .clone()
            .map_err(OAuthError::Rejected)
    }

    fn revoke(&self, authorize_id: &str, verifier: &str) {
        self.seen.lock().expect("log").revoked =
            Some((authorize_id.to_string(), verifier.to_string()));
    }
}

impl FakePlatform {
    fn seen(&self) -> Seen {
        self.seen.lock().expect("the fake platform's log").clone()
    }
}

fn script() -> Script {
    Script {
        init: Ok(Initialization {
            authorize_url: AUTHORIZE.to_string(),
            authorize_id: "attempt-1".to_string(),
            expires_in: 600,
        }),
        exchange: Ok(Exchanged {
            token: TOKEN.to_string(),
            user: None,
        }),
        profile: Ok(json!({
            "id": "user-1",
            "email": "dev@example.com",
            "id_profile": { "name": "Dev" },
        })),
    }
}

fn device() -> Device {
    Device::new("device-1".to_string(), Some("25.2.0".to_string()))
}

fn fake(script: Script) -> Arc<FakePlatform> {
    Arc::new(FakePlatform {
        script,
        seen: Mutex::new(Seen::default()),
    })
}

/// 起一次登录并记进一张测试自己的注册表（不碰进程里那张）。
fn try_start(
    platform: &Arc<FakePlatform>,
) -> Result<(crate::oauth::session::Registry, LoginStart), OAuthError> {
    let started = start_with(LOGIN, &StartOptions::default(), platform.clone(), device())?;
    let registry = crate::oauth::session::Registry::new();
    registry.insert(started.start.clone(), started.pending);
    let start = registry.get(LOGIN).expect("the login is registered");
    Ok((registry, start))
}

type Running = (
    crate::oauth::session::Registry,
    LoginStart,
    Arc<FakePlatform>,
);

fn start_fake(script: Script) -> Result<Running, OAuthError> {
    let platform = fake(script);
    let (registry, start) = try_start(&platform)?;
    Ok((registry, start, platform))
}

fn port_of(redirect_uri: &str) -> u16 {
    Url::parse(redirect_uri)
        .expect("redirect uri")
        .port()
        .expect("an explicit loopback port")
}

/// 浏览器回跳一次：对环回监听说一句 HTTP，带回它回的那一页。
fn send_callback(port: u16, target: &str) -> String {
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
    let mut byte = [0_u8; 1];
    while !response.ends_with("</html>") {
        let read = stream.read(&mut byte).expect("response");
        assert!(read == 1, "the listener closed before the page ended: {response}");
        response.push(byte[0] as char);
    }
    response
}

fn result_of(results: &mpsc::Receiver<OAuthResult<LoginOutcome>>) -> OAuthResult<LoginOutcome> {
    results
        .recv_timeout(Duration::from_secs(10))
        .expect("the login ended")
}

/// 浏览器带着授权码回跳，等到登录结束。
fn finish_with_a_callback(
    registry: &crate::oauth::session::Registry,
    platform: &Arc<FakePlatform>,
) -> OAuthResult<LoginOutcome> {
    let seen = platform.seen();
    let port = port_of(&seen.redirect_uri);
    let results = registry.take_receiver(LOGIN).expect("receiver");
    let response = send_callback(
        port,
        &format!("/oauth/callback?code=code-1&state={}", seen.state),
    );
    assert!(response.starts_with("HTTP/1.1 200"), "response: {response}");
    result_of(&results)
}

/// 等后台线程做完一步（它每 200 ms 醒一次看有没有被取消）。
fn wait_until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(
            Instant::now() < deadline,
            "the login thread did not get there"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 作废请求里交上去的校验串，必须是 `auth_init` 用那一个 challenge 问过的。
fn assert_revoked_with_its_verifier(seen: &Seen) {
    let (id, verifier) = seen
        .revoked
        .as_ref()
        .unwrap_or_else(|| panic!("the attempt was left waiting on the platform"));
    assert_eq!(id, "attempt-1");
    assert_eq!(pkce::challenge_s256(verifier), seen.challenge);
}

#[test]
fn the_login_is_the_official_pkce_and_finishes_on_the_loopback_callback() {
    let (registry, start, platform) = start_fake(script()).expect("start");
    assert_eq!(start.flow, LoginFlow::LocalCallback);
    assert_eq!(start.auth_url, AUTHORIZE);
    assert!(start.user_code.is_none());
    assert!(start.verification_uri.is_none());
    assert!(
        start
            .expires_at
            .is_some_and(|at| at >= crate::oauth::now_secs() + 600),
        "the platform gave 600 seconds: {:?}",
        start.expires_at
    );

    let seen = platform.seen();
    let port = port_of(&seen.redirect_uri);
    assert_eq!(
        seen.redirect_uri,
        format!("http://localhost:{port}/oauth/callback")
    );
    assert_eq!(seen.challenge.len(), 43, "base64url of sha256");
    assert_eq!(seen.state.len(), 43, "base64url of 32 bytes");
    assert_ne!(seen.state, seen.challenge);

    let outcome = finish_with_a_callback(&registry, &platform).expect("the login succeeded");
    assert_eq!(outcome.agent, AGENT_ID);
    assert_eq!(
        outcome.tokens,
        TokenSet {
            access_token: TOKEN.to_string(),
            refresh_token: None,
            id_token: None,
            expires_at: None,
            token_type: "Bearer".to_string(),
        }
    );
    assert!(outcome.provider_state.is_none());
    assert_eq!(
        outcome.identity,
        Identity {
            email: Some("dev@example.com".to_string()),
            display_name: Some("Dev".to_string()),
            plan: None,
            account_id: Some("user-1".to_string()),
        }
    );

    // 换票带回了授权码、同一个 redirect_uri、与 auth_init 那个 challenge 对得上的校验串。
    let seen = platform.seen();
    let (code, redirect_uri, verifier, sent) = seen.exchanged.expect("exchanged");
    assert_eq!(code, "code-1");
    assert_eq!(redirect_uri, seen.redirect_uri);
    assert_eq!(pkce::challenge_s256(&verifier), seen.challenge);
    assert_eq!(sent, device());
    assert_eq!(
        seen.profile_token.as_deref(),
        Some(TOKEN),
        "the exchange came without a user, so the new token named the account"
    );
    assert!(seen.revoked.is_none(), "a finished login is not revoked");
}

#[test]
fn the_exchange_names_the_account_and_the_profile_is_not_asked() {
    let mut script = script();
    script.exchange = Ok(Exchanged {
        token: TOKEN.to_string(),
        user: Some(json!({ "id": "user-9", "email": "nine@example.com" })),
    });
    script.profile = Err("not asked".to_string());
    let (registry, _, platform) = start_fake(script).expect("start");
    let outcome = finish_with_a_callback(&registry, &platform).expect("the login succeeded");
    assert_eq!(outcome.identity.account_id.as_deref(), Some("user-9"));
    assert_eq!(outcome.identity.email.as_deref(), Some("nine@example.com"));
    assert!(
        platform.seen().profile_token.is_none(),
        "the profile endpoint would have refused: it was not asked"
    );
}

#[test]
fn an_unreadable_profile_still_stores_the_login_without_a_name() {
    let mut script = script();
    script.profile = Err("HTTP 503".to_string());
    let (registry, _, platform) = start_fake(script).expect("start");
    let outcome = finish_with_a_callback(&registry, &platform).expect("the login succeeded");
    assert_eq!(outcome.identity, Identity::default());
    assert_eq!(outcome.tokens.access_token, TOKEN);
    assert_eq!(platform.seen().profile_token.as_deref(), Some(TOKEN));
}

#[test]
fn a_timed_out_wait_revokes_the_attempt_on_the_platform() {
    let mut script = script();
    script.init = Ok(Initialization {
        authorize_url: AUTHORIZE.to_string(),
        authorize_id: "attempt-1".to_string(),
        expires_in: 1,
    });
    let (registry, _, platform) = start_fake(script).expect("start");
    let results = registry.take_receiver(LOGIN).expect("receiver");
    let error = result_of(&results).expect_err("nobody answered the callback");
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("超时")),
        "got {error:?}"
    );
    let seen = platform.seen();
    assert!(seen.exchanged.is_none(), "no code arrived");
    assert_revoked_with_its_verifier(&seen);
}

#[test]
fn a_cancelled_wait_revokes_the_attempt_too() {
    let (registry, _, platform) = start_fake(script()).expect("start");
    let results = registry.take_receiver(LOGIN).expect("receiver");
    assert!(registry.cancel(LOGIN));
    let error = result_of(&results).expect_err("cancelled");
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("取消")),
        "got {error:?}"
    );
    wait_until(|| platform.seen().revoked.is_some());
    let seen = platform.seen();
    assert!(seen.exchanged.is_none());
    assert_revoked_with_its_verifier(&seen);
}

#[test]
fn a_refused_exchange_fails_the_login_and_leaves_the_attempt_alone() {
    let mut script = script();
    script.exchange = Err("DeepSeek auth_exchange: code 40001: bad code".to_string());
    let (registry, _, platform) = start_fake(script).expect("start");
    let error = finish_with_a_callback(&registry, &platform).expect_err("refused");
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("40001")),
        "got {error:?}"
    );
    let seen = platform.seen();
    assert!(seen.exchanged.is_some());
    assert!(
        seen.revoked.is_none(),
        "the code was handed over; there is nothing left to void"
    );
}

#[test]
fn a_callback_for_another_login_is_refused_before_any_exchange() {
    let (registry, _, platform) = start_fake(script()).expect("start");
    let seen = platform.seen();
    let port = port_of(&seen.redirect_uri);
    let results = registry.take_receiver(LOGIN).expect("receiver");
    send_callback(port, "/oauth/callback?code=code-1&state=someone-elses");
    let error = result_of(&results).expect_err("mismatched state");
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("state")),
        "got {error:?}"
    );
    let seen = platform.seen();
    assert!(seen.exchanged.is_none());
    assert!(seen.revoked.is_none(), "the callback arrived; only the wait is voided");
}

#[test]
fn a_denied_authorization_is_named_and_never_exchanged() {
    let (registry, _, platform) = start_fake(script()).expect("start");
    let seen = platform.seen();
    let port = port_of(&seen.redirect_uri);
    let results = registry.take_receiver(LOGIN).expect("receiver");
    let response = send_callback(
        port,
        &format!("/oauth/callback?error=access_denied&state={}", seen.state),
    );
    assert!(
        response.starts_with("HTTP/1.1 400"),
        "a denied login is not told it succeeded: {response}"
    );
    let error = result_of(&results).expect_err("denied");
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("授权被拒绝") && message.contains("access_denied")),
        "got {error:?}"
    );
    assert!(platform.seen().exchanged.is_none());
}

#[test]
fn the_platforms_deadline_only_ever_shortens_the_wait() {
    for (given, expected) in [(30_u64, 30_i64), (600, 600), (7200, 600)] {
        let mut script = script();
        if let Ok(init) = script.init.as_mut() {
            init.expires_in = given;
        }
        let (registry, start, platform) = start_fake(script).expect("start");
        let at = start.expires_at.expect("a deadline");
        let now = crate::oauth::now_secs();
        assert!(
            (now + expected..=now + expected + 5).contains(&at),
            "given {given}: {at} at {now}"
        );
        assert!(registry.cancel(LOGIN));
        wait_until(|| platform.seen().revoked.is_some());
    }
}

#[test]
fn an_authorize_page_off_the_platform_is_refused_and_the_attempt_revoked() {
    for (url, why) in [
        (
            "http://platform.deepseek.com/dsh/authorize",
            "not https",
        ),
        (
            "https://platform.deepseek.com.evil.example/dsh/authorize",
            "another host",
        ),
        (
            "https://platform.deepseek.com/dsh/other",
            "another path",
        ),
        (
            "https://platform.deepseek.com/dsh/authorize#fragment",
            "a fragment",
        ),
        (
            "https://user:secret@platform.deepseek.com/dsh/authorize",
            "user info",
        ),
        (
            "https://platform.deepseek.com:8443/dsh/authorize",
            "another port",
        ),
        ("not a url", "not a URL"),
    ] {
        let mut script = script();
        script.init = Ok(Initialization {
            authorize_url: url.to_string(),
            authorize_id: "attempt-1".to_string(),
            expires_in: 600,
        });
        let platform = fake(script);
        let error = match try_start(&platform) {
            Ok(_) => panic!("{why}: the page was handed to the browser"),
            Err(error) => error,
        };
        assert!(
            matches!(error, OAuthError::Rejected(_)),
            "{why}: got {error:?}"
        );
        let seen = platform.seen();
        assert!(seen.exchanged.is_none(), "{why}");
        assert_revoked_with_its_verifier(&seen);
    }
}

#[test]
fn an_authorize_page_on_the_platform_is_handed_to_the_browser() {
    assert_eq!(authorize_url(AUTHORIZE).expect("on the platform"), AUTHORIZE);
    // 显式写出的默认端口 443 还是同一个来源：交给浏览器的是规范化之后的地址。
    assert_eq!(
        authorize_url("https://platform.deepseek.com:443/dsh/authorize?authorize_id=attempt-1")
            .expect("on the platform"),
        AUTHORIZE
    );
}

#[test]
fn a_refused_auth_init_fails_the_login_before_anything_waits() {
    let mut script = script();
    script.init = Err("DeepSeek auth_init: code 40001".to_string());
    let error = match start_fake(script) {
        Ok(_) => panic!("a refused auth_init started a login"),
        Err(error) => error,
    };
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message.contains("40001")),
        "got {error:?}"
    );
}

#[test]
fn a_malformed_auth_init_answer_is_refused() {
    // 真实回答的形状（2026-12-12 实测：`authorize_id` 与地址里的那一个相同，600 秒）。
    let good = json!({
        "authorize_url": AUTHORIZE,
        "authorize_id": "attempt-1",
        "expires_in": 600,
    });
    assert_eq!(
        initialization_of(&good).expect("the real shape"),
        Initialization {
            authorize_url: AUTHORIZE.to_string(),
            authorize_id: "attempt-1".to_string(),
            expires_in: 600,
        }
    );
    for (broken, missing) in [
        (
            json!({ "authorize_id": "a", "expires_in": 600 }),
            "authorize_url",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "expires_in": 600 }),
            "authorize_id",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "authorize_id": "a" }),
            "expires_in",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "authorize_id": "a", "expires_in": 0 }),
            "expires_in",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "authorize_id": "a", "expires_in": -5 }),
            "expires_in",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "authorize_id": "a", "expires_in": "600" }),
            "expires_in",
        ),
        (
            json!({ "authorize_url": "https://x.example/", "authorize_id": "  ", "expires_in": 600 }),
            "authorize_id",
        ),
        (
            json!({ "authorize_url": "  ", "authorize_id": "a", "expires_in": 600 }),
            "authorize_url",
        ),
    ] {
        let error = initialization_of(&broken).expect_err("malformed");
        assert!(
            matches!(error, OAuthError::Rejected(ref message) if message.contains(missing)),
            "{broken}: got {error:?}"
        );
    }
}

#[test]
fn the_exchange_hands_out_a_token_that_can_go_into_a_header() {
    let exchanged = exchanged_of(&json!({
        "token": "  abc.DEF-123_~+/.=  ",
        "authorized_url": "https://platform.deepseek.com/dsh/authorized",
        "user": { "id": "u" },
    }))
    .expect("token");
    assert_eq!(exchanged.token, "abc.DEF-123_~+/.=");
    assert_eq!(exchanged.user, Some(json!({ "id": "u" })));

    for (broken, why) in [
        (json!({ "authorized_url": "https://platform.deepseek.com/" }), "no token"),
        (json!({ "token": "" }), "empty"),
        (json!({ "token": "   " }), "blank"),
        (json!({ "token": "has a space" }), "a space"),
        (json!({ "token": "含中文" }), "not ASCII"),
        (json!({ "token": 42 }), "not a string"),
    ] {
        let error = exchanged_of(&broken).expect_err(why);
        assert!(
            matches!(error, OAuthError::Rejected(ref message) if message.contains("no token")),
            "{broken}: got {error:?}"
        );
    }
    // `user` 不是对象就当作没给，由调用方去读资料。
    let bare = exchanged_of(&json!({ "token": "abc", "user": "who" })).expect("token");
    assert_eq!(bare.user, None);
    assert_eq!(
        exchanged_of(&json!({ "token": "abc", "user": null }))
            .expect("token")
            .user,
        None
    );
}

#[test]
fn the_requests_are_the_official_ones() {
    let redirect = "http://localhost:54321/oauth/callback";
    assert_eq!(
        init_body(redirect, "challenge", "state"),
        json!({
            "code_challenge": "challenge",
            "code_challenge_method": "S256",
            "state": "state",
            "redirect_uri": redirect,
            "locale": "zh_CN",
            "login_source": "desktop",
        })
    );
    assert_eq!(
        exchange_body("code", redirect, "verifier", &device()),
        json!({
            "code": "code",
            "code_verifier": "verifier",
            "redirect_uri": redirect,
            "device_id": "device-1",
            "device_model": device().model,
            "os_version": device().os_version,
        })
    );
}

#[test]
fn the_device_is_named_the_way_the_official_client_names_it() {
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    let full = Device::new("d".to_string(), Some("25.2.0".to_string()));
    assert_eq!(full.model, format!("{platform}-{arch}"));
    assert_eq!(full.os_version, format!("{platform} 25.2.0"));
    // 取不到内核版本（Windows 上没有 uname）时只报平台。
    assert_eq!(
        Device::new("d".to_string(), None).os_version,
        platform.to_string()
    );
    let current = Device::current();
    assert_eq!(current.model, format!("{platform}-{arch}"));
    assert!(
        uuid::Uuid::parse_str(&current.id).is_ok(),
        "the device id is a UUID: {}",
        current.id
    );
    if cfg!(unix) {
        assert!(
            current.os_version.starts_with(&format!("{platform} ")),
            "on unix the kernel version is reported: {}",
            current.os_version
        );
    }
}

#[test]
fn only_a_plain_kernel_version_is_reported() {
    for good in ["25.2.0", "6.8.0-generic", "6.12.47+deb13-amd64"] {
        assert!(is_release(good), "{good}");
    }
    for bad in ["", "25.2 0", "版本", "a\nb"] {
        assert!(!is_release(bad), "{bad:?}");
    }
    assert!(!is_release(&"1".repeat(65)));
    assert!(is_release(&"1".repeat(64)));
}

#[test]
fn a_present_token_is_not_refreshed_and_an_empty_one_asks_for_a_login() {
    let tokens = TokenSet {
        access_token: TOKEN.to_string(),
        ..TokenSet::default()
    };
    assert_eq!(refresh(&tokens).expect("kept"), tokens);
    assert!(
        !tokens.needs_refresh(i64::MAX, i64::MAX),
        "a token that never expires is never refreshed"
    );
    let error = refresh(&TokenSet::default()).expect_err("empty");
    assert!(
        matches!(error, OAuthError::AuthRequired(ref message) if message == NO_TOKEN_MESSAGE),
        "got {error:?}"
    );
    assert!(
        matches!(
            refresh(&TokenSet { access_token: "  ".to_string(), ..TokenSet::default() }),
            Err(OAuthError::AuthRequired(_))
        ),
        "a blank token is no token"
    );
}

// ---------------------------------------------------------------------------
// 身份
// ---------------------------------------------------------------------------

/// 真实的账号资料回答（2026-12-12 只读抓取，身份字段脱敏）。
const CURRENT: &str = include_str!("../../../tests/fixtures/deepseek/current_live.json");

#[test]
fn the_real_profile_names_the_account_and_never_keeps_the_echoed_token() {
    let reply: Value = serde_json::from_str(CURRENT).expect("fixture");
    let data = reply.pointer("/data/biz_data").expect("biz_data");
    let echoed = data
        .get("token")
        .and_then(Value::as_str)
        .expect("the profile echoes the token");
    let identity = identity_of(data).expect("an identity");
    assert_eq!(
        identity.account_id.as_deref(),
        Some("11111111-1111-4111-8111-111111111111")
    );
    assert_eq!(identity.email.as_deref(), Some("user1@example.com"));
    assert_eq!(identity.display_name.as_deref(), Some("Example User"));
    assert_eq!(identity.plan, None);
    let shown = serde_json::to_string(&identity).expect("json");
    assert!(
        !shown.contains(echoed),
        "the echoed token stays out of the identity"
    );
}

#[test]
fn a_profile_without_a_nickname_falls_back_to_the_phone_then_the_email() {
    // 官方客户端取联系方式的次序：mobile、mobile_number、email。
    let phone = identity_of(&json!({
        "id": "u",
        "email": "a@b.c",
        "mobile_number": "+8613800000000",
    }))
    .expect("identity");
    assert_eq!(phone.display_name.as_deref(), Some("+8613800000000"));
    let both = identity_of(&json!({
        "id": "u",
        "email": "a@b.c",
        "mobile": "10086",
        "mobile_number": "+8613800000000",
    }))
    .expect("identity");
    assert_eq!(both.display_name.as_deref(), Some("10086"));
    let bare = identity_of(&json!({ "id": "u", "email": "a@b.c", "id_profile": { "name": null } }))
        .expect("identity");
    assert_eq!(bare.display_name.as_deref(), Some("a@b.c"));
    // 没有 id 的账号按邮箱认；两样都没有就不是一份资料。
    let no_id = identity_of(&json!({ "id": null, "email": "a@b.c" })).expect("identity");
    assert_eq!(no_id.account_id, None);
    assert_eq!(no_id.email.as_deref(), Some("a@b.c"));
    assert_eq!(identity_of(&json!({ "id": null, "email": "" })), None);
    assert_eq!(identity_of(&json!("user")), None);
    assert_eq!(identity_of(&Value::Null), None);
}
