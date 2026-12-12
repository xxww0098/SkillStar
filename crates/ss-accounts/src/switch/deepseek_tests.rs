//! 切号入口的测试：官方客户端那份凭据文件读得回、写得进、写坏了放得回去。每次写入都落在
//! 临时目录里——路径是注入的，没有测试碰得到开发机真实的 `~/.dsh`。
//!
//! 文件的排版取自真机文件的脱敏副本（`tests/fixtures/deepseek/credentials_redacted.yaml`）。

use std::path::{Path, PathBuf};

use super::{credential_path, live_identity, read, snapshot, write};
use crate::oauth::{Identity, TokenSet};
use crate::switch::{self, DesktopOs, PathRoots, SwitchRequest};
use crate::test_support::Sandbox;

const REAL_FILE: &str =
    include_str!("../../tests/fixtures/deepseek/credentials_redacted.yaml");
/// 那份文件里 DeepSeek 账号令牌的占位。
const STORED: &str = "REDACTED-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
/// 真文件里那一条记录从第几行开始（从 0 数），令牌又在它之后第几行。
const RECORD_LINE: usize = 11;
const TOKEN_LINE: usize = RECORD_LINE + 4;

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

    /// The credential file, whose directory nothing has created yet.
    fn path(&self) -> PathBuf {
        credential_path(&self.roots)
    }

    /// 把一份现成的文件摆成官方客户端留下的样子。
    fn install(&self, text: &str) {
        let path = self.path();
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
        std::fs::write(&path, text).expect("the credential file");
    }

    /// `.dsh` 里现在有的文件名，排好序：写完不该留下锁、临时文件或认领文件。
    fn entries(&self) -> Vec<String> {
        let mut names = std::fs::read_dir(self.path().parent().expect("a parent"))
            .expect("the client's directory")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.path()).expect("the credential file")
    }
}

fn tokens(token: &str) -> TokenSet {
    TokenSet {
        access_token: token.to_string(),
        refresh_token: None,
        id_token: None,
        expires_at: None,
        token_type: "Bearer".to_string(),
    }
}

fn request<'a>(tokens: &'a TokenSet) -> SwitchRequest<'a> {
    SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent: "deepseek",
        tokens,
        provider_state: None,
        display_name: "Dev Example",
        account_id: Some("account-1"),
        email: Some("dev@example.com"),
    }
}

#[test]
fn the_login_lives_in_the_dsh_dir_under_the_home() {
    let fixture = Fixture::new();
    let expected = Path::new("/home/dev/.dsh/.credentials.yaml");
    for os in [DesktopOs::Macos, DesktopOs::Windows, DesktopOs::Linux] {
        let roots = PathRoots::for_os(os, PathBuf::from("/home/dev"));
        assert_eq!(credential_path(&roots), expected, "{os:?}");
        // 注册表把切号入口指到同一个地方。
        assert_eq!(
            switch::credential_path_with(&roots, "deepseek").expect("registered"),
            expected
        );
    }
    assert_eq!(
        credential_path(&fixture.roots),
        fixture.dir.path().join("home/.dsh/.credentials.yaml")
    );
    // 官方客户端自己认 DSH_HOME：挪过目录的用户要跟过去。
    let moved = PathRoots {
        dsh_home: Some(PathBuf::from("/opt/dsh")),
        ..PathRoots::for_os(DesktopOs::Macos, PathBuf::from("/home/dev"))
    };
    assert_eq!(
        credential_path(&moved),
        Path::new("/opt/dsh/.credentials.yaml")
    );
}

#[test]
fn a_first_login_writes_the_document_the_client_itself_writes() {
    let fixture = Fixture::new();
    let outcome = write(&fixture.roots, &request(&tokens("first-token"))).expect("write");
    assert_eq!(outcome.agent, "deepseek");
    // 这份文件不带身份：写完说不出客户端在服务谁，对账靠令牌指纹。
    assert_eq!(outcome.live, None);
    assert_eq!(Path::new(&outcome.target), fixture.path());
    assert_eq!(
        fixture.text(),
        concat!(
            "version: 1\n",
            "records:\n",
            "  deepseek-account-platform/default:\n",
            "    kind: grant\n",
            "    payload:\n",
            "      version: 1\n",
            "      token: \"first-token\"\n",
            "      issuer: https://platform.deepseek.com\n",
        )
    );
    // 官方客户端在非 Windows 上不读组或其他用户能读的文件：目录和文件一落盘就是私有的。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| std::fs::metadata(path).expect("metadata").permissions().mode();
        assert_eq!(mode(&fixture.path()) & 0o777, 0o600);
        assert_eq!(
            mode(fixture.path().parent().expect("a parent")) & 0o777,
            0o700
        );
    }
    // 没有锁、没有临时文件留下。
    assert_eq!(fixture.entries(), [".credentials.yaml"]);

    let local = read(&fixture.roots).expect("read").expect("a session");
    assert_eq!(local.tokens.access_token, "first-token");
    assert_eq!(local.tokens.refresh_token, None);
    assert_eq!(local.tokens.expires_at, None, "the platform token never expires");
    assert!(matches!(local.credential_kind, crate::CredentialKind::OAuth));
    assert_eq!(local.identity, Identity::default(), "the file holds no identity");
    assert_eq!(local.source, fixture.path().display().to_string());
}

#[test]
fn a_switch_rewrites_only_the_token_line_of_the_clients_own_file() {
    let fixture = Fixture::new();
    fixture.install(REAL_FILE);
    let before: Vec<&str> = REAL_FILE.lines().collect();
    assert!(before[TOKEN_LINE].ends_with(STORED), "the fixture moved");

    write(&fixture.roots, &request(&tokens("switched-token"))).expect("write");

    let written = fixture.text();
    let after: Vec<&str> = written.lines().collect();
    assert_eq!(after.len(), before.len(), "the record keeps its size");
    let changed: Vec<usize> = (0..before.len())
        .filter(|&index| before[index] != after[index])
        .collect();
    assert_eq!(
        changed,
        [TOKEN_LINE],
        "the device record, the browser session and the saved API keys stay as they were"
    );
    assert_eq!(after[TOKEN_LINE], "      token: \"switched-token\"");
    // 文件里只有令牌：账号的名字、邮箱、平台账号 id 都不往客户端的文件里写。
    let text = fixture.text();
    assert!(
        !text.contains("dev@example.com") && !text.contains("Dev Example") && !text.contains("account-1"),
        "the account's identity stays out of the client's file"
    );
    assert_eq!(fixture.entries(), [".credentials.yaml"]);
    assert_eq!(
        read(&fixture.roots).expect("read").expect("a session").tokens.access_token,
        "switched-token"
    );
}

#[test]
fn a_second_switch_replaces_the_first() {
    let fixture = Fixture::new();
    write(&fixture.roots, &request(&tokens("one"))).expect("write");
    let first = fixture.text();
    write(&fixture.roots, &request(&tokens("two"))).expect("write");
    assert_eq!(fixture.text(), first.replace("token: \"one\"", "token: \"two\""));
    assert_eq!(fixture.entries(), [".credentials.yaml"]);
}

#[test]
fn a_missing_client_and_a_logged_out_one_have_nothing_to_import() {
    let fixture = Fixture::new();
    assert!(read(&fixture.roots).expect("read").is_none());
    let live = switch::live_with(&fixture.roots, "deepseek").expect("live");
    assert_eq!(live.identity, None);
    assert_eq!(live.access_fingerprint, None);
    assert_eq!(live.source, fixture.path().display().to_string());

    // 登出后官方客户端把那一条记录从文件里拿掉，别的还在。
    let logged_out = REAL_FILE
        .lines()
        .enumerate()
        .filter(|(index, _)| !(RECORD_LINE..RECORD_LINE + 6).contains(index))
        .map(|(_, line)| format!("{line}\n"))
        .collect::<String>();
    fixture.install(&logged_out);
    assert!(read(&fixture.roots).expect("read").is_none());
    assert_eq!(switch::live_with(&fixture.roots, "deepseek").expect("live").identity, None);

    // 一个空文件同样没有登录，但下一次切换把它写成整份文档。
    fixture.install("");
    assert!(read(&fixture.roots).expect("read").is_none());
    write(&fixture.roots, &request(&tokens("after-empty"))).expect("write");
    assert!(fixture.text().starts_with("version: 1\nrecords:\n"));
    assert_eq!(
        read(&fixture.roots).expect("read").expect("a session").tokens.access_token,
        "after-empty"
    );
}

#[test]
fn live_is_known_by_the_token_fingerprint() {
    let fixture = Fixture::new();
    assert_eq!(live_identity(&Identity::default()), None);
    // 这份文件不写身份；哪天写了，稳定账号 id 优先，其次邮箱。
    assert_eq!(
        live_identity(&Identity {
            email: Some("dev@example.com".to_string()),
            ..Identity::default()
        })
        .as_deref(),
        Some("dev@example.com")
    );
    assert_eq!(
        live_identity(&Identity {
            email: Some("dev@example.com".to_string()),
            account_id: Some("account-1".to_string()),
            display_name: Some("Dev Example".to_string()),
            ..Identity::default()
        })
        .as_deref(),
        Some("account-1")
    );

    write(&fixture.roots, &request(&tokens("live-token"))).expect("write");
    let live = switch::live_with(&fixture.roots, "deepseek").expect("live");
    assert_eq!(live.identity, None);
    assert_eq!(live.display_name, None);
    assert_eq!(
        live.access_fingerprint.as_deref(),
        Some(crate::identity::fingerprint("live-token").as_str())
    );
    assert_eq!(live.refresh_fingerprint, None, "there is no refresh token");
    assert_eq!(live.source, fixture.path().display().to_string());
}

#[test]
fn an_empty_token_writes_nothing_and_a_padded_one_is_written_trimmed() {
    let fixture = Fixture::new();
    for blank in ["", "   ", "\n\t "] {
        let error = write(&fixture.roots, &request(&tokens(blank))).expect_err("no token");
        let shown = error.to_string();
        assert!(shown.contains("没有 DeepSeek 令牌"), "{shown}");
        assert!(
            !fixture.path().parent().expect("a parent").exists(),
            "nothing was created for an account with no token"
        );
    }

    write(&fixture.roots, &request(&tokens("  padded-token \n"))).expect("write");
    assert_eq!(
        read(&fixture.roots).expect("read").expect("a session").tokens.access_token,
        "padded-token"
    );
}

#[test]
fn a_file_the_client_did_not_write_is_left_as_it_is() {
    let fixture = Fixture::new();
    let hand_edited = REAL_FILE.replace("version: 1\n", "version: 1\n# my notes\n");
    assert_ne!(hand_edited, REAL_FILE);
    fixture.install(&hand_edited);

    let error = write(&fixture.roots, &request(&tokens("never-written"))).expect_err("refused");
    let shown = error.to_string();
    assert!(
        shown.contains(&format!("{} 没有被改动", fixture.path().display())),
        "{shown}"
    );
    assert!(!shown.contains(STORED), "{shown}");
    assert_eq!(fixture.text(), hand_edited, "not one byte was touched");
    assert_eq!(fixture.entries(), [".credentials.yaml"], "the lock was let go");
}

#[test]
fn an_unreadable_file_is_reported_without_quoting_it() {
    let fixture = Fixture::new();
    let broken = "records:\n  deepseek-account-platform/default: [unclosed\n  token: sk-leaked\n";
    fixture.install(broken);

    for error in [
        read(&fixture.roots).expect_err("unreadable"),
        switch::live_with(&fixture.roots, "deepseek").expect_err("unreadable"),
        write(&fixture.roots, &request(&tokens("never-written"))).expect_err("unreadable"),
    ] {
        let shown = error.to_string();
        assert!(shown.contains("不是一份读得出的 YAML 文档"), "{shown}");
        assert!(shown.contains(&fixture.path().display().to_string()), "{shown}");
        assert!(
            !shown.contains("sk-leaked") && !format!("{error:?}").contains("sk-leaked"),
            "the file's contents stay out of the error: {shown}"
        );
    }
    assert_eq!(fixture.text(), broken);
    assert_eq!(fixture.entries(), [".credentials.yaml"]);
}

#[test]
fn snapshot_puts_the_previous_file_back() {
    let fixture = Fixture::new();
    fixture.install(REAL_FILE);
    let captured = snapshot(&fixture.roots).expect("snapshot");
    assert!(matches!(captured, switch::ClientSnapshot::File { .. }));
    write(&fixture.roots, &request(&tokens("switched-token"))).expect("write");
    assert!(fixture.text().contains("switched-token"));

    switch::restore(&captured).expect("restore");
    assert_eq!(fixture.text(), REAL_FILE);
    assert_eq!(
        read(&fixture.roots).expect("read").expect("a session").tokens.access_token,
        STORED
    );
}

#[test]
fn snapshot_restores_absence_when_there_was_no_file() {
    let fixture = Fixture::new();
    let captured = snapshot(&fixture.roots).expect("snapshot");
    write(&fixture.roots, &request(&tokens("first"))).expect("write");
    assert!(fixture.path().is_file());

    switch::restore(&captured).expect("restore");
    assert!(
        !fixture.path().exists(),
        "a client that had no credential gets none back"
    );
}

#[test]
fn the_env_sandbox_keeps_a_real_switch_out_of_the_real_home() {
    // SKILLSTAR_TOOL_SYNC_HOME is what stops the public entry points (the ones
    // that read the process environment) from touching a developer's ~/.dsh.
    let sandbox = Sandbox::new();
    let roots = PathRoots::from_env();
    let written = sandbox.tool_path(&[".dsh", ".credentials.yaml"]);
    assert_eq!(credential_path(&roots), written);
    // 测试环境里 DSH_HOME 被清掉，沙箱压过它。
    assert_eq!(roots.dsh_home, None);

    switch::write(&request(&tokens("env-token"))).expect("write through the environment");
    assert!(written.is_file(), "{}", written.display());
    assert_eq!(std::fs::read_to_string(&written).expect("file").lines().count(), 8);

    let live = switch::live("deepseek").expect("live through the environment");
    assert_eq!(
        live.access_fingerprint.as_deref(),
        Some(crate::identity::fingerprint("env-token").as_str())
    );
    assert_eq!(live.source, written.display().to_string());

    let local = read(&roots).expect("read").expect("a session");
    assert_eq!(local.tokens.access_token, "env-token");
}

// ---------------------------------------------------------------------------
// 接进账号库：经服务层的三个入口（本机导入、粘贴令牌、切换）。上游的答复是注入的。
// ---------------------------------------------------------------------------

use crate::oauth::{OAuthError, RefreshOutcome};
use crate::service::{activate_with, add_from_local_with, add_from_token_with, refresh_with};
use crate::usage::{
    Credentials, MoneyAmount, MoneyReading, UsageError, UsageOutcome, UsageSnapshot,
};
use crate::{store, AccountView};

/// 一次读到的余额：一行钱包读数（充值余额、赠金余额），没有窗口。
fn balance(
    _agent: &str,
    creds: &Credentials,
) -> Result<UsageOutcome, UsageError> {
    Ok(UsageOutcome {
        snapshot: UsageSnapshot {
            fetched_at: 1_800_000_000,
            money_readings: vec![MoneyReading {
                key: "wallets".to_string(),
                label: "Top-up / bonus balance".to_string(),
                amounts: vec![
                    MoneyAmount {
                        amount: 1.25,
                        currency: "CNY".to_string(),
                    },
                    MoneyAmount {
                        amount: 0.5,
                        currency: "CNY".to_string(),
                    },
                ],
                count: None,
            }],
            ..UsageSnapshot::default()
        },
        tokens: creds.tokens.clone(),
        provider_state: None,
        identity: None,
    })
}

/// DeepSeek 的令牌不过期：刷新腿永远不该被问到，问到就当失败。
fn oauth_refuses(
    _agent: &str,
    _tokens: &TokenSet,
    _state: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    Err(OAuthError::AuthRequired(
        "the refresh leg of an account token that never expires was asked".to_string(),
    ))
}

fn view_of(id: &str) -> AccountView {
    list_rows()
        .into_iter()
        .find(|view| view.id == id)
        .unwrap_or_else(|| panic!("the row {id} is gone"))
}

fn list_rows() -> Vec<AccountView> {
    crate::service::list().expect("list")
}

/// 读回来的那一行钱包读数。
fn wallet_row(view: &AccountView) -> &MoneyReading {
    view.usage
        .as_ref()
        .expect("a reading")
        .money_readings
        .first()
        .expect("the wallet row")
}

#[test]
fn importing_the_clients_login_names_the_account_on_its_first_reading() {
    let sandbox = Sandbox::new();
    sandbox.write_file(
        &sandbox.tool_path(&[".dsh", ".credentials.yaml"]),
        REAL_FILE,
    );
    fn reading_that_names(
        agent: &str,
        creds: &Credentials,
    ) -> Result<UsageOutcome, UsageError> {
        assert_eq!(agent, "deepseek");
        // 凭据文件里只有令牌：这一次读取要补上账号是谁。
        assert!(creds.needs_identity, "the file carries no identity to carry over");
        let mut outcome = balance(agent, creds)?;
        outcome.identity = Some(Identity {
            account_id: Some("user-1".to_string()),
            email: Some("dev@example.com".to_string()),
            display_name: Some("Dev Example".to_string()),
            plan: None,
        });
        Ok(outcome)
    }
    fn reading_without_asking(
        agent: &str,
        creds: &Credentials,
    ) -> Result<UsageOutcome, UsageError> {
        assert!(
            !creds.needs_identity,
            "the account is known now: the profile is not asked again"
        );
        balance(agent, creds)
    }

    let imported = add_from_local_with("deepseek", reading_that_names).expect("import");
    assert_eq!(imported.agent, "deepseek");
    assert_eq!(imported.display_name, "Dev Example");
    assert_eq!(imported.email.as_deref(), Some("dev@example.com"));
    assert_eq!(imported.account_id.as_deref(), Some("user-1"));
    assert_eq!(imported.plan, None, "a wallet has no plan");
    assert!(matches!(imported.credential_kind, crate::CredentialKind::OAuth));
    assert_eq!(wallet_row(&imported).key, "wallets");
    assert_eq!(
        wallet_row(&imported).amounts[0].amount, 1.25,
        "the topped-up balance is the first amount"
    );
    // 客户端文件里就是这一枚令牌：导入进来的这一行是在役的。
    assert!(imported.is_active);
    let stored = store::get(&imported.id).expect("the row");
    assert_eq!(stored.tokens().expect("tokens").access_token, STORED);

    // 令牌不过期：刷新不问刷新腿，读额度也不再问资料。
    let refreshed = refresh_with(&imported.id, oauth_refuses, reading_without_asking).expect("refresh");
    assert_eq!(refreshed.display_name, "Dev Example");
    assert!(refreshed.is_active);
}

#[test]
fn a_pasted_token_is_checked_before_it_is_stored() {
    let sandbox = Sandbox::new();
    let _ = sandbox.tool_path(&[".dsh", ".credentials.yaml"]);
    assert_eq!(list_rows().len(), 0, "a client that was never logged in imports nothing");
    assert!(crate::add_from_local("deepseek").is_err(), "no login to import");

    fn rejects(_agent: &str, _creds: &Credentials) -> Result<UsageOutcome, UsageError> {
        Err(UsageError::AuthRequired(
            "DeepSeek get_user_summary: HTTP 401".to_string(),
        ))
    }
    assert!(matches!(
        add_from_token_with("deepseek", "dead-token", rejects),
        Err(crate::AccountError::AuthRequired(_))
    ));
    assert_eq!(list_rows().len(), 0, "a rejected token is never stored");

    let pasted = add_from_token_with("deepseek", "  pasted-token\n", balance).expect("add");
    let stored = store::get(&pasted.id).expect("the row");
    assert_eq!(stored.tokens().expect("tokens").access_token, "pasted-token");
    assert!(
        !pasted.is_active,
        "the client still holds no login: a pasted account is not what it serves"
    );

    // 凭据 JSON 里的那一种写法也认。
    let pasted = add_from_token_with(
        "deepseek",
        r#"{"access_token":"json-token","refresh_token":null}"#,
        balance,
    )
    .expect("add");
    let stored = store::get(&pasted.id).expect("the row");
    assert_eq!(stored.tokens().expect("tokens").access_token, "json-token");
    assert_eq!(stored.tokens().expect("tokens").refresh_token, None);
}

#[test]
fn activating_puts_the_chosen_token_in_the_clients_file_and_calls_that_row_current() {
    let sandbox = Sandbox::new();
    let path = sandbox.tool_path(&[".dsh", ".credentials.yaml"]);
    sandbox.write_file(&path, REAL_FILE);

    // 客户端在服务的那一个（文件里只有令牌，所以这一行没有名字）……
    let serving = add_from_local_with("deepseek", balance).expect("import");
    assert!(serving.is_active);
    // 文件里没有名字：这一行的显示名还是占位的 agent 名，等读额度时补上。
    assert_eq!(serving.display_name, "deepseek");

    // ……和另一个账号（粘贴进来的，读额度时补上了身份）。
    fn reading_of_the_other(
        agent: &str,
        creds: &Credentials,
    ) -> Result<UsageOutcome, UsageError> {
        assert!(creds.needs_identity);
        let mut outcome = balance(agent, creds)?;
        outcome.identity = Some(Identity {
            account_id: Some("user-2".to_string()),
            email: Some("two@example.com".to_string()),
            display_name: Some("Two Example".to_string()),
            plan: None,
        });
        Ok(outcome)
    }
    let other = add_from_token_with("deepseek", "second-account-token", reading_of_the_other)
        .expect("add");
    assert_ne!(other.id, serving.id);
    assert!(!other.is_active);

    let outcome = activate_with(&other.id, oauth_refuses, balance).expect("switch");
    assert_eq!(outcome.target, path.display().to_string());
    assert_eq!(outcome.client_restart, None, "the client reloads the file by itself");
    assert!(outcome.account.is_active);
    assert_eq!(outcome.account.display_name, "Two Example");

    // 文件里只换了令牌那一行：设备号、浏览器会话、API key 都还在。
    let text = std::fs::read_to_string(&path).expect("the file");
    assert_eq!(
        text,
        REAL_FILE.replace(
            &format!("token: {STORED}"),
            "token: \"second-account-token\""
        )
    );
    // 对账跟着文件走。
    let rows = list_rows();
    assert!(rows.iter().any(|row| row.id == other.id && row.is_active));
    assert!(rows.iter().any(|row| row.id == serving.id && !row.is_active));
    assert!(view_of(&other.id).last_used_at.is_some());
}
