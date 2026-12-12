//! Devin：CLI 的 `credentials.toml`，以及已经存在的编辑器数据库。
//!
//! `devin auth login` 把登录写在 `credentials.toml` 的四个键上：
//! `windsurf_api_key`、`api_server_url`、`devin_webapp_host`、`devin_api_url`。
//! 切号写这一份，并回读同一把钥匙。编辑器（原 Windsurf）如果已经有
//! `state.vscdb`，同时更新它认的三行；库不存在就不建。
//!
//! 一次切号同时碰文件和库，回滚走 [ClientSnapshot::Devin]。不写系统钥匙串，
//! 也不读 `WINDSURF_API_SERVER_URL`：那个环境变量会把每个账号都赶到同一台
//! 服务器上。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{Map, Value, json};

use super::paths::{self, PathRoots};
use super::vscdb;
use super::{ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest};
use crate::error::{AccountError, AccountResult};
use crate::oauth::{Identity, TokenSet};
use crate::usage::fetch::devin_parse::{
    self, DEFAULT_API_SERVER, DEFAULT_API_URL, DEFAULT_WEBAPP_HOST,
};

/// 权威登录行。
pub(crate) const AUTH_STATUS_KEY: &str = "windsurfAuthStatus";
/// 选中的登录行：客户端从它恢复当前会话。
const SELECTED_AUTH_KEY: &str = "codeium.windsurf-windsurf_auth";
/// 明文 apiServer 行。
const API_SERVER_PLAIN_KEY: &str = "windsurf.apiServerUrl";
/// provider_state 里的键，与 toml 的键同名。
const API_SERVER_STATE_KEY: &str = "api_server_url";
const WEBAPP_STATE_KEY: &str = "devin_webapp_host";
const API_URL_STATE_KEY: &str = "devin_api_url";
const TOML_KEY: &str = "windsurf_api_key";

/// CLI 凭据文件和编辑器三行的上一份现场。Debug 只打印路径和键名。
#[derive(Clone)]
pub struct DevinSnapshot {
    pub(crate) credentials_path: PathBuf,
    pub(crate) credentials: Option<Vec<u8>>,
    pub(crate) database_path: Option<PathBuf>,
    pub(crate) database_rows: Vec<(String, Option<String>)>,
}

impl std::fmt::Debug for DevinSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DevinSnapshot")
            .field("credentials_path", &self.credentials_path)
            .field(
                "credentials",
                &self
                    .credentials
                    .as_ref()
                    .map(|bytes| format!("<{} bytes>", bytes.len())),
            )
            .field("database_path", &self.database_path)
            .field(
                "database_rows",
                &self
                    .database_rows
                    .iter()
                    .map(|(key, _)| key.as_str())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

/// The file `devin auth status` names.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::devin_cli_credentials_path(roots)
}

/// Write the CLI credential, and the editor rows when that database exists.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let api_key = request.tokens.access_token.trim();
    if api_key.is_empty() {
        return Err(AccountError::Client(
            "这个 Devin 账号没有可写入的令牌".to_string(),
        ));
    }
    if api_key.contains(['\n', '\r']) {
        return Err(AccountError::Client(
            "Devin 的令牌含有换行，不能写入 credentials.toml".to_string(),
        ));
    }
    let captured = capture(roots)?;
    match write_both(roots, request, api_key) {
        Ok(outcome) => Ok(outcome),
        Err(error) => {
            if let Err(rollback) = restore(&captured) {
                tracing::error!(
                    target: "accounts",
                    cause = %error,
                    error = %rollback,
                    "putting Devin's previous login back failed"
                );
            }
            Err(error)
        }
    }
}

fn write_both(
    roots: &PathRoots,
    request: &SwitchRequest<'_>,
    api_key: &str,
) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    let server =
        state_value(request.provider_state, API_SERVER_STATE_KEY).unwrap_or(DEFAULT_API_SERVER);
    let webapp =
        state_value(request.provider_state, WEBAPP_STATE_KEY).unwrap_or(DEFAULT_WEBAPP_HOST);
    let api = state_value(request.provider_state, API_URL_STATE_KEY).unwrap_or(DEFAULT_API_URL);
    let body = credentials_document(api_key, server, webapp, api);
    super::write_restricted(&path, body.as_bytes())?;
    let written = read_cli_fields(&path)?
        .ok_or_else(|| AccountError::Client(format!("{} 没有留下 Devin 的登录", path.display())))?;
    if written.get(TOML_KEY).map(String::as_str) != Some(api_key) {
        return Err(AccountError::Client(format!(
            "{} 回读的令牌和写入的不一致",
            path.display()
        )));
    }

    let database = paths::devin_desktop_state_db_path(roots);
    if database.is_file() {
        let api_server_url = owned_state(request.provider_state, API_SERVER_STATE_KEY);
        let document = auth_status_json(request, api_key, api_server_url.as_deref());
        write_rows(&database, &document, api_server_url.as_deref())?;
    }

    Ok(SwitchOutcome {
        agent: "devin-desktop".to_string(),
        live: live_identity(&identity_of(request)),
        target: path.display().to_string(),
    })
}

/// Read the CLI login first. A missing file, or one with no key, falls through
/// to an editor database that is already there.
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    if let Some(local) = read_cli(roots)? {
        return Ok(Some(local));
    }
    read_editor(roots)
}

fn read_cli(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    let Some(fields) = read_cli_fields(&path)? else {
        return Ok(None);
    };
    let Some(api_key) = fields.get(TOML_KEY).filter(|key| !key.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: token_set(api_key),
        identity: Identity::default(),
        provider_state: cli_state(&fields),
        source: path.display().to_string(),
    }))
}

fn read_editor(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    let path = paths::devin_desktop_state_db_path(roots);
    if !path.is_file() {
        return Ok(None);
    }
    let rows = read_rows(&path)?;
    let raw = rows
        .iter()
        .find(|(key, _)| key == AUTH_STATUS_KEY)
        .or_else(|| rows.iter().find(|(key, _)| key == SELECTED_AUTH_KEY))
        .and_then(|(_, value)| value.clone());
    let Some(raw) = raw else {
        return Ok(None);
    };
    let document: Value = serde_json::from_str(&raw).map_err(|error| {
        AccountError::Client(format!(
            "{}: the Devin Desktop login is not valid JSON: {error}",
            path.display()
        ))
    })?;
    let field = |name: &str| json_field(&raw, name);
    let Some(api_key) = field("apiKey").or_else(|| field("auth1Token")) else {
        return Ok(None);
    };
    let api_server_url = field("apiServerUrl").or_else(|| {
        rows.iter()
            .find(|(key, _)| key == API_SERVER_PLAIN_KEY)
            .and_then(|(_, value)| value.clone())
    });
    let email = devin_parse::email_of(&document).or_else(|| field("email"));
    let name = field("name");
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: token_set(&api_key),
        identity: Identity {
            display_name: name.or_else(|| email.clone()),
            email,
            plan: None,
            account_id: None,
        },
        provider_state: api_server_state(api_server_url.as_deref()),
        source: path.display().to_string(),
    }))
}

fn token_set(api_key: &str) -> TokenSet {
    TokenSet {
        access_token: api_key.to_string(),
        refresh_token: None,
        id_token: None,
        expires_at: None,
        token_type: "Bearer".to_string(),
    }
}

/// provider_state：只记 apiServer。粘贴里没有另外两个主机时用它。
pub(crate) fn api_server_state(api_server_url: Option<&str>) -> Option<Value> {
    provider_state_from(api_server_url, None, None)
}

/// 三个主机一起记。空的字段不写进去。
pub(crate) fn provider_state_from(
    api_server_url: Option<&str>,
    webapp_host: Option<&str>,
    api_url: Option<&str>,
) -> Option<Value> {
    let mut map = Map::new();
    insert_state(&mut map, API_SERVER_STATE_KEY, api_server_url);
    insert_state(&mut map, WEBAPP_STATE_KEY, webapp_host);
    insert_state(&mut map, API_URL_STATE_KEY, api_url);
    if map.is_empty() {
        None
    } else {
        Some(Value::Object(map))
    }
}

fn insert_state(map: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return;
    };
    map.insert(key.to_string(), json!(value));
}

fn cli_state(fields: &BTreeMap<String, String>) -> Option<Value> {
    provider_state_from(
        Some(
            fields
                .get(API_SERVER_STATE_KEY)
                .map(String::as_str)
                .unwrap_or(DEFAULT_API_SERVER),
        ),
        Some(
            fields
                .get(WEBAPP_STATE_KEY)
                .map(String::as_str)
                .unwrap_or(DEFAULT_WEBAPP_HOST),
        ),
        Some(
            fields
                .get(API_URL_STATE_KEY)
                .map(String::as_str)
                .unwrap_or(DEFAULT_API_URL),
        ),
    )
}

fn state_value<'a>(state: Option<&'a Value>, key: &str) -> Option<&'a str> {
    state
        .and_then(|state| state.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn owned_state(state: Option<&Value>, key: &str) -> Option<String> {
    state_value(state, key).map(str::to_string)
}

/// The identity a live Devin shows: the email, else the provider account id.
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity
        .email
        .clone()
        .or_else(|| identity.account_id.clone())
}

/// Capture the CLI file and, when the editor database exists, its three rows.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    Ok(ClientSnapshot::Devin(capture(roots)?))
}

fn capture(roots: &PathRoots) -> AccountResult<DevinSnapshot> {
    let credentials_path = credential_path(roots);
    let credentials = match std::fs::read(&credentials_path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(AccountError::Io(error)),
    };
    let database = paths::devin_desktop_state_db_path(roots);
    let (database_path, database_rows) = if database.is_file() {
        let rows = read_rows(&database)?;
        let wanted = keys()
            .into_iter()
            .map(|key| {
                let previous = rows
                    .iter()
                    .find(|(row_key, _)| row_key == key)
                    .and_then(|(_, value)| value.clone());
                (key.to_string(), previous)
            })
            .collect();
        (Some(database), wanted)
    } else {
        (None, Vec::new())
    };
    Ok(DevinSnapshot {
        credentials_path,
        credentials,
        database_path,
        database_rows,
    })
}

/// Put a captured Devin login back.
pub(crate) fn restore(snapshot: &DevinSnapshot) -> AccountResult<()> {
    super::restore_file(&snapshot.credentials_path, &snapshot.credentials)?;
    if let Some(path) = &snapshot.database_path {
        vscdb::restore_items(path, &snapshot.database_rows)?;
    }
    Ok(())
}

fn credentials_document(key: &str, server: &str, webapp: &str, api: &str) -> String {
    [
        (TOML_KEY, key),
        (API_SERVER_STATE_KEY, server),
        (WEBAPP_STATE_KEY, webapp),
        (API_URL_STATE_KEY, api),
    ]
    .into_iter()
    .map(|(name, value)| format!("{name} = {}\n", toml_basic(value)))
    .collect()
}

fn toml_basic(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

type DevinCliFields = BTreeMap<String, String>;

fn read_cli_fields(path: &Path) -> AccountResult<Option<DevinCliFields>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AccountError::Io(error)),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        AccountError::Client(format!("{} 不是 UTF-8 的 Devin 凭据", path.display()))
    })?;
    Ok(Some(parse_credentials(text)))
}

/// The keys of a credentials.toml the CLI wrote. Comments and blank lines
/// are ignored. A basic string unescapes `\X` to X; a literal string does not.
fn parse_credentials(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = parse_credential_line(line) {
            fields.insert(key, value);
        }
    }
    fields
}

fn parse_credential_line(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (key, rest) = line.split_once('=')?;
    let key = key.trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let value = parse_quoted(rest.trim())?;
    Some((key.to_string(), value))
}

fn parse_quoted(rest: &str) -> Option<String> {
    let mut chars = rest.chars();
    let quote = chars.next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if ch == '\\' && quote == '"' {
            out.push(chars.next()?);
            continue;
        }
        if ch == quote {
            return chars.as_str().trim().is_empty().then_some(out);
        }
        out.push(ch);
    }
    None
}

/// 三行的内容。auth1Token 只在记录里有时写（旧版登录用它）。
fn auth_status_json(
    request: &SwitchRequest<'_>,
    api_key: &str,
    api_server_url: Option<&str>,
) -> String {
    let mut map = Map::new();
    map.insert("apiKey".to_string(), json!(api_key));
    if let Some(api_server_url) = api_server_url {
        map.insert("apiServerUrl".to_string(), json!(api_server_url));
    }
    if let Some(email) = email_of(request) {
        map.insert("email".to_string(), json!(email));
    }
    if let Some(name) = display_name_of(request) {
        map.insert("name".to_string(), json!(name));
    }
    Value::Object(map).to_string()
}

fn write_rows(path: &Path, document: &str, api_server_url: Option<&str>) -> AccountResult<()> {
    let mut rows = vec![
        (AUTH_STATUS_KEY, Some(document)),
        (SELECTED_AUTH_KEY, Some(document)),
    ];
    if let Some(url) = api_server_url {
        rows.push((API_SERVER_PLAIN_KEY, Some(url)));
    }
    vscdb::write_rows(
        path,
        vscdb::DEFAULT_BUSY_TIMEOUT,
        true,
        "Devin Desktop",
        missing_database,
        &rows,
    )?;
    let connection = open_read_only(path)?;
    let stored = vscdb::read_value(&connection, AUTH_STATUS_KEY, "Devin Desktop")?;
    let Some(stored) = stored else {
        return Err(AccountError::Client(format!(
            "{} did not keep the Devin Desktop login",
            path.display()
        )));
    };
    if json_field(&stored, "apiKey") != json_field(document, "apiKey") {
        return Err(AccountError::Client(format!(
            "{} did not keep the Devin Desktop login: it reads back a different apiKey",
            path.display()
        )));
    }
    Ok(())
}

fn keys() -> [&'static str; 3] {
    [AUTH_STATUS_KEY, SELECTED_AUTH_KEY, API_SERVER_PLAIN_KEY]
}

fn missing_database(path: &Path) -> AccountError {
    AccountError::Client(format!(
        "Devin Desktop 的 state.vscdb 不在 {}：请先启动客户端并登录一次，再切号",
        path.display()
    ))
}

fn open_read_only(path: &Path) -> AccountResult<Connection> {
    vscdb::open_read_only(path, vscdb::READ_BUSY_TIMEOUT, missing_database)
}

fn read_rows(path: &Path) -> AccountResult<Vec<(String, Option<String>)>> {
    let connection = open_read_only(path)?;
    vscdb::read_values(&connection, &keys(), "Devin Desktop")
}

fn json_field(document: &str, name: &str) -> Option<String> {
    let value: Value = serde_json::from_str(document).ok()?;
    value
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn email_of(request: &SwitchRequest<'_>) -> Option<String> {
    request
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
}

fn display_name_of(request: &SwitchRequest<'_>) -> Option<String> {
    let name = request.display_name.trim();
    (!name.is_empty()
        && !name.eq_ignore_ascii_case("devin desktop")
        && !name.eq_ignore_ascii_case("devin"))
    .then(|| name.to_string())
}

fn identity_of(request: &SwitchRequest<'_>) -> Identity {
    Identity {
        display_name: Some(request.display_name.to_string()),
        email: email_of(request),
        plan: None,
        account_id: None,
    }
}

#[cfg(test)]
#[path = "devin_tests.rs"]
mod devin_tests;
