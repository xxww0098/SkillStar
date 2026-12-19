//! Tests for the token keeper: only the inside-lead accounts, a per-agent
//! budget, the per-account failure backoff, and the same-session write-back.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::oauth::{Identity, OAuthError, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::test_support::Sandbox;

use super::{KeeperState, run_due_at, run_due_at_outcome, same_session};

static CALLS: AtomicUsize = AtomicUsize::new(0);

fn token_set(access: &str, expires_at: Option<i64>) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: Some(format!("rt-{access}")),
        id_token: None,
        expires_at,
        token_type: "Bearer".to_string(),
    }
}

fn store_account(agent: &str, tokens: TokenSet) -> Account {
    let account =
        Account::from_login(agent, &Identity::default(), &tokens, None, 1_000).expect("record");
    store::upsert(&account).expect("store");
    account
}

fn counting_rotates(
    _agent: &str,
    tokens: &TokenSet,
    _state: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    let mut next = tokens.clone();
    next.access_token = format!("rotated-{}", tokens.access_token);
    next.expires_at = Some(crate::service::now_secs() + 3_600);
    Ok(RefreshOutcome {
        tokens: next,
        provider_state: None,
    })
}

fn transient_refresh(
    _agent: &str,
    _tokens: &TokenSet,
    _state: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    Err(OAuthError::Transient("provider busy".to_string()))
}

#[test]
fn only_accounts_inside_the_lead_window_are_refreshed() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let due = store_account("codex", token_set("at-due", Some(now + 600)));
    let far = store_account("codex", token_set("at-far", Some(now + 1_200)));
    let never = store_account("codex", token_set("at-never", None));
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        1
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(
        store::get(&due.id)
            .expect("due")
            .tokens()
            .expect("tokens")
            .access_token,
        "rotated-at-due"
    );
    assert_eq!(
        store::get(&far.id)
            .expect("far")
            .tokens()
            .expect("tokens")
            .access_token,
        "at-far"
    );
    assert_eq!(
        store::get(&never.id)
            .expect("never")
            .tokens()
            .expect("tokens")
            .access_token,
        "at-never"
    );
}

#[test]
fn each_agent_gets_three_attempts_per_tick_and_the_rest_waits() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let accounts: Vec<Account> = (0..4)
        .map(|index| {
            store_account(
                "codex",
                token_set(&format!("at-{index}"), Some(now + 100 + index)),
            )
        })
        .collect();
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        3
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 3);
    assert_eq!(
        store::get(&accounts[3].id)
            .expect("last")
            .tokens()
            .expect("tokens")
            .access_token,
        "at-3"
    );

    // The fourth one is still due and goes out on the next tick.
    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        1
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 4);
}

#[test]
fn a_failed_account_backs_off_for_fifteen_minutes_then_retries() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let account = store_account("codex", token_set("at-a", Some(now + 600)));
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    let failed_tick = run_due_at_outcome(now, transient_refresh, &mut state).expect("run");
    assert_eq!(failed_tick.refreshed, 0);
    assert_eq!(failed_tick.attempted, 1);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    let blocked_until = *state
        .next_attempt_at
        .get(&account.id)
        .expect("a failed account has a next attempt");
    assert!(blocked_until >= now + 900);
    assert!(blocked_until <= crate::service::now_secs() + 900);

    // The edge is inclusive: at `next_attempt_at` another try is allowed.
    assert_eq!(
        run_due_at(blocked_until - 1, transient_refresh, &mut state).expect("run"),
        0
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(
        run_due_at(blocked_until, counting_rotates, &mut state).expect("run"),
        1
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 2);
    assert!(!state.next_attempt_at.contains_key(&account.id));
}

#[test]
fn the_lead_edge_is_inclusive_and_one_second_past_it_is_not() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let edge = store_account("codex", token_set("at-edge", Some(now + 900)));
    let past = store_account("codex", token_set("at-past", Some(now + 901)));
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        1
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(
        store::get(&edge.id)
            .expect("edge")
            .tokens()
            .expect("tokens")
            .access_token,
        "rotated-at-edge"
    );
    assert_eq!(
        store::get(&past.id)
            .expect("past")
            .tokens()
            .expect("tokens")
            .access_token,
        "at-past"
    );
}

#[test]
fn reauth_api_key_no_refresh_and_devin_are_never_touched_by_the_keeper() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let reauth = store_account("codex", token_set("at-reauth", Some(now + 100)));
    store::update(&reauth.id, |account| {
        account.requires_reauth = true;
        Ok(())
    })
    .expect("mark reauth");
    let api = Account::from_credential(
        "opencode",
        &Identity::default(),
        &token_set("sk-api", Some(now + 100)),
        None,
        crate::CredentialKind::ApiKey,
        1_000,
    )
    .expect("api record");
    store::upsert(&api).expect("store api");
    store_account("devin-desktop", token_set("at-devin", Some(now + 60)));
    let mut no_refresh = token_set("at-no-refresh", Some(now + 100));
    no_refresh.refresh_token = None;
    store_account("codex", no_refresh);
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        0
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
}

#[test]
fn same_session_requires_the_access_fingerprint_and_agrees_on_refresh_when_both_show_one() {
    use crate::switch::LiveCredential;

    fn live(access: Option<&str>, refresh: Option<&str>) -> LiveCredential {
        LiveCredential {
            access_fingerprint: access.map(crate::identity::fingerprint),
            refresh_fingerprint: refresh.map(crate::identity::fingerprint),
            ..LiveCredential::default()
        }
    }
    let old = |access: &str, refresh: Option<&str>| TokenSet {
        access_token: access.to_string(),
        refresh_token: refresh.map(str::to_string),
        ..TokenSet::default()
    };

    assert!(same_session(
        &live(Some("a"), Some("r")),
        &old("a", Some("r"))
    ));
    assert!(same_session(&live(Some("a"), None), &old("a", Some("r"))));
    assert!(same_session(&live(Some("a"), None), &old("a", None)));
    assert!(same_session(&live(None, Some("r")), &old("", Some("r"))));
    assert!(!same_session(&live(None, None), &old("", None)));
    assert!(!same_session(&live(Some("b"), None), &old("a", None)));
    assert!(!same_session(
        &live(Some("a"), Some("rotated")),
        &old("a", Some("r"))
    ));
    assert!(!same_session(&live(None, None), &old("a", Some("r"))));
}

fn codex_account_with_identity(now: i64) -> (Account, TokenSet) {
    let identity = Identity {
        email: Some("one@example.com".to_string()),
        display_name: Some("One".to_string()),
        account_id: Some("acct-one".to_string()),
        ..Identity::default()
    };
    let tokens = token_set("old-access", Some(now + 600));
    let account = Account::from_login("codex", &identity, &tokens, None, 1_000).expect("record");
    store::upsert(&account).expect("store");
    (account, tokens)
}

fn seed_codex_session(account: &Account, tokens: &TokenSet) {
    let request = crate::switch::SwitchRequest {
        agent: "codex",
        tokens,
        credential_kind: account.credential_kind,
        provider_state: None,
        display_name: &account.display_name,
        account_id: account.account_id.as_deref(),
        email: account.email.as_deref(),
    };
    crate::switch::write(&request).expect("seed the Codex session");
}

#[test]
fn a_successful_refresh_writes_new_tokens_back_to_the_same_client_session() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let (account, old) = codex_account_with_identity(now);
    seed_codex_session(&account, &old);
    let last_used_at = store::get(&account.id).expect("stored").last_used_at;
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        1
    );
    let live = crate::switch::live("codex").expect("live");
    assert_eq!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("rotated-old-access"))
    );
    assert_eq!(
        store::get(&account.id).expect("stored").last_used_at,
        last_used_at
    );
}

#[test]
fn a_different_client_session_is_not_overwritten_after_refresh() {
    let _sandbox = Sandbox::new();
    let now = crate::service::now_secs();
    let (account, _old) = codex_account_with_identity(now);
    let other = token_set("other-access", Some(now + 600));
    seed_codex_session(&account, &other);
    CALLS.store(0, Ordering::SeqCst);
    let mut state = KeeperState::default();

    assert_eq!(
        run_due_at(now, counting_rotates, &mut state).expect("run"),
        1
    );
    let live = crate::switch::live("codex").expect("live");
    assert_eq!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("other-access"))
    );
    assert_ne!(
        live.access_fingerprint,
        Some(crate::identity::fingerprint("rotated-old-access"))
    );
}

#[test]
fn the_lead_is_fifteen_minutes_and_devin_keeps_its_own() {
    assert_eq!(crate::oauth::token_refresh_lead_seconds("codex"), 900);
    assert_eq!(crate::oauth::token_refresh_lead_seconds("antigravity"), 900);
    assert_eq!(
        crate::oauth::token_refresh_lead_seconds("devin-desktop"),
        120
    );
}
