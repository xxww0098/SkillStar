//! ZCode 自愈：额度读取被拒后，用官方客户端里同一个账号的另一套令牌再读一次。
//!
//! 读得回来才采用，读不回来保持原样。客户端的会话用 v1 密文种在沙箱的工具
//! 目录里，不碰真实的 ~/.zcode，也不碰系统钥匙串。

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::refresh_with;
use crate::oauth::{Identity, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::switch::{self, PathRoots, zcode};
use crate::test_support::{Sandbox, jwt_with_claims};
use crate::usage::{Credentials, UsageError, UsageOutcome, UsageSnapshot, UsageUnit, UsageWindow};

/// 额度读取被调用的次数：由各个读取函数自己记。
static READS: AtomicUsize = AtomicUsize::new(0);

/// 登录腿的旧令牌：上游早已判过期。
const STALE: &str = "at-login";
/// 关联账号带来的那条：官方客户端正在用的。
const FRESH: &str = "at-linked";

fn reads() -> usize {
    READS.load(Ordering::SeqCst)
}

// ---------------------------------------------------------------------------
// 注入的读取
// ---------------------------------------------------------------------------

fn unused_oauth(
    _agent: &str,
    _tokens: &TokenSet,
    _state: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, crate::oauth::OAuthError> {
    panic!("ZCode 的令牌没有过期时间，不该走刷新")
}

fn outcome(creds: &Credentials, windows: usize, error: Option<&str>) -> UsageOutcome {
    UsageOutcome {
        snapshot: UsageSnapshot {
            fetched_at: 1_700_000_000,
            windows: (0..windows)
                .map(|index| UsageWindow {
                    key: format!("window-{index}"),
                    label: "5h".to_string(),
                    remaining_percent: 80.0,
                    used: None,
                    total: None,
                    unit: UsageUnit::Percent,
                    resets_at: None,
                    starts_at: None,
                    expiring: false,
                    disabled: false,
                })
                .collect(),
            plan: Some("max".to_string()),
            credits: None,
            error: error.map(str::to_string),
            gcp_tos: None,
            reset_credits: None,
            reset_credits_expires_at: None,
            reset_credit_kinds: None,
            subscription_expires_at: None,
            action: None,
            money_readings: Vec::new(),
        },
        tokens: creds.tokens.clone(),
        provider_state: None,
        identity: Some(Identity {
            account_id: Some("u-1".to_string()),
            ..Identity::default()
        }),
    }
}

/// 真实接口的行为：登录腿的旧令牌被拒，关联账号的那条读得回来。
fn only_the_linked_token_reads(
    _agent: &str,
    creds: &Credentials,
) -> Result<UsageOutcome, UsageError> {
    READS.fetch_add(1, Ordering::SeqCst);
    match creds.tokens.access_token.as_str() {
        FRESH => Ok(outcome(creds, 3, None)),
        _ => Err(UsageError::AuthRequired(
            "zcode quota limit: 登录状态已过期".to_string(),
        )),
    }
}

/// 旧令牌只读回 JWT 那一半（带话的部分成功），关联的那条读全。
fn only_half_without_the_linked_token(
    _agent: &str,
    creds: &Credentials,
) -> Result<UsageOutcome, UsageError> {
    READS.fetch_add(1, Ordering::SeqCst);
    match creds.tokens.access_token.as_str() {
        FRESH => Ok(outcome(creds, 3, None)),
        _ => Ok(outcome(
            creds,
            1,
            Some("业务令牌被上游拒绝，Coding Plan 的配额没读到"),
        )),
    }
}

fn everything_is_rejected(_agent: &str, _creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    READS.fetch_add(1, Ordering::SeqCst);
    Err(UsageError::AuthRequired(
        "zcode profile: 登录状态已过期".to_string(),
    ))
}

fn upstream_is_busy(_agent: &str, _creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    READS.fetch_add(1, Ordering::SeqCst);
    Err(UsageError::Transient("503".to_string()))
}

// ---------------------------------------------------------------------------
// 夹具
// ---------------------------------------------------------------------------

fn zcode_jwt() -> String {
    jwt_with_claims(json!({ "sub": "u-1" }))
}

/// 一套没有过期时间的 ZCode 令牌：`access` 是业务令牌，JWT 同一个。
fn zcode_tokens(access: &str) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: None,
        id_token: Some(zcode_jwt()),
        expires_at: None,
        token_type: "Bearer".to_string(),
    }
}

/// 在沙箱的工具目录里放一份官方客户端的会话（bigmodel，带关联账号）。
fn seed_client_session(user: &str, email: Option<&str>, linked_access: &str) {
    let roots = PathRoots::from_env();
    let path = zcode::credential_path(&roots);
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    let key =
        switch::zcode_store::credential_key(&roots.home, &switch::zcode_store::current_username());
    let seal = |plain: &str| switch::zcode_store::seal(&key, plain).expect("seal");
    let user_info = match email {
        Some(email) => {
            json!({ "id": user, "username": "alice", "displayName": "alice", "email": email })
        }
        None => json!({ "id": user, "username": "alice", "displayName": "alice" }),
    };
    let linked = json!({ "userId": user, "customerId": user, "accessToken": linked_access });
    let seed = json!({
        "oauth:active_provider": seal("bigmodel"),
        "oauth:bigmodel:access_token": seal(STALE),
        "oauth:bigmodel:user_info": seal(&user_info.to_string()),
        "oauth:linked_bigmodel": seal(&linked.to_string()),
        "zcodejwttoken": seal(&zcode_jwt()),
    });
    std::fs::write(path, serde_json::to_vec(&seed).expect("json")).expect("seed");
}

fn stored_zcode_account(tokens: &TokenSet, flagged: bool) -> Account {
    let account = Account::from_login(
        "zcode",
        &Identity {
            account_id: Some("u-1".to_string()),
            ..Identity::default()
        },
        tokens,
        Some(&json!({ "provider": "bigmodel" })),
        1_000,
    )
    .expect("record");
    store::upsert(&account).expect("store");
    if flagged {
        store::update(&account.id, |row| {
            row.requires_reauth = true;
            Ok(())
        })
        .expect("flag");
    }
    account
}

fn stored_tokens(id: &str) -> TokenSet {
    store::get(id).expect("row").tokens().expect("tokens")
}

// ---------------------------------------------------------------------------
// 自愈
// ---------------------------------------------------------------------------

/// 一条已被标记"需要重新登录"的旧记录：客户端里同一个账号另有一套令牌，读得回来
/// 就采用，标记随之清掉。
#[test]
fn a_flagged_zcode_account_recovers_from_the_clients_session() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(STALE), true);

    let view = refresh_with(&stored.id, unused_oauth, only_the_linked_token_reads)
        .expect("the client's session reads");
    assert_eq!(reads(), 2, "the stale token once, the client's once");
    assert!(!view.requires_reauth);
    let usage = view.usage.expect("snapshot");
    assert_eq!(usage.windows.len(), 3);
    assert_eq!(usage.error, None);

    let healed = store::get(&stored.id).expect("reloaded");
    assert_eq!(healed.tokens().expect("tokens").access_token, FRESH);
    assert!(!healed.requires_reauth);
    assert_eq!(
        healed.provider_state().expect("state"),
        Some(json!({ "provider": "bigmodel" })),
        "the upstream follows the client's session"
    );
}

/// 客户端那套也读不回来：不采用，记录原样留着，照样标记。
#[test]
fn the_clients_session_is_not_adopted_when_it_does_not_read_either() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(STALE), false);

    let error =
        refresh_with(&stored.id, unused_oauth, everything_is_rejected).expect_err("still rejected");
    assert!(
        matches!(error, crate::AccountError::AuthRequired(_)),
        "got {error:?}"
    );
    assert_eq!(reads(), 2);
    assert_eq!(
        stored_tokens(&stored.id).access_token,
        STALE,
        "ours is kept"
    );
    assert!(store::get(&stored.id).expect("row").requires_reauth);
}

#[test]
fn another_accounts_session_in_the_client_is_left_alone() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-2", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(STALE), false);

    let error =
        refresh_with(&stored.id, unused_oauth, everything_is_rejected).expect_err("rejected");
    assert!(matches!(error, crate::AccountError::AuthRequired(_)));
    assert_eq!(reads(), 1, "nobody else's token is tried");
    assert_eq!(stored_tokens(&stored.id).access_token, STALE);
}

/// 只读回 JWT 那一半也算被拒：补读一次，把 Coding Plan 的配额补全。
#[test]
fn a_partial_read_is_completed_from_the_clients_session() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(STALE), false);

    let view = refresh_with(&stored.id, unused_oauth, only_half_without_the_linked_token)
        .expect("completed");
    assert_eq!(reads(), 2);
    let usage = view.usage.expect("snapshot");
    assert_eq!(usage.windows.len(), 3);
    assert_eq!(usage.error, None, "the note about the missing half is gone");
    assert_eq!(stored_tokens(&stored.id).access_token, FRESH);
}

#[test]
fn a_transient_failure_does_not_look_at_the_client() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(STALE), false);

    let view = refresh_with(&stored.id, unused_oauth, upstream_is_busy).expect("a view");
    assert_eq!(reads(), 1);
    assert!(!view.requires_reauth);
    assert!(view.usage.expect("snapshot").error.is_some());
    assert_eq!(stored_tokens(&stored.id).access_token, STALE);
}

/// 客户端里就是同一套令牌：没什么可补读的。
#[test]
fn an_identical_client_session_is_not_reread() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = stored_zcode_account(&zcode_tokens(FRESH), false);

    let error =
        refresh_with(&stored.id, unused_oauth, everything_is_rejected).expect_err("rejected");
    assert!(matches!(error, crate::AccountError::AuthRequired(_)));
    assert_eq!(reads(), 1);
}

/// 别的 agent 不走这条路。
#[test]
fn only_zcode_looks_at_the_clients_session() {
    let _sandbox = Sandbox::new();
    READS.store(0, Ordering::SeqCst);
    seed_client_session("u-1", None, FRESH);
    let stored = Account::from_login(
        "codex",
        &Identity {
            email: Some("dev@example.com".to_string()),
            ..Identity::default()
        },
        &TokenSet {
            access_token: "at-codex".to_string(),
            refresh_token: None,
            id_token: None,
            expires_at: None,
            token_type: "Bearer".to_string(),
        },
        None,
        1_000,
    )
    .expect("record");
    store::upsert(&stored).expect("store");

    let error =
        refresh_with(&stored.id, unused_oauth, everything_is_rejected).expect_err("rejected");
    assert!(matches!(error, crate::AccountError::AuthRequired(_)));
    assert_eq!(reads(), 1);
}

// ---------------------------------------------------------------------------
// 找客户端里的替换会话
// ---------------------------------------------------------------------------

#[test]
fn the_replacement_needs_the_same_account_and_a_different_token_set() {
    let _sandbox = Sandbox::new();

    // 没有客户端会话。
    assert!(
        switch::zcode::local_replacement(Some("u-1"), None, &zcode_tokens(STALE))
            .expect("read")
            .is_none()
    );

    // 同一个账号（account_id 对得上）、另一套令牌。
    seed_client_session("u-1", None, FRESH);
    let local = switch::zcode::local_replacement(Some("u-1"), None, &zcode_tokens(STALE))
        .expect("read")
        .expect("a replacement");
    assert_eq!(local.tokens.access_token, FRESH);
    assert_eq!(
        local.provider_state,
        Some(json!({ "provider": "bigmodel" }))
    );

    // 同一个账号、就是同一套令牌。
    assert!(
        switch::zcode::local_replacement(Some("u-1"), None, &zcode_tokens(FRESH))
            .expect("read")
            .is_none()
    );

    // 别的账号。
    assert!(
        switch::zcode::local_replacement(Some("u-2"), None, &zcode_tokens(STALE))
            .expect("read")
            .is_none()
    );

    // 记录里没有 account_id：email 对得上也算同一个账号。
    seed_client_session("u-9", Some("alice@example.com"), FRESH);
    assert!(
        switch::zcode::local_replacement(None, Some("alice@example.com"), &zcode_tokens(STALE))
            .expect("read")
            .is_some()
    );
    // 身份一概不知：不是"同一个账号"。
    assert!(
        switch::zcode::local_replacement(None, None, &zcode_tokens(STALE))
            .expect("read")
            .is_none()
    );
}
