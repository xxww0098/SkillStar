//! DeepSeek 平台的线上格式：请求头与回答信封。登录腿（[`super::deepseek`]）与额度读取
//! （[`crate::usage::fetch::deepseek`]）共用这一份，三态怎么分只在 [`data_of`] 里写一次。
//!
//! 网关（华为云 WAF）按 User-Agent 拦脚本：`curl`、`Python-urllib` 回 429 的 HTML 页，不带
//! UA（共享 HTTP 客户端的默认）放行，所以这里不设 UA。官方客户端另带五个 `x-client-*`
//! 身份头，其中平台（`x-client-platform`）在 `auth_exchange` 上非要不可：缺了回 HTTP 422，
//! 取值只认 `web`、`desktop-win`、`desktop-mac`（2026-12-12 实测；另外四个头不带也放行）。
//! 所以登录的几次调用只带它（[`login_headers`]），报本机的桌面平台，不报官方客户端的版本号；
//! 资料与余额不带它也照常回答，照旧只带令牌。
//!
//! 回答是 `{code, msg, data: {biz_code, biz_msg, biz_data}}` 两层信封：HTTP 2xx 里 `code`
//! 与 `biz_code` 任一非 0 都是失败。鉴权失效有两种写法——带令牌的请求回 HTTP 401，或 HTTP
//! 2xx 里顶层 `code` 为 `40003`——官方客户端两种都当作登录失效，这里两种都算；没带令牌的
//! 请求（登录的几步）遇上它们只是这一次被拒。
//! 参数校验失败是另一种回答：HTTP 422，正文不是信封，点名缺的那一项
//! （`{"detail":[{"loc":"header.x-client-platform"}]}`）。

use serde_json::Value;

use crate::oauth::error::{OAuthError, OAuthResult};

/// 顶层 `code` 里表示鉴权失效的那一个。
const UNAUTHORIZED_CODE: i64 = 40003;

// ---------------------------------------------------------------------------
// 请求头与信封：登录、额度读取共用
// ---------------------------------------------------------------------------

pub(crate) type Headers = Vec<(&'static str, String)>;

/// 带账号的请求头：令牌放在 `x-dsh-auth-token` 里（不是 Bearer）。
pub(crate) fn account_headers(access_token: &str) -> Headers {
    vec![
        ("x-dsh-auth-token", access_token.trim().to_string()),
        ("Accept", "application/json".to_string()),
    ]
}

/// 登录的几次调用（`auth_init`、`auth_exchange`、`auth_cancel`）的请求头。平台只在
/// `auth_exchange` 上非要 `x-client-platform` 不可：缺了回 HTTP 422，正文点名
/// `header.x-client-platform`；取值只认官方客户端的那三个（2026-12-12 实测）。官方客户端三次
/// 调用都带它，这里也一样。
pub(crate) fn login_headers() -> Headers {
    vec![
        ("Accept", "application/json".to_string()),
        (
            "x-client-platform",
            platform_header(std::env::consts::OS).to_string(),
        ),
    ]
}

/// `x-client-platform` 的取值：官方客户端按桌面端的平台报，没有桌面平台（它的网页版）时报
/// `web`。Linux 不在那张表上，照它的退法报 `web`。
pub(crate) fn platform_header(os: &str) -> &'static str {
    match os {
        "macos" => "desktop-mac",
        "windows" => "desktop-win",
        _ => "web",
    }
}

/// 一次回答：HTTP 状态与 `{code, msg, data: {biz_code, biz_msg, biz_data}}` 两层信封。
/// 不是 JSON 对象的回答（网关拦下的 HTML 页、裸 401）就是没有信封。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) code: Option<i64>,
    pub(crate) msg: Option<String>,
    pub(crate) data: Value,
    /// 参数校验失败（HTTP 422）点名的地方，如 `header.x-client-platform`；不是这种回答就是空。
    pub(crate) invalid: Vec<String>,
}

/// 读一次回答的 HTTP 状态与信封。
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
        invalid: refused_locations(&envelope),
    }
}

/// 参数校验失败的回答长这样：`{"detail":[{"loc":"header.x-client-platform"}]}`。`loc` 该是平台
/// 写下的字段路径，所以只收不长、没有空白的可见 ASCII——别的形状不往报错里抄。
fn refused_locations(envelope: &Value) -> Vec<String> {
    let Some(items) = envelope.get("detail").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| item.get("loc").and_then(Value::as_str))
        .filter(|location| {
            !location.is_empty()
                && location.len() <= 64
                && location
                    .chars()
                    .all(|character| character.is_ascii_graphic())
        })
        .take(8)
        .map(str::to_owned)
        .collect()
}

impl Reply {
    fn biz_code(&self) -> Option<i64> {
        self.data.get("biz_code").and_then(Value::as_i64)
    }

    fn biz_msg(&self) -> Option<&str> {
        self.data
            .get("biz_msg")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|msg| !msg.is_empty())
    }

    /// 业务载荷 `biz_data`（回答没给时是 `Null`，由读它的人判定形状）。
    fn biz_data(&self) -> Value {
        self.data
            .get("biz_data")
            .cloned()
            .unwrap_or(Value::Null)
    }
}

/// 成功回答的业务载荷 `biz_data`：2xx，且两层信封的业务码都是 0。
///
/// `authenticated` 说这次请求带没带账号令牌。带了的，HTTP 401 与顶层 `code 40003` 是凭据
/// 失效（账号要标成需重新授权）；没带的（登录的几步）遇上它们只是被拒。429 与 5xx 是对端
/// 忙；别的状态码、任一层业务码非 0、不是这个信封，都是这一次被拒——不是凭据失效。
pub(crate) fn data_of(label: &str, reply: &Reply, authenticated: bool) -> OAuthResult<Value> {
    if !(200..300).contains(&reply.status) {
        return Err(refused(label, reply, authenticated));
    }
    if authenticated && reply.code == Some(UNAUTHORIZED_CODE) {
        return Err(OAuthError::AuthRequired(format!(
            "{label}: code {UNAUTHORIZED_CODE}{}",
            with_message(reply)
        )));
    }
    match reply.code {
        Some(0) => {}
        Some(code) => {
            return Err(OAuthError::Rejected(format!(
                "{label}: code {code}{}",
                with_message(reply)
            )));
        }
        None => {
            return Err(OAuthError::Rejected(format!(
                "{label}: the reply is not a {{code, msg, data}} envelope"
            )));
        }
    }
    match reply.biz_code() {
        Some(0) => {}
        Some(code) => {
            return Err(OAuthError::Rejected(format!(
                "{label}: biz_code {code}{}",
                reply
                    .biz_msg()
                    .map(|msg| format!(": {msg}"))
                    .unwrap_or_default()
            )));
        }
        None => {
            return Err(OAuthError::Rejected(format!(
                "{label}: the reply's data is not a {{biz_code, biz_data}} envelope"
            )));
        }
    }
    Ok(reply.biz_data())
}

fn refused(label: &str, reply: &Reply, authenticated: bool) -> OAuthError {
    let detail = format!(
        "{label}: HTTP {}{}{}{}",
        reply.status,
        reply
            .code
            .map(|code| format!(" code {code}"))
            .unwrap_or_default(),
        with_message(reply),
        with_locations(reply)
    );
    match reply.status {
        401 if authenticated => OAuthError::AuthRequired(detail),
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

/// 参数校验失败点名的地方，接在后面：`HTTP 422: header.x-client-platform`。
fn with_locations(reply: &Reply) -> String {
    if reply.invalid.is_empty() {
        return String::new();
    }
    format!(": {}", reply.invalid.join(", "))
}

#[cfg(test)]
#[path = "deepseek_envelope_tests.rs"]
mod deepseek_envelope_tests;
