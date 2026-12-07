//! WorkBuddy（腾讯，国内版）账号：官方的浏览器外链登录，加令牌刷新。
//!
//! 桌面版与 CLI 是同一套登录（WorkBuddy 5.12.3 真机核对，2026-12-06）：
//!
//! 1. `POST /v2/plugin/auth/state?platform=workbuddy` 要一把 `state` 和登录页
//!    `authUrl`。这一步不带任何账号信息。
//! 2. 用户在浏览器里登录，服务端把令牌挂到这把 `state` 上；这边每秒轮询
//!    `GET /v2/plugin/auth/token?state=..`，还没好时回业务码 11217。
//! 3. 拿到令牌后再轮询 `GET /v2/plugin/login/account?state=..` 取账号，还没好时
//!    回 12151。
//!
//! 没有本地监听，也没有可粘贴的回调：`RemotePoll`。登录拿到的是独立的一套会话，
//! 不动 WorkBuddy 客户端自己的登录；要把客户端切到这个账号，走 `switch::workbuddy`
//! （D-130：客户端的凭据保护在那里解，登录文件也照客户端的形状写）。
//!
//! 令牌是 JWT（`sub` 就是账号的 uid）：access 28 天、refresh 约 30 天（真实返回的
//! `expiresIn` / `refreshExpiresIn`）。刷新是 `POST /v2/plugin/auth/token/refresh`，refresh
//! token 放在 `X-Refresh-Token` 请求头里，回答与登录同形，并且**会轮换 refresh token**
//! （2026-12-06 真机核对）：刷新后新的那一套才是有效的，旧的作废。
//!
//! 回答一律是 `{code, msg, data}`：HTTP 2xx 里 `code` 非 0 也是失败（被拒的令牌
//! 是裸 401，没有信封）。网关拒的是**不带 `User-Agent`** 的请求（403 / 10085「请求不合法」）；
//! 带上真令牌实测，任何非空 UA 都放行。这里仍按官方客户端自报 [user_agent]，与其余
//! 几家的做法一致，网关日后收紧也不受影响——额度读取的每个请求同样要带。

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Map, Value, json};
use url::Url;

use crate::oauth::agents::Started;
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::token;
use crate::oauth::{Identity, LoginOutcome, TokenSet, rt};

pub(crate) const AGENT_ID: &str = "workbuddy";

/// 国内版的 API 根（WorkBuddy 5.12.3 `product.json` 的 `endpoint`）。
pub(crate) const ENDPOINT: &str = "https://www.workbuddy.cn";
/// 自报的客户端版本：`User-Agent: WorkBuddy/<版本>`，也是登录页拿到的 `version`。
pub(crate) const CLIENT_VERSION: &str = "5.12.3";
/// 登录页自报的平台：`auth/state` 的 `platform` 参数。
const PLATFORM: &str = "workbuddy";
const STATE_PATH: &str = "/v2/plugin/auth/state";
const TOKEN_PATH: &str = "/v2/plugin/auth/token";
const ACCOUNT_PATH: &str = "/v2/plugin/login/account";
const REFRESH_PATH: &str = "/v2/plugin/auth/token/refresh";
const STATE_LABEL: &str = "WorkBuddy auth/state";
const TOKEN_LABEL: &str = "WorkBuddy auth/token";
const ACCOUNT_LABEL: &str = "WorkBuddy login/account";
const REFRESH_LABEL: &str = "WorkBuddy token refresh";
/// 轮询的「还没好」：令牌 11217、账号 12151。
const TOKEN_PENDING_CODE: i64 = 11217;
const ACCOUNT_PENDING_CODE: i64 = 12151;
const POLL_INTERVAL: Duration = Duration::from_secs(1);
/// 整个登录（两段轮询）一共等多久，与官方客户端的 5 分钟一致。
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

type Headers = Vec<(&'static str, String)>;

/// 这一家的 provider_state：账号的 uid（额度请求的 `X-User-Id`）与它被服务的
/// 域名（`X-Domain`）。登录写入，之后的读取沿用。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkbuddyState {
    pub(crate) uid: Option<String>,
    pub(crate) domain: Option<String>,
    /// 客户端的账号资料（见 [`client_profile`]）：读额度时顺手取，切号时照它写登录文件。
    pub(crate) client_profile: Option<Value>,
}

/// `provider_state.clientProfile` 的键名。
pub(crate) const CLIENT_PROFILE: &str = "clientProfile";

impl WorkbuddyState {
    /// 从 JSON 读；格式不对当作空（旧记录里可能是别的形状）。
    pub(crate) fn parse(value: Option<&Value>) -> Self {
        let Some(map) = value.and_then(Value::as_object) else {
            return Self::default();
        };
        Self {
            uid: owned(map, &["uid"]),
            domain: owned(map, &["domain"]),
            client_profile: map
                .get(CLIENT_PROFILE)
                .filter(|profile| profile_is_well_formed(profile))
                .cloned(),
        }
    }

    /// 写回 provider_state；全空时给 None，不存空对象。
    pub(crate) fn to_value(&self) -> Option<Value> {
        let mut map = Map::new();
        for (key, value) in [
            ("uid", self.uid.as_deref()),
            ("domain", self.domain.as_deref()),
        ] {
            if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
                map.insert(key.to_string(), Value::String(value.to_string()));
            }
        }
        if let Some(profile) = self.client_profile.as_ref() {
            map.insert(CLIENT_PROFILE.to_string(), profile.clone());
        }
        (!map.is_empty()).then_some(Value::Object(map))
    }

    /// 手里的账号资料是不是这个账号的：资料在、取它时的 uid 也是这个账号。
    pub(crate) fn has_profile_for(&self, uid: Option<&str>) -> bool {
        let Some(profile) = self.client_profile.as_ref() else {
            return false;
        };
        match (uid, profile.get("uid").and_then(Value::as_str)) {
            (Some(uid), Some(owner)) => uid == owner,
            // 两边都没有 uid：只要资料在就算数。
            (None, None) => true,
            _ => false,
        }
    }
}

/// 客户端登录后向 `/v2/plugin/accounts` 取、再写进登录文件的那份账号资料。切号时
/// 客户端的登录文件要照它的形状写（`account` / `accounts` / `allAccounts`），所以读额度
/// 时顺手带上：`{uid, accounts:[…]}`，连同取它时的 uid——清单只对那一个账号有效。
pub(crate) fn client_profile(uid: Option<&str>, accounts: &[Value]) -> Value {
    let mut profile = Map::new();
    if let Some(uid) = uid.map(str::trim).filter(|uid| !uid.is_empty()) {
        profile.insert("uid".to_string(), Value::String(uid.to_string()));
    }
    profile.insert(
        "accounts".to_string(),
        Value::Array(accounts.to_vec()),
    );
    Value::Object(profile)
}

/// 账号资料的形状：一个对象，`accounts` 是数组。
pub(crate) fn profile_is_well_formed(profile: &Value) -> bool {
    profile.is_object()
        && profile.get("accounts").is_some_and(Value::is_array)
}

/// 自报的 `User-Agent`：官方桌面客户端的写法。网关只拒空 UA（实测 `SkillStar/x`、
/// `WorkBuddy/5.5.6` 都放行）；照官方自报是为了网关日后收紧时不受影响。
pub(crate) fn user_agent() -> String {
    format!("WorkBuddy/{CLIENT_VERSION}")
}

/// 一次带账号的请求头（额度读取用的就是这一份，所以连 Accept 与 UA 一起给全）：
/// Bearer、`X-User-Id`（知道 uid 时；实测缺了也认）、`X-Domain`（账号自己的域名，缺时
/// 是端点的 authority）。
pub(crate) fn auth_headers(access_token: &str, uid: Option<&str>, domain: Option<&str>) -> Headers {
    let mut headers: Headers = vec![
        ("Accept", "application/json".to_string()),
        ("Authorization", format!("Bearer {}", access_token.trim())),
        ("User-Agent", user_agent()),
    ];
    if let Some(uid) = uid.map(str::trim).filter(|uid| !uid.is_empty()) {
        headers.push(("X-User-Id", uid.to_string()));
    }
    headers.push(("X-Domain", domain_of(domain)));
    headers
}

/// `X-Domain`：账号自己的域名，缺时是端点的 authority。客户端登录文件里的 `auth.domain`
/// 也是它。
pub(crate) fn domain_of(domain: Option<&str>) -> String {
    domain
        .map(str::trim)
        .filter(|domain| !domain.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            Url::parse(ENDPOINT)
                .ok()
                .and_then(|url| url.host_str().map(str::to_owned))
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// 协议：回答与信封
// ---------------------------------------------------------------------------

/// 一次回答：HTTP 状态与 `{code, msg, data}` 信封。被拒的令牌是裸 401，没有信封。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) code: Option<i64>,
    pub(crate) msg: Option<String>,
    pub(crate) data: Value,
}

/// 读一次回答。不是 JSON 对象的回答（裸 401 的 HTML 页）就是没有信封。
pub(crate) fn decode(status: u16, body: &str) -> Reply {
    let envelope = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    let map = envelope.as_object();
    Reply {
        status,
        code: map.and_then(|map| map.get("code")).and_then(Value::as_i64),
        msg: map
            .and_then(|map| map.get("msg"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        data: map
            .and_then(|map| map.get("data"))
            .cloned()
            .unwrap_or(Value::Null),
    }
}

/// 成功回答的 `data`：2xx 且业务码为 0。其余按三态分——401 是凭据失效，429 与
/// 5xx 是对端忙，别的（含 403：这一家的 403 是网关拒请求或账号被限制，重新登录
/// 解决不了）是这次请求被拒。
pub(crate) fn data_of(label: &str, reply: &Reply) -> OAuthResult<Value> {
    if !(200..300).contains(&reply.status) {
        return Err(refused(label, reply));
    }
    match reply.code {
        Some(0) => Ok(reply.data.clone()),
        Some(code) => Err(OAuthError::Rejected(format!(
            "{label}: code {code}{}",
            with_message(reply)
        ))),
        None => Err(OAuthError::Rejected(format!(
            "{label}: the reply is not a {{code, msg, data}} envelope"
        ))),
    }
}

fn refused(label: &str, reply: &Reply) -> OAuthError {
    let code = reply
        .code
        .map(|code| format!(" code {code}"))
        .unwrap_or_default();
    let detail = format!(
        "{label}: HTTP {}{code}{}",
        reply.status,
        with_message(reply)
    );
    match reply.status {
        401 => OAuthError::AuthRequired(detail),
        429 | 500..=599 => OAuthError::Transient(detail),
        _ => OAuthError::Rejected(detail),
    }
}

fn with_message(reply: &Reply) -> String {
    reply
        .msg
        .as_deref()
        .map(str::trim)
        .filter(|msg| !msg.is_empty())
        .map(|msg| format!(": {msg}"))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// 登录
// ---------------------------------------------------------------------------

/// 一次登录会话：服务端认得的那把 `state`，加上给用户开的页面。
struct LoginSession {
    state: String,
    auth_url: String,
}

/// 启动一次 WorkBuddy 登录：先向服务端要 `state` 与登录页，再在后台轮询换票。
pub(crate) fn start(login_id: &str, _opts: &StartOptions) -> OAuthResult<Started> {
    let session = begin()?;
    let auth_url = session.auth_url.clone();

    // Nothing can be pasted into a RemotePoll flow.
    let (pending, channel) = PendingLogin::pair(None);
    std::thread::spawn(move || {
        let outcome = rt::block_on(sign_in(&session, &channel.cancel)).and_then(|outcome| outcome);
        let _ = channel.results.send(outcome);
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

/// 向服务端要一把 `state` 与登录页。
fn begin() -> OAuthResult<LoginSession> {
    let url = format!("{ENDPOINT}{STATE_PATH}?platform={PLATFORM}");
    let (status, body) = rt::block_on(send(
        reqwest::Method::POST,
        &url,
        &anonymous_headers(),
        Some(&json!({})),
    ))??;
    let data = data_of(STATE_LABEL, &decode(status, &body))?;
    let state = text_in(&data, &["state"]).ok_or_else(|| {
        OAuthError::Rejected(format!("{STATE_LABEL}: the reply carries no state"))
    })?;
    let page = text_in(&data, &["authUrl", "auth_url"]).ok_or_else(|| {
        OAuthError::Rejected(format!("{STATE_LABEL}: the reply carries no authUrl"))
    })?;
    Ok(LoginSession {
        state,
        auth_url: sign_in_url(&page)?,
    })
}

/// 给用户开的登录页：服务端给的地址必须是 https，再按官方客户端的做法带上
/// 自报的 `version`。纯函数，测试据此核对。
pub(crate) fn sign_in_url(raw: &str) -> OAuthResult<String> {
    let mut url = Url::parse(raw.trim())
        .map_err(|_| OAuthError::Rejected("WorkBuddy 没有给出可用的登录页".to_string()))?;
    if url.scheme() != "https" {
        return Err(OAuthError::Rejected(
            "WorkBuddy 给出的登录页不是 https 地址".to_string(),
        ));
    }
    url.query_pairs_mut().append_pair("version", CLIENT_VERSION);
    Ok(url.to_string())
}

/// 等浏览器那边登录：先换票，再取账号。
async fn sign_in(session: &LoginSession, cancel: &CancelSignal) -> OAuthResult<LoginOutcome> {
    let state = urlencode(&session.state);
    let auth = poll(
        &format!("{ENDPOINT}{TOKEN_PATH}?state={state}"),
        TOKEN_LABEL,
        &anonymous_headers(),
        TOKEN_PENDING_CODE,
        0,
        cancel,
        |data| text_in(data, &["accessToken", "access_token"]).is_some(),
    )
    .await?;
    let tokens = tokens_of(&auth, crate::oauth::now_secs()).ok_or_else(|| {
        OAuthError::Rejected(format!("{TOKEN_LABEL}: the reply carries no access token"))
    })?;
    let domain = domain_in(&auth);
    let account = poll(
        &format!("{ENDPOINT}{ACCOUNT_PATH}?state={state}"),
        ACCOUNT_LABEL,
        &account_headers(&tokens.access_token, domain.as_deref()),
        ACCOUNT_PENDING_CODE,
        1,
        cancel,
        |data| text_in(data, &["uid"]).is_some(),
    )
    .await?;
    let identity = identity_of(&account);
    let provider_state = WorkbuddyState {
        uid: identity.account_id.clone(),
        domain,
        client_profile: None,
    }
    .to_value();
    Ok(LoginOutcome {
        agent: AGENT_ID.to_string(),
        tokens,
        identity,
        provider_state,
    })
}

/// 轮询到 `ready(data)` 为真。「还没好」的业务码、408 / 429 / 5xx 与传输抖动都
/// 只是再问一次；令牌刚签发时账号接口可能还没认得它，`auth_retries` 是 401 / 403
/// 再问几次的额度，用完才算被拒。
async fn poll(
    url: &str,
    label: &str,
    headers: &Headers,
    pending_code: i64,
    mut auth_retries: u8,
    cancel: &CancelSignal,
    ready: impl Fn(&Value) -> bool,
) -> OAuthResult<Value> {
    let deadline = tokio::time::Instant::now() + LOGIN_TIMEOUT;
    loop {
        // 先等再问：用户还没打开页面，取消了的登录也绝不碰网络。
        if wait(cancel).await {
            return Err(OAuthError::Rejected("登录已取消".to_string()));
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(OAuthError::Rejected(
                "WorkBuddy 登录等待超时，请重新发起登录".to_string(),
            ));
        }
        let answer = match send(reqwest::Method::GET, url, headers, None).await {
            Ok(answer) => answer,
            Err(OAuthError::Transient(_)) => continue,
            Err(error) => return Err(error),
        };
        let reply = decode(answer.0, &answer.1);
        if reply.code == Some(pending_code) || matches!(reply.status, 408 | 429 | 500..=599) {
            continue;
        }
        if matches!(reply.status, 401 | 403) && auth_retries > 0 {
            auth_retries -= 1;
            continue;
        }
        let data = data_of(label, &reply)?;
        if ready(&data) {
            return Ok(data);
        }
        // 说好了却还是空的：再问一次。
    }
}

/// 睡一个轮询间隔，期间每 200ms 看一次有没有被取消；返回是否已取消。
async fn wait(cancel: &CancelSignal) -> bool {
    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if cancel.is_cancelled() {
            return true;
        }
    }
    cancel.is_cancelled()
}

// ---------------------------------------------------------------------------
// 刷新
// ---------------------------------------------------------------------------

/// 刷新一个 WorkBuddy 凭据：refresh token 放在 `X-Refresh-Token` 请求头里。
pub(crate) fn refresh(tokens: &TokenSet, provider_state: Option<&Value>) -> OAuthResult<TokenSet> {
    let refresh_token = crate::oauth::agents::refresh_token_of(AGENT_ID, tokens)?;
    let state = WorkbuddyState::parse(provider_state);
    let headers: Headers = vec![
        ("X-Refresh-Token", refresh_token),
        ("X-Auth-Refresh-Source", "plugin".to_string()),
        ("X-Domain", domain_of(state.domain.as_deref())),
    ];
    let (status, body) = rt::block_on(send(
        reqwest::Method::POST,
        &format!("{ENDPOINT}{REFRESH_PATH}"),
        &headers,
        Some(&json!({})),
    ))??;
    let reply = decode(status, &body);
    // 官方客户端把刷新上的 401 与 403 一律读成登录失效（isAuthenticationInvalidError）。
    if reply.status == 403 {
        return Err(OAuthError::AuthRequired(format!(
            "{REFRESH_LABEL}: HTTP 403{}",
            with_message(&reply)
        )));
    }
    let auth = data_of(REFRESH_LABEL, &reply)?;
    let refreshed = tokens_of(&auth, crate::oauth::now_secs()).ok_or_else(|| {
        OAuthError::Rejected(format!(
            "{REFRESH_LABEL}: the reply carries no access token"
        ))
    })?;
    Ok(token::carry_over(tokens, refreshed))
}

// ---------------------------------------------------------------------------
// 请求
// ---------------------------------------------------------------------------

/// 不带账号的请求头：官方客户端用 `X-No-*` 关掉拦截器自动加的那几个。
fn anonymous_headers() -> Headers {
    vec![
        ("X-Domain", domain_of(None)),
        ("X-No-Authorization", "true".to_string()),
        ("X-No-User-Id", "true".to_string()),
        ("X-No-Enterprise-Id", "true".to_string()),
        ("X-No-Department-Info", "true".to_string()),
    ]
}

/// 刚换了票、还没取到账号时的请求头：只带令牌与域名。
fn account_headers(access_token: &str, domain: Option<&str>) -> Headers {
    vec![
        ("Authorization", format!("Bearer {}", access_token.trim())),
        ("X-Domain", domain_of(domain)),
        ("X-No-User-Id", "true".to_string()),
        ("X-No-Enterprise-Id", "true".to_string()),
    ]
}

async fn send(
    method: reqwest::Method,
    url: &str,
    headers: &Headers,
    body: Option<&Value>,
) -> OAuthResult<(u16, String)> {
    let client = ss_core::infra::http_client::probe_http_client_for_url(url, REQUEST_TIMEOUT)
        .map_err(|error| OAuthError::Other(format!("无法构建 HTTP 客户端: {error}")))?;
    let mut request = client
        .request(method, url)
        .header("Accept", "application/json")
        .header("User-Agent", user_agent())
        .headers(header_map(headers)?);
    if let Some(body) = body {
        request = request.json(body);
    }
    let response = request
        .send()
        .await
        .map_err(|error| token::transport_error("WorkBuddy 请求失败", error))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| token::transport_error("WorkBuddy 回答读取失败", error))?;
    Ok((status, body))
}

/// 这一家特有的那几个头。令牌里混进 HTTP 头放不下的字符时，发出去就是一个没有
/// 鉴权的请求，报错比那好。
fn header_map(headers: &Headers) -> OAuthResult<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| {
            OAuthError::Rejected(format!("WorkBuddy 请求头 {name} 无法发送: {error}"))
        })?;
        let header_value = HeaderValue::from_str(value).map_err(|_| {
            OAuthError::Rejected(format!(
                "WorkBuddy 的 {name} 请求头里有 HTTP 头放不下的字符"
            ))
        })?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// 纯函数：令牌与身份
// ---------------------------------------------------------------------------

/// WorkBuddy 的令牌形状（登录与刷新同形）：camelCase 为主，也接受 snake_case。
/// 过期时刻优先响应里的 `expiresAt`（毫秒），否则按 `expiresIn`（秒）从 `now` 推。
pub(crate) fn tokens_of(auth: &Value, now: i64) -> Option<TokenSet> {
    let access_token = text_in(auth, &["accessToken", "access_token"])?;
    let expires_at = number_in(auth, &["expiresAt", "expires_at"])
        .filter(|millis| *millis > 0.0)
        .map(|millis| (millis / 1000.0).floor() as i64)
        .or_else(|| {
            number_in(auth, &["expiresIn", "expires_in"])
                .filter(|seconds| *seconds > 0.0)
                .map(|seconds| now + seconds as i64)
        });
    Some(TokenSet {
        access_token,
        refresh_token: text_in(auth, &["refreshToken", "refresh_token"]),
        id_token: text_in(auth, &["idToken", "id_token"]),
        expires_at,
        token_type: text_in(auth, &["tokenType", "token_type"])
            .unwrap_or_else(|| "Bearer".to_string()),
    })
}

/// 账号即身份：显示名依次取昵称、手机号，账号 id 是 uid。
pub(crate) fn identity_of(account: &Value) -> Identity {
    let phone = text_in(account, &["phoneNumber", "phone_number"]);
    Identity {
        display_name: text_in(account, &["nickname", "nickName"]).or_else(|| phone.clone()),
        email: text_in(account, &["email"]),
        plan: None,
        account_id: text_in(account, &["uid"]),
    }
}

/// 账号被服务的域名（`domain`）：登录与刷新的回答里有，客户端的登录文件里也有。
pub(crate) fn domain_in(auth: &Value) -> Option<String> {
    text_in(auth, &["domain"])
}

fn urlencode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

fn owned(map: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        map.get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

/// 第一个非空字符串字段。
fn text_in(node: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        node.get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

/// 第一个有限数：数字，或写成字符串的数字。
fn number_in(node: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| match node.get(*key)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    })
}

#[cfg(test)]
#[path = "workbuddy_tests.rs"]
mod workbuddy_tests;
