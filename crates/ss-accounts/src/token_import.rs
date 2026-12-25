//! Reading a pasted token or credential JSON into a token set.
//!
//! Two shapes are accepted, because two are what people actually paste: a bare
//! access token, and the JSON a provider's own client keeps on disk. snake_case
//! and camelCase both count - Codex writes access_token, Cursor's storage is
//! accessToken - and a nested "tokens" / "token" object (Codex's auth.json,
//! Antigravity's go-keyring payload) is descended into.
//!
//! Antigravity also pastes the macOS Keychain value verbatim, which is
//! `go-keyring-base64:` + base64(that JSON); the wrapper is unwrapped first.
//!
//! Nothing here trades a refresh token for a new one: a Google refresh would
//! invalidate the same grant in the client, so an import copies what is on disk.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use crate::credential::CredentialKind;
use crate::oauth::agents::opencode::OpencodeState;
use crate::oauth::{Identity, TokenSet};

use crate::error::{AccountError, AccountResult};
use crate::identity;

/// One pasted credential, ready to become an account row.
pub(crate) struct ImportedToken {
    pub tokens: TokenSet,
    /// OAuth 令牌还是 API key：OpenCode 两种都收，别的 agent 只有前一种。
    pub credential_kind: CredentialKind,
    pub identity: Identity,
    /// Provider-private context the credential came with, when it did.
    pub provider_state: Option<serde_json::Value>,
}

impl std::fmt::Debug for ImportedToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ImportedToken")
            .field("identity", &self.identity)
            .field("credential_kind", &self.credential_kind)
            .field("tokens", &"<redacted>")
            .finish()
    }
}

/// Parse a pasted token or credential JSON for the agent.
pub(crate) fn parse(agent: &str, payload: &str) -> AccountResult<ImportedToken> {
    let text = payload.trim();
    if text.is_empty() {
        return Err(AccountError::Client(
            "paste an access token or a credential JSON".to_string(),
        ));
    }
    let text = unwrap_keychain(text)?;
    let text = if agent == "zcode" && text.starts_with("enc:") {
        open_zcode_value(&zcode_keys(), &text)?
    } else {
        text
    };
    if text.trim_start().starts_with('{') {
        let mut root: Value = serde_json::from_str(&text)?;
        if agent == "zcode" {
            parse_zcode_json(&root)
        } else if agent == "opencode" {
            parse_opencode_json(&root)
        } else {
            // WorkBuddy 客户端开着凭据保护时，粘贴的是它的加密信封：用本机客户端的主密钥开
            // （见 `switch::workbuddy::open_pasted`）。
            crate::switch::workbuddy::open_pasted(agent, &mut root)?;
            parse_json(agent, &root)
        }
    } else {
        let provider_state =
            (agent == "zcode").then(|| crate::oauth::agents::zcode::provider_state("zai"));
        build(
            agent,
            Fields {
                access_token: text,
                provider_state,
                // OpenCode 的裸字符串是一枚 API key（官方的另一种认证方式），不是访问令牌。
                credential_kind: if agent == "opencode" {
                    CredentialKind::ApiKey
                } else {
                    CredentialKind::OAuth
                },
                ..Fields::default()
            },
        )
    }
}

/// OpenCode 的凭据 JSON：官方客户端 `credential` 表里一行的值，`opencode auth export` 的
/// 一行（值在 `value` 里），或旧版 `auth.json` 里挂在 `opencode` / `opencode-go` 下的那一条。
/// `type` 说是哪一种：`key`（与旧版的 `api`、`wellknown`）是 API key，`oauth` 是设备授权的
/// 那一套令牌。形状按官方客户端 2.5.1 的迁移与 `Credential` schema 钉。
fn parse_opencode_json(root: &Value) -> AccountResult<ImportedToken> {
    let legacy = ["opencode", "opencode-go"]
        .into_iter()
        .find_map(|key| root.get(key))
        .filter(|node| node.is_object());
    let node = root
        .get("value")
        .filter(|value| value.is_object() && value.get("type").is_some())
        .unwrap_or(root);
    let (node, kind) = match node.get("type").and_then(Value::as_str) {
        Some(kind) => (node, kind),
        // 没说种类：旧版 `auth.json` 的那一条，或者只是一套没贴全的令牌。
        None => match legacy {
            Some(node) => (
                node,
                node.get("type").and_then(Value::as_str).unwrap_or("oauth"),
            ),
            None if text_field(root, &["access_token", "accessToken"]).is_some() => (root, "oauth"),
            None => return Err(no_opencode_credential()),
        },
    };
    let field = |keys: &[&str]| text_field(node, keys);
    match kind {
        "key" | "api" => api_key(field(&["key"]).ok_or_else(no_opencode_credential)?),
        // 旧版 `wellknown` 的令牌就是 key 本身（官方迁移也是这么搬的）。
        "wellknown" => api_key(
            field(&["token"])
                .or_else(|| field(&["key"]))
                .ok_or_else(no_opencode_credential)?,
        ),
        "oauth" => {
            let metadata = node.get("metadata");
            let meta = |keys: &[&str]| {
                metadata
                    .and_then(|metadata| text_field(metadata, keys))
                    .or_else(|| field(keys))
            };
            let state = OpencodeState {
                org_id: meta(&["orgID", "org_id"]),
                org_name: meta(&["orgName", "org_name"]),
                zen_denied_at: None,
            };
            build(
                "opencode",
                Fields {
                    access_token: field(&["access", "access_token", "accessToken"])
                        .ok_or_else(no_opencode_credential)?,
                    refresh_token: field(&["refresh", "refresh_token", "refreshToken"]),
                    // 官方记毫秒；旧版的 `expires` 与新版同名。
                    expires_at: timestamp_field(node, &["expires", "expires_at", "expiresAt"]),
                    account_id: meta(&["accountID", "accountId", "account_id"]),
                    email: meta(&["email"]),
                    provider_state: Some(state.to_value()),
                    ..Fields::default()
                },
            )
        }
        _ => Err(no_opencode_credential()),
    }
}

fn api_key(key: String) -> AccountResult<ImportedToken> {
    build(
        "opencode",
        Fields {
            access_token: key,
            credential_kind: CredentialKind::ApiKey,
            ..Fields::default()
        },
    )
}

fn no_opencode_credential() -> AccountError {
    AccountError::Client("the pasted JSON carries no OpenCode credential".to_string())
}

/// 把 `go-keyring-base64:` 包装剥掉（Antigravity 的 macOS Keychain / Windows WinCred 值）。
fn unwrap_keychain(text: &str) -> AccountResult<String> {
    let prefix = crate::switch::antigravity_credential::KEYCHAIN_PREFIX;
    let Some(encoded) = text.strip_prefix(prefix) else {
        return Ok(text.to_string());
    };
    let decoded = STANDARD.decode(encoded.trim()).map_err(|error| {
        AccountError::Client(format!("粘贴的 Keychain 凭据解码失败: {error}"))
    })?;
    String::from_utf8(decoded).map_err(|_| {
        AccountError::Client("粘贴的 Keychain 凭据不是有效 UTF-8".to_string())
    })
}

/// 粘贴进来的 ZCode 密文按本机的密钥解：v1 用回退材料，v2 还会去系统钥匙串
/// 或托管密钥取密钥（所以 `os` 源的值只在同一台机器的同一路径下解得开）。
fn zcode_keys() -> crate::switch::zcode_store::Keys {
    let roots = crate::switch::paths::PathRoots::from_env();
    crate::switch::zcode_store::Keys::resolve(
        &roots,
        &crate::switch::paths::zcode_credentials_path(&roots),
    )
}

fn open_zcode_value(
    keys: &crate::switch::zcode_store::Keys,
    raw: &str,
) -> AccountResult<String> {
    if !raw.starts_with("enc:") {
        return Ok(raw.to_string());
    }
    crate::switch::zcode_store::open(keys, raw)
        .map_err(|error| AccountError::Client(error.to_string()))
}

/// The expiry spellings the clients on disk actually use: `expires_at`/`expiry`
/// from the OAuth clients, `expiry_date` (in milliseconds) from Google's own
/// credential files.
const EXPIRY_KEYS: [&str; 4] = ["expires_at", "expiresAt", "expiry", "expiry_date"];

/// Every field a paste may carry, before the token itself fills in the rest.
///
/// 凭据池的导入（[`crate::pool`]）也拿它拼字段：同一个 `build` 收尾，身份从令牌里补、
/// API key 不带刷新令牌这些规矩只写一处。
#[derive(Default)]
pub(crate) struct Fields {
    pub(crate) access_token: String,
    pub(crate) credential_kind: CredentialKind,
    pub(crate) refresh_token: Option<String>,
    pub(crate) id_token: Option<String>,
    pub(crate) expires_at: Option<i64>,
    pub(crate) account_id: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) display_name: Option<String>,
    pub(crate) plan: Option<String>,
    pub(crate) provider_state: Option<Value>,
}

fn parse_zcode_json(root: &Value) -> AccountResult<ImportedToken> {
    let session = nested_session("zcode", root);
    let key = std::cell::OnceCell::new();
    let get_key = || key.get_or_init(zcode_keys);
    let decode = |raw: &str| -> AccountResult<Option<String>> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let plain = if trimmed.starts_with("enc:") {
            open_zcode_value(get_key(), trimmed)?
        } else {
            trimmed.to_string()
        };
        Ok(Some(plain).filter(|value| !value.trim().is_empty()))
    };
    let zcode_field = |keys: &[&str]| -> AccountResult<Option<String>> {
        for scope in [session, root] {
            for k in keys {
                if let Some(raw) = scope.get(*k).and_then(Value::as_str)
                    && let Some(val) = decode(raw)?
                {
                    return Ok(Some(val));
                }
            }
        }
        Ok(None)
    };
    let inferred_provider = zcode_field(&["oauth:active_provider", "provider", "active_provider", "oauthProvider"])?
        .or_else(|| {
            if session.get("oauth:bigmodel:access_token").is_some()
                || root.get("oauth:bigmodel:access_token").is_some()
            {
                Some("bigmodel".to_string())
            } else if session.get("oauth:zai:access_token").is_some()
                || root.get("oauth:zai:access_token").is_some()
            {
                Some("zai".to_string())
            } else {
                None
            }
        });
    let provider = crate::oauth::agents::zcode::normalize_provider(inferred_provider.as_deref())
        .map_err(|error| AccountError::Client(error.to_string()))?;

    let access_key = format!("oauth:{provider}:access_token");
    let refresh_key = format!("oauth:{provider}:refresh_token");
    let user_key = format!("oauth:{provider}:user_info");

    let id_token = zcode_field(&["zcodejwttoken", "zcodeJwtToken", "id_token", "idToken", "jwt"])?;
    let login_token = zcode_field(&[&access_key, "access_token", "accessToken", "token"])?
        .or_else(|| id_token.clone());
    let refresh_token = zcode_field(&[&refresh_key, "refresh_token", "refreshToken"])?;

    let user_info = [session, root].into_iter().find_map(|scope| {
        for k in [user_key.as_str(), "user_info", "userInfo"] {
            match scope.get(k) {
                Some(Value::Object(_)) => return scope.get(k).cloned(),
                Some(Value::String(raw)) => {
                    if let Ok(Some(decoded)) = decode(raw)
                        && let Ok(parsed) = serde_json::from_str::<Value>(&decoded)
                    {
                        return Some(parsed);
                    }
                }
                _ => {}
            }
        }
        None
    });

    // bigmodel 家族的业务令牌：关联账号带来的那条优先于登录腿自己的，与本机导入同一口径。
    let linked = if provider == "bigmodel" {
        zcode_field(&["oauth:linked_bigmodel"])?.and_then(|raw| {
            crate::switch::zcode::linked_access_token(Some(&raw), user_info.as_ref())
        })
    } else {
        None
    };
    let access_token = linked.or(login_token).ok_or_else(|| {
        AccountError::Client("the pasted JSON carries no access token".to_string())
    })?;

    let token_preview = TokenSet {
        access_token: access_token.clone(),
        refresh_token: refresh_token.clone(),
        id_token: id_token.clone(),
        expires_at: None,
        token_type: "Bearer".to_string(),
    };
    let zcode_identity = crate::oauth::agents::zcode::identity_of(&token_preview, user_info.as_ref());
    let email = zcode_field(&["email", "cachedEmail"])?.or(zcode_identity.email);
    let display_name = zcode_field(&["display_name", "displayName", "name"])?
        .or(zcode_identity.display_name);
    let account_id = zcode_field(&["account_id", "accountId", "authId", "userId", "user_id"])?
        .or(zcode_identity.account_id);

    let expires_at = timestamp_field(session, &EXPIRY_KEYS)
        .or_else(|| timestamp_field(root, &EXPIRY_KEYS))
        .or_else(|| id_token.as_deref().and_then(identity::jwt_exp));

    build(
        "zcode",
        Fields {
            access_token,
            credential_kind: CredentialKind::OAuth,
            refresh_token,
            id_token,
            expires_at,
            account_id,
            email,
            display_name,
            plan: None,
            provider_state: Some(crate::oauth::agents::zcode::provider_state(provider)),
        },
    )
}

fn parse_json(agent: &str, root: &Value) -> AccountResult<ImportedToken> {
    let session = nested_session(agent, root);
    let access_keys: &[&str] = match agent {
        "devin-desktop" => &[
            "windsurf_api_key",
            "windsurfApiKey",
            "sessionToken",
            "session_token",
            "apiKey",
            "api_key",
            "auth1Token",
            "access_token",
            "accessToken",
            "token",
            "key",
        ],
        "grok" => &["access_token", "accessToken", "token", "key"],
        _ => &["access_token", "accessToken", "token"],
    };
    let access_token = text_from(session, root, access_keys).ok_or_else(|| {
        AccountError::Client("the pasted JSON carries no access token".to_string())
    })?;
    let account_id = text_from(
        session,
        root,
        &[
            "account_id",
            "accountId",
            "authId",
            "user_id",
            "userId",
            "principal_id",
            "principalId",
            "sub",
        ],
    )
    .or_else(|| {
        (agent == "kiro")
            .then(|| text_from(session, root, &["profileArn", "profile_arn"]))
            .flatten()
    })
    // WorkBuddy 的账号在文件自己的 `account` 块里，不在 `auth` 那一层。
    .or_else(|| {
        (agent == "workbuddy")
            .then(|| workbuddy_account_field(root, &["uid"]))
            .flatten()
    });
    let email = text_from(session, root, &["email", "cachedEmail", "loginHint"]);
    let display_name = text_from(session, root, &["display_name", "displayName", "name"])
        .or_else(|| {
            (agent == "grok")
                .then(|| grok_full_name(session).or_else(|| grok_full_name(root)))
                .flatten()
        })
        .or_else(|| {
            (agent == "workbuddy")
                .then(|| workbuddy_account_field(root, &["nickname", "phoneNumber"]))
                .flatten()
        });
    let plan = (agent == "claude-code")
        .then(|| text_from(session, root, &["subscriptionType", "rateLimitTier"]))
        .flatten();
    let provider_state = match agent {
        "kiro" => kiro_state_from(session, root),
        "devin-desktop" => crate::switch::devin::provider_state_from(
            text_from(session, root, &["apiServerUrl", "api_server_url"]).as_deref(),
            text_from(session, root, &["devinWebappHost", "devin_webapp_host"]).as_deref(),
            text_from(session, root, &["devinApiUrl", "devin_api_url"]).as_deref(),
        ),
        "workbuddy" => crate::oauth::agents::workbuddy::WorkbuddyState {
            uid: account_id.clone(),
            domain: text_from(session, root, &["domain"]),
            client_profile: None,
        }
        .to_value(),
        "claude-code" => plan
            .as_ref()
            .map(|tier| serde_json::json!({ "plan": tier })),
        _ => None,
    };

    build(
        agent,
        Fields {
            access_token,
            credential_kind: CredentialKind::OAuth,
            refresh_token: text_from(session, root, &["refresh_token", "refreshToken"]),
            id_token: text_from(session, root, &["id_token", "idToken"]),
            expires_at: timestamp_field(session, &EXPIRY_KEYS)
                .or_else(|| timestamp_field(root, &EXPIRY_KEYS)),
            account_id,
            email,
            display_name,
            plan,
            provider_state,
        },
    )
}

fn kiro_state_from(session: &Value, root: &Value) -> Option<Value> {
    crate::oauth::agents::kiro::KiroState {
        client_id: text_from(session, root, &["clientId", "client_id"]),
        client_secret: text_from(session, root, &["clientSecret", "client_secret"]),
        region: text_from(session, root, &["region", "idcRegion", "idc_region"]),
        start_url: text_from(
            session,
            root,
            &["issuerUrl", "issuer_url", "startUrl", "start_url"],
        ),
        profile_arn: text_from(session, root, &["profileArn", "profile_arn"]),
    }
    .to_value()
}

fn grok_full_name(value: &Value) -> Option<String> {
    let first = text_field(value, &["first_name", "firstName"]);
    let last = text_field(value, &["last_name", "lastName"]);
    match (first, last) {
        (Some(f), Some(l)) => Some(format!("{f} {l}")),
        (Some(f), None) => Some(f),
        (None, Some(l)) => Some(l),
        (None, None) => None,
    }
}

/// A field of the `account` block a WorkBuddy client file carries next to `auth`.
fn workbuddy_account_field(root: &Value, keys: &[&str]) -> Option<String> {
    text_field(root.get("account")?, keys)
}

fn text_from(session: &Value, root: &Value, keys: &[&str]) -> Option<String> {
    text_field(session, keys).or_else(|| text_field(root, keys))
}

/// The nested session object, when the payload carries one.
fn nested_session<'a>(agent: &str, root: &'a Value) -> &'a Value {
    if agent == "grok" {
        let scope = crate::oauth::agents::grok::scope_key();
        if let Some(entry) = root.get(&scope).filter(|value| value.is_object()) {
            return entry;
        }
        if let Some(map) = root.as_object()
            && let Some(entry) = map.iter().find_map(|(k, v)| {
                (k.starts_with("https://auth.x.ai::") && v.is_object()).then_some(v)
            })
        {
            return entry;
        }
    }
    if agent == "claude-code"
        && let Some(entry) = root.get("claudeAiOauth").filter(|value| value.is_object())
    {
        return entry;
    }
    // WorkBuddy 客户端的文件：令牌在 `auth` 块里，账号在旁边的 `account` 块里。
    if agent == "workbuddy"
        && let Some(entry) = root.get("auth").filter(|value| value.is_object())
    {
        return entry;
    }
    ["tokens", "token"]
        .into_iter()
        .find_map(|key| root.get(key).filter(|value| value.is_object()))
        .unwrap_or(root)
}

pub(crate) fn build(agent: &str, fields: Fields) -> AccountResult<ImportedToken> {
    let access_token = fields.access_token.trim().to_string();
    if crate::switch::cursor::is_safe_storage_ciphertext(&access_token) {
        return Err(AccountError::Client(
            "粘贴的 Grok Build 令牌是本地加密密文（cursor-safe-storage:v1:），请改用「本地导入」或粘贴 cursor.accessToken 明文令牌"
                .to_string(),
        ));
    }
    let refresh_token = clean(fields.refresh_token)
        .filter(|token| !crate::switch::cursor::is_safe_storage_ciphertext(token));
    let id_token = clean(fields.id_token);
    let account_id = clean(fields.account_id)
        .or_else(|| provider_account_id(agent, &access_token, id_token.as_deref()));
    let email = clean(fields.email)
        .or_else(|| identity::jwt_email(&access_token))
        .or_else(|| id_token.as_deref().and_then(identity::jwt_email));
    let expires_at = fields.expires_at.or_else(|| identity::jwt_exp(&access_token));
    if agent == "grok" && email.is_none() && account_id.is_none() && expires_at.is_none() {
        return Err(AccountError::Client(
            "Grok 裸不透明令牌缺少可还原的元数据（email / user_id / expires_at），请改用 OAuth 登录、本地导入，或粘贴包含上述字段的 ~/.grok/auth.json"
                .to_string(),
        ));
    }
    let display_name = clean(fields.display_name).or_else(|| email.clone());
    // API key 不是一套会话：没有刷新令牌，也没有过期时刻可言（粘贴的 JSON 里带了也不算）。
    let (refresh_token, expires_at) = match fields.credential_kind {
        CredentialKind::OAuth => (refresh_token, expires_at),
        CredentialKind::ApiKey => (None, None),
    };
    Ok(ImportedToken {
        tokens: TokenSet {
            expires_at,
            access_token,
            refresh_token,
            id_token,
            token_type: "Bearer".to_string(),
        },
        credential_kind: fields.credential_kind,
        identity: Identity {
            email,
            display_name,
            plan: clean(fields.plan),
            account_id,
        },
        provider_state: fields.provider_state,
    })
}

/// The provider's own account id, when the tokens themselves attest one.
fn provider_account_id(agent: &str, access_token: &str, id_token: Option<&str>) -> Option<String> {
    crate::Agent::from_id(agent)
        .ok()
        .and_then(|parsed| (crate::agents::spec(parsed).provider_account_id)(access_token, id_token))
}

pub(crate) fn text_field(root: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        root.get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    })
}

/// An expiry time: epoch seconds / milliseconds as a number or numeric string,
/// or RFC 3339 (Antigravity writes the latter).
pub(crate) fn timestamp_field(root: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|key| {
        let value = root.get(*key)?;
        if let Some(number) = value.as_i64() {
            return Some(epoch_seconds(number));
        }
        let text = value.as_str()?.trim();
        if let Ok(number) = text.parse::<i64>() {
            return Some(epoch_seconds(number));
        }
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|at| at.timestamp())
    })
}

/// Providers disagree: the OAuth module counts unix seconds, some clients store
/// milliseconds. Anything past 1973-in-milliseconds is treated as milliseconds.
fn epoch_seconds(raw: i64) -> i64 {
    if raw > 100_000_000_000 {
        raw / 1000
    } else {
        raw
    }
}

fn clean(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
#[path = "token_import_tests.rs"]
mod token_import_tests;
