//! CLIProxyAPI（下称 CPA）的凭据目录：一个账号一个明文 JSON，`type` 写明是哪家。
//!
//! 形状读自 CPA `v8` 分支（`bdfbde6`）：文件是它的 `Auth.Metadata` 摊平的一层，各家的键
//! 取自各家的存储结构体。没见过真实文件，夹具是照这些结构体合成的。
//!
//! | `type` | 键 | 出处 |
//! | --- | --- | --- |
//! | `codex` | `access_token` `refresh_token` `id_token` `account_id` `email` `expired` `plan_type` | `internal/auth/codex/token.go` 的 `CodexTokenStorage` |
//! | `claude` | `access_token` `refresh_token` `email` `expired` `rate_limit_tier` | `internal/auth/claude/token.go` 的 `ClaudeTokenStorage` |
//! | `antigravity` | `access_token` `refresh_token` `expired` `email` `project_id` `paid_tier` | `sdk/auth/antigravity.go` 的 `BuildAntigravityAuthWithTier` |
//! | `xai` | `access_token` `refresh_token` `id_token` `expired` `email` `sub` | `internal/auth/xai/token.go` 的 `TokenStorage` |
//! | `devin` | `api_key` `session_token` `user_name` `email` `plan` `base_url` | `internal/auth/devin/record.go` 的 `CreateAuthRecord` |
//!
//! 目录默认 `~/.cli-proxy-api`（CPA 自己的默认 `auth-dir`）。这里只读：不写、不改名、不删。

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{PoolEntry, PoolRead, PoolSkipReason, expand_tilde, read_limited, skipped};
use crate::error::{AccountError, AccountResult};
use crate::switch::{PathRoots, paths};
use crate::token_import::{Fields, build, text_field, timestamp_field};
use crate::Agent;

/// 一份凭据文件的读取上限。真实文件只有几 KB；超出的一律当作指错了目录。
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// 带不进来的一条：原因，加上给日志看的一句。
type Skip = (PoolSkipReason, String);

fn unreadable(detail: impl Into<String>) -> Skip {
    (PoolSkipReason::Unreadable, detail.into())
}

pub(super) fn read(roots: &PathRoots, input: &str) -> AccountResult<PoolRead> {
    // 空输入就是 CPA 自己的默认目录；填了的才认填的那一个。
    let target = resolve_target(roots, input);
    let mut read = PoolRead::default();
    for (name, path) in credential_files(&target)? {
        match parse_file(&name, &path) {
            Ok(entry) => read.entries.push(entry),
            Err((reason, detail)) => read.skipped.push(skipped(name, reason, detail)),
        }
    }
    Ok(read)
}

/// Read a single CLIProxyAPI credential file by its scan key, avoiding
/// re-parsing all `M` files in `auth-dir` on every item of a batch import.
pub(super) fn read_one(roots: &PathRoots, input: &str, key: &str) -> AccountResult<Option<PoolEntry>> {
    if key.is_empty()
        || key.contains('/')
        || key.contains('\\')
        || key.contains("..")
        || !key.to_ascii_lowercase().ends_with(".json")
    {
        return Ok(None);
    }
    let target = resolve_target(roots, input);
    let metadata = std::fs::metadata(&target).map_err(|error| missing(&target, &error))?;
    let path = if metadata.is_dir() {
        target.join(key)
    } else if metadata.is_file() && file_name(&target) == key {
        target
    } else {
        return Ok(None);
    };
    if !path.is_file() {
        return Ok(None);
    }
    match parse_file(key, &path) {
        Ok(entry) => Ok(Some(entry)),
        Err((_, _)) => Ok(None),
    }
}

fn resolve_target(roots: &PathRoots, input: &str) -> PathBuf {
    if input.trim().is_empty() {
        paths::cli_proxy_api_auth_dir(roots)
    } else {
        expand_tilde(roots, input)
    }
}

/// 指着目录就列第一层的 `*.json`，按文件名排（扫两次得到同一份清单）；指着单个文件的
/// 就它一个。
fn credential_files(target: &Path) -> AccountResult<Vec<(String, PathBuf)>> {
    let metadata = std::fs::metadata(target).map_err(|error| missing(target, &error))?;
    if !metadata.is_dir() {
        if metadata.is_file() {
            return Ok(vec![(file_name(target), target.to_path_buf())]);
        }
        return Err(AccountError::Client(format!(
            "{} 不是目录也不是文件",
            target.display()
        )));
    }
    let listed =
        std::fs::read_dir(target).map_err(|error| unreadable_dir(target, &error))?;
    let mut files = Vec::new();
    for entry in listed {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                // 列不出来的那一条跳过，别让一个坏条目挡住整个目录；记一笔，不静默。
                tracing::warn!(
                    target: "accounts",
                    dir = %target.display(),
                    error = %error,
                    "an entry of the CLIProxyAPI credential directory could not be listed; skipped"
                );
                continue;
            }
        };
        let path = entry.path();
        if is_json(&path) && path.is_file() {
            files.push((file_name(&path), path));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn missing(target: &Path, error: &std::io::Error) -> AccountError {
    if error.kind() == std::io::ErrorKind::NotFound {
        AccountError::Client(format!(
            "找不到 CLIProxyAPI 的账号目录或凭据文件：{}。目录不在默认位置的，把它的 auth-dir 填进来",
            target.display()
        ))
    } else {
        unreadable_dir(target, error)
    }
}

fn unreadable_dir(target: &Path, error: &std::io::Error) -> AccountError {
    AccountError::Io(std::io::Error::new(
        error.kind(),
        format!("{}: {error}", target.display()),
    ))
}

fn is_json(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn parse_file(name: &str, path: &Path) -> Result<PoolEntry, Skip> {
    let bytes =
        read_limited(path, MAX_FILE_BYTES).map_err(|error| unreadable(error.to_string()))?;
    let root: Value =
        serde_json::from_slice(&bytes).map_err(|_| unreadable("不是合法的 JSON"))?;
    parse(name, &root)
}

fn parse(name: &str, root: &Value) -> Result<PoolEntry, Skip> {
    if !root.is_object() {
        return Err(unreadable("不是 JSON 对象"));
    }
    let Some(kind) = text_field(root, &["type"]).map(|kind| kind.to_ascii_lowercase()) else {
        return Err(unreadable("没有 type，认不出是哪家的凭据"));
    };
    let agent = match kind.as_str() {
        "codex" => Agent::Codex,
        "claude" => Agent::ClaudeCode,
        "antigravity" => Agent::Antigravity,
        "xai" => Agent::Grok,
        "devin" => Agent::DevinDesktop,
        // gemini（D-119 已移除）、kimi、meta、copilot、google-ultra，以及别的不认识的。
        _ => return Err((PoolSkipReason::UnsupportedAgent, kind)),
    };
    let optional = |key: &str| text_field(root, &[key]);
    let required = |key: &str| {
        text_field(root, &[key]).ok_or_else(|| unreadable(format!("没有 {key}")))
    };
    let expired = timestamp_field(root, &["expired"]);
    let (fields, plan) = match agent {
        // 与官方 auth.json 的 tokens 段同名同义，一样不少。
        Agent::Codex => (
            Fields {
                access_token: required("access_token")?,
                refresh_token: optional("refresh_token"),
                id_token: optional("id_token"),
                expires_at: expired,
                account_id: optional("account_id"),
                email: optional("email"),
                ..Fields::default()
            },
            optional("plan_type"),
        ),
        // 这一家读额度只认 provider_state 里的档位（usage::fetch::claude_code），粘贴也是这么落的。
        Agent::ClaudeCode => {
            let tier = optional("rate_limit_tier");
            (
                Fields {
                    access_token: required("access_token")?,
                    refresh_token: optional("refresh_token"),
                    expires_at: expired,
                    email: optional("email"),
                    provider_state: tier
                        .clone()
                        .map(|tier| serde_json::json!({ "plan": tier })),
                    ..Fields::default()
                },
                tier,
            )
        }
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
                    expires_at: expired,
                    email: optional("email"),
                    provider_state: state
                        .as_object()
                        .is_some_and(|state| !state.is_empty())
                        .then_some(state),
                    ..Fields::default()
                },
                optional("paid_tier"),
            )
        }
        Agent::Grok => (
            Fields {
                access_token: required("access_token")?,
                refresh_token: optional("refresh_token"),
                id_token: optional("id_token"),
                expires_at: expired,
                email: optional("email"),
                account_id: optional("sub"),
                ..Fields::default()
            },
            None,
        ),
        // CPA 的 devin 是 CLI 的 session token（api_key 与 session_token 同一个值），没有
        // refresh：和本机导入读到的是同一种凭据。
        Agent::DevinDesktop => (
            Fields {
                access_token: optional("api_key")
                    .or_else(|| optional("session_token"))
                    .ok_or_else(|| unreadable("没有 api_key"))?,
                email: optional("email"),
                display_name: optional("user_name"),
                provider_state: crate::switch::devin::provider_state_from(
                    optional("base_url").as_deref(),
                    None,
                    None,
                ),
                ..Fields::default()
            },
            optional("plan"),
        ),
        _ => return Err((PoolSkipReason::UnsupportedAgent, kind)),
    };
    let imported = build(agent.id(), fields).map_err(|error| unreadable(error.to_string()))?;
    Ok(PoolEntry {
        key: name.to_string(),
        origin: name.to_string(),
        agent,
        imported,
        plan,
    })
}

#[cfg(test)]
#[path = "cli_proxy_api_tests.rs"]
mod tests;
