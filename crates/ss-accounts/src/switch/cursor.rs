//! Cursor: its global storage SQLite database, cursorAuth keys.
//!
//! <userData>/User/globalStorage/state.vscdb, table ItemTable(key, value).
//! Cursor keeps its OAuth session as plain key/value rows rather than one JSON
//! file, so a switch is one SQLite transaction that INSERT OR REPLACEs the rows
//! the editor reads at startup:
//!
//!   cursorAuth/accessToken, cursorAuth/refreshToken, cursorAuth/cachedEmail,
//!   cursorAuth/authId, plus the cursor.accessToken / cursor.email mirrors.
//!
//! The authId is the part of the access token's JWT subject after the bar
//! (Cursor's subject is "<user>|<auth id>"). Every row is read back after the
//! commit; a database that does not keep them fails the switch instead of
//! reporting success. Nothing else in the database is touched, and the file
//! itself must already exist: Cursor owns its schema, and creating a stand-in
//! database would only look like a switch.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::paths::{self, PathRoots};
use super::vscdb;
use super::{ClientSnapshot, LocalCredential, ReadPurpose, SwitchOutcome, SwitchRequest};
use crate::error::{AccountError, AccountResult};

const ACCESS_TOKEN_KEY: &str = "cursorAuth/accessToken";
const REFRESH_TOKEN_KEY: &str = "cursorAuth/refreshToken";
const EMAIL_KEY: &str = "cursorAuth/cachedEmail";
const AUTH_ID_KEY: &str = "cursorAuth/authId";
const MIRROR_ACCESS_TOKEN_KEY: &str = "cursor.accessToken";
const MIRROR_EMAIL_KEY: &str = "cursor.email";

/// Cursor 3.29+ 在 `authTokenEncryptionAtRest` 下写入的 safeStorage 密文前缀。
pub(crate) const SAFE_STORAGE_PREFIX: &str = "cursor-safe-storage:v1:";

pub(crate) fn is_safe_storage_ciphertext(value: &str) -> bool {
    value.trim().starts_with(SAFE_STORAGE_PREFIX)
}

/// Every row a switch writes, in the order it writes them.
const SWITCH_KEYS: [&str; 6] = [
    ACCESS_TOKEN_KEY,
    REFRESH_TOKEN_KEY,
    EMAIL_KEY,
    AUTH_ID_KEY,
    MIRROR_ACCESS_TOKEN_KEY,
    MIRROR_EMAIL_KEY,
];

/// How long a writer waits for Cursor to finish a write of its own.
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// The database Cursor keeps its session in.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::cursor_state_db_path(roots)
}

/// The two portable tokens the desktop client needs to open a session.
pub(crate) fn writable_tokens(tokens: &crate::oauth::TokenSet) -> AccountResult<(&str, &str)> {
    let access_token = tokens.access_token.trim();
    if access_token.is_empty() {
        return Err(AccountError::Client(
            "this account has no access token to write into Grok Build".to_string(),
        ));
    }
    if is_safe_storage_ciphertext(access_token) {
        return Err(AccountError::Client(
            "Grok Build 凭据是本地加密密文（cursor-safe-storage:v1:），无法写回；请先刷新或重新授权"
                .to_string(),
        ));
    }
    let refresh_token = tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty() && !is_safe_storage_ciphertext(token))
        .ok_or_else(|| {
            AccountError::Client(
                "此账号缺少可写入 Grok Build 的刷新令牌，请通过 OAuth 重新授权后再切换".to_string(),
            )
        })?;
    Ok((access_token, refresh_token))
}

/// Write the Cursor credential.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    let (access_token, refresh_token) = writable_tokens(request.tokens)?;
    let mut connection = open(&path)?;

    let email = request
        .email
        .map(str::trim)
        .filter(|email| email.contains('@'))
        .map(str::to_string)
        .or_else(|| {
            request
                .display_name
                .contains('@')
                .then(|| request.display_name.trim().to_string())
        })
        .or(read_non_empty(&connection, EMAIL_KEY)?)
        .or(read_non_empty(&connection, MIRROR_EMAIL_KEY)?);
    let auth_id = request
        .account_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .or_else(|| crate::identity::jwt_subject_tail(access_token));
    let transaction = connection
        .transaction()
        .map_err(|error| vscdb::sqlite_error("开始事务", &path, error))?;
    vscdb::apply_rows(
        &transaction,
        &[
            (ACCESS_TOKEN_KEY, Some(access_token)),
            (MIRROR_ACCESS_TOKEN_KEY, Some(access_token)),
            (REFRESH_TOKEN_KEY, Some(refresh_token)),
            (EMAIL_KEY, email.as_deref()),
            (MIRROR_EMAIL_KEY, email.as_deref()),
            (AUTH_ID_KEY, auth_id.as_deref()),
        ],
        "Grok Build",
    )?;
    transaction
        .commit()
        .map_err(|error| vscdb::sqlite_error("提交事务", &path, error))?;

    // Read the session back: a database that rolled the rows away must fail the
    // switch rather than report a success the editor will not see.
    let stored_access = vscdb::read_value(&connection, ACCESS_TOKEN_KEY, "Grok Build")?;
    let stored_refresh = vscdb::read_value(&connection, REFRESH_TOKEN_KEY, "Grok Build")?;
    let stored_email = vscdb::read_value(&connection, EMAIL_KEY, "Grok Build")?;
    if stored_access.as_deref() != Some(access_token)
        || stored_refresh.as_deref() != Some(refresh_token)
        || stored_email != email
    {
        return Err(AccountError::Client(format!(
            "{} did not keep the session rows",
            path.display()
        )));
    }
    Ok(SwitchOutcome {
        agent: "cursor".to_string(),
        live: email,
        target: path.display().to_string(),
    })
}

/// Read the Cursor credential in full.
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    read_for(roots, ReadPurpose::Import)
}

pub(crate) fn read_for(
    roots: &PathRoots,
    purpose: ReadPurpose,
) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    if !path.is_file() {
        return Ok(None);
    }
    let mut db = open_read_only(&path)?;
    let connection = db
        .transaction()
        .map_err(|error| vscdb::sqlite_error("读取登录状态", &path, error))?;
    let primary = read_non_empty(&connection, ACCESS_TOKEN_KEY)?;
    let refresh = read_non_empty(&connection, REFRESH_TOKEN_KEY)?;
    let plaintext = |value: &String| !is_safe_storage_ciphertext(value);
    let access_token = match purpose {
        ReadPurpose::Live => {
            // Grok Build's isAuthenticated() checks both primary rows. Mirrors can outlive logout.
            if primary.is_none() || refresh.is_none() {
                return Ok(None);
            }
            // A protected token has no comparable fingerprint. The cached identity can still match.
            primary.filter(plaintext).unwrap_or_default()
        }
        ReadPurpose::Import => {
            let mirror = read_non_empty(&connection, MIRROR_ACCESS_TOKEN_KEY)?;
            if primary.is_none() && mirror.is_none() {
                return Ok(None);
            }
            primary
                .into_iter()
                .chain(mirror)
                .find(plaintext)
                .ok_or_else(|| {
                    AccountError::Client(
                        "Grok Build 已启用本地凭据加密且缺少明文镜像令牌，请使用 OAuth 授权登录"
                            .to_string(),
                    )
                })?
        }
    };
    let mut email = read_non_empty(&connection, EMAIL_KEY)?;
    if purpose == ReadPurpose::Import && email.is_none() {
        email = read_non_empty(&connection, MIRROR_EMAIL_KEY)?;
    }
    let account_id = read_non_empty(&connection, AUTH_ID_KEY)?
        .or_else(|| crate::identity::jwt_subject_tail(&access_token));
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: crate::oauth::TokenSet {
            expires_at: crate::identity::jwt_exp(&access_token),
            access_token,
            refresh_token: refresh.filter(plaintext),
            id_token: None,
            token_type: "Bearer".to_string(),
        },
        identity: crate::oauth::Identity {
            display_name: email.clone(),
            email,
            plan: None,
            account_id,
        },
        provider_state: None,
        source: path.display().to_string(),
    }))
}

fn read_non_empty(connection: &Connection, key: &str) -> AccountResult<Option<String>> {
    Ok(vscdb::read_value(connection, key, "Grok Build")?
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty()))
}

/// The email or account ID stored alongside the primary session.
pub(crate) fn live_identity(identity: &crate::oauth::Identity) -> Option<String> {
    identity
        .email
        .as_ref()
        .or(identity.account_id.as_ref())
        .cloned()
}

/// Capture the session rows so a failed switch can put them back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    let path = credential_path(roots);
    if !path.is_file() {
        return Ok(ClientSnapshot::Items {
            path,
            rows: SWITCH_KEYS
                .iter()
                .map(|key| ((*key).to_string(), None))
                .collect(),
        });
    }
    let connection = open_read_only(&path)?;
    let rows = vscdb::read_values(&connection, &SWITCH_KEYS, "Grok Build")?;
    Ok(ClientSnapshot::Items { path, rows })
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod cursor_tests;

/// Open the editor's database for writing; the editor owns the file, we only borrow it.
fn open(path: &Path) -> AccountResult<Connection> {
    vscdb::open_existing(path, BUSY_TIMEOUT, false, |missing| {
        AccountError::Client(format!(
            "Grok Build's state.vscdb is not at {}: start Grok Build once, sign in, then switch",
            missing.display()
        ))
    })
}

/// Open the editor's database strictly read-only for live checks and snapshots.
fn open_read_only(path: &Path) -> AccountResult<Connection> {
    vscdb::open_read_only(path, vscdb::READ_BUSY_TIMEOUT, |missing| {
        AccountError::Client(format!(
            "Grok Build's state.vscdb is not at {}: start Grok Build once, sign in, then switch",
            missing.display()
        ))
    })
}
