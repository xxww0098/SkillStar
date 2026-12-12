//! OpenCode 登录：OpenCode Console 的设备授权（浏览器里输一个码），没有本机监听，也没有
//! 可粘贴的回调。
//!
//! 协议取自官方 CLI（`@opencode/cli` 2.5.1）里 `opencode` 这一个 integration 的 `device`
//! 认证方式，照它的解析器与轮询逻辑落地：
//!
//! * 要码 `POST {console}/auth/device/code`，表单 `client_id=opencode-cli` 与
//!   `supports_org_scope=true`；回 `device_code` / `user_code` / `verification_uri_complete` /
//!   `expires_in` / `interval`。链接就是 `verification_uri_complete`，提示是
//!   `Enter code: <user_code>`。
//! * 轮询 `POST {console}/auth/device/token`，表单 `grant_type=urn:ietf:params:oauth:grant-type:
//!   device_code`、`device_code`、`client_id`。先等一个 `interval` 再问；`authorization_pending`
//!   接着问，`slow_down` 多等 5 秒，别的 `error` 就此失败；答出 `access_token` 才算完成，
//!   可能带 `org_id`（授权时选了组织）。
//! * 刷新同一个端点，`grant_type=refresh_token`；400 且 `{"error":"invalid_grant"}` 是登录作废。
//!
//! 身份与组织不在这里读：登录一完成，账号层的第一次额度读取（[`crate::usage::fetch::opencode`]）
//! 按 [`crate::service`] 的口径去问 `/api/user` 与 `/api/orgs`，问不到下一次刷新再问。
//!
//! 官方客户端把这套凭据存成 `{type:"oauth", methodID:"device", access, refresh, expires(毫秒),
//! metadata:{server, accountID, email, orgID, orgName}}`，切号写回照这个形状
//! （[`crate::switch::opencode`]）。同一张表里的另一种凭据是 API key
//! （[`crate::CredentialKind`]，入口在 `token_import`）。
//!
//! 2026-12-12 按官方客户端静态核对。设备授权与刷新**没有在真实账号上走通**（本机只有一枚
//! API key）；要码答复的形状按官方解析器钉，不是抓包。

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::oauth::agents::Started;
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::token;
use crate::oauth::{LoginOutcome, TokenSet, rt};

pub(crate) const AGENT_ID: &str = "opencode";
/// OpenCode Console：要码、换令牌、读身份与余额都在它下面。
pub(crate) const CONSOLE_URL: &str = "https://opencode.ai/console";
/// 官方 CLI 设备授权的 client id。
const CLIENT_ID: &str = "opencode-cli";
/// 官方凭据里记认证方式的 `methodID`（切号写回照抄，见 `switch::opencode`）。
pub(crate) const METHOD_ID: &str = "device";
const DEVICE_CODE_PATH: &str = "/auth/device/code";
const DEVICE_TOKEN_PATH: &str = "/auth/device/token";
/// RFC 8628 的设备授权 grant。
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// 上游不说间隔时等多久（RFC 8628 的缺省值）。
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(5);
/// 上游不说有效期时等多久；到点还没授权就结束这次登录。
const DEFAULT_LOGIN_LIFETIME: Duration = Duration::from_secs(300);
/// `slow_down` 之后每轮多等的那一段。
const SLOW_DOWN_EXTRA: Duration = Duration::from_secs(5);

/// OpenCode 的私有状态：这次登录是给哪个组织的，以及余额那一路上次被拒的时刻。
///
/// Go 用量要带 `x-opencode-org-id`，所以读到一次组织就记下来，以后不再问
/// `/api/orgs`。`zen_denied_at` 是 [`crate::usage::fetch::opencode`] 写的：余额端点拒过
/// 一次，一天之内不再多问。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) struct OpencodeState {
    #[serde(default)]
    pub(crate) org_id: Option<String>,
    #[serde(default)]
    pub(crate) org_name: Option<String>,
    #[serde(default)]
    pub(crate) zen_denied_at: Option<i64>,
}

impl OpencodeState {
    /// The state an account carries, or an empty one when it carries none.
    pub(crate) fn from_value(state: Option<&Value>) -> Self {
        // 读不出来按没有处理：缺的只是组织与退避时刻，下一次读取会补回来。
        state
            .and_then(|value| serde_json::from_value::<Self>(value.clone()).ok())
            .unwrap_or_default()
    }

    /// The state as the account layer stores it.
    pub(crate) fn to_value(&self) -> Value {
        serde_json::json!({
            "org_id": self.org_id,
            "org_name": self.org_name,
            "zen_denied_at": self.zen_denied_at,
        })
    }
}

/// Start an OpenCode login: ask for a device code, hand the user the link, and
/// poll in the background.
pub(crate) fn start(login_id: &str, _opts: &StartOptions) -> OAuthResult<Started> {
    let server = normalize_server(CONSOLE_URL)?;
    let url = format!("{server}{DEVICE_CODE_PATH}");
    let pairs = device_code_form();
    let answer = rt::block_on(async move { post_form(&url, &pairs).await })??;
    if !(200..300).contains(&answer.status) {
        return Err(token::classify_status(answer.status, &answer.body));
    }
    let granted = DeviceAuthorization::parse(&answer.body, &server)?;
    let start = LoginStart {
        login_id: login_id.to_string(),
        flow: LoginFlow::RemotePoll,
        auth_url: granted.verification_url.clone(),
        user_code: Some(granted.user_code.clone()),
        verification_uri: None,
        interval_secs: Some(granted.interval.as_secs()),
        expires_at: Some(crate::oauth::now_secs() + granted.lifetime.as_secs() as i64),
    };

    // Nothing can be pasted into a RemotePoll flow.
    let (pending, channel) = PendingLogin::pair(None);
    std::thread::spawn(move || {
        let outcome = poll_for_tokens(&server, &granted, &channel.cancel);
        channel.deliver(outcome);
    });

    Ok(Started { start, pending })
}

/// Refresh an OpenCode access token.
pub(crate) fn refresh(tokens: &TokenSet, provider_state: Option<&Value>) -> OAuthResult<TokenSet> {
    let refresh_token = crate::oauth::agents::refresh_token_of(AGENT_ID, tokens)?;
    let url = format!("{}{DEVICE_TOKEN_PATH}", server_of(provider_state));
    let pairs = refresh_form(&refresh_token);
    let answer = rt::block_on(async move { post_form(&url, &pairs).await })??;
    if !(200..300).contains(&answer.status) {
        // 400 配 `invalid_grant` 是登录作废，401 也是；429 与 5xx 是忙。统一走令牌端点的表。
        return Err(token::classify_status(answer.status, &answer.body));
    }
    let value: Value = serde_json::from_str(&answer.body).map_err(|error| {
        OAuthError::Rejected(format!("OpenCode 刷新响应不是合法 JSON: {error}"))
    })?;
    let refreshed = refreshed_tokens(&value, &refresh_token, crate::oauth::now_secs())?;
    Ok(token::carry_over(tokens, refreshed))
}

/// The console the credential belongs to: the one its login named, else the public console.
pub(crate) fn server_of(provider_state: Option<&Value>) -> String {
    // 登录记下的地址不合法时退回公共 Console：这一枚凭据本来就是从它那儿来的。
    provider_state
        .and_then(|state| state.get("server"))
        .and_then(Value::as_str)
        .and_then(|server| normalize_server(server).ok())
        .unwrap_or_else(|| CONSOLE_URL.to_string())
}

/// A server address the way the official client normalises it: origin plus the
/// path without its trailing slash, and only over HTTP(S).
pub(crate) fn normalize_server(server: &str) -> OAuthResult<String> {
    let parsed = Url::parse(server)
        .map_err(|error| OAuthError::Other(format!("OpenCode Console 地址不合法: {error}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(OAuthError::Other(format!(
            "OpenCode Console 地址只能是 HTTP(S): {server}"
        )));
    }
    let path = parsed.path().trim_end_matches('/');
    Ok(format!(
        "{}{}",
        parsed.origin().ascii_serialization(),
        path
    ))
}

/// The device-code request, as pure data so a test can assert the exact shape.
pub(crate) fn device_code_form() -> Vec<(String, String)> {
    vec![
        ("client_id".to_string(), CLIENT_ID.to_string()),
        ("supports_org_scope".to_string(), "true".to_string()),
    ]
}

/// One poll of the token endpoint.
pub(crate) fn poll_form(device_code: &str) -> Vec<(String, String)> {
    vec![
        ("grant_type".to_string(), DEVICE_GRANT.to_string()),
        ("device_code".to_string(), device_code.to_string()),
        ("client_id".to_string(), CLIENT_ID.to_string()),
    ]
}

/// A refresh of the token endpoint.
pub(crate) fn refresh_form(refresh_token: &str) -> Vec<(String, String)> {
    vec![
        ("grant_type".to_string(), "refresh_token".to_string()),
        ("refresh_token".to_string(), refresh_token.to_string()),
        ("client_id".to_string(), CLIENT_ID.to_string()),
    ]
}

/// What the device-code endpoint handed out.
#[derive(Debug, Clone)]
pub(crate) struct DeviceAuthorization {
    pub(crate) device_code: String,
    pub(crate) user_code: String,
    /// The page the user opens; the code is already in it.
    pub(crate) verification_url: String,
    /// How long the code stays redeemable.
    pub(crate) lifetime: Duration,
    /// How long to wait before each poll.
    pub(crate) interval: Duration,
}

impl DeviceAuthorization {
    /// Read a device-code answer. `device_code`, `user_code` and
    /// `verification_uri_complete` are all required: without the first there is
    /// nothing to poll, without the other two the user has nowhere to go.
    pub(crate) fn parse(body: &str, server: &str) -> OAuthResult<Self> {
        let value: Value = serde_json::from_str(body).map_err(|error| {
            OAuthError::Rejected(format!("OpenCode 要码响应不是合法 JSON: {error}"))
        })?;
        let text = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let device_code = text("device_code")
            .ok_or_else(|| OAuthError::Rejected("OpenCode 要码响应缺少 device_code".to_string()))?;
        let user_code = text("user_code")
            .ok_or_else(|| OAuthError::Rejected("OpenCode 要码响应缺少 user_code".to_string()))?;
        let verification = text("verification_uri_complete").ok_or_else(|| {
            OAuthError::Rejected("OpenCode 要码响应缺少 verification_uri_complete".to_string())
        })?;
        // RFC 8628 要的是绝对地址。上游给了相对的，就按 Console 地址解，与浏览器解相对
        // 链接同一个算法（`/device` 落在域名根下，`device` 落在 Console 的同级）。只收
        // HTTP(S)：这个链接是要在用户的浏览器里打开的。
        let parsed = Url::parse(&verification)
            .or_else(|_| Url::parse(server).and_then(|base| base.join(&verification)))
            .map_err(|error| OAuthError::Rejected(format!("OpenCode 验证链接不合法: {error}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(OAuthError::Rejected(format!(
                "OpenCode 验证链接只能是 HTTP(S): {verification}"
            )));
        }
        Ok(Self {
            device_code,
            user_code,
            verification_url: parsed.to_string(),
            lifetime: seconds_of(&value, "expires_in").unwrap_or(DEFAULT_LOGIN_LIFETIME),
            interval: seconds_of(&value, "interval").unwrap_or(DEFAULT_POLL_INTERVAL),
        })
    }
}

/// What one poll answer means.
#[derive(Debug)]
pub(crate) enum PollAnswer {
    /// The user has not finished in the browser. `slow_down` asks the client to
    /// wait longer between polls.
    Pending { slow_down: bool },
    /// The tokens, with the organisation the user picked when they picked one.
    Tokens { tokens: TokenSet, org_id: Option<String> },
    /// The provider refused for real; polling on would not help.
    Refused(OAuthError),
}

/// Read one poll answer the way the official poller does.
pub(crate) fn read_poll(status: u16, body: &str, now: i64) -> PollAnswer {
    // 忙与故障是「还没好」：到有效期为止接着问，不把一次抖动报成登录失败。
    if status == 429 || (500..600).contains(&status) {
        return PollAnswer::Pending { slow_down: false };
    }
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(error) => {
            return PollAnswer::Refused(if (200..300).contains(&status) {
                OAuthError::Rejected(format!("OpenCode 轮询响应不是合法 JSON: {error}"))
            } else {
                token::classify_status(status, body)
            });
        }
    };
    if let Some(access_token) = string_field(&value, &["access_token"]) {
        let refresh_token = string_field(&value, &["refresh_token"]);
        if refresh_token.is_none() {
            return PollAnswer::Refused(OAuthError::Rejected(
                "OpenCode 登录响应缺少 refresh_token".to_string(),
            ));
        }
        return PollAnswer::Tokens {
            tokens: TokenSet {
                access_token,
                refresh_token,
                id_token: None,
                expires_at: seconds_of(&value, "expires_in").map(|seconds| now + seconds.as_secs() as i64),
                token_type: "Bearer".to_string(),
            },
            org_id: string_field(&value, &["org_id"]),
        };
    }
    // 令牌端点统一的分类：401 与作废类的错误码是 AuthRequired，忙是 Transient。
    let classified = token::classify_status(status, body);
    match string_field(&value, &["error"]).as_deref() {
        Some("authorization_pending") => PollAnswer::Pending { slow_down: false },
        Some("slow_down") => PollAnswer::Pending { slow_down: true },
        Some(_) if matches!(classified, OAuthError::AuthRequired(_)) => {
            PollAnswer::Refused(classified)
        }
        Some(error) => PollAnswer::Refused(OAuthError::Rejected(format!(
            "OpenCode 登录被拒绝：{error}"
        ))),
        None => PollAnswer::Refused(if (200..300).contains(&status) {
            OAuthError::Rejected("OpenCode 登录响应缺少 access_token".to_string())
        } else {
            classified
        }),
    }
}

/// The tokens in a refresh answer: a new access token under the same `expires_in`
/// spelling, and the previous refresh token when the answer does not rotate it.
pub(crate) fn refreshed_tokens(
    value: &Value,
    previous_refresh_token: &str,
    now: i64,
) -> OAuthResult<TokenSet> {
    let access_token = string_field(value, &["access_token"])
        .ok_or_else(|| OAuthError::Rejected("OpenCode 刷新响应缺少 access_token".to_string()))?;
    Ok(TokenSet {
        access_token,
        refresh_token: Some(
            string_field(value, &["refresh_token"]).unwrap_or_else(|| previous_refresh_token.to_string()),
        ),
        id_token: None,
        expires_at: seconds_of(value, "expires_in").map(|seconds| now + seconds.as_secs() as i64),
        token_type: "Bearer".to_string(),
    })
}

/// An `expires_in` / `interval` number of seconds, when it is a positive one.
fn seconds_of(value: &Value, key: &str) -> Option<Duration> {
    let raw = match value.get(key) {
        Some(Value::Number(number)) => number.as_f64()?,
        Some(Value::String(text)) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (raw.is_finite() && raw > 0.0).then(|| Duration::from_secs(raw as u64))
}

fn string_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn poll_for_tokens(
    server: &str,
    granted: &DeviceAuthorization,
    cancel: &CancelSignal,
) -> OAuthResult<LoginOutcome> {
    let url = format!("{server}{DEVICE_TOKEN_PATH}");
    let pairs = poll_form(&granted.device_code);
    rt::block_on(async move {
        let client = client()?;
        let deadline = Instant::now() + granted.lifetime;
        let mut wait = granted.interval;
        loop {
            // Wait before each poll, including the first: the user has not even
            // opened the link yet, and a cancelled login never touches the wire.
            tokio::time::sleep(wait).await;
            if cancel.is_cancelled() {
                return Err(OAuthError::Rejected("登录已取消".to_string()));
            }
            if Instant::now() >= deadline {
                return Err(OAuthError::Rejected(
                    "OpenCode 登录已超时，请重新发起登录".to_string(),
                ));
            }
            match poll_once(&client, &url, &pairs).await {
                PollAnswer::Pending { slow_down } => {
                    if slow_down {
                        wait += SLOW_DOWN_EXTRA;
                    }
                }
                PollAnswer::Refused(error) => return Err(error),
                PollAnswer::Tokens { tokens, org_id } => {
                    let state = OpencodeState {
                        org_id: org_id.clone(),
                        // 组织的名字还没读到；下一次额度读取（`fetch::opencode`）去问 `/api/orgs`。
                        org_name: None,
                        zen_denied_at: None,
                    };
                    return Ok(LoginOutcome {
                        agent: AGENT_ID.to_string(),
                        tokens,
                        identity: crate::oauth::Identity::default(),
                        provider_state: Some(state.to_value()),
                    });
                }
            }
        }
    })?
}

/// One poll. A transport hiccup is "not yet": the provider is asked again on
/// the next round.
async fn poll_once(client: &reqwest::Client, url: &str, pairs: &[(String, String)]) -> PollAnswer {
    let response = match client
        .post(url)
        .header("Accept", "application/json")
        .form(pairs)
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            tracing::debug!(
                error = %token::transport_error("OpenCode 登录轮询请求失败", error),
                "opencode login poll did not reach the provider"
            );
            return PollAnswer::Pending { slow_down: false };
        }
    };
    let status = response.status().as_u16();
    match response.text().await {
        Ok(body) => read_poll(status, &body, crate::oauth::now_secs()),
        Err(error) => {
            tracing::debug!(
                error = %token::transport_error("OpenCode 登录轮询读不到响应", error),
                "opencode login poll did not finish"
            );
            PollAnswer::Pending { slow_down: false }
        }
    }
}

struct Answer {
    status: u16,
    body: String,
}

async fn post_form(url: &str, pairs: &[(String, String)]) -> OAuthResult<Answer> {
    let client = client()?;
    let response = client
        .post(url)
        .header("Accept", "application/json")
        .form(pairs)
        .send()
        .await
        .map_err(transport)?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(transport)?;
    Ok(Answer { status, body })
}

fn client() -> OAuthResult<reqwest::Client> {
    ss_core::infra::http_client::probe_http_client_for_url(CONSOLE_URL, REQUEST_TIMEOUT)
        .map_err(|error| OAuthError::Other(format!("无法构建 HTTP 客户端: {error}")))
}

fn transport(error: reqwest::Error) -> OAuthError {
    token::transport_error("OpenCode 令牌端点请求失败", error)
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod opencode_tests;
