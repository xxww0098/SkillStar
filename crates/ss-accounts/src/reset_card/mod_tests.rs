//! 花卡编排的测试：门面把结果落在账号上的方式。
//!
//! 上游调用都是注入的函数指针，不碰网络；谁被问了几次、拿哪把令牌问的、问的是回满哪个窗口，
//! 靠线程局部的计数器与记录核对。

use std::cell::{Cell, RefCell};

use serde_json::json;

use super::*;
use crate::error::AccountError;
use crate::oauth::{Identity, OAuthError, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::test_support::Sandbox;
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::{UsageSnapshot, UsageUnit, UsageWindow};

thread_local! {
    static SPENDS: Cell<u32> = const { Cell::new(0) };
    static REREADS: Cell<u32> = const { Cell::new(0) };
    static RENEWALS: Cell<u32> = const { Cell::new(0) };
    static SEEN_WINDOW: Cell<Option<ResetCardWindow>> = const { Cell::new(None) };
    static SEEN_TOKEN: RefCell<String> = const { RefCell::new(String::new()) };
}

// ---------------------------------------------------------------------------
// Injected provider calls
// ---------------------------------------------------------------------------

fn seen(creds: &Credentials, window: ResetCardWindow) {
    SPENDS.with(|spends| spends.set(spends.get() + 1));
    SEEN_WINDOW.with(|seen| seen.set(Some(window)));
    SEEN_TOKEN.with(|token| *token.borrow_mut() = creds.tokens.access_token.clone());
}

fn spent(_: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    Ok(SpendAnswer::Spent)
}

fn nothing_to_reset(_: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    Ok(SpendAnswer::NothingToReset)
}

fn no_credit(_: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    Ok(SpendAnswer::NoCredit)
}

/// 请求发出去了，答复没等到（超时）：这一张花没花说不准。
fn unanswered(_: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    Err(UsageError::Transient(
        "codex wham/rate-limit-reset-credits/consume: request failed: timed out".to_string(),
    ))
}

fn rejected(_: &str, creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    Err(UsageError::AuthRequired(
        "codex wham/rate-limit-reset-credits/consume: HTTP 401".to_string(),
    ))
}

/// 花卡的时候有人改了名字：花完的重读只许窄写，不许把整条记录写回去。
fn renames_meanwhile(
    _: &str,
    creds: &Credentials,
    window: ResetCardWindow,
) -> UsageResult<SpendAnswer> {
    seen(creds, window);
    for account in store::list().expect("rows") {
        store::update(&account.id, |row| {
            row.display_name = "Renamed meanwhile".to_string();
            Ok(())
        })
        .expect("rename");
    }
    Ok(SpendAnswer::Spent)
}

/// 花完那一次重读交回的额度：一张卡花掉了，周额度回满。
fn fresh_usage() -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: 9_000,
        windows: vec![UsageWindow {
            key: "week".to_string(),
            label: "7d".to_string(),
            remaining_percent: 100.0,
            used: None,
            total: None,
            unit: UsageUnit::Percent,
            resets_at: Some(9_604_800),
            starts_at: None,
            expiring: false,
            disabled: false,
        }],
        reset_credits: Some(1),
        ..UsageSnapshot::default()
    }
}

fn reread_ok(_: &str, creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    REREADS.with(|rereads| rereads.set(rereads.get() + 1));
    Ok(UsageOutcome {
        snapshot: fresh_usage(),
        tokens: creds.tokens.clone(),
        provider_state: None,
        identity: None,
    })
}

fn reread_unavailable(_: &str, _: &Credentials) -> Result<UsageOutcome, UsageError> {
    REREADS.with(|rereads| rereads.set(rereads.get() + 1));
    Err(UsageError::Transient("codex wham/usage: HTTP 503".to_string()))
}

fn reread_rejected(_: &str, _: &Credentials) -> Result<UsageOutcome, UsageError> {
    REREADS.with(|rereads| rereads.set(rereads.get() + 1));
    Err(UsageError::AuthRequired(
        "codex wham/usage: HTTP 401".to_string(),
    ))
}

fn never_needed(
    _: &str,
    _: &TokenSet,
    _: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    Err(OAuthError::Other(
        "a token that does not expire was renewed".to_string(),
    ))
}

fn renews(
    _: &str,
    _: &TokenSet,
    _: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    RENEWALS.with(|renewals| renewals.set(renewals.get() + 1));
    Ok(RefreshOutcome {
        tokens: token("at-rotated", Some(i64::MAX)),
        provider_state: None,
    })
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn token(access: &str, expires_at: Option<i64>) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: Some(format!("rt-{access}")),
        id_token: None,
        expires_at,
        token_type: "Bearer".to_string(),
    }
}

fn stored(agent: &str, tokens: TokenSet) -> Account {
    let identity = Identity {
        account_id: Some("u-1".to_string()),
        ..Identity::default()
    };
    let account = Account::from_login(agent, &identity, &tokens, None, 1_000).expect("record");
    store::upsert(&account).expect("store");
    account
}

/// 上一次读到的额度：周额度用光了，还剩两张卡。
fn previous_usage() -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: 5_000,
        windows: vec![UsageWindow {
            key: "week".to_string(),
            label: "7d".to_string(),
            remaining_percent: 0.0,
            used: None,
            total: None,
            unit: UsageUnit::Percent,
            resets_at: Some(6_048_000),
            starts_at: None,
            expiring: false,
            disabled: false,
        }],
        reset_credits: Some(2),
        ..UsageSnapshot::default()
    }
}

fn reset() {
    for counter in [&SPENDS, &REREADS, &RENEWALS] {
        counter.with(|cell| cell.set(0));
    }
    SEEN_WINDOW.with(|seen| seen.set(None));
    SEEN_TOKEN.with(|token| *token.borrow_mut() = String::new());
}

fn calls() -> (u32, u32, u32) {
    (SPENDS.get(), REREADS.get(), RENEWALS.get())
}

fn provider(
    spend: fn(&str, &Credentials, ResetCardWindow) -> UsageResult<SpendAnswer>,
    reread: fn(&str, &Credentials) -> Result<UsageOutcome, UsageError>,
) -> Provider {
    Provider {
        renew: never_needed,
        spend,
        reread,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn an_agent_that_cannot_spend_a_card_is_refused_before_anything_is_asked() {
    let _sandbox = Sandbox::new();
    reset();
    // Antigravity 读得到卡，但不能花；Kiro 连卡都没有。两家都在换令牌之前就被拒。
    for agent in ["antigravity", "kiro"] {
        let account = stored(agent, token("at", None));
        store::update(&account.id, |row| {
            row.usage = Some(previous_usage());
            Ok(())
        })
        .expect("seed a reading with cards");
        let error = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_ok))
            .expect_err("this agent cannot spend");
        assert!(
            matches!(&error, AccountError::UnsupportedAgent(message) if message.contains(agent)),
            "{error:?}"
        );
    }
    assert_eq!(calls(), (0, 0, 0));
}

#[test]
fn a_spent_card_is_followed_by_a_fresh_reading() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    store::update(&account.id, |row| {
        row.usage = Some(previous_usage());
        Ok(())
    })
    .expect("seed the reading before");

    let outcome = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_ok))
        .expect("the card was spent");
    assert_eq!(outcome.result, ResetCardResult::Spent);
    assert_eq!(outcome.note, None);
    // 卡上的数字是花完之后重读的：额度回满了，卡少了一张。
    let usage = outcome.account.usage.as_ref().expect("a reading");
    assert_eq!(usage.windows[0].remaining_percent, 100.0);
    assert_eq!(usage.reset_credits, Some(1));
    assert!(outcome.account.supports_reset_card);
    // 落盘的也是这一份，交回的视图就是记录现在的样子。
    let row = store::get(&account.id).expect("the row");
    assert_eq!(row.usage, outcome.account.usage);
    assert_eq!(calls(), (1, 1, 0));
    assert_eq!(SEEN_WINDOW.get(), Some(ResetCardWindow::Any));
}

#[test]
fn the_window_the_caller_asked_for_is_the_window_the_provider_is_asked_for() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("zcode", token("at", None));
    use_reset_card_with(&account.id, ResetCardWindow::Week, &provider(spent, reread_ok))
        .expect("the card was spent");
    assert_eq!(SEEN_WINDOW.get(), Some(ResetCardWindow::Week));
}

#[test]
fn a_refusal_spends_nothing_and_reads_nothing() {
    let _sandbox = Sandbox::new();
    let account = stored("codex", token("at", None));
    store::update(&account.id, |row| {
        row.usage = Some(previous_usage());
        Ok(())
    })
    .expect("seed the reading before");
    let before = previous_usage();

    for (spend, result) in [
        (nothing_to_reset as fn(&str, &Credentials, ResetCardWindow) -> UsageResult<SpendAnswer>, ResetCardResult::NothingToReset),
        (no_credit, ResetCardResult::NoCredit),
    ] {
        reset();
        let outcome = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spend, reread_ok))
            .expect("a refusal is an answer, not a failure");
        assert_eq!(outcome.result, result);
        assert_eq!(outcome.note, None);
        // 卡没花：额度原样，一次都不重读。
        assert_eq!(outcome.account.usage, Some(before.clone()));
        assert_eq!(calls(), (1, 0, 0));
    }
}

#[test]
fn a_spend_that_got_no_answer_re_reads_before_reporting() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    store::update(&account.id, |row| {
        row.usage = Some(previous_usage());
        Ok(())
    })
    .expect("seed the reading before");

    // 请求发出去了才超时的：这一张花没花说不准。原因照报，但账号已经重读过——
    // 花掉了的话卡上的张数就是新的，不花钱的那一半只是一次普通刷新。
    let error = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(unanswered, reread_ok))
        .expect_err("the call failed");
    assert!(
        matches!(&error, AccountError::Domain(message) if message.contains("timed out")),
        "{error:?}"
    );
    assert_eq!(calls(), (1, 1, 0));
    assert_eq!(
        store::get(&account.id).expect("the row").usage,
        Some(fresh_usage())
    );
    assert!(!store::get(&account.id).expect("the row").requires_reauth);
}

#[test]
fn a_rejected_credential_flags_the_account_and_reads_nothing() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    let error = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(rejected, reread_ok))
        .expect_err("rejected");
    assert!(
        matches!(&error, AccountError::AuthRequired(message) if message.contains("HTTP 401")),
        "{error:?}"
    );
    let row = store::get(&account.id).expect("the row is kept");
    assert!(row.requires_reauth);
    assert_eq!(calls(), (1, 0, 0), "a rejected login is not retried by a re-read");
}

#[test]
fn a_spent_card_whose_reading_failed_is_still_spent() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    store::update(&account.id, |row| {
        row.usage = Some(previous_usage());
        Ok(())
    })
    .expect("seed the reading before");

    // 卡已经花了，重读没读回数字撤不回它：不是错误，是「花掉了」加一句没读回来的原因。
    let outcome =
        use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_unavailable))
            .expect("the card was spent all the same");
    assert_eq!(outcome.result, ResetCardResult::Spent);
    let note = outcome.note.as_deref().expect("why the numbers are stale");
    assert!(note.contains("HTTP 503"), "{note}");
    // 读数还是花之前的那一份（快照上多了那一次读取写的原因），等下一次刷新跟上；登录没被
    // 拒，不标重新授权。
    let usage = outcome.account.usage.as_ref().expect("a reading");
    assert_eq!(usage.windows, previous_usage().windows);
    assert_eq!(usage.reset_credits, Some(2));
    assert_eq!(outcome.note.as_deref(), usage.error.as_deref(), "the note is the snapshot's own reason");
    assert!(!outcome.account.requires_reauth);
    assert_eq!(store::get(&account.id).expect("the row").usage, outcome.account.usage);
    assert_eq!(calls(), (1, 1, 0));
}

#[test]
fn a_rejected_credential_during_the_reading_still_spent_the_card() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    let outcome =
        use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_rejected))
            .expect("the card was spent all the same");
    assert_eq!(outcome.result, ResetCardResult::Spent);
    assert!(outcome.note.is_some());
    assert!(outcome.account.requires_reauth, "the refresh flags the account itself");
    assert!(store::get(&account.id).expect("the row").requires_reauth);
}

#[test]
fn tokens_about_to_expire_are_renewed_before_the_card_is_spent() {
    let _sandbox = Sandbox::new();
    reset();
    // 令牌还有一分钟就过期：先换新，拿换到的那把去花卡，新令牌当场落库。
    let account = stored("codex", token("at-old", Some(crate::service::now_secs() + 60)));
    let provider = Provider {
        renew: renews,
        spend: spent,
        reread: reread_ok,
    };
    use_reset_card_with(&account.id, ResetCardWindow::Any, &provider).expect("spent");
    assert_eq!(calls(), (1, 1, 1));
    assert_eq!(
        SEEN_TOKEN.with(|token| token.borrow().clone()),
        "at-rotated",
        "the card is spent with the renewed token"
    );
    assert_eq!(
        store::get(&account.id).expect("the row").tokens().expect("tokens").access_token,
        "at-rotated"
    );
}

#[test]
fn a_rename_during_the_spend_survives_the_reading_after_it() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    let outcome =
        use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(renames_meanwhile, reread_ok))
            .expect("spent");
    assert_eq!(outcome.result, ResetCardResult::Spent);
    assert_eq!(outcome.account.display_name, "Renamed meanwhile");
    assert_eq!(outcome.account.usage, Some(fresh_usage()), "the quota still landed");
}

#[test]
fn the_outcome_serialises_as_camel_case_and_leaves_the_note_out_when_all_went_well() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", token("at", None));
    let outcome = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_ok))
        .expect("spent");
    let json = serde_json::to_value(&outcome).expect("json");
    assert_eq!(json["result"], json!("spent"));
    assert_eq!(json["account"]["supportsResetCard"], json!(true));
    assert!(
        json.get("note").is_none(),
        "a reading that came back leaves no note: {json}"
    );

    let stale = use_reset_card_with(&account.id, ResetCardWindow::Any, &provider(spent, reread_unavailable))
        .expect("spent");
    let json = serde_json::to_value(&stale).expect("json");
    assert!(json["note"].as_str().is_some_and(|note| note.contains("HTTP 503")));
    for (answer, spelled) in [
        (SpendAnswer::Unconfirmed, "unconfirmed"),
        (SpendAnswer::NothingToReset, "nothing_to_reset"),
        (SpendAnswer::NoCredit, "no_credit"),
        (SpendAnswer::AlreadyRedeemed, "already_redeemed"),
    ] {
        assert_eq!(
            serde_json::to_value(ResetCardResult::from(answer)).expect("json"),
            json!(spelled)
        );
    }
}

#[test]
fn an_unknown_account_is_not_found() {
    let _sandbox = Sandbox::new();
    let error = use_reset_card_with("nope", ResetCardWindow::Any, &provider(spent, reread_ok))
        .expect_err("no such row");
    assert!(matches!(error, AccountError::NotFound(_)), "{error:?}");
}
