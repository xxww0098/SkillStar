//! OpenCode 切号测试：行的形状、当前的那一行、旧 integration 的只读回退、回读、回滚。
//!
//! 一律落在 temp 目录（PathRoots 注入），碰不到真实的 opencode.db。表结构照官方客户端的
//! 迁移原样建。文件形状按官方客户端 2.5.1 的读写代码钉住，API key 那一行与本机真实的一行
//! 对上；没有用真实客户端做过端到端验证（写回后正在运行的客户端会不会换过来没验证）。

use std::path::PathBuf;

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::CredentialKind;
use crate::oauth::TokenSet;
use crate::oauth::agents::opencode::OpencodeState;

use super::{credential_path, live_identity, read, snapshot, write};
use crate::switch::{self, ClientSnapshot, DesktopOs, PathRoots, SwitchRequest};

/// The table exactly as the official client's migration creates it.
const DDL: &str = "
CREATE TABLE `credential` (
  `id` text PRIMARY KEY,
  `integration_id` text,
  `label` text NOT NULL,
  `value` text NOT NULL,
  `connector_id` text,
  `method_id` text,
  `active` integer,
  `time_created` integer NOT NULL,
  `time_updated` integer NOT NULL
);";

/// A temp home plus the roots that resolve inside it.
struct Fixture {
    dir: tempfile::TempDir,
    roots: PathRoots,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let roots = PathRoots::for_os(DesktopOs::Macos, dir.path().join("home"));
        Self { dir, roots }
    }

    fn path(&self) -> PathBuf {
        credential_path(&self.roots)
    }

    /// Create the database the way the official client does, before any login;
    /// open it as it is when it is already there.
    fn database(&self) -> Connection {
        let path = self.path();
        std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
        let existed = path.exists();
        let connection = Connection::open(&path).expect("database");
        if !existed {
            connection.execute_batch(DDL).expect("table");
        }
        connection
    }

    /// Put rows there as if the official client had written them.
    fn seed(&self, rows: &[(&str, &str, &str, &str, i64)]) {
        let mut connection = self.database();
        let transaction = connection.transaction().expect("transaction");
        for (id, integration, label, value, active) in rows {
            transaction
                .execute(
                    "INSERT INTO credential (id, integration_id, label, value, active, time_created, time_updated) \
                     VALUES (?1, ?2, ?3, ?4, ?5, 1000, 1000)",
                    rusqlite::params![id, integration, label, value, active],
                )
                .expect("seed row");
        }
        transaction.commit().expect("commit");
    }

    /// Every row of one integration, current first (the official ordering).
    fn rows(&self, integration: &str) -> Vec<(String, String, Value, bool)> {
        let connection = Connection::open(self.path()).expect("database");
        let mut statement = connection
            .prepare(
                "SELECT id, label, value, active FROM credential WHERE integration_id = ?1 \
                 ORDER BY active DESC, time_created DESC, id DESC",
            )
            .expect("select");
        statement
            .query_map([integration], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)? != 0,
                ))
            })
            .expect("rows")
            .map(|row| row.expect("row"))
            .map(|(id, label, value, active)| (id, label, serde_json::from_str(&value).expect("json"), active))
            .collect()
    }
}

const KEY_ROW: &str = r#"{"type":"key","key":"oc_sk_test_key_0001"}"#;
/// The user's real row shape (an older client's Go login), with a made-up key.
const LEGACY_KEY_ROW: &str = r#"{"type":"key","key":"oc_legacy_key_0001"}"#;
const OAUTH_ROW: &str = r#"{"type":"oauth","methodID":"device","refresh":"rt-stored","access":"at-stored","expires":1800003600000,"metadata":{"server":"https://opencode.ai/console","accountID":"user-stored","email":"stored@example.com","orgID":"org-stored","orgName":"Stored Org"}}"#;

fn oauth_tokens(access: &str, refresh: &str) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: Some(refresh.to_string()),
        id_token: None,
        expires_at: Some(1_800_003_600),
        token_type: "Bearer".to_string(),
    }
}

fn api_key(key: &str) -> TokenSet {
    TokenSet {
        access_token: key.to_string(),
        ..TokenSet::default()
    }
}

fn state(org_id: Option<&str>, org_name: Option<&str>) -> Value {
    OpencodeState {
        org_id: org_id.map(str::to_string),
        org_name: org_name.map(str::to_string),
        zen_denied_at: None,
    }
    .to_value()
}

fn request<'a>(
    tokens: &'a TokenSet,
    credential_kind: CredentialKind,
    provider_state: Option<&'a Value>,
) -> SwitchRequest<'a> {
    SwitchRequest {
        agent: "opencode",
        tokens,
        credential_kind,
        provider_state,
        display_name: "dev@example.com",
        account_id: Some("user-1"),
        email: Some("dev@example.com"),
    }
}

#[test]
fn an_api_key_row_reads_as_an_api_key_credential() {
    let fixture = Fixture::new();
    fixture.seed(&[("cred_a", "opencode", "default", KEY_ROW, 1)]);
    let local = read(&fixture.roots).expect("read").expect("a credential");
    assert_eq!(local.credential_kind, CredentialKind::ApiKey);
    assert_eq!(local.tokens.access_token, "oc_sk_test_key_0001");
    assert_eq!(local.tokens.refresh_token, None, "a key never refreshes");
    assert_eq!(local.tokens.expires_at, None, "a key never expires");
    assert_eq!(local.identity.account_id, None, "the row does not say whose key it is");
    assert!(local.provider_state.is_none());
    assert_eq!(local.source, fixture.path().display().to_string());

    // 没有账号 id 也没有邮箱：对账只能拿 key 的指纹去对。
    assert_eq!(live_identity(&local.identity), None);
}

#[test]
fn an_oauth_row_reads_with_its_expiry_in_seconds_and_its_organisation() {
    let fixture = Fixture::new();
    fixture.seed(&[("cred_a", "opencode", "Stored Org", OAUTH_ROW, 1)]);
    let local = read(&fixture.roots).expect("read").expect("a credential");
    assert_eq!(local.credential_kind, CredentialKind::OAuth);
    assert_eq!(local.tokens.access_token, "at-stored");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("rt-stored"));
    assert_eq!(local.tokens.expires_at, Some(1_800_003_600), "the row counts milliseconds");
    assert_eq!(local.identity.account_id.as_deref(), Some("user-stored"));
    assert_eq!(local.identity.email.as_deref(), Some("stored@example.com"));
    assert_eq!(local.identity.display_name, None, "the title is the email");
    assert_eq!(
        local.provider_state,
        Some(state(Some("org-stored"), Some("Stored Org")))
    );
    assert_eq!(live_identity(&local.identity).as_deref(), Some("user-stored"));
}

#[test]
fn the_current_row_is_the_active_one_and_an_older_client_s_login_still_reads() {
    let fixture = Fixture::new();
    fixture.seed(&[
        ("cred_old", "opencode", "default", KEY_ROW, 0),
        ("cred_now", "opencode", "Stored Org", OAUTH_ROW, 1),
    ]);
    let local = read(&fixture.roots).expect("read").expect("a credential");
    assert_eq!(local.tokens.access_token, "at-stored", "the active row wins");

    // 只有旧版本留下的 `opencode-go` 那一行：本机导入与「当前」照样读得到它。
    let legacy = Fixture::new();
    legacy.seed(&[("cred_legacy", "opencode-go", "OpenCode Go", LEGACY_KEY_ROW, 1)]);
    let local = read(&legacy.roots).expect("read").expect("the legacy login");
    assert_eq!(local.credential_kind, CredentialKind::ApiKey);
    assert_eq!(local.tokens.access_token, "oc_legacy_key_0001");

    // 两族都在时读当前这一族，旧的那一行不动。
    fixture.seed(&[("cred_legacy", "opencode-go", "OpenCode Go", LEGACY_KEY_ROW, 1)]);
    let local = read(&fixture.roots).expect("read").expect("a credential");
    assert_eq!(local.tokens.access_token, "at-stored");
}

#[test]
fn nothing_is_read_before_the_first_login() {
    let fixture = Fixture::new();
    assert!(read(&fixture.roots).expect("read").is_none(), "no database yet");

    // 库在、表还没建出来（比凭据表更老的库）。
    let path = fixture.path();
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    Connection::open(&path).expect("database").execute_batch("CREATE TABLE other (id text)").expect("table");
    assert!(read(&fixture.roots).expect("read").is_none());
    assert!(matches!(
        snapshot(&fixture.roots).expect("snapshot"),
        ClientSnapshot::Opencode(_)
    ));
}

#[test]
fn a_connection_that_is_neither_a_login_nor_a_key_imports_nothing() {
    let fixture = Fixture::new();
    fixture.seed(&[
        ("cred_env", "opencode", "env", r#"{"type":"external","methodID":"env"}"#, 1),
        ("cred_broken", "opencode", "default", "not json", 0),
    ]);
    assert!(read(&fixture.roots).expect("read").is_none());
}

#[test]
fn writing_an_api_key_adds_one_active_row_in_the_official_shape() {
    let fixture = Fixture::new();
    fixture.seed(&[("cred_old", "opencode", "Stored Org", OAUTH_ROW, 1)]);
    let key = api_key("  oc_sk_new_key_0001  ");
    let outcome = write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None)).expect("write");
    assert_eq!(outcome.agent, "opencode");
    assert_eq!(outcome.live, None, "a key row names no account");
    assert_eq!(outcome.target, fixture.path().display().to_string());

    let rows = fixture.rows("opencode");
    assert_eq!(rows.len(), 2);
    let (id, label, value, active) = &rows[0];
    assert!(id.starts_with("cred_") && id.len() == 31, "the official id shape: {id}");
    assert_eq!(label, "default");
    assert_eq!(*value, json!({"type": "key", "key": "oc_sk_new_key_0001"}), "trimmed, nothing else in the row");
    assert!(*active);
    // 上一行登录留在表里，只是不再是他。
    assert_eq!(rows[1].0, "cred_old");
    assert!(!rows[1].3);

    // 回读：同一枚 key，按指纹认得出是刚写进去的。
    let live = switch::live_with(&fixture.roots, "opencode").expect("live");
    assert_eq!(
        live.access_fingerprint.as_deref(),
        Some(crate::identity::fingerprint("oc_sk_new_key_0001").as_str())
    );
    assert_eq!(
        read(&fixture.roots).expect("read").expect("the key").tokens.access_token,
        "oc_sk_new_key_0001"
    );
}

#[test]
fn writing_the_same_key_again_lifts_its_own_row_instead_of_adding_one() {
    let fixture = Fixture::new();
    fixture.database();
    let key = api_key("oc_sk_again_0001");
    write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None)).expect("write");
    let first_id = fixture.rows("opencode")[0].0.clone();
    // 换到别的凭据，再切回来：行 id 不变，客户端对它的引用还在。
    write(&fixture.roots, &request(&oauth_tokens("at-x", "rt-x"), CredentialKind::OAuth, None))
        .expect("write another");
    assert!(!fixture.rows("opencode").iter().any(|row| row.3 && row.0 == first_id));
    write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None)).expect("write again");
    let rows = fixture.rows("opencode");
    assert_eq!(rows.len(), 2, "no third row for the same key");
    assert_eq!(rows[0].0, first_id);
    assert!(rows[0].3);
}

#[test]
fn writing_a_login_stores_the_official_oauth_row() {
    let fixture = Fixture::new();
    fixture.database();
    let tokens = oauth_tokens("at-1", "rt-1");
    let state = state(Some("org-1"), Some("Default"));
    write(&fixture.roots, &request(&tokens, CredentialKind::OAuth, Some(&state))).expect("write");

    let (_, label, value, active) = fixture.rows("opencode")[0].clone();
    assert!(active);
    assert_eq!(label, "Default", "the row is named after the organisation");
    assert_eq!(
        value,
        json!({
            "type": "oauth",
            "methodID": "device",
            "refresh": "rt-1",
            "access": "at-1",
            "expires": 1_800_003_600_000_i64,
            "metadata": {
                "server": "https://opencode.ai/console",
                "accountID": "user-1",
                "email": "dev@example.com",
                "orgID": "org-1",
                "orgName": "Default"
            }
        })
    );

    let live = switch::live_with(&fixture.roots, "opencode").expect("live");
    assert_eq!(live.identity.as_deref(), Some("user-1"));
    assert_eq!(
        live.refresh_fingerprint.as_deref(),
        Some(crate::identity::fingerprint("rt-1").as_str())
    );
}

#[test]
fn a_login_without_an_organisation_is_stored_without_one() {
    let fixture = Fixture::new();
    fixture.database();
    let tokens = oauth_tokens("at-1", "rt-1");
    write(&fixture.roots, &request(&tokens, CredentialKind::OAuth, None)).expect("write");
    let (label, value) = {
        let (_, label, value, _) = fixture.rows("opencode")[0].clone();
        (label, value)
    };
    assert_eq!(label, "default");
    assert_eq!(
        value["metadata"],
        json!({"server": "https://opencode.ai/console", "accountID": "user-1", "email": "dev@example.com"})
    );
}

#[test]
fn writing_never_touches_the_older_client_s_rows() {
    let fixture = Fixture::new();
    fixture.seed(&[("cred_legacy", "opencode-go", "OpenCode Go", LEGACY_KEY_ROW, 1)]);
    let key = api_key("oc_sk_other_0001");
    write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None)).expect("write");
    let legacy = fixture.rows("opencode-go");
    assert_eq!(legacy.len(), 1);
    assert_eq!(legacy[0].0, "cred_legacy");
    assert!(legacy[0].3, "another integration keeps serving its own login");
}

#[test]
fn nothing_is_written_before_the_first_login() {
    let fixture = Fixture::new();
    let key = api_key("oc_sk_early_0001");
    let error = write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None))
        .expect_err("no database to write into");
    assert!(error.to_string().contains("先在官方客户端里登录一次"), "{error}");
    assert!(!fixture.path().exists(), "an empty database is never created for the client");

    let empty = TokenSet::default();
    fixture.database();
    assert!(write(&fixture.roots, &request(&empty, CredentialKind::ApiKey, None)).is_err());
}

#[test]
fn a_failed_switch_puts_every_row_back() {
    let fixture = Fixture::new();
    fixture.seed(&[
        ("cred_old", "opencode", "default", KEY_ROW, 0),
        ("cred_now", "opencode", "Stored Org", OAUTH_ROW, 1),
    ]);
    let before = snapshot(&fixture.roots).expect("snapshot");
    let key = api_key("oc_sk_rollback_0001");
    write(&fixture.roots, &request(&key, CredentialKind::ApiKey, None)).expect("write");
    assert_eq!(fixture.rows("opencode").len(), 3);
    switch::restore(&before).expect("restore");

    let rows = fixture.rows("opencode");
    assert_eq!(rows.len(), 2, "the inserted row is gone again");
    assert_eq!(rows[0].0, "cred_now");
    assert!(rows[0].3, "the previous login serves again");
    assert_eq!(rows[1].0, "cred_old");
    assert!(!rows[1].3);
    let connection = Connection::open(fixture.path()).expect("database");
    let (created, updated, method, connector): (i64, i64, Option<String>, Option<String>) =
        connection
            .query_row(
                "SELECT time_created, time_updated, method_id, connector_id FROM credential WHERE id = 'cred_now'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("the row");
    assert_eq!((created, updated), (1000, 1000));
    assert_eq!((method, connector), (None, None), "the official columns are left alone");
}

#[test]
fn new_row_ids_have_the_official_shape() {
    let id = super::super::opencode_store::new_row_id(1_800_000_000_000);
    assert!(id.starts_with("cred_"));
    assert_eq!(id.len(), 31);
    let (stamp, random) = id["cred_".len()..].split_at(12);
    assert!(
        stamp.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "the first 12 are the time in hex: {id}"
    );
    assert!(
        random
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric()),
        "the last 14 are base62: {id}"
    );
    assert_ne!(
        super::super::opencode_store::new_row_id(1_800_000_000_000),
        id,
        "two ids in the same millisecond differ"
    );
}

#[test]
fn the_database_lives_where_the_official_client_puts_it() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture.path(),
        fixture.dir.path().join("home/.local/share/opencode/opencode.db")
    );
}
