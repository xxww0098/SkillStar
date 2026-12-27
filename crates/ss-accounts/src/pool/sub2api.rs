//! sub2api 的账号导出（后台「导出账号数据」，`GET /api/v1/admin/accounts/data`）。
//!
//! 那边账号的 `credentials` 在它的管理 API 里一律脱敏，导出是唯一拿得到令牌的通道，而它要
//! 管理员本人过 2FA step-up——所以这里不调它的 API，只认用户下载下来的那一份。
//!
//! 形状读自 sub2api `main`（`fd2cd2e`）的 `DataPayload` / `DataAccount`
//! （`backend/internal/handler/admin/account_data.go`）与各家写凭据的地方。没见过真实文件，
//! 夹具是照这些合成的。`credentials` 里与导入有关的键：
//!
//! | `platform` / `type` | 键 | 出处 |
//! | --- | --- | --- |
//! | `anthropic` / `oauth` | `access_token` `refresh_token` `expires_at`（unix 秒） | `internal/service/oauth_refresh_api.go` 的 `BuildClaudeAccountCredentials` |
//! | `openai` / `oauth` | `access_token` `refresh_token` `id_token` `expires_at`（RFC 3339）`email` `chatgpt_account_id` `plan_type` | `internal/service/openai_oauth_service.go` 的 `BuildAccountCredentials` |
//! | `antigravity` / `oauth` | `access_token` `refresh_token` `expires_at`（unix 秒）`email` `project_id` `plan_type` | `internal/service/antigravity_oauth_service.go` 的 `BuildAccountCredentials` |
//! | `grok` / `oauth` | `access_token` `refresh_token` `id_token` `expires_at`（RFC 3339）`email` `sub` | `internal/service/grok_oauth_service.go` 的 `BuildAccountCredentials` |
//! | `opencode_go` / `apikey` | `api_key` | `internal/service/opencode_go_usage.go` |
//!
//! 邮箱各家放得不一样：openai / antigravity / grok 在 `credentials.email`，anthropic 在
//! `extra.email_address`（前端 `useAccountOAuth.ts` 建账号时放的）。四个位置都认。

use serde_json::Value;

use super::{PoolEntry, PoolRead, PoolSkipReason, expand_tilde, read_limited, skipped};
use crate::credential::CredentialKind;
use crate::error::{AccountError, AccountResult};
use crate::switch::PathRoots;
use crate::token_import::{Fields, build, text_field, timestamp_field};
use crate::Agent;

/// 一份导出的读取上限。账号再多也只是令牌与几个字段，几百个账号不过几百 KB。
const MAX_EXPORT_BYTES: u64 = 16 * 1024 * 1024;

/// 带不进来的一条：原因，加上给日志看的一句。
type Skip = (PoolSkipReason, String);

fn unreadable(detail: impl Into<String>) -> Skip {
    (PoolSkipReason::Unreadable, detail.into())
}

fn not_export() -> AccountError {
    AccountError::Client(
        "不是 sub2api 导出的账号数据：里面没有 accounts".to_string(),
    )
}

/// Read one entry from a sub2api export by its scan key (`{index}:...`),
/// skipping JWT decoding and conversion for all other entries.
pub(super) fn read_one(roots: &PathRoots, input: &str, key: &str) -> AccountResult<Option<PoolEntry>> {
    let Some(idx_str) = key.split(':').next() else {
        return Ok(None);
    };
    let Ok(index) = idx_str.parse::<usize>() else {
        return Ok(None);
    };
    let text = load(roots, input)?;
    let root: Value = serde_json::from_str(&text)
        .map_err(|_| AccountError::Client("这不是一份 JSON：要 sub2api 导出的账号数据".to_string()))?;
    let accounts = accounts_of(&root)?;
    let Some(account) = accounts.get(index) else {
        return Ok(None);
    };
    match parse(index, account) {
        Ok(entry) if entry.key == key => Ok(Some(entry)),
        _ => Ok(None),
    }
}

pub(super) fn read(roots: &PathRoots, input: &str) -> AccountResult<PoolRead> {
    let text = load(roots, input)?;
    let root: Value = serde_json::from_str(&text)
        .map_err(|_| AccountError::Client("这不是一份 JSON：要 sub2api 导出的账号数据".to_string()))?;
    let accounts = accounts_of(&root)?;
    let mut read = PoolRead::default();
    for (index, account) in accounts.iter().enumerate() {
        let origin = account_name(account).unwrap_or_else(|| format!("#{}", index + 1));
        match parse(index, account) {
            Ok(entry) => read.entries.push(entry),
            Err((reason, detail)) => read.skipped.push(skipped(origin, reason, detail)),
        }
    }
    Ok(read)
}

/// 导出的载荷本身；被人连响应信封一起存下来的 `{"data": {…}}`；裸数组；单个账号。
fn accounts_of(root: &Value) -> AccountResult<&[Value]> {
    let mut payload = root;
    if let Some(data) = root.get("data")
        && data.get("accounts").is_some()
    {
        payload = data;
    }
    if let Some(accounts) = payload.get("accounts").and_then(Value::as_array) {
        return Ok(accounts);
    }
    if let Some(accounts) = root.as_array() {
        return Ok(accounts);
    }
    if root.get("platform").is_some() && root.get("credentials").is_some() {
        return Ok(std::slice::from_ref(root));
    }
    Err(not_export())
}

/// 贴进来的 JSON 原样用；否则当成文件路径读。
fn load(roots: &PathRoots, input: &str) -> AccountResult<String> {
    let trimmed = input.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Ok(trimmed.to_string());
    }
    if trimmed.is_empty() {
        return Err(AccountError::Client(
            "填 sub2api 导出文件的路径，或把导出的 JSON 贴进来".to_string(),
        ));
    }
    let path = expand_tilde(roots, trimmed);
    let bytes = read_limited(&path, MAX_EXPORT_BYTES).map_err(|error| match error {
        AccountError::Io(inner) if inner.kind() == std::io::ErrorKind::NotFound => {
            AccountError::Client(format!(
                "找不到 sub2api 的导出文件：{}",
                path.display()
            ))
        }
        other => other,
    })?;
    String::from_utf8(bytes).map_err(|_| {
        AccountError::Client(format!("{} 不是 UTF-8 文本", path.display()))
    })
}

fn account_name(account: &Value) -> Option<String> {
    text_field(account, &["name"])
}

fn parse(index: usize, account: &Value) -> Result<PoolEntry, Skip> {
    if !account.is_object() {
        return Err(unreadable("不是 JSON 对象"));
    }
    let platform = text_field(account, &["platform"]).unwrap_or_default();
    let kind = text_field(account, &["type"]).unwrap_or_default();
    if platform.is_empty() {
        return Err(unreadable("没有 platform，认不出是哪家的账号"));
    }
    let Some(credentials) = account.get("credentials").filter(|value| value.is_object()) else {
        return Err(unreadable("没有 credentials"));
    };
    let extra = account.get("extra").filter(|value| value.is_object());
    let spelled = if kind.is_empty() {
        platform.clone()
    } else {
        format!("{platform}/{kind}")
    };
    let agent = match (platform.to_ascii_lowercase().as_str(), kind.to_ascii_lowercase().as_str())
    {
        ("anthropic", "oauth") => Agent::ClaudeCode,
        ("openai", "oauth") => Agent::Codex,
        ("antigravity", "oauth") => Agent::Antigravity,
        ("grok", "oauth") => Agent::Grok,
        ("opencode_go", "apikey") => Agent::Opencode,
        // 客户端对得上，凭据的种类导不了：只够推理的 setup-token、别种 API key。
        ("anthropic" | "openai" | "antigravity" | "grok" | "opencode_go", _) => {
            return Err((PoolSkipReason::UnsupportedKind, spelled));
        }
        // gemini（D-119 已移除）与其余供应商平台：没有对应的客户端。
        (_, _) => return Err((PoolSkipReason::UnsupportedAgent, spelled)),
    };
    let optional = |key: &str| text_field(credentials, &[key]);
    let required = |key: &str| {
        text_field(credentials, &[key]).ok_or_else(|| unreadable(format!("没有 {key}")))
    };
    let expires_at = timestamp_field(credentials, &["expires_at"]);
    let email = || {
        ["email", "email_address"]
            .into_iter()
            .find_map(|key| text_field(credentials, &[key]))
            .or_else(|| {
                extra.and_then(|extra| {
                    ["email_address", "email"]
                        .into_iter()
                        .find_map(|key| text_field(extra, &[key]))
                })
            })
    };
    let (fields, plan) = match agent {
        Agent::ClaudeCode => (
            Fields {
                access_token: required("access_token")?,
                refresh_token: optional("refresh_token"),
                expires_at,
                email: email(),
                ..Fields::default()
            },
            None,
        ),
        Agent::Codex => (
            Fields {
                access_token: required("access_token")?,
                refresh_token: optional("refresh_token"),
                id_token: optional("id_token"),
                expires_at,
                email: email(),
                account_id: optional("chatgpt_account_id"),
                ..Fields::default()
            },
            optional("plan_type"),
        ),
        // 带着项目 id 进 provider_state：读额度时直接用，省掉一次建项。
        Agent::Antigravity => {
            let state = crate::usage::fetch::antigravity::provider_state(
                optional("project_id").as_deref(),
                None,
                false,
            );
            (
                Fields {
                    access_token: required("access_token")?,
                    refresh_token: optional("refresh_token"),
                    expires_at,
                    email: email(),
                    provider_state: state
                        .as_object()
                        .is_some_and(|state| !state.is_empty())
                        .then_some(state),
                    ..Fields::default()
                },
                optional("plan_type"),
            )
        }
        Agent::Grok => (
            Fields {
                access_token: required("access_token")?,
                refresh_token: optional("refresh_token"),
                id_token: optional("id_token"),
                expires_at,
                email: email(),
                account_id: optional("sub"),
                ..Fields::default()
            },
            None,
        ),
        // 官方 integration 的那一种「API key (service account)」（D-136）：不过期、不刷新。
        Agent::Opencode => (
            Fields {
                access_token: required("api_key")?,
                credential_kind: CredentialKind::ApiKey,
                ..Fields::default()
            },
            None,
        ),
        _ => return Err((PoolSkipReason::UnsupportedAgent, spelled)),
    };
    let imported = build(agent.id(), fields).map_err(|error| unreadable(error.to_string()))?;
    // 句柄是「第几条 + 叫什么」：导出文件换了之后同一条还在不在，导入时按它对得上。
    Ok(PoolEntry {
        key: format!("{index}:{}", account_name(account).unwrap_or_default()),
        origin: account_name(account).unwrap_or_else(|| format!("#{}", index + 1)),
        agent,
        imported,
        plan,
    })
}

#[cfg(test)]
#[path = "sub2api_tests.rs"]
mod tests;
