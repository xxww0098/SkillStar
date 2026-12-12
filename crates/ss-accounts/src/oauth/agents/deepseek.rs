//! DeepSeek 开放平台的账号：浏览器登录（PKCE）。
//!
//! 官方客户端 DeepSeek Harness 的账号模块（`@deepseek-ai/dsh-deepseek-account`，读自
//! 0.2.2-rc.5，2026-12-12）走的就是这一条：先向平台要一页授权地址（`auth_init`），用户在
//! 浏览器里登录并授权后回跳本机的 `/oauth/callback`，再用授权码换一枚账号令牌
//! （`auth_exchange`）。令牌不过期、不刷新（官方客户端也没有这条流程），之后每个请求都把
//! 它放在 `x-dsh-auth-token` 请求头里。额度读取（[`crate::usage::fetch::deepseek`]）用同一份
//! 请求头与同一张信封表（[`account_headers`] / [`decode`] / [`data_of`]）。
//!
//! ```text
//! POST https://platform.deepseek.com/auth-api/v0/dsh/auth_init      见 [`init_body`]
//!   -> {authorize_url, authorize_id, expires_in}
//! GET  http://localhost:<port>/oauth/callback?code=…&state=…        浏览器回跳，或粘贴
//! POST https://platform.deepseek.com/auth-api/v0/dsh/auth_exchange  见 [`exchange_body`]
//!   -> {token, authorized_url, user?}
//! POST https://platform.deepseek.com/auth-api/v0/dsh/auth_cancel    等待被中止时作废这一次
//! ```
//!
//! 请求头与回答信封在 [`super::deepseek_envelope`]：网关按 UA 拦脚本所以不设 UA、换票
//! 非要 `x-client-platform` 不可、两层信封与三态怎么分，都写在那里。

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};
use url::Url;

use crate::oauth::agents::Started;
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::loopback::{CALLBACK_TIMEOUT, LoopbackCallback, LoopbackServer};
use crate::oauth::pkce;
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::token;
use crate::oauth::{Identity, LoginOutcome, TokenSet, rt};

pub(crate) use super::deepseek_envelope::{account_headers, data_of, decode};
use super::deepseek_envelope::login_headers;

pub(crate) const AGENT_ID: &str = "deepseek";

/// 平台来源：登录、资料与余额都在它下面（官方客户端 `platformOrigin` 的默认值）。
pub(crate) const PLATFORM_ORIGIN: &str = "https://platform.deepseek.com";
/// 账号资料：id、邮箱、手机号、昵称。
pub(crate) const PROFILE_PATH: &str = "/auth-api/v0/users/current";
/// 钱包余额：充值钱包、赠金钱包，与官方客户端不读的累计消费。
pub(crate) const SUMMARY_PATH: &str = "/api/v0/users/get_user_summary";

/// 官方客户端固定的回跳路径；`redirect_uri` 是环回来源加它。
const CALLBACK_PATH: &str = "/oauth/callback";
/// 授权页所在的路径。平台给的地址必须落在平台来源的这一路径上，否则不交给浏览器。
const AUTHORIZE_PATH: &str = "/dsh/authorize";

const INIT_LABEL: &str = "DeepSeek auth_init";
const EXCHANGE_LABEL: &str = "DeepSeek auth_exchange";
const CANCEL_LABEL: &str = "DeepSeek auth_cancel";
const PROFILE_LABEL: &str = "DeepSeek users/current";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

/// 没有 access token 时对用户说的那一句：额度读取与刷新同一个说法。
pub(crate) const NO_TOKEN_MESSAGE: &str = "DeepSeek 没有可用的账号令牌，请重新登录";

// ---------------------------------------------------------------------------
// 平台：登录用得到的四步。生产走 HTTP，测试给一份假的
// ---------------------------------------------------------------------------

/// `auth_init` 的回答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Initialization {
    /// 要交给浏览器的授权页。
    pub(crate) authorize_url: String,
    /// 这一次授权尝试在平台上的编号，作废它时用。
    pub(crate) authorize_id: String,
    /// 平台给这次尝试留的秒数。
    pub(crate) expires_in: u64,
}

/// `auth_exchange` 的回答。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Exchanged {
    /// 账号令牌，不过期。
    pub(crate) token: String,
    /// 换票时顺带给的账号资料（与 `users/current` 同形），没给就是 `None`。
    pub(crate) user: Option<Value>,
}

/// 这台机器报给平台的设备身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Device {
    /// 设备号。官方客户端把它记在自己的凭据文件里、每次登录沿用同一个；这里不碰那个
    /// 文件，每次登录新生成一个——官方客户端在一台机器上的第一次登录也是这么来的。
    pub(crate) id: String,
    /// `<平台>-<架构>`（`darwin-arm64`、`win32-x64`）。
    pub(crate) model: String,
    /// `<平台> <内核版本>`；取不到内核版本时只有平台。
    pub(crate) os_version: String,
}

/// 登录用得到的平台四步。生产是 [`HttpPlatform`]；测试给一份假的，登录腿离线走完。
pub(crate) trait Platform: Send + Sync + 'static {
    /// `auth_init`：要一页授权地址。
    fn initialize(
        &self,
        redirect_uri: &str,
        challenge: &str,
        state: &str,
    ) -> OAuthResult<Initialization>;
    /// `auth_exchange`：拿授权码换令牌。
    fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
        device: &Device,
    ) -> OAuthResult<Exchanged>;
    /// `users/current`：账号资料（`biz_data`）。
    fn profile(&self, token: &str) -> OAuthResult<Value>;
    /// `auth_cancel`：作废一次没走完的授权尝试。尽力而为：没作废成，它到平台给的期限
    /// 自己过期。
    fn revoke(&self, authorize_id: &str, verifier: &str);
}

struct HttpPlatform;

impl Platform for HttpPlatform {
    fn initialize(
        &self,
        redirect_uri: &str,
        challenge: &str,
        state: &str,
    ) -> OAuthResult<Initialization> {
        let data = rpc(
            INIT_LABEL,
            "auth_init",
            &init_body(redirect_uri, challenge, state),
        )?;
        initialization_of(&data)
    }

    fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        verifier: &str,
        device: &Device,
    ) -> OAuthResult<Exchanged> {
        let data = rpc(
            EXCHANGE_LABEL,
            "auth_exchange",
            &exchange_body(code, redirect_uri, verifier, device),
        )?;
        exchanged_of(&data)
    }

    fn profile(&self, token: &str) -> OAuthResult<Value> {
        let url = format!("{PLATFORM_ORIGIN}{PROFILE_PATH}");
        let (status, text) = rt::block_on(send(
            reqwest::Method::GET,
            &url,
            &account_headers(token),
            None,
        ))??;
        data_of(PROFILE_LABEL, &decode(status, &text), true)
    }

    fn revoke(&self, authorize_id: &str, verifier: &str) {
        let body = json!({ "authorize_id": authorize_id, "code_verifier": verifier });
        if let Err(error) = rpc(CANCEL_LABEL, "auth_cancel", &body) {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "DeepSeek auth_cancel was not accepted; the attempt expires on its own"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 登录
// ---------------------------------------------------------------------------

/// Start a DeepSeek browser login: ask the platform for its authorize page,
/// then wait for the loopback callback and exchange the code.
pub(crate) fn start(login_id: &str, opts: &StartOptions) -> OAuthResult<Started> {
    start_with(login_id, opts, Arc::new(HttpPlatform), Device::current())
}

/// [`start`] against one platform and one device identity, so a test drives the
/// whole leg offline and without asking the machine for its kernel version.
pub(crate) fn start_with(
    login_id: &str,
    opts: &StartOptions,
    platform: Arc<dyn Platform>,
    device: Device,
) -> OAuthResult<Started> {
    let pkce = pkce::generate();
    let state = random_state();
    let preferred: Vec<u16> = opts.prefer_port.into_iter().collect();
    // 回跳路径是平台认的那一个，端口由系统给：官方客户端用的也是自己监听器上的端口。
    let server = LoopbackServer::bind_with(&preferred, CALLBACK_PATH)?;
    let redirect_uri = server.redirect_uri();
    let init = platform.initialize(&redirect_uri, &pkce.challenge, &state)?;
    // 平台已经记下这次尝试：从这儿起没走完就让它作废。
    let authorize_url = match authorize_url(&init.authorize_url) {
        Ok(url) => url,
        Err(error) => {
            platform.revoke(&init.authorize_id, &pkce.verifier);
            return Err(error);
        }
    };
    let wait = wait_for(init.expires_in);

    let (callback_tx, callback_rx) = mpsc::channel::<LoopbackCallback>();
    let (pending, channel) = PendingLogin::pair(Some(callback_tx));
    let attempt = Attempt {
        state,
        redirect_uri,
        verifier: pkce.verifier,
        authorize_id: init.authorize_id,
        platform,
        device,
    };
    std::thread::spawn(move || {
        let outcome = receive_and_exchange(server, &callback_rx, wait, &channel.cancel, &attempt);
        channel.deliver(outcome);
    });

    Ok(Started {
        start: LoginStart {
            login_id: login_id.to_string(),
            flow: LoginFlow::LocalCallback,
            auth_url: authorize_url,
            user_code: None,
            verification_uri: None,
            interval_secs: None,
            expires_at: Some(crate::oauth::now_secs() + wait.as_secs() as i64),
        },
        pending,
    })
}

/// The token a DeepSeek login hands out never expires: a present one is
/// returned as it is, an empty one needs a new browser login.
pub(crate) fn refresh(tokens: &TokenSet) -> OAuthResult<TokenSet> {
    if tokens.access_token.trim().is_empty() {
        return Err(OAuthError::AuthRequired(NO_TOKEN_MESSAGE.to_string()));
    }
    Ok(tokens.clone())
}

/// 一次登录尝试在等待期间手里的一切。
struct Attempt {
    state: String,
    redirect_uri: String,
    verifier: String,
    authorize_id: String,
    platform: Arc<dyn Platform>,
    device: Device,
}

fn receive_and_exchange(
    server: LoopbackServer,
    callbacks: &mpsc::Receiver<LoopbackCallback>,
    wait: Duration,
    cancel: &CancelSignal,
    attempt: &Attempt,
) -> OAuthResult<LoginOutcome> {
    // 等待被中止（超时、取消、监听器出错）时授权还有效，让平台作废它。回调到了之后的
    // 失败不作废：授权码已经交出去了，官方客户端这时也不发作废请求。
    let callback = match server.wait_for_callback(callbacks, wait, || cancel.is_cancelled()) {
        Ok(callback) => callback,
        Err(error) => {
            attempt
                .platform
                .revoke(&attempt.authorize_id, &attempt.verifier);
            return Err(error);
        }
    };
    let code = crate::oauth::agents::code_from_query(&callback.query, &attempt.state)?;
    let exchanged = attempt.platform.exchange(
        &code,
        &attempt.redirect_uri,
        &attempt.verifier,
        &attempt.device,
    )?;
    // 账号是哪一位：换票顺带给的资料，没有就用刚换到的令牌读一次。读不到照样收下登录，
    // 只是这一行暂时没有名字与邮箱，下一次读额度时再补。
    let identity = exchanged
        .user
        .as_ref()
        .and_then(identity_of)
        .or_else(|| match attempt.platform.profile(&exchanged.token) {
            Ok(user) => identity_of(&user),
            Err(error) => {
                tracing::debug!(
                    target: "accounts",
                    error = %error,
                    "DeepSeek users/current is unreadable; the account is stored unnamed for now"
                );
                None
            }
        });
    Ok(LoginOutcome {
        agent: AGENT_ID.to_string(),
        tokens: TokenSet {
            access_token: exchanged.token,
            refresh_token: None,
            id_token: None,
            expires_at: None,
            token_type: "Bearer".to_string(),
        },
        identity: identity.unwrap_or_default(),
        provider_state: None,
    })
}

// ---------------------------------------------------------------------------
// 请求
// ---------------------------------------------------------------------------

/// 登录的一次调用：`POST /auth-api/v0/dsh/<method>`，不带账号，回答取 `biz_data`。
fn rpc(label: &str, method: &str, body: &Value) -> OAuthResult<Value> {
    let url = format!("{PLATFORM_ORIGIN}/auth-api/v0/dsh/{method}");
    let (status, text) = rt::block_on(send(
        reqwest::Method::POST,
        &url,
        &login_headers(),
        Some(body),
    ))??;
    data_of(label, &decode(status, &text), false)
}

async fn send(
    method: reqwest::Method,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&Value>,
) -> OAuthResult<(u16, String)> {
    let client = ss_core::infra::http_client::probe_http_client_for_url(url, REQUEST_TIMEOUT)
        .map_err(|error| OAuthError::Other(format!("无法构建 HTTP 客户端: {error}")))?;
    let mut request = client.request(method, url).headers(header_map(headers)?);
    if let Some(body) = body {
        request = request.json(body);
    }
    let response = request
        .send()
        .await
        .map_err(|error| token::transport_error("DeepSeek 请求失败", error))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|error| token::transport_error("DeepSeek 回答读取失败", error))?;
    Ok((status, body))
}

/// 令牌里混进 HTTP 头放不下的字符时，发出去就是一个没有鉴权的请求，报错比那好。
fn header_map(headers: &[(&str, String)]) -> OAuthResult<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| {
            OAuthError::Rejected(format!("DeepSeek 请求头 {name} 无法发送: {error}"))
        })?;
        let header_value = HeaderValue::from_str(value).map_err(|_| {
            OAuthError::Rejected(format!(
                "DeepSeek 的 {name} 请求头里有 HTTP 头放不下的字符"
            ))
        })?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// 纯函数：请求体与回答
// ---------------------------------------------------------------------------

/// `auth_init` 的请求体。
pub(crate) fn init_body(redirect_uri: &str, challenge: &str, state: &str) -> Value {
    json!({
        "code_challenge": challenge,
        "code_challenge_method": "S256",
        "state": state,
        "redirect_uri": redirect_uri,
        // 授权页按简体中文给；`desktop` 说发起登录的一端是桌面程序。
        "locale": "zh_CN",
        "login_source": "desktop",
    })
}

/// `auth_exchange` 的请求体：授权码、PKCE 校验串、同一个 `redirect_uri`，与这台机器的设备身份。
pub(crate) fn exchange_body(
    code: &str,
    redirect_uri: &str,
    verifier: &str,
    device: &Device,
) -> Value {
    json!({
        "code": code,
        "code_verifier": verifier,
        "redirect_uri": redirect_uri,
        "device_id": device.id,
        "device_model": device.model,
        "os_version": device.os_version,
    })
}

/// 平台给这次尝试留多久：只能把这里的等待缩短，不能延长。
fn wait_for(expires_in: u64) -> Duration {
    Duration::from_secs(expires_in.clamp(1, CALLBACK_TIMEOUT.as_secs()))
}

impl Device {
    /// 这台机器的设备身份：设备号是这次登录新建的随机 UUID，型号与系统版本照官方客户端的
    /// 拼法（`darwin-arm64`、`darwin 25.2.0`）。
    pub(crate) fn current() -> Self {
        Self::new(uuid::Uuid::new_v4().to_string(), kernel_release())
    }

    /// [`Self::current`] 的形状，吃参数，测试不碰机器。
    pub(crate) fn new(id: String, kernel_release: Option<String>) -> Self {
        let platform = node_platform();
        Self {
            id,
            model: format!("{platform}-{}", node_arch()),
            os_version: kernel_release
                .map(|release| format!("{platform} {release}"))
                .unwrap_or_else(|| platform.to_string()),
        }
    }
}

/// Node 的 `os.platform()`：官方客户端报的就是它，Windows 上是 `win32`。
fn node_platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

/// Node 的 `os.arch()`。
fn node_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        "x86" => "ia32",
        other => other,
    }
}

/// 内核版本（`uname -r`）：官方客户端报的「系统版本」就是它。取不到就不报。按绝对路径
/// 找 `uname`，不走 `PATH`；Windows 上没有，那边只报平台名。
fn kernel_release() -> Option<String> {
    if !cfg!(unix) {
        return None;
    }
    let output = run_uname()?;
    if !output.status.success() {
        tracing::debug!(target: "accounts", "uname -r did not succeed");
        return None;
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        // 内核版本不是 UTF-8 文本：不往平台上报一个读不懂的版本号。
        return None;
    };
    let release = text.trim();
    is_release(release).then(|| release.to_string())
}

fn run_uname() -> Option<std::process::Output> {
    for path in ["/usr/bin/uname", "/bin/uname"] {
        match std::process::Command::new(path).arg("-r").output() {
            Ok(output) => return Some(output),
            // 这台机器的 `uname` 不在这个路径上，换下一个找。
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                tracing::debug!(target: "accounts", error = %error, "uname -r could not be run");
                return None;
            }
        }
    }
    None
}

/// 内核版本是一串不长的可见 ASCII（`25.2.0`、`6.8.0-generic`）；别的形状不往平台上报。
fn is_release(release: &str) -> bool {
    !release.is_empty()
        && release.len() <= 64
        && release.chars().all(|character| character.is_ascii_graphic())
}

/// `auth_init` 的回答：授权页地址、这次尝试的编号与期限。
pub(crate) fn initialization_of(data: &Value) -> OAuthResult<Initialization> {
    let field = |key: &str| {
        data.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let authorize_url = field("authorize_url")
        .ok_or_else(|| OAuthError::Rejected(format!("{INIT_LABEL}: no authorize_url")))?;
    let authorize_id = field("authorize_id")
        .ok_or_else(|| OAuthError::Rejected(format!("{INIT_LABEL}: no authorize_id")))?;
    let expires_in = data
        .get("expires_in")
        .and_then(as_positive_seconds)
        .ok_or_else(|| OAuthError::Rejected(format!("{INIT_LABEL}: no expires_in")))?;
    Ok(Initialization {
        authorize_url,
        authorize_id,
        expires_in,
    })
}

/// 一个正的秒数。平台给的是整数（真实返回 600）；0、负数或不是数字都当作没给。
fn as_positive_seconds(value: &Value) -> Option<u64> {
    value.as_u64().filter(|seconds| *seconds > 0)
}

/// `auth_exchange` 的回答：令牌是不含空格的可见 ASCII；`user` 是对象时原样留着，别的都算没给。
pub(crate) fn exchanged_of(data: &Value) -> OAuthResult<Exchanged> {
    let token = data
        .get("token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|token| {
            !token.is_empty()
                && token
                    .chars()
                    .all(|character| ('!'..='~').contains(&character))
        })
        .ok_or_else(|| {
            OAuthError::Rejected(format!("{EXCHANGE_LABEL}: the reply carries no token"))
        })?;
    Ok(Exchanged {
        token: token.to_string(),
        user: data.get("user").filter(|user| user.is_object()).cloned(),
    })
}

/// 平台给的授权页地址：必须是平台来源上的 `/dsh/authorize`。别的地址——别的来源、别的
/// 路径、带着用户名密码或片段——不交给浏览器。
fn authorize_url(value: &str) -> OAuthResult<String> {
    let url = Url::parse(value).map_err(|error| {
        OAuthError::Rejected(format!("DeepSeek 给出的授权页地址无效: {error}"))
    })?;
    let on_platform = url.origin().ascii_serialization() == PLATFORM_ORIGIN
        && url.path() == AUTHORIZE_PATH
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none();
    if !on_platform {
        return Err(OAuthError::Rejected(
            "DeepSeek 给出的授权页地址不在开放平台上，已拒绝打开".to_string(),
        ));
    }
    Ok(url.to_string())
}

/// 账号资料（`users/current` 的 `biz_data`，或换票时顺带给的 `user`）→ 身份。稳定账号 id
/// 是 `id`；邮箱是 `email`；名字先取昵称（`id_profile.name`），没有昵称按官方客户端取联系
/// 方式的次序退到手机号（`mobile`、`mobile_number`），再退到邮箱。响应里回显的 `token`
/// 不读：凭据只认账号库里那一份。
pub(crate) fn identity_of(user: &Value) -> Option<Identity> {
    if !user.is_object() {
        return None;
    }
    let account_id = text_at(user, &["id"]);
    let email = text_at(user, &["email"]);
    let display_name = text_at(user, &["id_profile", "name"])
        .or_else(|| text_at(user, &["mobile"]))
        .or_else(|| text_at(user, &["mobile_number"]))
        .or_else(|| email.clone());
    (account_id.is_some() || email.is_some()).then_some(Identity {
        email,
        display_name,
        plan: None,
        account_id,
    })
}

fn text_at(node: &Value, keys: &[&str]) -> Option<String> {
    let text = keys
        .iter()
        .try_fold(node, |node, key| node.get(*key))?
        .as_str()?
        .trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn random_state() -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let mut bytes = [0_u8; 32];
    for byte in &mut bytes {
        *byte = rand::random::<u8>();
    }
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
#[path = "deepseek_tests.rs"]
mod deepseek_tests;
