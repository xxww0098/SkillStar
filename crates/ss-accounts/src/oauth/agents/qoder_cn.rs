//! Qoder CN（qoder.cn）登录：设备授权页 + 远程轮询，没有本机监听，也没有可粘贴的回调。
//!
//! 与 Cursor 同一种形状（`RemotePoll`）：PKCE 的 verifier 明文放在轮询参数里，浏览器里
//! 授权完成后轮询才交出设备令牌，登录不经由任何回调完成。
//!
//! 协议取自官方 CLI（`@qodercn-ai/qoderclicn` 1.1.106）内置的设备登录 SDK，并与现役的
//! magpie 插件（`@magpie-community/opencode-qoder-auth` 0.2.91）核对一致：
//!
//! * 授权页 `https://qoder.cn/device/selectAccounts`，参数 `challenge` /
//!   `challenge_method=S256` / `nonce` / `machine_id` / `client_id`。
//! * 轮询 `GET https://openapi.qoder.com.cn/api/v1/deviceToken/poll`：**404 = 还没授权**
//!   （无凭据只读探针实测 `{"errorCode":"NotFound"}`），200 且带 `token` 才算完成。
//! * 刷新 `POST …/api/v1/deviceToken/refresh`，体是 `{"refresh_token": …}`；400 / 401 是
//!   登录作废（拿编造的令牌探一次，端点回 400）。
//! * 身份 `GET …/api/v1/userinfo`（设备令牌）。
//!
//! 设备令牌就是账号端点（额度）要的令牌，不再换别的令牌。形状按官方 CLI 的解析器核对，
//! 2026-12-06 在真实账号上走通（登录响应自带 30 天寿命，缺省值没用上）。

use std::time::{Duration, Instant};

use serde_json::Value;
use url::Url;

use crate::oauth::agents::Started;
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::pkce;
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::token;
use crate::oauth::{Identity, LoginOutcome, TokenSet, rt};

pub(crate) const AGENT_ID: &str = "qoder-cn";

const WEBSITE_URL: &str = "https://qoder.cn";
/// 账号端点的主机：轮询、刷新、用户资料与额度（[`crate::usage::fetch::qoder_cn`]）都在
/// 它下面。
pub(crate) const OPENAPI_BASE_URL: &str = "https://openapi.qoder.com.cn";
/// Qoder CN CLI 的设备流 client id（官方 CLI 与 magpie 插件用的是同一个）。
const CLIENT_ID: &str = "e883ade2-e6e3-4d6d-adf7-f92ceff5fdcb";

const AUTHORIZE_PATH: &str = "/device/selectAccounts";
const POLL_PATH: &str = "/api/v1/deviceToken/poll";
const REFRESH_PATH: &str = "/api/v1/deviceToken/refresh";
const USERINFO_PATH: &str = "/api/v1/userinfo";

/// 授权页的有效期：官方 SDK 的口径（5 分钟），到点还没授权就结束这次登录。
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// 上游不说令牌寿命时记多久。
///
/// 官方 SDK 记 30 天，magpie 插件记 1 天，这里取短的：本仓库的额度读取只在临近过期时
/// 刷新，没有「401 再刷新重试」，寿命记长了会把一次本可刷新的过期报成「需要重新登录」；
/// 记短了只是多刷新一次。
const DEFAULT_TOKEN_LIFETIME_SECS: i64 = 24 * 3600;

/// Start a Qoder CN login: hand the user the link and poll in the background.
pub(crate) fn start(login_id: &str, _opts: &StartOptions) -> OAuthResult<Started> {
    let pkce = pkce::generate();
    let nonce = uuid::Uuid::new_v4().to_string();
    let machine_id = uuid::Uuid::new_v4().to_string();
    let auth_url = authorize_url(&pkce.challenge, &nonce, &machine_id);

    // Nothing can be pasted into a RemotePoll flow.
    let (pending, channel) = PendingLogin::pair(None);
    let verifier = pkce.verifier;
    std::thread::spawn(move || {
        let outcome = poll_for_tokens(&nonce, &verifier, &channel.cancel);
        channel.deliver(outcome);
    });

    Ok(Started {
        start: LoginStart {
            login_id: login_id.to_string(),
            flow: LoginFlow::RemotePoll,
            auth_url,
            user_code: None,
            verification_uri: None,
            interval_secs: Some(POLL_INTERVAL.as_secs()),
            expires_at: Some(crate::oauth::now_secs() + LOGIN_TIMEOUT.as_secs() as i64),
        },
        pending,
    })
}

/// The link the user opens. Pure so a test can check the parameters.
#[expect(clippy::expect_used, reason = "the endpoint is two string constants that the `authorize_url` tests in `qoder_cn_tests.rs` parse")]
pub(crate) fn authorize_url(challenge: &str, nonce: &str, machine_id: &str) -> String {
    let mut url = Url::parse(&format!("{WEBSITE_URL}{AUTHORIZE_PATH}"))
        .expect("static authorize endpoint parses");
    url.query_pairs_mut()
        .append_pair("challenge", challenge)
        .append_pair("challenge_method", "S256")
        .append_pair("nonce", nonce)
        .append_pair("machine_id", machine_id)
        .append_pair("client_id", CLIENT_ID);
    url.to_string()
}

/// The poll URL. The provider wants the verifier in plaintext here.
#[expect(clippy::expect_used, reason = "the endpoint is two string constants that the `poll_url` tests in `qoder_cn_tests.rs` parse")]
pub(crate) fn poll_url(nonce: &str, verifier: &str) -> String {
    let mut url =
        Url::parse(&format!("{OPENAPI_BASE_URL}{POLL_PATH}")).expect("static poll endpoint parses");
    url.query_pairs_mut()
        .append_pair("nonce", nonce)
        .append_pair("verifier", verifier)
        .append_pair("challenge_method", "S256");
    url.to_string()
}

/// The refresh request body, pure for testing.
pub(crate) fn refresh_body(refresh_token: &str) -> Value {
    serde_json::json!({ "refresh_token": refresh_token })
}

/// Refresh a Qoder CN device token.
pub(crate) fn refresh(tokens: &TokenSet) -> OAuthResult<TokenSet> {
    let refresh_token = crate::oauth::agents::refresh_token_of(AGENT_ID, tokens)?;
    let body = refresh_body(&refresh_token);
    let url = format!("{OPENAPI_BASE_URL}{REFRESH_PATH}");
    let answer = rt::block_on(async { post(&url, &body).await })??;
    if !(200..300).contains(&answer.status) {
        return Err(classify_refresh(answer.status, &answer.body));
    }
    let value: Value = serde_json::from_str(&answer.body).map_err(|error| {
        OAuthError::Rejected(format!("Qoder CN 刷新响应不是合法 JSON: {error}"))
    })?;
    let refreshed = refreshed_tokens(&value, &refresh_token, crate::oauth::now_secs())?;
    Ok(token::carry_over(tokens, refreshed))
}

/// A non-2xx refresh answer. 400 and 401 both mean the login is gone: the
/// device-token refresh endpoint answers 400 for a refresh token it no longer
/// honours, which the official SDK reads as `invalid_grant`.
pub(crate) fn classify_refresh(status: u16, body: &str) -> OAuthError {
    if status == 400 || status == 401 {
        return OAuthError::AuthRequired(format!(
            "Qoder CN 设备令牌刷新被拒（HTTP {status}），需要重新登录: {}",
            head(body)
        ));
    }
    token::classify_status(status, body)
}

/// What one poll answer means.
#[derive(Debug)]
pub(crate) enum PollAnswer {
    /// The user has not finished in the browser (404), or the provider is
    /// busy: ask again.
    Pending,
    /// The device tokens, with the answer they came in (it also names the user).
    Tokens { tokens: TokenSet, answer: Value },
    /// The provider refused for real; polling on would not help.
    Refused(OAuthError),
}

/// Read one poll answer. Only a 2xx body that carries both tokens finishes the
/// login; 404 and a body without a token mean "keep polling".
pub(crate) fn read_poll(status: u16, body: &str, now: i64) -> PollAnswer {
    if status == 404 || status == 429 || (500..600).contains(&status) {
        return PollAnswer::Pending;
    }
    if !(200..300).contains(&status) {
        return PollAnswer::Refused(OAuthError::Rejected(format!(
            "Qoder CN 登录被拒绝：HTTP {status} {}",
            head(body)
        )));
    }
    let value: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(error) => {
            return PollAnswer::Refused(OAuthError::Rejected(format!(
                "Qoder CN 轮询响应不是合法 JSON: {error}"
            )));
        }
    };
    if string_field(&value, &["token"]).is_none() {
        return PollAnswer::Pending;
    }
    match tokens_from_poll(&value, now) {
        Ok(tokens) => PollAnswer::Tokens {
            tokens,
            answer: value,
        },
        Err(error) => PollAnswer::Refused(error),
    }
}

/// The tokens in a finished poll answer. `token` and `refresh_token` are both
/// required: the official SDK treats a token without a refresh token as a
/// broken answer rather than a login.
pub(crate) fn tokens_from_poll(value: &Value, now: i64) -> OAuthResult<TokenSet> {
    let access_token = string_field(value, &["token"])
        .ok_or_else(|| OAuthError::Rejected("Qoder CN 登录响应缺少 token".to_string()))?;
    let refresh_token = string_field(value, &["refresh_token", "refreshToken"])
        .ok_or_else(|| OAuthError::Rejected("Qoder CN 登录响应缺少 refresh_token".to_string()))?;
    Ok(TokenSet {
        access_token,
        refresh_token: Some(refresh_token),
        id_token: None,
        expires_at: Some(expiry_of(value, now)),
        token_type: "Bearer".to_string(),
    })
}

/// The tokens in a refresh answer: the new device token under any of the three
/// spellings the official SDK accepts, and the previous refresh token when the
/// answer does not rotate it.
pub(crate) fn refreshed_tokens(
    value: &Value,
    previous_refresh_token: &str,
    now: i64,
) -> OAuthResult<TokenSet> {
    let access_token = string_field(value, &["device_token", "token", "access_token"])
        .ok_or_else(|| OAuthError::Rejected("Qoder CN 刷新响应缺少 device_token".to_string()))?;
    Ok(TokenSet {
        access_token,
        refresh_token: Some(
            string_field(value, &["refresh_token", "refreshToken"])
                .unwrap_or_else(|| previous_refresh_token.to_string()),
        ),
        id_token: None,
        expires_at: Some(expiry_of(value, now)),
        token_type: "Bearer".to_string(),
    })
}

/// When a token dies, unix seconds: `expires_at` (RFC 3339, seconds or
/// milliseconds) first, then `expires_in` counted from `now`, else
/// [`DEFAULT_TOKEN_LIFETIME_SECS`].
pub(crate) fn expiry_of(value: &Value, now: i64) -> i64 {
    if let Some(at) = epoch_seconds(field(value, &["expires_at", "expiresAt"])) {
        return at;
    }
    now + field(value, &["expires_in", "expiresIn"])
        .and_then(lifetime_seconds)
        .unwrap_or(DEFAULT_TOKEN_LIFETIME_SECS)
}

/// Unix seconds from an `expires_at` value, read the way the official SDK
/// reads it: a number above 1e12 is milliseconds, above 1e9 seconds, anything
/// smaller is not a timestamp; a string may also be an RFC 3339 date.
pub(crate) fn epoch_seconds(value: Option<&Value>) -> Option<i64> {
    let raw = match value? {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => {
            let text = text.trim();
            if text.is_empty() {
                return None;
            }
            match text.parse::<f64>() {
                Ok(raw) => raw,
                Err(_) => {
                    return chrono::DateTime::parse_from_rfc3339(text)
                        .ok()
                        .map(|at| at.timestamp());
                }
            }
        }
        _ => return None,
    };
    if !raw.is_finite() {
        return None;
    }
    if raw > 1e12 {
        Some((raw / 1000.0) as i64)
    } else if raw > 1e9 {
        Some(raw as i64)
    } else {
        None
    }
}

fn lifetime_seconds(value: &Value) -> Option<i64> {
    let raw = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    // 官方 SDK 与插件都按秒读这个字段。
    (raw.is_finite() && raw > 0.0).then_some(raw as i64)
}

fn field<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|key| value.get(*key))
        .filter(|found| !found.is_null())
}

fn string_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// [`string_field`] on a node that may not be there (no profile was read).
fn field_in(node: Option<&Value>, keys: &[&str]) -> Option<String> {
    string_field(node?, keys)
}

fn head(body: &str) -> String {
    body.chars().take(200).collect()
}

fn poll_for_tokens(
    nonce: &str,
    verifier: &str,
    cancel: &CancelSignal,
) -> OAuthResult<LoginOutcome> {
    let url = poll_url(nonce, verifier);
    rt::block_on(async move {
        let client = client()?;
        let deadline = Instant::now() + LOGIN_TIMEOUT;
        loop {
            // Wait before each poll, including the first: the user has not even
            // opened the link yet, and a cancelled login never touches the wire.
            tokio::time::sleep(POLL_INTERVAL).await;
            if cancel.is_cancelled() {
                return Err(OAuthError::Rejected("登录已取消".to_string()));
            }
            if Instant::now() >= deadline {
                return Err(OAuthError::Rejected(
                    "Qoder CN 登录已超时，请重新发起登录".to_string(),
                ));
            }
            match poll_once(&client, &url).await {
                PollAnswer::Pending => {}
                PollAnswer::Refused(error) => return Err(error),
                PollAnswer::Tokens { tokens, answer } => {
                    let profile = read_profile(&client, &tokens.access_token).await;
                    let identity = identity_from_userinfo(profile.as_ref(), Some(&answer));
                    return Ok(LoginOutcome {
                        agent: AGENT_ID.to_string(),
                        tokens,
                        identity,
                        provider_state: None,
                    });
                }
            }
        }
    })?
}

/// One poll. A transport hiccup is "not yet": the provider is asked again on
/// the next round, as the official SDK and the plugin both do.
async fn poll_once(client: &reqwest::Client, url: &str) -> PollAnswer {
    let response = match client
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            tracing::debug!(
                error = %token::transport_error("Qoder CN 登录轮询请求失败", error),
                "qoder cn login poll did not reach the provider"
            );
            return PollAnswer::Pending;
        }
    };
    let status = response.status().as_u16();
    match response.text().await {
        Ok(body) => read_poll(status, &body, crate::oauth::now_secs()),
        Err(error) => {
            tracing::debug!(
                error = %token::transport_error("Qoder CN 登录轮询读不到响应", error),
                "qoder cn login poll did not finish"
            );
            PollAnswer::Pending
        }
    }
}

/// The account profile behind a device token. Best effort: `None` leaves the
/// identity to what the poll answer already said.
async fn read_profile(client: &reqwest::Client, access_token: &str) -> Option<Value> {
    let response = client
        .get(format!("{OPENAPI_BASE_URL}{USERINFO_PATH}"))
        .header("Accept", "application/json")
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<Value>().await.ok()
}

/// The identity of a finished login, read the way the official CLI reads it:
/// the uid is the profile's `id`, else what the poll answer gave as `user_id`;
/// the name is the profile's nick name, else its `name`, else the poll's
/// `user_name`, else the uid.
pub(crate) fn identity_from_userinfo(profile: Option<&Value>, poll: Option<&Value>) -> Identity {
    let uid = field_in(profile, &["id", "user_id", "uid"]).or_else(|| field_in(poll, &["user_id"]));
    let display_name = field_in(profile, &["nick_name", "nickName"])
        .or_else(|| field_in(profile, &["name", "username", "user_name"]))
        .or_else(|| field_in(poll, &["user_name"]))
        .or_else(|| uid.clone());
    Identity {
        email: field_in(profile, &["email"]),
        display_name,
        plan: None,
        account_id: uid,
    }
}

/// The profile identity behind a stored device token, for an account whose
/// record has no name or email yet. Best effort: `None` changes nothing.
pub(crate) fn read_identity(tokens: &TokenSet) -> Option<Identity> {
    let access_token = tokens.access_token.trim().to_string();
    if access_token.is_empty() {
        return None;
    }
    let profile = rt::block_on(async move {
        let client = client().ok()?;
        read_profile(&client, &access_token).await
    })
    .ok()
    .flatten()?;
    Some(identity_from_userinfo(Some(&profile), None))
}

struct Answer {
    status: u16,
    body: String,
}

async fn post(url: &str, body: &Value) -> OAuthResult<Answer> {
    let client = client()?;
    let response = client
        .post(url)
        .header("Accept", "application/json")
        .json(body)
        .send()
        .await
        .map_err(transport)?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(transport)?;
    Ok(Answer { status, body })
}

fn client() -> OAuthResult<reqwest::Client> {
    ss_core::infra::http_client::probe_http_client_for_url(OPENAPI_BASE_URL, REQUEST_TIMEOUT)
        .map_err(|error| OAuthError::Other(format!("无法构建 HTTP 客户端: {error}")))
}

fn transport(error: reqwest::Error) -> OAuthError {
    token::transport_error("Qoder CN 令牌端点请求失败", error)
}

#[cfg(test)]
#[path = "qoder_cn_tests.rs"]
mod qoder_cn_tests;
