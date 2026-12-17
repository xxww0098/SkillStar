//! Qoder CN：官方 CLI 的明文登录存储 `~/.qoder-cn/qoder_oauth_creds.json`（配置目录可被
//! QODERCN_CONFIG_DIR 等覆盖，见 [`paths::qoder_cn_config_dir`]）。
//!
//! 文件形状取自官方 CLI（`@qodercn-ai/qoderclicn` 1.1.106）自己的读写代码：它做设备登录
//! 时写这一份，按区域各存一条：
//!
//! ```text
//! { "version": 1, "accounts": { "cn": {
//!     "region": "cn", "userId": "…", "userName": "…", "email"?: "…",
//!     "organizationId"?: "…", "organizationName"?: "…",
//!     "accessToken": "…", "refreshToken": "…", "expiresAt": <毫秒>,
//!     "refreshTokenExpiresAt"?: <毫秒>, "createdAt": <毫秒>, "updatedAt": <毫秒> } } }
//! ```
//!
//! 写回的两条硬约束，都来自官方读取代码（`Vqi` / `Eel`）：
//!
//! 1. **条目要过官方的校验**：`version` 必须是 1，条目的 `region` 是 `global` 或 `cn`，
//!    `userId` / `userName` / `accessToken` / `refreshToken` 是非空字符串，
//!    `expiresAt` / `createdAt` / `updatedAt` 是有限数。差一项，官方就把这条（版本不对则是
//!    整个文件）当没登录略过，表现为「切换成功、CLI 里还是没账号」。
//! 2. **别的区域与未知键原样保留**：同一个文件还存着国际站的登录（`global`）。
//!
//! `expiresAt` 已过时官方 CLI 拿 `refreshToken` 去刷新，不直接判掉登录，所以上游没说寿命的
//! 令牌诚实地写成「现在」，CLI 启动即刷新。
//!
//! 官方 CLI 另有一份加密存储 `~/.qoder-cn/.auth/user`（由它自带的 `qoder_auth_wasm` 加解密），
//! 这里不读也不写。不写系统钥匙串。尚未用真实 CLI 做端到端验证。

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::paths::{self, PathRoots};
use super::{
    ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest, read_json_file, snapshot_file,
    write_restricted,
};
use crate::error::{AccountError, AccountResult};
use crate::oauth::{Identity, TokenSet};

/// The ss-skills agent id whose client is written.
const AGENT_ID: &str = "qoder-cn";
/// Qoder CN 的账号在官方存储里的区域键（国际站是 `global`）。
const REGION: &str = "cn";
/// The regions the official reader keeps an entry for.
const REGIONS: [&str; 2] = ["global", "cn"];
/// The one file version the official reader accepts.
const FILE_VERSION: i64 = 1;
/// The entry fields the official reader requires as non-empty strings.
const REQUIRED_TEXT: [&str; 4] = ["userId", "userName", "accessToken", "refreshToken"];
/// The entry fields it requires as finite numbers.
const REQUIRED_NUMBERS: [&str; 3] = ["expiresAt", "createdAt", "updatedAt"];
/// Fields of the previous entry that belong to the account and are kept when
/// the same account gets new tokens.
const CARRIED_OVER: [&str; 2] = ["organizationId", "organizationName"];

/// The file the Qoder CN CLI reads its device login from.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::qoder_cn_credentials_path(roots)
}

/// What the `cn` entry is written from.
struct Login<'a> {
    user_id: &'a str,
    user_name: String,
    email: Option<String>,
    access_token: &'a str,
    refresh_token: &'a str,
    expires_at_ms: i64,
}

/// Write the Qoder CN CLI credential.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    let now_ms = now_ms();
    let login = login_of(request, now_ms)?;

    let existing = read_json_file(&path)?;
    let mut root = materialize(existing.as_ref(), &path, &login, now_ms)?;
    // 合成出来的条目必须过官方读取代码的校验，否则 CLI 里表现为「没登录」。
    if !official_accounts(&root, &path)?.contains_key(REGION) {
        return Err(AccountError::Client(
            "the Qoder CN CLI would ignore this login: it does not match the shape its reader accepts"
                .to_string(),
        ));
    }
    // 官方写的是两格缩进加一个换行。
    // Keep the same wire format with or without serde_json/preserve_order.
    root.sort_all_objects();
    let mut body = serde_json::to_vec_pretty(&root)?;
    body.push(b'\n');
    write_restricted(&path, &body)?;

    // 回读：写不进去（或写进去的是别的账号）必须让切换失败。
    let stored = read_entry(&path)?.ok_or_else(|| {
        AccountError::Client(format!(
            "{} did not keep the Qoder CN login: no readable entry for the {REGION} region",
            path.display()
        ))
    })?;
    if stored.tokens.access_token != login.access_token
        || stored.tokens.refresh_token.as_deref() != Some(login.refresh_token)
    {
        return Err(AccountError::Client(format!(
            "{} did not keep the Qoder CN login: it reads back a different token",
            path.display()
        )));
    }
    Ok(SwitchOutcome {
        agent: AGENT_ID.to_string(),
        live: live_identity(&stored.identity),
        target: path.display().to_string(),
    })
}

/// The entry's fields from the account record. Everything the official reader
/// requires has to be there before anything is written.
fn login_of<'a>(request: &'a SwitchRequest<'a>, now_ms: i64) -> AccountResult<Login<'a>> {
    let access_token = request.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(AccountError::Client(
            "this account has no device token to write into the Qoder CN CLI".to_string(),
        ));
    }
    let refresh_token = request
        .tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            AccountError::Client(
                "this account has no Qoder CN refresh token; a switch needs both tokens".to_string(),
            )
        })?;
    let user_id = request
        .account_id
        .map(str::trim)
        .filter(|user_id| !user_id.is_empty())
        .ok_or_else(|| {
            AccountError::Client(
                "this account has no Qoder CN user id; read its usage once before switching"
                    .to_string(),
            )
        })?;
    Ok(Login {
        user_id,
        user_name: request_user_name(request, user_id),
        email: request
            .email
            .map(str::trim)
            .filter(|email| !email.is_empty() && email.contains('@'))
            .map(str::to_owned),
        access_token,
        refresh_token,
        // 上游没说寿命：写成「现在」，CLI 一启动就去刷新，而不是拿着一枚可能早已作废的令牌。
        expires_at_ms: request
            .tokens
            .expires_at
            .map_or(now_ms, |expires_at| expires_at * 1000),
    })
}

/// The name the CLI shows for the entry, falling back the way the official
/// sign-in does: the account's name, else its email, else its user id.
fn request_user_name(request: &SwitchRequest<'_>, user_id: &str) -> String {
    Some(request.display_name.trim())
        .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case(request.agent))
        .or_else(|| {
            request
                .email
                .map(str::trim)
                .filter(|email| !email.is_empty() && email.contains('@'))
        })
        .unwrap_or(user_id)
        .to_string()
}

/// 合成要写进去的那一份文件：只换 `accounts.cn` 这一条，别的区域与未知键原样保留。
fn materialize(
    base: Option<&Value>,
    path: &Path,
    login: &Login<'_>,
    now_ms: i64,
) -> AccountResult<Value> {
    // 不是对象（或还没有这个文件）：从官方的空文件起步。
    let mut root = base
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    let version = root.get("version").and_then(Value::as_i64);
    if let Some(version) = version.filter(|version| *version != FILE_VERSION) {
        return Err(AccountError::Client(format!(
            "{} is a Qoder CN credential file of version {version}; this app writes version {FILE_VERSION} only",
            path.display()
        )));
    }
    let previous = root
        .get("accounts")
        .and_then(|accounts| accounts.get(REGION))
        .and_then(Value::as_object);
    // 同一个账号换新令牌：它的组织字段与首次登录时刻保留；换了账号，那些就是别人的了。
    let same_account =
        previous.is_some_and(|entry| text(entry, "userId").is_some_and(|id| id == login.user_id));
    let created_at = previous
        .filter(|_| same_account)
        .and_then(|entry| number(entry, "createdAt"))
        .map_or(now_ms, |at| at as i64);
    let carried: Vec<(&str, Value)> = CARRIED_OVER
        .iter()
        .filter_map(|field| {
            let value = text(previous.filter(|_| same_account)?, field)?;
            Some((*field, Value::String(value)))
        })
        .collect();

    let mut entry = Map::new();
    let mut put = |key: &str, value: Value| {
        entry.insert(key.to_string(), value);
    };
    put("region", Value::String(REGION.to_string()));
    put("userId", Value::String(login.user_id.to_string()));
    put("userName", Value::String(login.user_name.clone()));
    if let Some(email) = login.email.as_deref() {
        put("email", Value::String(email.to_string()));
    }
    for (field, value) in carried {
        put(field, value);
    }
    put(
        "accessToken",
        Value::String(login.access_token.to_string()),
    );
    put(
        "refreshToken",
        Value::String(login.refresh_token.to_string()),
    );
    put("expiresAt", Value::from(login.expires_at_ms));
    put("createdAt", Value::from(created_at));
    put("updatedAt", Value::from(now_ms));

    let mut accounts = root
        .get("accounts")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    accounts.insert(REGION.to_string(), Value::Object(entry));
    root.insert("version".to_string(), Value::from(FILE_VERSION));
    root.insert("accounts".to_string(), Value::Object(accounts));
    Ok(Value::Object(root))
}

/// The accounts the official reader keeps from a credential file. The file's
/// shape, its version and the per-entry checks are that reader's own: a file
/// of another version is an error, a malformed entry is simply not a login.
fn official_accounts(root: &Value, path: &Path) -> AccountResult<Map<String, Value>> {
    let Some(object) = root.as_object() else {
        return Ok(Map::new());
    };
    let version = object.get("version");
    if version.and_then(Value::as_i64) != Some(FILE_VERSION) {
        let shown = version.map_or_else(|| "none".to_string(), ToString::to_string);
        return Err(AccountError::Client(format!(
            "{} is a Qoder CN credential file of version {shown}; the Qoder CN CLI reads version {FILE_VERSION} only",
            path.display()
        )));
    }
    Ok(object
        .get("accounts")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(region, entry)| {
            REGIONS.contains(&region.as_str()) && official_accepts(entry)
        })
        .map(|(region, entry)| (region.clone(), entry.clone()))
        .collect())
}

/// Whether the official reader keeps this entry (`Eel`).
fn official_accepts(entry: &Value) -> bool {
    let Some(entry) = entry.as_object() else {
        return false;
    };
    entry
        .get("region")
        .and_then(Value::as_str)
        .is_some_and(|region| REGIONS.contains(&region))
        && REQUIRED_TEXT.iter().all(|field| text(entry, field).is_some())
        && REQUIRED_NUMBERS
            .iter()
            .all(|field| number(entry, field).is_some())
}

/// Read the Qoder CN CLI credential in full (this is how "add from this machine" works).
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    let Some(stored) = read_entry(&path)? else {
        return Ok(None);
    };
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: stored.tokens,
        identity: stored.identity,
        provider_state: None,
        source: path.display().to_string(),
    }))
}

/// 一份读出来的登录。
struct StoredEntry {
    tokens: TokenSet,
    identity: Identity,
}

/// 文件里 `accounts.cn` 那一条，前提是它过了官方的校验：官方当没登录略过的条目，
/// 这里也一样（`Ok(None)`）。
fn read_entry(path: &Path) -> AccountResult<Option<StoredEntry>> {
    let Some(root) = read_json_file(path)? else {
        return Ok(None);
    };
    let accounts = official_accounts(&root, path)?;
    let Some(object) = accounts.get(REGION).and_then(Value::as_object) else {
        return Ok(None);
    };
    let expires_at_ms = number(object, "expiresAt").unwrap_or_default();
    Ok(Some(StoredEntry {
        tokens: TokenSet {
            access_token: text(object, "accessToken").unwrap_or_default(),
            refresh_token: text(object, "refreshToken"),
            id_token: None,
            // 官方存的是毫秒。
            expires_at: Some((expires_at_ms / 1000.0).floor() as i64),
            token_type: "Bearer".to_string(),
        },
        identity: Identity {
            display_name: text(object, "userName"),
            email: text(object, "email"),
            plan: None,
            account_id: text(object, "userId"),
        },
    }))
}

/// 条目的身份：provider 侧账号 id 优先，其次 email。
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity.account_id.clone().or_else(|| identity.email.clone())
}

/// Capture the credential file so a failed switch can put it back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    snapshot_file(&credential_path(roots))
}

fn text(entry: &Map<String, Value>, field: &str) -> Option<String> {
    entry
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn number(entry: &Map<String, Value>, field: &str) -> Option<f64> {
    entry.get(field).and_then(Value::as_f64).filter(|value| value.is_finite())
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
#[path = "qoder_cn_tests.rs"]
mod qoder_cn_tests;
