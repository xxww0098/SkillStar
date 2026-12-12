//! ZCode：~/.zcode/v2 下的两个文件 + `enc:` 凭据。
//!
//! 一次切号写两处，缺一处客户端就读到半个会话：
//!
//! 1. v2/credentials.json：oauth:active_provider、oauth:{provider}:access_token、
//!    oauth:{provider}:refresh_token、oauth:{provider}:user_info、zcodejwttoken，
//!    值全是 `enc:v1` / `enc:v2` 密文。
//! 2. v2/setting.json：modelProviderFamilyModes[provider] = "oauth"。
//!
//! 格式与密钥在 [zcode_store]：读得懂官方 4.x 的 v2（密钥在系统钥匙串，只读），
//! 写入跟随这份存储当前的方案。**不写系统钥匙串**。
//!
//! 读会话时，bigmodel 的业务令牌按官方 4.x 的口径取：zcode.z.ai 账号关联的
//! bigmodel 账号带来的那条（oauth:linked_bigmodel，须与登录的是同一个用户）优先
//! 于登录腿自己的。登录腿的令牌可能早已被上游判过期，而关联的那条才是官方客户端
//! 正在用的。zai 只认登录腿自己的。

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::paths::{self, PathRoots};
use super::zcode_store::{self as store, EncError, Keys, Sealer};
use super::{
    ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest, read_json_file, write_restricted,
};
use crate::error::{AccountError, AccountResult};
use crate::oauth::agents::zcode;
use crate::oauth::{Identity, TokenSet};

/// credentials.json 里的键。
const ACTIVE: &str = "oauth:active_provider";
const JWT: &str = "zcodejwttoken";
/// 官方 4.x：zai 登录关联的 bigmodel 账号带来的业务令牌。
const LINKED: &str = "oauth:linked_bigmodel";
const BIGMODEL: &str = "bigmodel";
/// setting.json 里的键。
const FAMILY_MODES: &str = "modelProviderFamilyModes";
const MODE_OAUTH: &str = "oauth";

/// The credentials file ZCode reads at startup.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::zcode_credentials_path(roots)
}

/// The settings file that decides which provider family is in use.
pub fn settings_path(roots: &PathRoots) -> PathBuf {
    paths::zcode_settings_path(roots)
}

fn access_key(provider: &str) -> String {
    format!("oauth:{provider}:access_token")
}

fn refresh_key(provider: &str) -> String {
    format!("oauth:{provider}:refresh_token")
}

fn user_key(provider: &str) -> String {
    format!("oauth:{provider}:user_info")
}

/// Write the ZCode OAuth session into both files.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let credentials_path = credential_path(roots);
    let settings_path = settings_path(roots);
    let provider = zcode::provider_of(request.provider_state)
        .map_err(|error| AccountError::Client(error.to_string()))?;
    let access_token = request.tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(AccountError::Client(
            "this account has no access token to write into ZCode".to_string(),
        ));
    }
    // zcodejwttoken 是 ZCode 用来查计费的那条令牌：没有它，账号能登录但看不到额度。
    let jwt = request
        .tokens
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            AccountError::Client(
                "this ZCode account has no JWT; a switch needs the token exchange's jwt".to_string(),
            )
        })?;
    let keys = Keys::resolve(roots, &credentials_path);
    let snapshot = capture(roots)?;
    match write_all(
        &credentials_path,
        &settings_path,
        request,
        provider,
        access_token,
        jwt,
        &keys,
    ) {
        Ok(()) => Ok(SwitchOutcome {
            agent: "zcode".to_string(),
            live: live_identity(&identity_of(request)),
            target: credentials_path.display().to_string(),
        }),
        Err(error) => {
            if let Err(rollback) = super::restore(&snapshot) {
                tracing::error!(
                    target: "accounts",
                    cause = %error,
                    error = %rollback,
                    "putting ZCode's previous credential back failed"
                );
            }
            Err(error)
        }
    }
}

fn write_all(
    credentials_path: &Path,
    settings_path: &Path,
    request: &SwitchRequest<'_>,
    provider: &str,
    access_token: &str,
    jwt: &str,
    keys: &Keys,
) -> AccountResult<()> {
    let mut credentials = match read_json_file(credentials_path)? {
        Some(Value::Object(existing)) => existing,
        _ => Map::new(),
    };
    // 跟着这份存储当前说的方案封：官方 4.x 写的是 v2，就还按 v2 写回去。
    let sealer = keys.sealer(credentials.get(ACTIVE).and_then(Value::as_str));
    credentials.insert(ACTIVE.to_string(), sealed(&sealer, provider)?);
    credentials.insert(access_key(provider), sealed(&sealer, access_token)?);
    match request
        .tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        Some(refresh_token) => {
            credentials.insert(refresh_key(provider), sealed(&sealer, refresh_token)?);
        }
        None => {
            credentials.remove(&refresh_key(provider));
        }
    }
    if let Some(user_info) =
        user_info_json(request, existing_user_info(&credentials, provider, keys))
    {
        credentials.insert(user_key(provider), sealed(&sealer, &user_info)?);
    } else {
        credentials.remove(&user_key(provider));
    }
    // 关联账号带来的业务令牌属于上一个会话。官方取 bigmodel 的令牌时它优先，留着
    // 客户端就还在用旧账号那条；这次写进去的会话没有它。
    credentials.remove(LINKED);
    credentials.insert(JWT.to_string(), sealed(&sealer, jwt)?);
    write_json(credentials_path, &Value::Object(credentials))?;

    // setting.json：家族模式改成 oauth，客户端才会用 credentials.json 里的行。
    let mut settings = match read_json_file(settings_path)? {
        Some(Value::Object(existing)) => existing,
        _ => Map::new(),
    };
    let mode = settings
        .entry(FAMILY_MODES.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(mode) = mode.as_object_mut() else {
        return Err(AccountError::Client(
            "ZCode 的 setting.json 里 modelProviderFamilyModes 不是对象，切换未生效"
                .to_string(),
        ));
    };
    mode.insert(provider.to_string(), Value::String(MODE_OAUTH.to_string()));
    write_json(settings_path, &Value::Object(settings))?;

    verify(credentials_path, provider, access_token, keys)
}

fn sealed(sealer: &Sealer, plaintext: &str) -> AccountResult<Value> {
    sealer
        .seal(plaintext)
        .map(Value::String)
        .map_err(|error| AccountError::Client(error.to_string()))
}

fn write_json(path: &Path, value: &Value) -> AccountResult<()> {
    let body = serde_json::to_vec_pretty(value)?;
    write_restricted(path, &body)
}

/// 写后回读：解出来的 access 和我们写的是同一条才算成功。
fn verify(
    credentials_path: &Path,
    provider: &str,
    access_token: &str,
    keys: &Keys,
) -> AccountResult<()> {
    let Some(stored) = read_stored(credentials_path, keys)? else {
        return Err(AccountError::Client(format!(
            "{} did not keep the ZCode session: no readable credential",
            credentials_path.display()
        )));
    };
    if stored.provider != provider || stored.tokens.access_token != access_token {
        return Err(AccountError::Client(format!(
            "{} did not keep the ZCode session: it reads back a different account",
            credentials_path.display()
        )));
    }
    Ok(())
}

/// Read the ZCode OAuth session in full.
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    let keys = Keys::resolve(roots, &path);
    let Some(stored) = read_stored(&path, &keys)? else {
        return Ok(None);
    };
    // 上游（zai / bigmodel）是账号的一部分：导入时记下来，额度与切号都读它。
    let provider_state = Some(zcode::provider_state(&stored.provider));
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: stored.tokens,
        identity: stored.identity,
        provider_state,
        source: path.display().to_string(),
    }))
}

/// 官方客户端此刻拿着的会话，当它属于同一个账号、却与 `tokens` 不是同一套时。
///
/// 给额度读取被拒后的自愈用：SkillStar 记的那套被上游拒了，客户端里同一个账号
/// 另有一套（重新登录过，或关联账号的令牌换了），就拿客户端那套再读一次。
/// 客户端里是别的账号、或就是同一套：None。
pub fn local_replacement(
    account_id: Option<&str>,
    email: Option<&str>,
    tokens: &TokenSet,
) -> AccountResult<Option<LocalCredential>> {
    let Some(local) = read(&paths::PathRoots::from_env())? else {
        return Ok(None);
    };
    let same_account =
        crate::identity::same_identity(local.identity.account_id.as_deref(), account_id);
    let same_email = crate::identity::same_identity(local.identity.email.as_deref(), email);
    Ok(((same_account || same_email) && local.tokens != *tokens).then_some(local))
}

/// The identity a live ZCode is serving: the provider account id, then the email.
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity.account_id.clone().or_else(|| identity.email.clone())
}

/// Capture both files so a failed switch can put them back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    capture(roots)
}

fn capture(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    let credentials = credential_path(roots);
    let settings = settings_path(roots);
    Ok(ClientSnapshot::Files {
        entries: vec![
            (credentials.clone(), read_bytes(&credentials)?),
            (settings.clone(), read_bytes(&settings)?),
        ],
    })
}

fn read_bytes(path: &Path) -> AccountResult<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AccountError::Io(error)),
    }
}

/// 一份解出来的会话。
struct StoredSession {
    provider: String,
    tokens: TokenSet,
    identity: Identity,
}

fn read_stored(path: &Path, keys: &Keys) -> AccountResult<Option<StoredSession>> {
    let Some(root) = read_json_file(path)? else {
        return Ok(None);
    };
    let field = |name: &str| open(&root, name, keys);
    // active_provider 决定读哪一组键；读不到说明这份文件不是 OAuth 会话。
    let Some(provider) = field(ACTIVE)? else {
        return Ok(None);
    };
    let Some(login_token) = field(&access_key(&provider))? else {
        return Ok(None);
    };
    let refresh_token = field(&refresh_key(&provider))?;
    let user_info =
        field(&user_key(&provider))?.and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let jwt = field(JWT)?;
    // bigmodel 的业务令牌：关联账号带来的那条优先于登录腿自己的。登录腿的令牌
    // 可能早已被上游判过期，而关联的那条才是官方客户端正在用的。
    let linked = match field(LINKED)? {
        Some(raw) if provider == BIGMODEL => linked_access_token(Some(&raw), user_info.as_ref()),
        _ => None,
    };
    let access_token = linked.unwrap_or(login_token);
    let expires_at = jwt
        .as_deref()
        .and_then(crate::identity::jwt_exp)
        .or_else(|| crate::identity::jwt_exp(&access_token));
    let tokens = TokenSet {
        access_token,
        refresh_token,
        id_token: jwt,
        expires_at,
        token_type: "Bearer".to_string(),
    };
    let identity = zcode::identity_of(&tokens, user_info.as_ref());
    Ok(Some(StoredSession {
        provider,
        tokens,
        identity,
    }))
}

/// `oauth:linked_bigmodel` 里那条业务令牌：`{userId, customerId, accessToken}`，
/// 并且必须属于当前登录的同一个用户——官方只在这种情况认它。
pub(crate) fn linked_access_token(raw: Option<&str>, user_info: Option<&Value>) -> Option<String> {
    let raw = raw?;
    let linked: Value = serde_json::from_str(raw).ok()?;
    let profile_id = user_info
        .and_then(|info| {
            ["id", "user_id"]
                .into_iter()
                .find_map(|key| info.get(key))
                .and_then(Value::as_str)
        })
        .map(str::trim)
        .filter(|id| !id.is_empty())?;
    if linked.get("userId").and_then(Value::as_str)?.trim() != profile_id {
        return None;
    }
    let customer_id = linked.get("customerId").and_then(Value::as_str)?.trim();
    let access_token = linked.get("accessToken").and_then(Value::as_str)?.trim();
    (!customer_id.is_empty() && !access_token.is_empty()).then(|| access_token.to_string())
}

/// 读一个 `enc:` 字段：缺失给 None，解不开就是错误（不能当成空）。
fn open(root: &Value, name: &str, keys: &Keys) -> AccountResult<Option<String>> {
    let Some(raw) = root.get(name).and_then(Value::as_str) else {
        return Ok(None);
    };
    store::open(keys, raw)
        .map(Some)
        .map_err(|error| match error {
            EncError::Format => AccountError::Client(format!(
                "ZCode 的 {name} 不是 enc:v1 / enc:v2 密文，跳过这条凭据"
            )),
            other => AccountError::Client(other.to_string()),
        })
}

fn existing_user_info(
    credentials: &Map<String, Value>,
    provider: &str,
    keys: &Keys,
) -> Option<Map<String, Value>> {
    let raw = credentials.get(&user_key(provider))?.as_str()?;
    let plain = store::open(keys, raw).ok()?;
    serde_json::from_str::<Value>(&plain)
        .ok()
        .and_then(|value| value.as_object().cloned())
}

/// 记录侧的身份（兼容无邮箱账号，并用令牌 claim 兜底）。
fn identity_of(request: &SwitchRequest<'_>) -> Identity {
    let inferred = zcode::identity_of(request.tokens, None);
    let email = request
        .email
        .map(str::trim)
        .filter(|email| email.contains('@'))
        .map(str::to_string)
        .or(inferred.email);
    let account_id = request
        .account_id
        .map(str::trim)
        .filter(|id| !id.is_empty() && !id.eq_ignore_ascii_case("unknown"))
        .map(str::to_string)
        .or(inferred.account_id);
    let display_name = Some(request.display_name.trim())
        .filter(|name| {
            !name.is_empty()
                && !name.eq_ignore_ascii_case(zcode::AGENT_ID)
                && !name.eq_ignore_ascii_case("unknown")
        })
        .map(str::to_string)
        .or(inferred.display_name)
        .or_else(|| email.clone());
    Identity {
        email,
        display_name,
        plan: None,
        account_id,
    }
}

fn user_info_conflicts(existing: &Map<String, Value>, target: &Identity) -> bool {
    let previous = zcode::identity_of(&TokenSet::default(), Some(&Value::Object(existing.clone())));
    let differs = |left: &Option<String>, right: &Option<String>| match (left, right) {
        (Some(left), Some(right)) => !crate::identity::same_identity(Some(left), Some(right)),
        _ => false,
    };
    if differs(&previous.account_id, &target.account_id)
        || differs(&previous.email, &target.email)
    {
        return true;
    }
    previous.account_id.is_some()
        && target.account_id.is_none()
        && !crate::identity::same_identity(previous.email.as_deref(), target.email.as_deref())
}

/// oauth:{provider}:user_info 的内容：写入 id/userId/username/displayName/email，
/// 同账号时保留已有扩展字段（如 rawProfile、avatarUrl）。
fn user_info_json(
    request: &SwitchRequest<'_>,
    existing: Option<Map<String, Value>>,
) -> Option<String> {
    let identity = identity_of(request);
    let mut map = match existing {
        Some(prev) if !user_info_conflicts(&prev, &identity) => prev,
        _ => Map::new(),
    };
    if let Some(account_id) = identity.account_id {
        map.insert("id".to_string(), json!(account_id));
        map.insert("userId".to_string(), json!(account_id));
    }
    if let Some(name) = identity.display_name {
        map.insert("username".to_string(), json!(name));
        map.insert("displayName".to_string(), json!(name));
    }
    match identity.email {
        Some(email) => {
            map.insert("email".to_string(), json!(email));
        }
        None => {
            map.remove("email");
        }
    }
    (!map.is_empty()).then(|| Value::Object(map).to_string())
}

#[cfg(test)]
#[path = "zcode_tests.rs"]
mod zcode_tests;
