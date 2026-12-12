//! Devin 切号测试：CLI 凭据、已有的编辑器库、回读与回滚。
//!
//! 路径经 PathRoots 注入。没有编辑器库时只写 credentials.toml，不新建 state.vscdb。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::oauth::TokenSet;
use crate::switch::paths::{self, devin_desktop_state_db_path};
use crate::switch::{self, DesktopOs, PathRoots, SwitchRequest};
use crate::test_support::Sandbox;
use crate::usage::fetch::devin_parse::{
    DEFAULT_API_SERVER, DEFAULT_API_URL, DEFAULT_WEBAPP_HOST,
};

use super::{AUTH_STATUS_KEY, credential_path, live_identity, read, snapshot, write};

struct Fixture {
    // 目录只在测试期间存在：靠它保证 temp 生命周期覆盖 roots 里的路径。
    _dir: tempfile::TempDir,
    roots: PathRoots,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let roots = PathRoots::for_os(DesktopOs::Macos, dir.path().join("home"));
        Self { _dir: dir, roots }
    }

    /// 造一张和编辑器同形的库，并预置一行「上一个账号」。
    fn with_database(&self) -> PathBuf {
        let path = devin_desktop_state_db_path(&self.roots);
        std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
        let connection = Connection::open(&path).expect("db");
        connection
            .execute(
                "CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value TEXT)",
                [],
            )
            .expect("table");
        connection
            .execute(
                "INSERT INTO ItemTable (key, value) VALUES (?1, ?2)",
                [
                    AUTH_STATUS_KEY,
                    r#"{"apiKey":"previous-key","email":"previous@example.com"}"#,
                ],
            )
            .expect("seed");
        path
    }
}

fn tokens(marker: &str) -> TokenSet {
    TokenSet {
        access_token: format!("key-{marker}"),
        refresh_token: None,
        id_token: None,
        expires_at: None,
        token_type: "Bearer".to_string(),
    }
}

fn request<'a>(tokens: &'a TokenSet) -> SwitchRequest<'a> {
    SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent: "devin-desktop",
        tokens,
        provider_state: None,
        display_name: "dev@example.com",
        account_id: None,
        email: Some("dev@example.com"),
    }
}

fn row(path: &Path, key: &str) -> Option<String> {
    let connection = Connection::open(path).expect("db");
    connection
        .query_row(
            "SELECT value FROM ItemTable WHERE key = ?1",
            [key],
            |cursor| cursor.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
}

fn toml_text(roots: &PathRoots) -> String {
    std::fs::read_to_string(credential_path(roots)).expect("credentials.toml")
}

#[test]
fn a_switch_writes_the_cli_file_and_the_three_editor_rows() {
    let fixture = Fixture::new();
    let path = fixture.with_database();
    let tokens = tokens("one");
    let outcome = write(&fixture.roots, &request(&tokens)).expect("write");
    assert_eq!(outcome.agent, "devin-desktop");
    assert_eq!(outcome.live.as_deref(), Some("dev@example.com"));
    assert_eq!(
        outcome.target,
        credential_path(&fixture.roots).display().to_string()
    );
    assert!(toml_text(&fixture.roots).contains("windsurf_api_key = \"key-one\""));

    let status: Value =
        serde_json::from_str(&row(&path, AUTH_STATUS_KEY).expect("status")).expect("json");
    assert_eq!(status["apiKey"], "key-one");
    assert_eq!(status["email"], "dev@example.com");
    let selected = row(&path, "codeium.windsurf-windsurf_auth").expect("selected");
    assert_eq!(
        selected,
        row(&path, AUTH_STATUS_KEY).expect("status"),
        "both rows carry one login"
    );
}

#[test]
fn a_switch_without_an_editor_database_writes_only_the_cli_file() {
    let fixture = Fixture::new();
    let tokens = tokens("one");
    write(&fixture.roots, &request(&tokens)).expect("write");
    let database = devin_desktop_state_db_path(&fixture.roots);
    assert!(!database.exists(), "an editor database is not invented");
    assert!(credential_path(&fixture.roots).is_file());

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "key-one");
    assert_eq!(local.tokens.refresh_token, None);
    assert_eq!(
        local.tokens.expires_at, None,
        "a session token has no expiry"
    );
    assert_eq!(local.identity.email, None, "credentials.toml has no email");
    assert_eq!(
        local.provider_state,
        Some(json!({
            "api_server_url": DEFAULT_API_SERVER,
            "devin_api_url": DEFAULT_API_URL,
            "devin_webapp_host": DEFAULT_WEBAPP_HOST,
        }))
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(credential_path(&fixture.roots))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn the_cli_file_wins_over_a_different_editor_key() {
    let fixture = Fixture::new();
    fixture.with_database();
    let tokens = tokens("cli");
    write(&fixture.roots, &request(&tokens)).expect("write");
    let path = credential_path(&fixture.roots);
    let body = std::fs::read_to_string(&path).expect("toml");
    let replaced = body.replace("key-cli", "cli-only");
    std::fs::write(&path, replaced).expect("rewrite");

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "cli-only");
    assert_eq!(local.identity.email, None);
}

#[test]
fn an_editor_database_without_a_cli_file_is_still_imported() {
    let fixture = Fixture::new();
    fixture.with_database();
    let local = read(&fixture.roots).expect("read").expect("editor login");
    assert_eq!(local.tokens.access_token, "previous-key");
    assert_eq!(
        local.identity.email.as_deref(),
        Some("previous@example.com")
    );
    assert!(local.provider_state.is_none());
}

#[test]
fn reads_back_the_login_by_its_fingerprint_when_the_cli_file_has_no_email() {
    let fixture = Fixture::new();
    let path = fixture.with_database();
    let tokens = tokens("one");
    write(&fixture.roots, &request(&tokens)).expect("write");

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "key-one");
    assert_eq!(local.identity.email, None);

    let live = switch::live_with(&fixture.roots, "devin-desktop").expect("live");
    assert_eq!(live.identity, None);
    assert_eq!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("key-one"))
    );
    assert!(path.is_file());
}

#[test]
fn the_api_server_is_written_into_the_cli_file_and_the_editor() {
    let fixture = Fixture::new();
    let database = fixture.with_database();
    let tokens = tokens("one");
    let state = json!({ "api_server_url": "https://server.self-serve.windsurf.com" });
    let request = SwitchRequest {
        provider_state: Some(&state),
        ..request(&tokens)
    };
    write(&fixture.roots, &request).expect("write");

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(
        local
            .provider_state
            .as_ref()
            .and_then(|state| state.get("api_server_url")),
        Some(&json!("https://server.self-serve.windsurf.com"))
    );
    assert!(toml_text(&fixture.roots).contains("https://server.self-serve.windsurf.com"));
    assert_eq!(
        row(&database, "windsurf.apiServerUrl").as_deref(),
        Some("https://server.self-serve.windsurf.com")
    );
}

#[test]
fn a_database_without_a_key_is_not_a_login() {
    let fixture = Fixture::new();
    let path = fixture.with_database();
    let connection = Connection::open(&path).expect("db");
    connection
        .execute("DELETE FROM ItemTable", [])
        .expect("clear");
    connection
        .execute(
            "INSERT INTO ItemTable (key, value) VALUES (?1, ?2)",
            [AUTH_STATUS_KEY, r#"{"email":"dev@example.com"}"#],
        )
        .expect("seed");
    assert!(read(&fixture.roots).expect("read").is_none());
}

#[test]
fn a_quoted_session_token_roundtrips_through_the_cli_file() {
    let fixture = Fixture::new();
    let mut tokens = tokens("one");
    tokens.access_token = r#"devin-session-token$abc"quoted\slash"#.to_string();
    write(&fixture.roots, &request(&tokens)).expect("write");
    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(
        local.tokens.access_token,
        r#"devin-session-token$abc"quoted\slash"#
    );
}

#[test]
fn a_token_with_a_newline_is_refused_before_anything_is_written() {
    let fixture = Fixture::new();
    let mut tokens = tokens("one");
    tokens.access_token = "key\ninjected = \"other\"".to_string();
    let error = write(&fixture.roots, &request(&tokens)).expect_err("newline");
    assert!(error.to_string().contains("换行"), "{error}");
    assert!(!credential_path(&fixture.roots).exists());
}

#[test]
fn the_snapshot_puts_the_previous_cli_file_and_editor_rows_back() {
    let fixture = Fixture::new();
    let path = fixture.with_database();
    let previous = tokens("old");
    write(&fixture.roots, &request(&previous)).expect("seed cli");
    let snapshot = snapshot(&fixture.roots).expect("snapshot");
    let tokens = tokens("one");
    write(&fixture.roots, &request(&tokens)).expect("write");
    switch::restore(&snapshot).expect("restore");

    assert!(toml_text(&fixture.roots).contains("windsurf_api_key = \"key-old\""));
    let status: Value =
        serde_json::from_str(&row(&path, AUTH_STATUS_KEY).expect("status")).expect("json");
    assert_eq!(status["apiKey"], "key-old");
}

#[test]
fn restoring_a_snapshot_taken_before_any_cli_file_removes_it() {
    let fixture = Fixture::new();
    let path = fixture.with_database();
    let snapshot = snapshot(&fixture.roots).expect("snapshot");
    let tokens = tokens("one");
    write(&fixture.roots, &request(&tokens)).expect("write");
    switch::restore(&snapshot).expect("restore");

    assert!(
        !credential_path(&fixture.roots).exists(),
        "the new file is removed"
    );
    let status: Value =
        serde_json::from_str(&row(&path, AUTH_STATUS_KEY).expect("status")).expect("json");
    assert_eq!(status["apiKey"], "previous-key");
}

#[test]
fn live_identity_is_the_email_the_status_row_shows() {
    let identity = crate::oauth::Identity {
        email: Some("dev@example.com".to_string()),
        ..crate::oauth::Identity::default()
    };
    assert_eq!(live_identity(&identity).as_deref(), Some("dev@example.com"));
    assert_eq!(live_identity(&crate::oauth::Identity::default()), None);
}

#[test]
fn the_env_sandbox_keeps_a_real_switch_inside_the_sandbox() {
    let sandbox = Sandbox::new();
    let roots = PathRoots::from_env();
    let tokens = tokens("one");
    let outcome = write(&roots, &request(&tokens)).expect("write");
    let expected = sandbox.tool_path(&[".local", "share", "devin", "credentials.toml"]);
    assert_eq!(PathBuf::from(&outcome.target), expected);
    assert!(expected.is_file());
    assert!(
        !paths::devin_desktop_state_db_path(&roots).exists(),
        "the sandbox switch does not invent an editor database"
    );
}
