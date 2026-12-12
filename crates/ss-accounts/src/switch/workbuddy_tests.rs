//! WorkBuddy 客户端登录文件的读写：明文照常导入，信封用客户端的主密钥开，切号照客户端
//! 的形状写回。文件与锁都在 temp 目录里现造；主密钥是测试用的，沙箱里没有客户端。

use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::paths::DesktopOs;
use super::super::workbuddy_build::AtRestKey;
use super::super::workbuddy_store::{self, is_sealed, lock_dir, logout_marker};
use super::{
    credential_path, hand_back_with_key, live_identity, profile_is_usable, read, read_with_key,
    refresh_handing_back, sealed_identity, snapshot, tokens_after_a_rejection, write_and_check,
    write_with_key,
};
use crate::oauth::error::OAuthError;
use crate::oauth::{RefreshOutcome, TokenSet};
use crate::oauth::agents::workbuddy::{client_profile, WorkbuddyState};
use crate::error::AccountResult;
use crate::record::Account;
use crate::switch::{self, PathRoots, SwitchRequest};
use crate::test_support::Sandbox;

struct Fixture {
    // 目录只在测试期间存在：靠它保证 temp 生命周期覆盖 roots 里的路径。
    _dir: tempfile::TempDir,
    roots: PathRoots,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let home = dir.path().join("home");
        // 沙箱根也在 temp 里：读不到真的客户端程序，也碰不到真的登录文件。
        let mut roots = PathRoots::for_os(DesktopOs::Macos, home.clone());
        roots.sandbox_home = Some(home);
        Self { _dir: dir, roots }
    }

    fn path(&self) -> PathBuf {
        credential_path(&self.roots)
    }

    /// 造一份和客户端同形的登录文件。
    fn with_file(&self, document: &Value) -> PathBuf {
        let path = self.path();
        std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
        std::fs::write(&path, serde_json::to_vec(document).expect("json")).expect("file");
        path
    }

    fn document(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.path()).expect("file")).expect("json")
    }
}

/// 凭据保护关闭时的文件（WorkBuddy 5.12.3 真机文件的形状，值是编的）。
fn plain_file() -> serde_json::Value {
    json!({
        "auth": {
            "accessToken": "access-plain",
            "expiresIn": 2_419_200,
            "refreshExpiresIn": 2_591_999,
            "refreshToken": "refresh-plain",
            "tokenType": "Bearer",
            "sessionState": "state-1",
            "domain": "www.workbuddy.cn",
            "lastRefreshTime": 1_794_000_000_000_i64,
            "expiresAt": 1_796_419_200_000_i64,
            "refreshExpiresAt": 1_796_591_999_000_i64
        },
        "account": {
            "uid": "uid-1",
            "nickname": "小王",
            "type": "",
            "phoneNumber": "13800000000"
        },
        "accounts": [{ "uid": "uid-1", "nickname": "小王" }],
        "allAccounts": [{ "uid": "uid-1", "nickname": "小王" }]
    })
}

/// 凭据保护开启时的文件：受保护的字段都是这把主密钥封的信封。
fn sealed_file(key: &AtRestKey) -> serde_json::Value {
    let mut document = plain_file();
    workbuddy_store::protect(&mut document, key).expect("seal");
    document
}

/// 读额度时带回来的账号资料：三个账号，其中一个没开插件。
fn profile_state(owner: &str) -> Value {
    let accounts = [
        json!({"uid": "uid-1", "nickname": "小王", "type": "personal", "pluginEnabled": true, "phoneNumber": "13800000000"}),
        json!({"uid": "uid-2", "nickname": "阿李", "type": "personal", "pluginEnabled": false}),
        json!({"uid": "uid-3", "nickname": "阿张", "type": "personal", "pluginEnabled": true}),
    ];
    WorkbuddyState {
        uid: Some(owner.to_string()),
        domain: Some("www.workbuddy.cn".to_string()),
        client_profile: Some(client_profile(Some(owner), &accounts)),
    }
    .to_value()
    .expect("state")
}

fn tokens(access: &str, refresh: &str) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: Some(refresh.to_string()),
        id_token: None,
        expires_at: Some(1_800_000_000),
        token_type: "Bearer".to_string(),
    }
}

fn request<'a>(
    tokens: &'a TokenSet,
    state: Option<&'a Value>,
    account_id: &'a str,
) -> SwitchRequest<'a> {
    SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent: "workbuddy",
        tokens,
        provider_state: state,
        display_name: "小王",
        account_id: Some(account_id),
        email: None,
    }
}

#[test]
fn a_plaintext_login_is_read_with_its_identity_and_state() {
    let fixture = Fixture::new();
    fixture.with_file(&plain_file());

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "access-plain");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("refresh-plain"));
    assert_eq!(local.tokens.token_type, "Bearer");
    // expiresAt 是毫秒：它说了就算，不再从 expiresIn 推。
    assert_eq!(local.tokens.expires_at, Some(1_796_419_200));
    assert_eq!(local.identity.account_id.as_deref(), Some("uid-1"));
    assert_eq!(local.identity.display_name.as_deref(), Some("小王"));
    assert_eq!(local.identity.email, None);
    assert_eq!(
        local.provider_state,
        Some(json!({ "uid": "uid-1", "domain": "www.workbuddy.cn" }))
    );
    assert_eq!(local.source, fixture.path().display().to_string());

    let live = switch::live_with(&fixture.roots, "workbuddy").expect("live");
    assert_eq!(live.identity.as_deref(), Some("uid-1"));
    assert_eq!(live.display_name.as_deref(), Some("小王"));
    assert_eq!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("access-plain"))
    );
}

#[test]
fn a_sealed_login_is_opened_with_the_client_s_key() {
    let fixture = Fixture::new();
    let key = AtRestKey::from_secret("the installed client's secret");
    fixture.with_file(&sealed_file(&key));

    let local = read_with_key(&fixture.roots, Some(&key))
        .expect("the sealed login opens")
        .expect("login");
    assert_eq!(local.tokens.access_token, "access-plain");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("refresh-plain"));
    assert_eq!(local.identity.account_id.as_deref(), Some("uid-1"));
    assert_eq!(local.identity.display_name.as_deref(), Some("小王"));
    assert_eq!(
        local.provider_state,
        Some(json!({ "uid": "uid-1", "domain": "www.workbuddy.cn" }))
    );
}

#[test]
fn a_sealed_login_without_the_key_says_so_and_still_names_the_account() {
    let fixture = Fixture::new();
    let key = AtRestKey::from_secret("the installed client's secret");
    let path = fixture.with_file(&sealed_file(&key));

    let error = read(&fixture.roots).expect_err("no client in the sandbox to read the key from");
    let message = error.to_string();
    assert!(message.contains("凭据保护"), "{message}");
    assert!(message.contains("解不开"), "{message}");
    assert!(message.contains("OAuth 授权"), "{message}");
    assert!(message.contains(&path.display().to_string()), "{message}");
    // 文件里明文写着的 uid 还在：对账拿它给「当前」做记号——有身份，没有指纹，没有名字。
    let named = sealed_identity(&fixture.roots).expect("the account is still named");
    assert_eq!(named.account_id.as_deref(), Some("uid-1"));
    assert_eq!(named.display_name, None);
    let live =
        switch::live_with(&fixture.roots, "workbuddy").expect("the account it serves is known");
    assert_eq!(live.identity.as_deref(), Some("uid-1"));
    assert_eq!(live.display_name, None);
    assert_eq!(live.access_fingerprint, None);
    assert_eq!(live.refresh_fingerprint, None);
    // 拿错了钥匙的那一把：同样是解不开，不去硬解。
    let other = AtRestKey::from_secret("another build's secret");
    assert!(read_with_key(&fixture.roots, Some(&other)).is_err());
    // 登出了的客户端没有账号可报。
    fixture.with_file(&json!({"auth": {}, "account": {}}));
    assert!(sealed_identity(&fixture.roots).is_none());
}

#[test]
fn no_file_or_no_token_is_no_login() {
    let fixture = Fixture::new();
    assert!(read(&fixture.roots).expect("read").is_none());
    assert!(sealed_identity(&fixture.roots).is_none());

    let mut logged_out = plain_file();
    logged_out["auth"] = json!({ "tokenType": "Bearer", "domain": "www.workbuddy.cn" });
    fixture.with_file(&logged_out);
    assert!(
        read(&fixture.roots).expect("read").is_none(),
        "an auth block without a token is a logged-out client"
    );

    let mut odd = plain_file();
    odd["auth"]["accessToken"] = json!({ "accessToken": "not-a-string" });
    fixture.with_file(&odd);
    assert!(read(&fixture.roots).expect("read").is_none());
}

#[test]
fn a_sealed_nickname_does_not_cost_the_login() {
    let fixture = Fixture::new();
    let mut mixed = plain_file();
    mixed["account"]["nickname"] = json!({ "$wbEncrypted": 1, "envelope": "cipher-name" });
    mixed["account"]["phoneNumber"] = json!({ "$wbEncrypted": 1, "envelope": "cipher-phone" });
    fixture.with_file(&mixed);

    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "access-plain");
    assert_eq!(local.identity.account_id.as_deref(), Some("uid-1"));
    assert_eq!(
        local.identity.display_name, None,
        "a sealed name is no name"
    );
}

#[test]
fn a_switch_writes_the_login_the_way_the_client_does() {
    let fixture = Fixture::new();
    let state = profile_state("uid-1");
    let tokens = tokens("access-new", "refresh-new");

    let outcome = write_with_key(&fixture.roots, &request(&tokens, Some(&state), "uid-1"), None)
        .expect("switch");

    assert_eq!(outcome.agent, "workbuddy");
    assert_eq!(outcome.live.as_deref(), Some("uid-1"));
    assert_eq!(outcome.target, fixture.path().display().to_string());
    let document = fixture.document();
    // auth：令牌、类型、域名、本次刷新时刻、到期时刻（毫秒）；不编造 expiresIn 那些。
    let auth = &document["auth"];
    assert_eq!(auth["accessToken"], "access-new");
    assert_eq!(auth["refreshToken"], "refresh-new");
    assert_eq!(auth["tokenType"], "Bearer");
    assert_eq!(auth["domain"], "www.workbuddy.cn");
    assert!(auth["lastRefreshTime"].as_i64().is_some_and(|ms| ms > 1_700_000_000_000));
    assert_eq!(auth["expiresAt"], 1_800_000_000_000_i64);
    assert_eq!(auth.as_object().expect("object").len(), 6);
    // 账号资料原样：account 是这个账号那一项，accounts 是开了插件的，allAccounts 是全部。
    assert_eq!(document["account"]["uid"], "uid-1");
    assert_eq!(document["account"]["type"], "personal");
    assert_eq!(
        document["accounts"]
            .as_array()
            .expect("array")
            .iter()
            .map(|item| item["uid"].as_str().expect("uid"))
            .collect::<Vec<_>>(),
        ["uid-1", "uid-3"]
    );
    assert_eq!(document["allAccounts"].as_array().expect("array").len(), 3);
    assert_eq!(document["accounts"][0], document["account"]);
    // 没有主密钥、也没有现有文件可跟：明文。客户端读到明文会自己封好。
    assert!(!is_sealed(&document["auth"]["accessToken"]));
    // 客户端写的是两格缩进、不带换行；权限只有本人可读写。
    let bytes = std::fs::read(fixture.path()).expect("file");
    assert_eq!(bytes, serde_json::to_vec_pretty(&document).expect("json"));
    assert!(bytes.starts_with(b"{\n  \""), "two-space indent");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(fixture.path()).expect("file").permissions().mode() & 0o777,
            0o600
        );
    }
    // 写完读回就是这份登录，对账也认得。
    let local = read(&fixture.roots).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "access-new");
    assert_eq!(live(&fixture.roots).identity.as_deref(), Some("uid-1"));
    assert_eq!(live(&fixture.roots).display_name.as_deref(), Some("小王"));
    // 没留下锁目录。
    assert!(!lock_dir(&fixture.path()).exists());
}

#[test]
fn a_switch_seals_when_there_is_no_file_yet_and_the_key_is_at_hand() {
    let fixture = Fixture::new();
    let key = AtRestKey::from_secret("the installed client's secret");
    let tokens = tokens("access-new", "refresh-new");

    write_with_key(
        &fixture.roots,
        &request(&tokens, Some(&profile_state("uid-1")), "uid-1"),
        Some(&key),
    )
    .expect("switch");

    let document = fixture.document();
    for sealed in [
        &document["auth"]["accessToken"],
        &document["auth"]["refreshToken"],
        &document["account"]["nickname"],
        &document["account"]["phoneNumber"],
        &document["accounts"][1]["nickname"],
        &document["allAccounts"][2]["nickname"],
    ] {
        assert!(is_sealed(sealed), "{sealed}");
    }
    assert!(!is_sealed(&document["auth"]["domain"]));
    assert!(!is_sealed(&document["account"]["uid"]));
    let local = read_with_key(&fixture.roots, Some(&key)).expect("read").expect("login");
    assert_eq!(local.tokens.access_token, "access-new");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("refresh-new"));
    assert_eq!(local.identity.display_name.as_deref(), Some("小王"));
}

#[test]
fn a_switch_follows_the_client_s_own_file() {
    let key = AtRestKey::from_secret("the installed client's secret");
    let other = AtRestKey::from_secret("another build's secret");
    let tokens = tokens("access-new", "refresh-new");
    let state = profile_state("uid-1");

    // 它现在是明文：有主密钥也写明文，不替客户端改主意。
    let fixture = Fixture::new();
    fixture.with_file(&plain_file());
    write_with_key(&fixture.roots, &request(&tokens, Some(&state), "uid-1"), Some(&key))
        .expect("switch");
    assert!(!is_sealed(&fixture.document()["auth"]["accessToken"]));

    // 它现在是这把主密钥封的信封：接着写它解得开的信封。
    let fixture = Fixture::new();
    fixture.with_file(&sealed_file(&key));
    write_with_key(&fixture.roots, &request(&tokens, Some(&state), "uid-1"), Some(&key))
        .expect("switch");
    assert!(is_sealed(&fixture.document()["auth"]["accessToken"]));
    assert_eq!(
        read_with_key(&fixture.roots, Some(&key))
            .expect("read")
            .expect("login")
            .tokens
            .access_token,
        "access-new"
    );

    // 它现在的信封是别的主密钥封的（换过版本、或不是这台机器的文件）：写明文，绝不写它
    // 解不开的信封。
    let fixture = Fixture::new();
    fixture.with_file(&sealed_file(&other));
    write_with_key(&fixture.roots, &request(&tokens, Some(&state), "uid-1"), Some(&key))
        .expect("switch");
    let document = fixture.document();
    assert!(!is_sealed(&document["auth"]["accessToken"]));
    assert_eq!(document["auth"]["accessToken"], "access-new");
    assert!(!is_sealed(&document["account"]["nickname"]));
}

#[test]
fn a_switch_needs_the_account_profile() {
    let tokens = tokens("access-new", "refresh-new");
    let state = profile_state("uid-1");

    // 还没读过额度、没有账号资料：拒，并说清先做什么。
    let fixture = Fixture::new();
    let path = fixture.with_file(&plain_file());
    let before = std::fs::read(&path).expect("bytes");
    let error = write_with_key(&fixture.roots, &request(&tokens, None, "uid-1"), None)
        .expect_err("no profile yet");
    let message = error.to_string();
    assert!(message.contains("小王") && message.contains("账号资料"), "{message}");
    assert!(message.contains("先刷新一次"), "{message}");
    // 资料是别的账号的：同样不算。
    let error = write_with_key(
        &fixture.roots,
        &request(&tokens, Some(&profile_state("uid-9")), "uid-1"),
        None,
    )
    .expect_err("someone else's profile");
    assert!(error.to_string().contains("账号资料"), "{error}");
    // 资料记着别的账号的 uid：对这个账号来说等于没有。
    let error = write_with_key(
        &fixture.roots,
        &request(&tokens, Some(&state), "uid-42"),
        None,
    )
    .expect_err("someone else's uid");
    let message = error.to_string();
    assert!(message.contains("账号资料") && message.contains("先刷新一次"), "{message}");
    // 资料说是这个账号的，清单里却没有它；有它、却没有客户端读得了的 type：都是没有能用的
    // 资料，同一句话、同一个出路（读额度时会重新去问）。
    let with = |owner: &str, accounts: &[Value]| {
        WorkbuddyState {
            uid: Some(owner.to_string()),
            domain: None,
            client_profile: Some(client_profile(Some(owner), accounts)),
        }
    };
    for (state, uid) in [
        (
            with("uid-42", &[json!({"uid": "uid-1", "type": "personal"})]),
            "uid-42",
        ),
        (with("uid-1", &[json!({"uid": "uid-1"})]), "uid-1"),
    ] {
        assert!(!profile_is_usable(&state, Some(uid)));
        let error = write_with_key(
            &fixture.roots,
            &request(&tokens, state.to_value().as_ref(), uid),
            None,
        )
        .expect_err("no usable profile");
        let message = error.to_string();
        assert!(message.contains("能用的账号资料") && message.contains("先刷新一次"), "{message}");
    }
    assert_eq!(std::fs::read(&path).expect("bytes"), before, "the file is untouched");
    // 手里的资料够用：读额度时不再去问（`usage::fetch::workbuddy` 只在不够用时才问）。
    let usable = WorkbuddyState::parse(Some(&profile_state("uid-1")));
    assert!(profile_is_usable(&usable, Some("uid-1")));
    assert!(!profile_is_usable(&usable, Some("uid-3")));
    assert!(!profile_is_usable(&usable, None));

    // 只有 uid、没有资料也不行；两样令牌缺一不可。
    let fixture = Fixture::new();
    let bare = WorkbuddyState {
        uid: Some("uid-1".to_string()),
        domain: None,
        client_profile: None,
    };
    let error = write_with_key(
        &fixture.roots,
        &request(&tokens, bare.to_value().as_ref(), "uid-1"),
        None,
    )
    .expect_err("uid alone is not a profile");
    assert!(error.to_string().contains("账号资料"), "{error}");
    let error = write_with_key(
        &fixture.roots,
        &request(
            &TokenSet {
                refresh_token: None,
                ..tokens.clone()
            },
            Some(&state),
            "uid-1",
        ),
        None,
    )
    .expect_err("no refresh token");
    assert!(error.to_string().contains("refresh token"), "{error}");
    let error = write_with_key(
        &fixture.roots,
        &request(
            &TokenSet {
                access_token: String::new(),
                ..tokens.clone()
            },
            Some(&state),
            "uid-1",
        ),
        None,
    )
    .expect_err("no access token");
    assert!(error.to_string().contains("access token"), "{error}");
    assert!(!fixture.path().exists(), "nothing was written");
}

#[test]
fn the_account_list_upstream_gives_is_what_the_login_is_written_from() {
    // 客户端登录后取账号资料的真实回答（脱敏原样落盘）：读额度时记下的就是它，登录文件
    // 里的 account / accounts / allAccounts 也都从它来。
    let fixture = Fixture::new();
    let captured = include_str!("../../tests/fixtures/workbuddy/accounts.json");
    let accounts = crate::usage::fetch::workbuddy::accounts_in(
        &crate::usage::fetch::workbuddy::data_of("captured", 200, captured).expect("envelope"),
    );
    let uid = accounts[0]["uid"].as_str().expect("uid");
    let state = WorkbuddyState {
        uid: Some(uid.to_string()),
        domain: Some("www.workbuddy.cn".to_string()),
        client_profile: Some(client_profile(Some(uid), &accounts)),
    };
    assert!(profile_is_usable(&state, Some(uid)));

    write_with_key(
        &fixture.roots,
        &request(&tokens("access-new", "refresh-new"), state.to_value().as_ref(), uid),
        None,
    )
    .expect("switch");

    let document = fixture.document();
    assert_eq!(document["account"], accounts[0]);
    assert_eq!(document["allAccounts"], json!(accounts));
    // 这份回答里只有开了插件的一个账号。
    assert_eq!(document["accounts"], json!(accounts));
    assert_eq!(document["account"]["type"], "personal");
    assert_eq!(document["account"]["pluginEnabled"], true);
}

#[test]
fn the_logout_marker_is_removed_by_a_switch_and_put_back_by_a_rollback() {
    let fixture = Fixture::new();
    let path = fixture.with_file(&sealed_file(&AtRestKey::from_secret("x")));
    let marker = logout_marker(&path);
    std::fs::write(&marker, b"").expect("marker");
    let bytes = std::fs::read(&path).expect("bytes");

    let before = snapshot(&fixture.roots).expect("snapshot");
    let tokens = tokens("access-new", "refresh-new");
    write_with_key(&fixture.roots, &request(&tokens, Some(&profile_state("uid-1")), "uid-1"), None)
        .expect("switch");
    assert!(!marker.exists(), "a new login revokes the client's own logout");

    switch::restore(&before).expect("restore");
    assert_eq!(std::fs::read(&path).expect("bytes"), bytes);
    assert!(marker.exists(), "the logged-out state is back as a whole");

    // 原本没有标记：还原后也不多出一个来。
    std::fs::remove_file(&marker).expect("marker");
    let before = snapshot(&fixture.roots).expect("snapshot");
    write_with_key(&fixture.roots, &request(&tokens, Some(&profile_state("uid-1")), "uid-1"), None)
        .expect("switch");
    switch::restore(&before).expect("restore");
    assert!(!marker.exists());
}

#[test]
fn a_login_that_does_not_read_back_as_written_is_not_kept() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let body = br#"{"auth": {}}"#;

    // 读不回来、读回来的是别人的令牌、或 refresh token 已经不是写进去的那把：都是没留住。
    fn nothing() -> AccountResult<Option<TokenSet>> {
        Ok(None)
    }
    fn someone_elses() -> AccountResult<Option<TokenSet>> {
        Ok(Some(tokens("access-other", "refresh-new")))
    }
    fn stale_refresh() -> AccountResult<Option<TokenSet>> {
        Ok(Some(tokens("access-new", "refresh-stale")))
    }
    fn no_refresh() -> AccountResult<Option<TokenSet>> {
        Ok(Some(tokens("access-new", "")))
    }
    for read_back in [nothing, someone_elses, stale_refresh, no_refresh] {
        let error = write_and_check(&path, body, "access-new", Some("refresh-new"), read_back)
            .expect_err("not kept");
        assert!(error.to_string().contains("没有留住"), "{error}");
        assert!(error.to_string().contains(&path.display().to_string()), "{error}");
    }
    // 读文件本身出错：错误原样交出去，不换成别的说法。
    let error = write_and_check(&path, body, "access-new", None, || {
        Err(crate::AccountError::Client("unreadable".to_string()))
    })
    .expect_err("unreadable");
    assert!(error.to_string().contains("unreadable"), "{error}");

    // 读回的就是写进去的（两头空白不算）：文件留下，内容原样。
    write_and_check(&path, body, " access-new ", Some("refresh-new"), || {
        Ok(Some(tokens("access-new", "refresh-new")))
    })
    .expect("kept");
    assert_eq!(std::fs::read(&path).expect("file"), body);
}

#[test]
fn a_switch_waits_for_the_client_and_does_not_write_over_it() {
    let fixture = Fixture::new();
    let path = fixture.with_file(&plain_file());
    let before = std::fs::read(&path).expect("bytes");
    // 客户端正持着它的写锁。
    let held = workbuddy_store::lock_login_file(&path).expect("lock");
    let tokens = tokens("access-new", "refresh-new");

    let error = write_with_key(
        &fixture.roots,
        &request(&tokens, Some(&profile_state("uid-1")), "uid-1"),
        None,
    )
    .expect_err("the client is writing");

    assert!(error.to_string().contains("正在写"), "{error}");
    assert_eq!(std::fs::read(&path).expect("bytes"), before);
    drop(held);
}

#[test]
fn refreshed_tokens_are_handed_to_a_client_that_keeps_that_session() {
    let key = AtRestKey::from_secret("the installed client's secret");
    let fresh = tokens("access-rotated", "refresh-rotated");

    // 客户端文件里正是被换掉的那把 refresh token：把新令牌交给它，其余字段原样。
    let fixture = Fixture::new();
    let path = fixture.with_file(&plain_file());
    assert!(hand_back_with_key(&fixture.roots, "refresh-plain", &fresh, None).expect("hand back"));
    let document = fixture.document();
    assert_eq!(document["auth"]["accessToken"], "access-rotated");
    assert_eq!(document["auth"]["refreshToken"], "refresh-rotated");
    assert_eq!(document["auth"]["expiresAt"], 1_800_000_000_000_i64);
    assert_eq!(document["account"]["nickname"], "小王");
    assert_eq!(document["allAccounts"][0]["uid"], "uid-1");
    assert_eq!(
        document["auth"]["sessionState"], "state-1",
        "untouched fields stay"
    );
    assert!(!lock_dir(&path).exists(), "released");

    // 客户端拿着的是别的会话：这次刷新没动它，一个字节也不碰。
    let before = std::fs::read(&path).expect("bytes");
    assert!(
        !hand_back_with_key(&fixture.roots, "rt-of-another-session", &fresh, None)
            .expect("nothing to hand back")
    );
    assert_eq!(std::fs::read(&path).expect("bytes"), before);

    // 信封文件、主密钥在手：交还的也是信封，账号那部分原样。
    let fixture = Fixture::new();
    fixture.with_file(&sealed_file(&key));
    let account_before = fixture.document()["account"].clone();
    assert!(
        hand_back_with_key(&fixture.roots, "refresh-plain", &fresh, Some(&key))
            .expect("hand back")
    );
    let document = fixture.document();
    assert!(is_sealed(&document["auth"]["accessToken"]), "still sealed");
    assert!(is_sealed(&document["auth"]["refreshToken"]));
    assert_eq!(document["account"], account_before);
    let local = read_with_key(&fixture.roots, Some(&key))
        .expect("read")
        .expect("login");
    assert_eq!(local.tokens.access_token, "access-rotated");
    assert_eq!(local.tokens.refresh_token.as_deref(), Some("refresh-rotated"));

    // 没有登录文件：什么都不做，也不去建一份。
    let fixture = Fixture::new();
    assert!(
        !hand_back_with_key(&fixture.roots, "refresh-plain", &fresh, None)
            .expect("nothing to hand back")
    );
    assert!(!fixture.path().exists());
}

/// 一条 WorkBuddy 记录（uid-1），令牌由调用方给。
fn record(tokens: &TokenSet) -> Account {
    Account::from_login(
        "workbuddy",
        &crate::oauth::Identity {
            account_id: Some("uid-1".to_string()),
            ..crate::oauth::Identity::default()
        },
        tokens,
        None,
        1_000,
    )
    .expect("record")
}

fn rejecting(
    _agent: &str,
    _tokens: &TokenSet,
    _state: Option<&Value>,
) -> Result<RefreshOutcome, OAuthError> {
    Err(OAuthError::AuthRequired(
        "the refresh token was rotated elsewhere".to_string(),
    ))
}

/// 刷新成功；新令牌里带着它是用哪一把换来的，测试据此核对。
fn rotating(
    _agent: &str,
    input: &TokenSet,
    _state: Option<&Value>,
) -> Result<RefreshOutcome, OAuthError> {
    let consumed = input.refresh_token.as_deref().expect("refresh token");
    Ok(RefreshOutcome {
        tokens: tokens("access-new", &format!("{consumed}-rotated")),
        provider_state: None,
    })
}

/// 客户端的登录文件落在 env 沙箱里：`uid` 是它在服务的账号，令牌由调用方给。
fn client_file(sandbox: &Sandbox, uid: &str, tokens: &TokenSet) -> PathBuf {
    let roots = PathRoots::from_env();
    let path = credential_path(&roots);
    assert!(path.starts_with(sandbox.root()), "{}", path.display());
    let mut document = plain_file();
    document["account"]["uid"] = json!(uid);
    document["auth"]["accessToken"] = json!(tokens.access_token);
    document["auth"]["refreshToken"] = json!(tokens.refresh_token);
    document["auth"]["expiresAt"] = json!(tokens.expires_at.map(|secs| secs * 1000));
    sandbox.write_file(&path, serde_json::to_vec(&document).expect("json"));
    path
}

#[test]
fn a_refresh_hands_the_new_tokens_to_whatever_keeps_the_rotated_session() {
    use std::sync::{Arc, Mutex};

    fn handed() -> Arc<Mutex<Vec<(String, String)>>> {
        Arc::new(Mutex::new(Vec::new()))
    }
    fn sink(
        handed: &Arc<Mutex<Vec<(String, String)>>>,
    ) -> impl FnOnce(&PathRoots, &str, &TokenSet) + use<'_> {
        let handed = handed.clone();
        move |_roots, consumed, fresh| {
            handed.lock().expect("sink").push((
                consumed.to_string(),
                fresh.access_token.clone(),
            ));
        }
    }
    let consumed = tokens("access-old", "refresh-old");
    let fresh = tokens("access-new", "refresh-new");

    // 换到了：交还的那一步拿到的正是「用哪把换的、换到了什么」。
    let log = handed();
    let outcome = refresh_handing_back(&consumed, None, |_, _| Ok(fresh.clone()), sink(&log))
        .expect("refreshed");
    assert_eq!(outcome, fresh);
    assert_eq!(
        *log.lock().expect("log"),
        vec![("refresh-old".to_string(), "access-new".to_string())]
    );

    // 上游没换到：不交。
    let log = handed();
    let refused = refresh_handing_back(
        &consumed,
        None,
        |_, _| Err(OAuthError::AuthRequired("revoked".to_string())),
        sink(&log),
    );
    assert!(refused.is_err());
    assert!(log.lock().expect("log").is_empty());

    // 手里没有 refresh token，无从轮换：换到了也没有可交还的。
    let log = handed();
    let bare = TokenSet {
        refresh_token: None,
        ..fresh.clone()
    };
    refresh_handing_back(&bare, None, |_, _| Ok(fresh.clone()), sink(&log))
        .expect("refreshed");
    assert!(log.lock().expect("log").is_empty());
}

#[test]
fn a_rejected_refresh_falls_back_to_the_session_the_client_keeps() {
    let sandbox = Sandbox::new();
    let now = crate::oauth::now_secs();
    let stale = TokenSet {
        expires_at: Some(now - 60),
        ..tokens("access-stale", "refresh-stale")
    };
    let stored = record(&stale);

    // 客户端（同一个账号）已经换过一套：它的令牌现在就能用，直接顶上，不再刷新。
    let fresh = tokens("access-client", "refresh-client");
    client_file(&sandbox, "uid-1", &fresh);
    let Some(Ok(adopted)) = tokens_after_a_rejection(&stored, &stale, rejecting, now, 300) else {
        panic!("the client's session stands in")
    };
    assert_eq!(adopted, fresh);

    // 它那一套也快过期了：刷它那一把（刷完由注册表里的刷新交还给客户端）。
    let aging = TokenSet {
        expires_at: Some(now + 60),
        ..tokens("access-aging", "refresh-aging")
    };
    client_file(&sandbox, "uid-1", &aging);
    let Some(Ok(rotated)) = tokens_after_a_rejection(&stored, &stale, rotating, now, 300) else {
        panic!("the client's session is refreshed")
    };
    assert_eq!(rotated.refresh_token.as_deref(), Some("refresh-aging-rotated"));
    // 它那一把也不中用：如实回错，没有顶替成功。
    assert!(matches!(
        tokens_after_a_rejection(&stored, &stale, rejecting, now, 300),
        Some(Err(crate::AccountError::AuthRequired(_)))
    ));

    // 客户端在服务别的账号、或它手里的本来就是被拒的那一套、或没有登录文件：没有可顶替的。
    client_file(&sandbox, "uid-2", &fresh);
    assert!(tokens_after_a_rejection(&stored, &stale, rotating, now, 300).is_none());
    client_file(&sandbox, "uid-1", &stale);
    assert!(tokens_after_a_rejection(&stored, &stale, rotating, now, 300).is_none());
    std::fs::remove_file(credential_path(&PathRoots::from_env())).expect("file");
    assert!(tokens_after_a_rejection(&stored, &stale, rotating, now, 300).is_none());

    // 别的 agent 从不去看 WorkBuddy 的登录文件。
    client_file(&sandbox, "uid-1", &fresh);
    let other = Account::from_login(
        "codex",
        &crate::oauth::Identity::default(),
        &stale,
        None,
        1_000,
    )
    .expect("record");
    assert!(tokens_after_a_rejection(&other, &stale, rotating, now, 300).is_none());
}

#[test]
fn live_identity_is_the_uid_then_an_email() {
    let mut identity = crate::oauth::Identity {
        account_id: Some("uid-1".to_string()),
        ..crate::oauth::Identity::default()
    };
    assert_eq!(live_identity(&identity).as_deref(), Some("uid-1"));
    identity.account_id = None;
    identity.email = Some("dev@example.com".to_string());
    assert_eq!(live_identity(&identity).as_deref(), Some("dev@example.com"));
    assert_eq!(live_identity(&crate::oauth::Identity::default()), None);
}

#[test]
fn the_env_sandbox_keeps_a_real_switch_out_of_the_real_home() {
    let sandbox = Sandbox::new();
    let roots = PathRoots::from_env();
    // 登录文件、写锁、登出标记都落在沙箱里；主密钥只从沙箱里的客户端读，所以读不到。
    for path in [
        credential_path(&roots),
        logout_marker(&credential_path(&roots)),
    ] {
        assert!(
            path.starts_with(sandbox.root()),
            "the path must stay in the sandbox: {}",
            path.display()
        );
    }
    assert_eq!(workbuddy_store::at_rest_key(&roots), Ok(None));
}

fn live(roots: &PathRoots) -> switch::LiveCredential {
    switch::live_with(roots, "workbuddy").expect("live")
}

/// 真机只读探针（默认不跑）：本机 WorkBuddy 的登录文件开不开得了——文件是信封时，用从它
/// 自己程序里读出的主密钥。客户端升级后跑一次（`--ignored`），就知道读密钥的那一段还认不
/// 认得它。只读，不打印令牌、uid 与主密钥。
#[cfg(target_os = "macos")]
#[test]
#[ignore = "reads this machine's real WorkBuddy client and login file"]
fn the_real_login_file_opens_with_the_key_read_from_the_real_client() {
    let roots = PathRoots::from_env();
    let path = credential_path(&roots);
    let Some(document) = super::super::read_json_file(&path).expect("login file is readable") else {
        panic!("no WorkBuddy login file on this machine: {}", path.display())
    };
    let sealed = workbuddy_store::carries_envelopes(&document);
    let local = read(&roots).expect("the real login opens").expect("a login");
    assert!(!local.tokens.access_token.is_empty());
    eprintln!(
        "the login file carries envelopes: {sealed}; tokens were read back: true; uid known: {}",
        local.identity.account_id.is_some()
    );
}
