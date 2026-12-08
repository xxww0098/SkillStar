//! Devin 浏览器登录：和 `devin auth login`、magpie 的 devin 插件同一条 PKCE。
//!
//! 授权页是 `https://app.devin.ai/auth/cli/continue`，回调必须是
//! `http://127.0.0.1:<port>/callback`（不是 localhost）。`prompt=select_account`
//! 让第二次登录可以换一个账号。换票走
//! `ExchangeDevinCLIPKCECode`，返回的 session token 已经是
//! `devin-session-token$…`，没有 refresh token。
//!
//! 换票之后用这把钥匙问一次 GetUserStatus。401 或 `unauthenticated` 判登录
//! 失败；别的失败仍收下登录，显示名用钥匙和服务器的稳定指纹，日志里不出现钥匙。

use std::time::Duration;

use serde_json::{Value, json};
use url::Url;

use crate::oauth::agents::Started;
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::loopback::{CALLBACK_TIMEOUT, LoopbackServer};
use crate::oauth::pkce;
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::{Identity, LoginOutcome, TokenSet};
use crate::switch::devin::provider_state_from;
use crate::usage::fetch::devin_parse::{
    self, DEFAULT_API_SERVER, DEFAULT_API_URL, DEFAULT_WEBAPP_HOST,
};

pub(crate) const AGENT_ID: &str = "devin-desktop";

const AUTHORIZE: &str = "https://app.devin.ai/auth/cli/continue";
const EXCHANGE_PATH: &str =
    "/exa.seat_management_pb.SeatManagementService/ExchangeDevinCLIPKCECode";
const STATUS_PATH: &str = "/exa.seat_management_pb.SeatManagementService/GetUserStatus";
const CALLBACK_PATH: &str = "/callback";
/// 请求自称的 CLI 版本，与 magpie 插件报的那一版一致。服务端拿它做身份，不协商。
const CLI_VERSION: &str = "3000.11.3";
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);
const STATUS_TIMEOUT: Duration = Duration::from_secs(15);

/// Start a Devin browser login and wait for the loopback callback.
pub(crate) fn start(login_id: &str, _opts: &StartOptions) -> OAuthResult<Started> {
    let pkce = pkce::generate();
    let state = random_state();
    let server = LoopbackServer::bind_with(&[], CALLBACK_PATH)?;
    let redirect_uri = format!(
        "http://127.0.0.1:{port}{CALLBACK_PATH}",
        port = server.port()
    );
    let auth_url = authorize_url(&redirect_uri, &pkce.challenge, &state);

    let (callback_tx, callback_rx) = std::sync::mpsc::channel();
    let (pending, channel) = PendingLogin::pair(Some(callback_tx));
    let verifier = pkce.verifier;
    std::thread::spawn(move || {
        let outcome = receive_and_exchange(
            server,
            callback_rx,
            &state,
            &redirect_uri,
            &verifier,
            &channel.cancel,
        );
        channel.deliver(outcome);
    });

    Ok(Started {
        start: LoginStart {
            login_id: login_id.to_string(),
            flow: LoginFlow::LocalCallback,
            auth_url,
            user_code: None,
            verification_uri: None,
            interval_secs: None,
            expires_at: Some(crate::oauth::now_secs() + CALLBACK_TIMEOUT.as_secs() as i64),
        },
        pending,
    })
}

/// The authorize URL for one login. Pure so a test can check every parameter
/// without a browser.
#[expect(clippy::expect_used, reason = "the endpoint is a string constant that `the_login_is_devins_cli_pkce_and_can_be_cancelled` parses")]
pub(crate) fn authorize_url(redirect_uri: &str, challenge: &str, state: &str) -> String {
    let mut url = Url::parse(AUTHORIZE).expect("static Devin authorize endpoint parses");
    url.query_pairs_mut()
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("state", state)
        .append_pair("prompt", "select_account")
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("cli_pkce_marker", "1");
    url.to_string()
}

/// A session token does not refresh. A present token is returned as it is;
/// an empty one needs a new browser login.
pub(crate) fn refresh(tokens: &TokenSet) -> OAuthResult<TokenSet> {
    if tokens.access_token.trim().is_empty() {
        return Err(OAuthError::AuthRequired(
            "Devin 的登录已失效，请重新在浏览器里授权".to_string(),
        ));
    }
    Ok(tokens.clone())
}

fn receive_and_exchange(
    server: LoopbackServer,
    callbacks: std::sync::mpsc::Receiver<crate::oauth::loopback::LoopbackCallback>,
    state: &str,
    redirect_uri: &str,
    verifier: &str,
    cancel: &CancelSignal,
) -> OAuthResult<LoginOutcome> {
    let query = server.wait_for_query(&callbacks, CALLBACK_TIMEOUT, || cancel.is_cancelled())?;
    let code = crate::oauth::agents::code_from_query(&query, state)?;
    let exchanged = exchange_code(&code, redirect_uri, verifier)?;
    let identity = identify(DEFAULT_API_SERVER, &exchanged.key)?;
    let provider_state = provider_state_from(
        Some(DEFAULT_API_SERVER),
        Some(exchanged.webapp.as_deref().unwrap_or(DEFAULT_WEBAPP_HOST)),
        Some(exchanged.api.as_deref().unwrap_or(DEFAULT_API_URL)),
    );
    Ok(LoginOutcome {
        agent: AGENT_ID.to_string(),
        tokens: TokenSet {
            access_token: exchanged.key,
            refresh_token: None,
            id_token: None,
            expires_at: None,
            token_type: "Bearer".to_string(),
        },
        identity,
        provider_state,
    })
}

struct Exchanged {
    key: String,
    webapp: Option<String>,
    api: Option<String>,
}

fn exchange_code(code: &str, redirect_uri: &str, verifier: &str) -> OAuthResult<Exchanged> {
    let url = format!("{DEFAULT_API_SERVER}{EXCHANGE_PATH}");
    let body = json!({
        "code": code,
        "code_verifier": verifier,
        "redirect_uri": redirect_uri,
    });
    let (status, text) = post_json(&url, &body, EXCHANGE_TIMEOUT, "Devin 换票")?;
    if !(200..300).contains(&status) {
        return Err(crate::oauth::token::classify_status(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| OAuthError::Rejected(format!("Devin 换票响应不是合法 JSON: {error}")))?;
    exchanged_from(&value)
}

fn exchanged_from(value: &Value) -> OAuthResult<Exchanged> {
    let key = text_field(
        value,
        &[
            "sessionToken",
            "session_token",
            "windsurfApiKey",
            "windsurf_api_key",
            "apiKey",
            "api_key",
        ],
    )
    .ok_or_else(|| OAuthError::Rejected("Devin 的换票响应里没有 session token".to_string()))?;
    Ok(Exchanged {
        key,
        webapp: text_field(value, &["devinWebappHost", "devin_webapp_host"]),
        api: text_field(value, &["devinApiUrl", "devin_api_url"]),
    })
}

fn identify(server: &str, key: &str) -> OAuthResult<Identity> {
    match ask_status(server, key) {
        Ok((status, body)) => identity_from_status_body(status, &body, server, key),
        Err(error) => {
            tracing::warn!(
                target: "accounts",
                error = %error,
                "Devin GetUserStatus failed; the login keeps a fingerprint"
            );
            Ok(fingerprint_identity(server, key))
        }
    }
}

fn ask_status(server: &str, key: &str) -> OAuthResult<(u16, String)> {
    let url = format!("{server}{STATUS_PATH}");
    let body = json!({
        "metadata": {
            "apiKey": key,
            "ideName": "devin-cli",
            "ideVersion": CLI_VERSION,
            "extensionName": "devin-cli",
            "extensionVersion": CLI_VERSION,
            "locale": "en",
            "os": ide_os(),
        }
    });
    post_json(&url, &body, STATUS_TIMEOUT, "Devin GetUserStatus")
}

/// Name the account from one GetUserStatus answer.
///
/// 401 and Connect's `unauthenticated` fail the login. Anything else that
/// does not carry a name still succeeds, under a fingerprint of the key.
pub(crate) fn identity_from_status_body(
    status: u16,
    body: &str,
    server: &str,
    key: &str,
) -> OAuthResult<Identity> {
    if login_refused(status, body) {
        return Err(OAuthError::AuthRequired(
            "Devin 没有接受这次登录，请重新在浏览器里授权".to_string(),
        ));
    }
    if (200..300).contains(&status)
        && let Ok(payload) = serde_json::from_str::<Value>(body)
    {
        let identity = devin_parse::account_identity(&payload);
        if identity
            .display_name
            .as_deref()
            .is_some_and(|name| !name.trim().is_empty())
        {
            return Ok(identity);
        }
    }
    tracing::warn!(
        target: "accounts",
        status,
        "Devin GetUserStatus did not name the account; the login keeps a fingerprint"
    );
    Ok(fingerprint_identity(server, key))
}

fn fingerprint_identity(server: &str, key: &str) -> Identity {
    Identity {
        display_name: Some(devin_parse::unnamed_label(server, key)),
        ..Identity::default()
    }
}

fn login_refused(status: u16, body: &str) -> bool {
    if status == 401 {
        return true;
    }
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let code = value
        .pointer("/error/code")
        .or_else(|| value.get("code"))
        .and_then(Value::as_str);
    code == Some("unauthenticated")
}

fn post_json(
    url: &str,
    body: &Value,
    timeout: Duration,
    label: &str,
) -> OAuthResult<(u16, String)> {
    let url = url.to_string();
    let body = body.clone();
    let label_owned = label.to_string();
    crate::oauth::rt::block_on(async move {
        let client = ss_core::infra::http_client::probe_http_client(timeout)
            .map_err(|error| OAuthError::Other(format!("无法构建 HTTP 客户端: {error}")))?;
        let response = client
            .post(&url)
            .header("Accept", "application/json")
            .header("Connect-Protocol-Version", "1")
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                crate::oauth::token::transport_error(&format!("{label_owned} 请求失败"), error)
            })?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|error| {
            crate::oauth::token::transport_error(&format!("{label_owned} 响应读取失败"), error)
        })?;
        Ok::<_, OAuthError>((status, text))
    })?
}

fn text_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    })
}

fn ide_os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "windows",
        other => other,
    }
}

fn random_state() -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let mut bytes = [0_u8; 24];
    for byte in &mut bytes {
        *byte = rand::random::<u8>();
    }
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn query_of(url: &str) -> BTreeMap<String, String> {
        Url::parse(url)
            .expect("authorize url parses")
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect()
    }

    #[test]
    fn the_login_is_devins_cli_pkce_and_can_be_cancelled() {
        let started = crate::oauth::start(AGENT_ID, &StartOptions::default()).expect("start");
        assert_eq!(started.flow, LoginFlow::LocalCallback);
        let url = Url::parse(&started.auth_url).expect("url");
        assert_eq!(url.host_str(), Some("app.devin.ai"));
        assert_eq!(url.path(), "/auth/cli/continue");
        let query = query_of(&started.auth_url);
        assert_eq!(
            query.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(
            query.get("prompt").map(String::as_str),
            Some("select_account")
        );
        assert_eq!(query.get("cli_pkce_marker").map(String::as_str), Some("1"));
        let redirect = query.get("redirect_uri").expect("redirect");
        assert!(redirect.starts_with("http://127.0.0.1:"), "{redirect}");
        assert!(redirect.ends_with("/callback"), "{redirect}");
        assert!(!redirect.contains("localhost"), "{redirect}");
        assert_eq!(query.get("code_challenge").map(String::len), Some(43));
        assert!(started.expires_at.is_some());
        crate::oauth::cancel(&started.login_id);
    }

    #[test]
    fn the_exchange_accepts_either_casing_of_the_session_token() {
        let camel = exchanged_from(&json!({
            "sessionToken": "devin-session-token$abc",
            "devinWebappHost": "app.devin.ai",
            "devinApiUrl": "https://api.devin.ai"
        }))
        .expect("camel");
        assert_eq!(camel.key, "devin-session-token$abc");
        assert_eq!(camel.webapp.as_deref(), Some("app.devin.ai"));
        assert_eq!(camel.api.as_deref(), Some("https://api.devin.ai"));

        let snake = exchanged_from(&json!({
            "session_token": "devin-session-token$def",
            "devin_webapp_host": "self.example",
            "devin_api_url": "https://api.example"
        }))
        .expect("snake");
        assert_eq!(snake.key, "devin-session-token$def");
        assert_eq!(snake.webapp.as_deref(), Some("self.example"));
        assert_eq!(snake.api.as_deref(), Some("https://api.example"));

        let api_key = exchanged_from(&json!({ "apiKey": "cog_key" })).expect("api key");
        assert_eq!(api_key.key, "cog_key");
        assert!(exchanged_from(&json!({ "email": "dev@example.com" })).is_err());
    }

    #[test]
    fn a_refused_status_fails_the_login_and_anything_else_keeps_a_fingerprint() {
        let refused =
            identity_from_status_body(401, "", DEFAULT_API_SERVER, "key-a").expect_err("401");
        assert!(
            matches!(refused, OAuthError::AuthRequired(message) if message.contains("没有接受"))
        );
        let coded = identity_from_status_body(
            200,
            r#"{"code":"unauthenticated"}"#,
            DEFAULT_API_SERVER,
            "key-a",
        )
        .expect_err("unauthenticated");
        assert!(
            matches!(coded, OAuthError::AuthRequired(_)),
            "got {coded:?}"
        );

        let named = identity_from_status_body(
            200,
            r#"{"userStatus":{"email":"dev@example.com","name":"Dev"}}"#,
            DEFAULT_API_SERVER,
            "key-a",
        )
        .expect("named");
        assert_eq!(named.email.as_deref(), Some("dev@example.com"));
        assert_eq!(named.display_name.as_deref(), Some("Dev"));

        let unnamed = identity_from_status_body(503, "busy", DEFAULT_API_SERVER, "key-a")
            .expect("fingerprint");
        assert_eq!(
            unnamed.display_name.as_deref(),
            Some(devin_parse::unnamed_label(DEFAULT_API_SERVER, "key-a").as_str())
        );
        assert!(!unnamed.display_name.unwrap_or_default().contains("key-a"));
    }

    #[test]
    fn a_login_is_stored_under_the_user_name_however_its_seat_is_organised() {
        // Every seat sits in an organisation; a personal one is auto-named "My Team".
        // It goes to the account id, never into the name.
        let seated = identity_from_status_body(
            200,
            r#"{"userStatus":{"email":"dev@example.com","name":"Dev Example","planStatus":{"planInfo":{"planName":"Free","teamsTier":"TEAMS_TIER_DEVIN_FREE","devinInfo":{"accountDisplayName":"My Team","orgId":"org-1"}}}}}"#,
            DEFAULT_API_SERVER,
            "key-a",
        )
        .expect("named");
        assert_eq!(seated.display_name.as_deref(), Some("Dev Example"));
        assert_eq!(seated.email.as_deref(), Some("dev@example.com"));
        assert_eq!(seated.account_id.as_deref(), Some("org-1"));
        assert_eq!(seated.plan.as_deref(), Some("Devin Free"));

        // Without a user name the seat is the email, still without its team.
        let unnamed = identity_from_status_body(
            200,
            r#"{"userStatus":{"email":"dev@example.com","planStatus":{"planInfo":{"devinInfo":{"accountDisplayName":"My Team","orgId":"org-1"}}}}}"#,
            DEFAULT_API_SERVER,
            "key-a",
        )
        .expect("named by the email");
        assert_eq!(unnamed.display_name.as_deref(), Some("dev@example.com"));
        assert_eq!(unnamed.account_id.as_deref(), Some("org-1"));
    }

    #[test]
    fn a_present_token_is_not_refreshed_and_an_empty_one_asks_for_a_login() {
        let tokens = TokenSet {
            access_token: "devin-session-token$abc".to_string(),
            ..TokenSet::default()
        };
        let kept = refresh(&tokens).expect("kept");
        assert_eq!(kept, tokens);
        let error = refresh(&TokenSet::default()).expect_err("empty");
        assert!(
            matches!(error, OAuthError::AuthRequired(_)),
            "got {error:?}"
        );
    }
}
