//! OpenCode：官方客户端凭据库里的 `opencode` 这一行（表见 [`super::opencode_store`]）。
//!
//! 一个 integration 两种凭据，行里的 JSON 各自成形，都是官方客户端的形状：
//!
//! * OAuth：`{type:"oauth", methodID:"device", access, refresh, expires(毫秒), metadata:{server,
//!   accountID, email, orgID, orgName}}`，行的 label 是组织名，没有就叫 `default`。
//! * API key：`{type:"key", key}`，label 是 `default`。
//!
//! 「当前」是同 integration 里 `active` 的那一行。切号在一个事务里做：其他行置为不活跃，
//! 已有同一条凭据的行就地顶起，没有就插一行新的（与官方的 `activate` / `create` 同一种
//! 做法）。回滚把这一族行原样放回去。
//!
//! 旧版本把 Go 登录记在 `opencode-go` 这一个 integration 下；当前客户端只在它已经有凭据时
//! 才认它。这一族**只读不写**：本机导入与「当前」读得到它，切号永远写 `opencode`，也不去动
//! 它——那是另一个 integration，客户端自己还在用它。
//!
//! 2026-12-12 按官方客户端 2.5.1 静态核对，API key 那一行的形状与本机真实的一行对上。
//! 切号写回之后**正在运行的客户端会不会立刻换过来没有验证**：官方靠自己的事件总线通知，
//! 外部写库不发事件，新起的进程才一定读到。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::opencode_store::{self, CredentialRow};
use super::paths::{self, PathRoots};
use super::vscdb;
use super::{LocalCredential, ReadPurpose, SwitchOutcome, SwitchRequest};
use crate::error::{AccountError, AccountResult};
use crate::oauth::agents::opencode::{CONSOLE_URL, METHOD_ID, OpencodeState};
use crate::oauth::{Identity, TokenSet};
use crate::CredentialKind;

/// 官方客户端这一个 integration 的 id。
const INTEGRATION: &str = "opencode";
/// 旧版本给 Go 登录用过的 integration。
const LEGACY_INTEGRATION: &str = "opencode-go";
/// 官方客户端给没起名字的凭据行的 label。
const DEFAULT_LABEL: &str = "default";

/// 切号前的现场：这个 integration 的每一行。Debug 只打印路径与行 id。
#[derive(Clone)]
pub struct OpencodeSnapshot {
    pub(crate) path: PathBuf,
    pub(crate) rows: Vec<CredentialRow>,
}

impl std::fmt::Debug for OpencodeSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpencodeSnapshot")
            .field("path", &self.path)
            .field("rows", &self.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>())
            .finish()
    }
}

/// The OpenCode credential database.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::opencode_db_path(roots)
}

/// Read the credential the client is serving, in full.
pub(crate) fn read_for(
    roots: &PathRoots,
    purpose: ReadPurpose,
) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    if !path.is_file() {
        return Ok(None);
    }
    // 对账每个 agent 都来一次，客户端正拿着库时不等；用户点了导入才值得多等一会儿。
    let timeout = match purpose {
        ReadPurpose::Live => vscdb::READ_BUSY_TIMEOUT,
        ReadPurpose::Import => vscdb::DEFAULT_BUSY_TIMEOUT,
    };
    let connection = opencode_store::open_read_only(&path, timeout)?;
    let current = match opencode_store::rows_of(&connection, &path, INTEGRATION)?.first() {
        Some(row) => Some(row.clone()),
        None => opencode_store::rows_of(&connection, &path, LEGACY_INTEGRATION)?
            .first()
            .cloned(),
    };
    Ok(current.and_then(|row| local_from_row(&row, &path)))
}

/// Read the client credential in full (this is how "add from this machine"
/// imports an account).
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    read_for(roots, ReadPurpose::Import)
}

/// The identity a live OpenCode client is serving: the account id, else the
/// email. An API key row names neither, so it is matched by its fingerprint.
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity
        .account_id
        .clone()
        .filter(|id| !id.trim().is_empty())
        .or_else(|| {
            identity
                .email
                .clone()
                .filter(|email| !email.trim().is_empty())
        })
}

/// Write the credential as the one the client serves.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    if !path.is_file() {
        return Err(opencode_store::missing_database(&path));
    }
    let access = request.tokens.access_token.trim();
    if access.is_empty() {
        return Err(AccountError::Client(
            "this account has no credential to write into OpenCode".to_string(),
        ));
    }
    let (value, label) = match request.credential_kind {
        CredentialKind::ApiKey => (json!({ "type": "key", "key": access }), DEFAULT_LABEL.to_string()),
        CredentialKind::OAuth => {
            let state = OpencodeState::from_value(request.provider_state);
            (oauth_value(request, access, &state), state.org_name.clone().unwrap_or_else(|| DEFAULT_LABEL.to_string()))
        }
    };
    let ours = credential_key(&value.to_string());
    let body = value.to_string();
    opencode_store::activate(&path, INTEGRATION, &label, &body, |row| {
        credential_key(row) == ours
    })?;

    let live = super::live_with(roots, INTEGRATION)?;
    Ok(SwitchOutcome {
        agent: INTEGRATION.to_string(),
        live: live.identity,
        target: path.display().to_string(),
    })
}

/// Capture the rows a failed switch has to put back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<super::ClientSnapshot> {
    let path = credential_path(roots);
    if !path.is_file() {
        return Ok(super::ClientSnapshot::Opencode(Box::new(OpencodeSnapshot {
            path,
            rows: Vec::new(),
        })));
    }
    let connection = opencode_store::open_read_only(&path, vscdb::DEFAULT_BUSY_TIMEOUT)?;
    let rows = opencode_store::rows_of(&connection, &path, INTEGRATION)?;
    Ok(super::ClientSnapshot::Opencode(Box::new(
        OpencodeSnapshot { path, rows },
    )))
}

/// Put the captured rows back.
pub(crate) fn restore(snapshot: &OpencodeSnapshot) -> AccountResult<()> {
    if !snapshot.path.is_file() {
        tracing::warn!(
            target: "accounts",
            path = %snapshot.path.display(),
            "OpenCode's credential database is gone; nothing to roll the switch back into"
        );
        return Ok(());
    }
    opencode_store::replace_rows(&snapshot.path, INTEGRATION, &snapshot.rows)
}

/// The OAuth row the way the official client stores it.
fn oauth_value(request: &SwitchRequest<'_>, access: &str, state: &OpencodeState) -> Value {
    let refresh = request
        .tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .unwrap_or_default();
    // 官方用毫秒；本仓库记秒。没说过期时刻就记 0：客户端看到已过期会拿 refresh token 去换。
    let expires = request
        .tokens
        .expires_at
        .map(|at| at.saturating_mul(1000))
        .unwrap_or(0);
    let mut metadata = serde_json::Map::new();
    metadata.insert("server".to_string(), Value::String(CONSOLE_URL.to_string()));
    for (key, value) in [
        ("accountID", request.account_id),
        ("email", request.email),
        ("orgID", state.org_id.as_deref()),
        ("orgName", state.org_name.as_deref()),
    ] {
        if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
            metadata.insert(key.to_string(), Value::String(value.to_string()));
        }
    }
    json!({
        "type": "oauth",
        "methodID": METHOD_ID,
        "refresh": refresh,
        "access": access,
        "expires": expires,
        "metadata": Value::Object(metadata),
    })
}

/// What makes a stored row "the same credential" as the one being written: the
/// key for an API key, the refresh token (else the access token) for OAuth.
fn credential_key(row_value: &str) -> Option<(CredentialKind, String)> {
    let value: Value = serde_json::from_str(row_value).ok()?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    match value.get("type").and_then(Value::as_str) {
        Some("key") => text("key").map(|key| (CredentialKind::ApiKey, key)),
        Some("oauth") => text("refresh")
            .or_else(|| text("access"))
            .map(|token| (CredentialKind::OAuth, token)),
        _ => None,
    }
}

/// One stored row as an importable credential. Rows that are not an OAuth
/// login or an API key (an external or environment connection) import nothing.
fn local_from_row(row: &CredentialRow, path: &Path) -> Option<LocalCredential> {
    let value: Value = serde_json::from_str(&row.value).ok()?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let source = path.display().to_string();
    match value.get("type").and_then(Value::as_str) {
        Some("key") => text("key").map(|key| LocalCredential {
            tokens: TokenSet {
                access_token: key,
                refresh_token: None,
                id_token: None,
                expires_at: None,
                token_type: "Bearer".to_string(),
            },
            credential_kind: CredentialKind::ApiKey,
            // 行里没有账号是谁：API key 的身份由额度读取去问 `/api/v2/me`。
            identity: Identity::default(),
            provider_state: None,
            source,
        }),
        Some("oauth") => {
            let access_token = text("access")?;
            let metadata = value.get("metadata");
            let meta = |key: &str| {
                metadata
                    .and_then(|metadata| metadata.get(key))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .map(str::to_owned)
            };
            let state = OpencodeState {
                org_id: meta("orgID"),
                org_name: meta("orgName"),
                zen_denied_at: None,
            };
            Some(LocalCredential {
                tokens: TokenSet {
                    access_token,
                    refresh_token: text("refresh"),
                    id_token: None,
                    expires_at: epoch_seconds(value.get("expires").and_then(Value::as_i64)),
                    token_type: "Bearer".to_string(),
                },
                credential_kind: CredentialKind::OAuth,
                identity: Identity {
                    account_id: meta("accountID"),
                    email: meta("email"),
                    display_name: None,
                    plan: None,
                },
                provider_state: Some(state.to_value()),
                source,
            })
        }
        _ => None,
    }
}

/// The row's `expires` is in milliseconds; 0 (never set) is no expiry claim.
fn epoch_seconds(milliseconds: Option<i64>) -> Option<i64> {
    milliseconds.filter(|ms| *ms > 0).map(|ms| ms.div_euclid(1000))
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod opencode_tests;
