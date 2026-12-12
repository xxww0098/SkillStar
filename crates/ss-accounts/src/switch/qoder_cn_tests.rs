//! Qoder CN 切号测试：条目形状、官方校验、换账号清字段、回读、回滚与沙箱。
//!
//! 一律落在 temp 目录（PathRoots 注入），碰不到真实的 ~/.qoder-cn。文件形状按官方 CLI
//! 的读写代码钉住，尚未用真实 CLI 做端到端验证。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::oauth::TokenSet;

use super::{credential_path, live_identity, read, snapshot, write};
use crate::switch::{self, DesktopOs, PathRoots, SwitchRequest};
use crate::test_support::Sandbox;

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

    fn home(&self) -> &Path {
        self.dir.path()
    }

    fn path(&self) -> PathBuf {
        credential_path(&self.roots)
    }

    /// Put a credential file there as if the CLI had written it.
    fn seed(&self, body: &str) {
        let path = self.path();
        std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
        std::fs::write(&path, body).expect("seed");
    }

    fn raw(&self) -> String {
        std::fs::read_to_string(self.path()).expect("file")
    }

    fn body(&self) -> Value {
        serde_json::from_str(&self.raw()).expect("json")
    }
}

const EXPIRES_AT: i64 = 1_800_003_600;

fn tokens(access_token: &str, refresh_token: Option<&str>, expires_at: Option<i64>) -> TokenSet {
    TokenSet {
        access_token: access_token.to_string(),
        refresh_token: refresh_token.map(str::to_string),
        id_token: None,
        expires_at,
        token_type: "Bearer".to_string(),
    }
}

fn request<'a>(
    tokens: &'a TokenSet,
    account_id: Option<&'a str>,
    display_name: &'a str,
    email: Option<&'a str>,
) -> SwitchRequest<'a> {
    SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent: "qoder-cn",
        tokens,
        provider_state: None,
        display_name,
        account_id,
        email,
    }
}

/// An official-shaped file with one `cn` entry, as the CLI leaves it.
fn official_file(user_id: &str, access_token: &str, created_at: i64) -> String {
    json!({
        "version": 1,
        "accounts": {
            "cn": {
                "region": "cn",
                "userId": user_id,
                "userName": "Ada",
                "email": "ada@example.com",
                "organizationId": "org-1",
                "organizationName": "Org One",
                "accessToken": access_token,
                "refreshToken": "drt-old",
                "expiresAt": 1_800_003_600_000_i64,
                "createdAt": created_at,
                "updatedAt": created_at
            }
        }
    })
    .to_string()
}

#[test]
fn writes_the_cn_entry_in_the_shape_the_cli_reads() {
    let fixture = Fixture::new();
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    let before = chrono::Utc::now().timestamp_millis();
    let outcome = write(
        &fixture.roots,
        &request(
            &tokens,
            Some("u-1"),
            "Ada",
            Some("ada@example.com"),
        ),
    )
    .expect("write");
    let after = chrono::Utc::now().timestamp_millis();
    assert_eq!(outcome.agent, "qoder-cn");
    assert_eq!(outcome.live.as_deref(), Some("u-1"));
    assert_eq!(
        std::path::Path::new(&outcome.target),
        fixture.home().join("home/.qoder-cn/qoder_oauth_creds.json")
    );

    let body = fixture.body();
    assert_eq!(body["version"], 1);
    assert_eq!(body["accounts"].as_object().expect("accounts").len(), 1);
    let entry = &body["accounts"]["cn"];
    assert_eq!(entry["region"], "cn");
    assert_eq!(entry["userId"], "u-1");
    assert_eq!(entry["userName"], "Ada");
    assert_eq!(entry["email"], "ada@example.com");
    assert_eq!(entry["accessToken"], "dt-1");
    assert_eq!(entry["refreshToken"], "drt-1");
    // 秒写成毫秒。
    assert_eq!(entry["expiresAt"], 1_800_003_600_000_i64);
    for stamp in ["createdAt", "updatedAt"] {
        let Value::Number(stamp) = &entry[stamp] else {
            panic!("{stamp} must be a JSON number, got {}", entry[stamp]);
        };
        let stamp = stamp.as_i64().expect("whole milliseconds");
        assert!(
            (before..=after).contains(&stamp),
            "{stamp} is outside the write window"
        );
    }
    // 官方读取代码要求的每个字段都在。
    for field in ["region", "userId", "userName", "accessToken", "refreshToken"] {
        assert!(entry[field].is_string(), "{field}");
    }
    for field in ["expiresAt", "createdAt", "updatedAt"] {
        assert!(entry[field].is_number(), "{field}");
    }

    // 官方写的是两格缩进加一个换行；文件只给本人读。
    let raw = fixture.raw();
    assert!(raw.starts_with("{\n  \"accounts\": {"), "{raw}");
    assert!(raw.ends_with("\n  \"version\": 1\n}\n"), "{raw}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(fixture.path())
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn the_name_falls_back_to_the_email_then_the_user_id() {
    let fixture = Fixture::new();
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    // 记录里还是占位名（agent id）：用邮箱。
    write(
        &fixture.roots,
        &request(
            &tokens,
            Some("u-1"),
            "qoder-cn",
            Some("ada@example.com"),
        ),
    )
    .expect("write");
    assert_eq!(fixture.body()["accounts"]["cn"]["userName"], "ada@example.com");

    // 邮箱也没有：官方登录最后的退路是 uid。
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "qoder-cn", None),
    )
    .expect("write");
    let entry = &fixture.body()["accounts"]["cn"];
    assert_eq!(entry["userName"], "u-1");
    assert!(entry.get("email").is_none(), "no email is written as none: {entry}");
}

#[test]
fn a_record_without_the_required_fields_is_refused_and_nothing_is_written() {
    let fixture = Fixture::new();
    let full = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));

    // 官方读取代码要求 accessToken / refreshToken / userId / userName 非空：缺一个，
    // CLI 就把这条当没登录。
    let no_refresh = write(
        &fixture.roots,
        &request(
            &tokens("dt-1", None, Some(EXPIRES_AT)),
            Some("u-1"),
            "Ada",
            None,
        ),
    )
    .expect_err("no refresh token");
    assert!(no_refresh.to_string().contains("refresh token"), "{no_refresh}");

    let no_user = write(&fixture.roots, &request(&full, None, "Ada", None))
        .expect_err("no user id");
    assert!(no_user.to_string().contains("user id"), "{no_user}");

    let no_access = write(
        &fixture.roots,
        &request(
            &tokens("  ", Some("drt-1"), Some(EXPIRES_AT)),
            Some("u-1"),
            "Ada",
            None,
        ),
    )
    .expect_err("no access token");
    assert!(no_access.to_string().contains("device token"), "{no_access}");

    assert!(!fixture.path().exists(), "nothing was written");
}

#[test]
fn an_unknown_expiry_is_written_as_now_so_the_cli_refreshes_first_thing() {
    let fixture = Fixture::new();
    let tokens = tokens("dt-1", Some("drt-1"), None);
    let before = chrono::Utc::now().timestamp_millis();
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect("write");
    let after = chrono::Utc::now().timestamp_millis();
    let written = fixture.body()["accounts"]["cn"]["expiresAt"]
        .as_i64()
        .expect("milliseconds");
    assert!(
        (before..=after).contains(&written),
        "an undated token is written as expiring now, got {written}"
    );
}

#[test]
fn other_regions_and_unknown_keys_survive() {
    let fixture = Fixture::new();
    fixture.seed(
        r#"{"version":1,"futureKey":"keep-me","accounts":{"global":{"region":"global","userId":"g-1","userName":"Global User","accessToken":"dt-g","refreshToken":"drt-g","expiresAt":1800003600000,"createdAt":1,"updatedAt":1}}}"#,
    );
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect("write");

    let body = fixture.body();
    assert_eq!(body["futureKey"], "keep-me");
    assert_eq!(body["accounts"]["global"]["accessToken"], "dt-g");
    assert_eq!(body["accounts"]["global"]["createdAt"], 1);
    assert_eq!(body["accounts"]["cn"]["accessToken"], "dt-1");
}

#[test]
fn a_file_without_a_version_or_without_a_object_root_starts_over() {
    let fixture = Fixture::new();
    fixture.seed(r#"{"accounts":{"cn":{"accessToken":"partial"}}}"#);
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect("write");
    assert_eq!(fixture.body()["version"], 1);
    assert_eq!(fixture.body()["accounts"]["cn"]["accessToken"], "dt-1");

    let fixture = Fixture::new();
    fixture.seed("[]");
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect("write");
    assert_eq!(fixture.body()["accounts"]["cn"]["userId"], "u-1");
}

#[test]
fn switching_to_another_account_drops_the_previous_accounts_fields() {
    let fixture = Fixture::new();
    fixture.seed(&official_file("u-1", "dt-old", 1_000));
    let tokens = tokens("dt-2", Some("drt-2"), Some(EXPIRES_AT));
    let before = chrono::Utc::now().timestamp_millis();
    write(&fixture.roots, &request(&tokens, Some("u-2"), "Grace", None)).expect("write");

    let entry = &fixture.body()["accounts"]["cn"];
    assert_eq!(entry["userId"], "u-2");
    assert_eq!(entry["userName"], "Grace");
    assert_eq!(entry["accessToken"], "dt-2");
    assert_eq!(entry["refreshToken"], "drt-2");
    // 上一个账号的组织、邮箱与首次登录时刻不属于这一个。
    assert!(entry.get("organizationId").is_none(), "{entry}");
    assert!(entry.get("organizationName").is_none(), "{entry}");
    assert!(entry.get("email").is_none(), "{entry}");
    assert!(
        entry["createdAt"].as_i64().unwrap_or_default() >= before,
        "a new account starts its own clock: {}",
        entry["createdAt"]
    );
}

#[test]
fn the_same_account_keeps_its_organization_and_first_login_time() {
    let fixture = Fixture::new();
    fixture.seed(&official_file("u-1", "dt-old", 1_000));
    let tokens = tokens("dt-new", Some("drt-new"), Some(EXPIRES_AT));
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", Some("ada@example.com")),
    )
    .expect("write");

    let entry = &fixture.body()["accounts"]["cn"];
    assert_eq!(entry["accessToken"], "dt-new");
    assert_eq!(entry["refreshToken"], "drt-new");
    assert_eq!(entry["organizationId"], "org-1");
    assert_eq!(entry["organizationName"], "Org One");
    assert_eq!(entry["createdAt"], 1_000);
    assert!(entry["updatedAt"].as_i64().unwrap_or_default() > 1_000);
}

#[test]
fn reads_back_the_login_and_its_identity() {
    let fixture = Fixture::new();
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", Some("ada@example.com")),
    )
    .expect("write");

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "dt-1");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("drt-1"));
    assert_eq!(local.tokens.expires_at, Some(EXPIRES_AT));
    assert_eq!(local.identity.account_id.as_deref(), Some("u-1"));
    assert_eq!(local.identity.display_name.as_deref(), Some("Ada"));
    assert_eq!(local.identity.email.as_deref(), Some("ada@example.com"));
    assert_eq!(
        std::path::Path::new(&local.source),
        fixture.home().join("home/.qoder-cn/qoder_oauth_creds.json")
    );

    let live = switch::live_with(&fixture.roots, "qoder-cn").expect("live");
    assert_eq!(live.identity.as_deref(), Some("u-1"));
    assert_eq!(live.display_name.as_deref(), Some("Ada"));
    assert_eq!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("dt-1"))
    );
    assert_eq!(
        live.refresh_fingerprint,
        Some(crate::identity::fingerprint("drt-1"))
    );
}

#[test]
fn an_entry_the_official_reader_ignores_is_no_login() {
    // 官方逐条校验：缺 userName、refreshToken 不是字符串、缺 expiresAt、region 不合法。
    // 这些条目在 CLI 里等于没登录，这里也不导入。
    let base = json!({
        "region": "cn", "userId": "u-1", "userName": "Ada",
        "accessToken": "dt-1", "refreshToken": "drt-1",
        "expiresAt": 1_800_003_600_000_i64, "createdAt": 1, "updatedAt": 1
    });
    let variants = [
        json!({ "version": 1, "accounts": { "cn": {} } }),
        {
            let mut entry = base.clone();
            entry.as_object_mut().expect("object").remove("userName");
            json!({ "version": 1, "accounts": { "cn": entry } })
        },
        {
            let mut entry = base.clone();
            entry["refreshToken"] = json!(42);
            json!({ "version": 1, "accounts": { "cn": entry } })
        },
        {
            let mut entry = base.clone();
            entry.as_object_mut().expect("object").remove("expiresAt");
            json!({ "version": 1, "accounts": { "cn": entry } })
        },
        {
            let mut entry = base.clone();
            entry["region"] = json!("eu");
            json!({ "version": 1, "accounts": { "cn": entry } })
        },
        json!({ "version": 1, "accounts": {} }),
        json!({ "version": 1, "accounts": [] }),
        json!({ "version": 1 }),
        json!([]),
        json!("not a file"),
    ];
    for body in variants {
        let fixture = Fixture::new();
        fixture.seed(&body.to_string());
        assert!(
            read(&fixture.roots)
                .expect("a malformed file is not an error")
                .is_none(),
            "{body}"
        );
        assert!(
            switch::live_with(&fixture.roots, "qoder-cn")
                .expect("live")
                .access_fingerprint
                .is_none(),
            "{body}"
        );
    }

    // 只存了国际站（global）的登录：Qoder CN 没有账号。
    let fixture = Fixture::new();
    fixture.seed(
        r#"{"version":1,"accounts":{"global":{"region":"global","userId":"g-1","userName":"Global User","accessToken":"dt-g","refreshToken":"drt-g","expiresAt":1800003600000,"createdAt":1,"updatedAt":1}}}"#,
    );
    assert!(read(&fixture.roots).expect("read").is_none());
}

#[test]
fn a_file_of_another_version_is_refused_on_read_and_on_write() {
    let fixture = Fixture::new();
    fixture.seed(r#"{"version":2,"accounts":{"cn":{"accessToken":"x"}}}"#);
    let error = read(&fixture.roots).expect_err("the CLI would refuse this file too");
    assert!(error.to_string().contains("version 2"), "{error}");

    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    let error = write(
        &fixture.roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect_err("never overwrite a file of a newer CLI");
    assert!(error.to_string().contains("version 2"), "{error}");
    assert_eq!(fixture.raw(), r#"{"version":2,"accounts":{"cn":{"accessToken":"x"}}}"#);
}

#[test]
fn a_missing_file_is_no_login_and_no_error() {
    let fixture = Fixture::new();
    assert!(read(&fixture.roots).expect("read").is_none());
    let live = switch::live_with(&fixture.roots, "qoder-cn").expect("live");
    assert_eq!(live.identity, None);
    assert_eq!(live.access_fingerprint, None);
}

#[test]
fn the_snapshot_puts_the_previous_file_back() {
    let fixture = Fixture::new();
    let previous = official_file("u-1", "dt-old", 1_000);
    fixture.seed(&previous);

    let snapshot = snapshot(&fixture.roots).expect("snapshot");
    let tokens = tokens("dt-2", Some("drt-2"), Some(EXPIRES_AT));
    write(&fixture.roots, &request(&tokens, Some("u-2"), "Grace", None)).expect("write");
    assert_eq!(fixture.body()["accounts"]["cn"]["userId"], "u-2");
    switch::restore(&snapshot).expect("restore");
    assert_eq!(fixture.raw(), previous);
}

#[test]
fn live_identity_prefers_the_provider_account_id() {
    let both = crate::oauth::Identity {
        email: Some("ada@example.com".to_string()),
        account_id: Some("u-1".to_string()),
        ..crate::oauth::Identity::default()
    };
    assert_eq!(live_identity(&both), Some("u-1".to_string()));
    let email_only = crate::oauth::Identity {
        email: Some("ada@example.com".to_string()),
        ..crate::oauth::Identity::default()
    };
    assert_eq!(
        live_identity(&email_only).as_deref(),
        Some("ada@example.com")
    );
    assert_eq!(live_identity(&crate::oauth::Identity::default()), None);
}

#[test]
fn the_env_sandbox_keeps_a_real_switch_out_of_the_real_home() {
    let sandbox = Sandbox::new();
    // 开发者若导出了 QODERCN_CONFIG_DIR，也不能把一次测试切换拽出沙箱。
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe {
        std::env::set_var(
            "QODERCN_CONFIG_DIR",
            sandbox.root().join("outside-the-sandbox"),
        );
    }
    let roots = PathRoots::from_env();
    let tokens = tokens("dt-1", Some("drt-1"), Some(EXPIRES_AT));
    let outcome = write(
        &roots,
        &request(&tokens, Some("u-1"), "Ada", None),
    )
    .expect("write");
    assert!(
        PathBuf::from(&outcome.target).starts_with(sandbox.tool_path(&[])),
        "{} escaped the sandbox",
        outcome.target
    );
    assert!(!sandbox.root().join("outside-the-sandbox").exists());
}
