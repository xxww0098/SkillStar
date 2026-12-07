//! 签到编排的测试：到点规则、一次询问的判读，以及门面把结果落在账号上的方式。
//!
//! 上游调用都是注入的函数指针，不碰网络；谁被问了几次、拿哪把令牌问的，靠线程局部的
//! 计数器与记录核对。答案的收场时刻一律写成遥远的将来：门面走的是真实时钟，测试不能
//! 到了某天就变红。

use std::cell::{Cell, RefCell};

use serde_json::json;

use super::*;
use crate::error::AccountError;
use crate::oauth::{Identity, OAuthError, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::test_support::Sandbox;
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};

/// 活动进行中的一天里的一刻。
const NOW: i64 = 1_796_567_301;
/// 2100-01-01：对真实时钟来说永远是「还没收场」。
const FAR: i64 = 4_102_444_800;

thread_local! {
    static READS: Cell<u32> = const { Cell::new(0) };
    static CLAIMS: Cell<u32> = const { Cell::new(0) };
    static RENEWALS: Cell<u32> = const { Cell::new(0) };
    static SEEN_TOKEN: RefCell<String> = const { RefCell::new(String::new()) };
}

// ---------------------------------------------------------------------------
// Injected provider calls
// ---------------------------------------------------------------------------

fn offer(credit: f64) -> CheckInOffer {
    CheckInOffer {
        id: "act-1".to_string(),
        end_at: Some(FAR),
        credit: Some(credit),
        streak: None,
    }
}

fn seen(creds: &Credentials) {
    READS.with(|reads| reads.set(reads.get() + 1));
    SEEN_TOKEN.with(|token| *token.borrow_mut() = creds.tokens.access_token.clone());
}

fn already_claimed(_: &str, creds: &Credentials) -> UsageResult<CheckInStatus> {
    seen(creds);
    Ok(CheckInStatus::Claimed(offer(100.0)))
}

/// 第一次问说能领，领完再问就说已经领了：真实的一天就是这个顺序。
fn claimable_until_claimed(_: &str, creds: &Credentials) -> UsageResult<CheckInStatus> {
    if READS.get() == 0 {
        seen(creds);
        Ok(CheckInStatus::Claimable(offer(100.0)))
    } else {
        already_claimed("", creds)
    }
}

fn rejected(_: &str, creds: &Credentials) -> UsageResult<CheckInStatus> {
    seen(creds);
    Err(UsageError::AuthRequired("401 unauthorized".to_string()))
}

/// 问的时候有人改了名字：询问期间只许窄写，不许把整条记录写回去。
fn renames_meanwhile(_: &str, creds: &Credentials) -> UsageResult<CheckInStatus> {
    seen(creds);
    for account in store::list().expect("rows") {
        store::update(&account.id, |row| {
            row.display_name = "Renamed meanwhile".to_string();
            Ok(())
        })
        .expect("rename");
    }
    Ok(CheckInStatus::Claimed(offer(100.0)))
}

fn claim_ok(_: &str, _: &Credentials, _: &CheckInOffer) -> UsageResult<Option<f64>> {
    CLAIMS.with(|claims| claims.set(claims.get() + 1));
    Ok(Some(100.0))
}

fn claim_refused(_: &str, _: &Credentials, _: &CheckInOffer) -> UsageResult<Option<f64>> {
    CLAIMS.with(|claims| claims.set(claims.get() + 1));
    Err(UsageError::Unreadable(
        "the claim was not accepted: {\"status\":\"FAILED\"}".to_string(),
    ))
}

fn never_needed(
    _: &str,
    _: &TokenSet,
    _: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    Err(OAuthError::Other("a token that does not expire was renewed".to_string()))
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

fn renewal_rejected(
    _: &str,
    _: &TokenSet,
    _: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError> {
    RENEWALS.with(|renewals| renewals.set(renewals.get() + 1));
    Err(OAuthError::AuthRequired(
        "the refresh token was revoked".to_string(),
    ))
}

fn settled_provider() -> Provider {
    Provider {
        renew: never_needed,
        status: already_claimed,
        claim: claim_ok,
    }
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn token(access: &str, expires_at: Option<i64>) -> TokenSet {
    TokenSet {
        access_token: access.to_string(),
        refresh_token: None,
        id_token: None,
        expires_at,
        token_type: "Bearer".to_string(),
    }
}

fn stored(agent: &str, account_id: &str, tokens: TokenSet) -> Account {
    let identity = Identity {
        account_id: Some(account_id.to_string()),
        ..Identity::default()
    };
    let account = Account::from_login(agent, &identity, &tokens, None, 1_000).expect("record");
    store::upsert(&account).expect("store");
    account
}

fn reset() {
    READS.with(|reads| reads.set(0));
    CLAIMS.with(|claims| claims.set(0));
    RENEWALS.with(|renewals| renewals.set(0));
    SEEN_TOKEN.with(|token| *token.borrow_mut() = String::new());
}

fn seen_token() -> String {
    SEEN_TOKEN.with(|token| token.borrow().clone())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn an_account_is_due_when_never_answered_or_once_its_answer_ran_out() {
    assert!(due(None, 10));
    let state = CheckInState::settled(CheckInOutcome::Done, None, 20, 0);
    assert!(!due(Some(&state), 19));
    assert!(due(Some(&state), 20));
}

#[test]
fn a_press_asks_again_even_while_the_last_answer_holds() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-1", token("at", None));
    store::update(&account.id, |row| {
        row.check_in = Some(CheckInState::settled(
            CheckInOutcome::Unavailable,
            None,
            FAR,
            1,
        ));
        Ok(())
    })
    .expect("seed an answer that still holds");

    let view = check_in_with(&account.id, &settled_provider()).expect("a view");
    let state = view.check_in.as_ref().expect("the answer");
    assert_eq!(state.outcome, CheckInOutcome::Done);
    assert_eq!(state.credit, Some(100.0));
    assert_eq!(state.ask_again_at, FAR);
    assert!(!view.auto_check_in, "a press does not turn anything on");
    assert_eq!((READS.get(), CLAIMS.get()), (1, 0));
    assert_eq!(store::get(&account.id).expect("row").check_in, view.check_in);
}

#[test]
fn an_offer_is_claimed_and_the_listing_confirms_it() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-2", token("at", None));
    let provider = Provider {
        renew: never_needed,
        status: claimable_until_claimed,
        claim: claim_ok,
    };

    let view = check_in_with(&account.id, &provider).expect("a view");
    let state = view.check_in.expect("the answer");
    assert_eq!(state.outcome, CheckInOutcome::Claimed);
    assert_eq!(state.credit, Some(100.0));
    assert_eq!(state.ask_again_at, FAR);
    assert_eq!(state.message, None);
    assert_eq!((READS.get(), CLAIMS.get()), (2, 1));
}

#[test]
fn a_rejected_credential_is_a_failed_check_in_and_flags_the_account() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-3", token("at", None));
    let provider = Provider {
        renew: never_needed,
        status: rejected,
        claim: claim_ok,
    };

    // 上游已经答复了：这不是调用失败，是一次失败的签到，卡片照常拿到视图。
    let view = check_in_with(&account.id, &provider).expect("the view still comes back");
    let state = view.check_in.expect("the answer");
    assert_eq!(state.outcome, CheckInOutcome::Failed);
    assert!(
        state.message.as_deref().is_some_and(|message| message.contains("401 unauthorized")),
        "{:?}",
        state.message
    );
    assert!(view.requires_reauth);
    assert_eq!((READS.get(), CLAIMS.get()), (1, 0), "nothing is claimed once the listing is refused");

    let row = store::get(&account.id).expect("the row is kept");
    assert!(row.requires_reauth);
    assert_eq!(row.tokens().expect("tokens").access_token, "at");
}

#[test]
fn a_refused_claim_is_a_failed_check_in_that_does_not_flag_the_account() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-4", token("at", None));
    let provider = Provider {
        renew: never_needed,
        status: claimable_until_claimed,
        claim: claim_refused,
    };

    let view = check_in_with(&account.id, &provider).expect("a view");
    let state = view.check_in.expect("the answer");
    assert_eq!(state.outcome, CheckInOutcome::Failed);
    assert!(
        state.message.as_deref().is_some_and(|message| message.contains("not accepted")),
        "{:?}",
        state.message
    );
    assert!(!view.requires_reauth, "a refused claim is not a dead login");
    assert_eq!((READS.get(), CLAIMS.get()), (1, 1));
}

#[test]
fn turning_automatic_check_in_on_asks_at_once_and_off_only_clears_the_flag() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-5", token("at", None));

    let on = set_auto_check_in_with(&account.id, true, &settled_provider()).expect("on");
    assert!(on.auto_check_in);
    assert_eq!(on.check_in.map(|state| state.outcome), Some(CheckInOutcome::Done));
    assert_eq!(READS.get(), 1, "turning it on checks in at once");

    // 答案还有效：再打开一次不重问。
    set_auto_check_in_with(&account.id, true, &settled_provider()).expect("on again");
    assert_eq!(READS.get(), 1);

    let provider = Provider {
        renew: never_needed,
        status: rejected,
        claim: claim_ok,
    };
    let off = set_auto_check_in_with(&account.id, false, &provider).expect("off");
    assert!(!off.auto_check_in);
    assert_eq!(
        off.check_in.map(|state| state.outcome),
        Some(CheckInOutcome::Done),
        "turning it off keeps the last answer"
    );
    assert_eq!(READS.get(), 1, "turning it off asks nothing");
}

#[test]
fn the_wake_asks_only_the_accounts_that_are_on_and_due() {
    let _sandbox = Sandbox::new();
    reset();
    let never_answered = stored("qoder-cn", "u-due", token("at-due", None));
    store::update(&never_answered.id, |row| {
        row.auto_check_in = true;
        Ok(())
    })
    .expect("on");
    let still_holds = stored("qoder-cn", "u-settled", token("at-settled", None));
    store::update(&still_holds.id, |row| {
        row.auto_check_in = true;
        row.check_in = Some(CheckInState::settled(
            CheckInOutcome::Done,
            None,
            NOW + 3_600,
            NOW - 60,
        ));
        Ok(())
    })
    .expect("on, answered");
    let failed_yesterday = stored("qoder-cn", "u-retry", token("at-retry", None));
    store::update(&failed_yesterday.id, |row| {
        row.auto_check_in = true;
        row.check_in = Some(CheckInState::failed(
            &UsageError::Transient("429".to_string()),
            NOW - 3_600,
        ));
        Ok(())
    })
    .expect("on, failed half an hour ago");
    let switched_off = stored("qoder-cn", "u-off", token("at-off", None));
    let flagged = stored("qoder-cn", "u-flagged", token("at-flagged", None));
    store::update(&flagged.id, |row| {
        row.auto_check_in = true;
        row.requires_reauth = true;
        Ok(())
    })
    .expect("on, but needs a new login");

    assert_eq!(run_due_at(NOW, &settled_provider()).expect("a run"), 2);
    assert_eq!(READS.get(), 2);
    for answered in [&never_answered, &failed_yesterday] {
        let state = store::get(&answered.id)
            .expect("row")
            .check_in
            .expect("answered");
        assert_eq!(state.outcome, CheckInOutcome::Done);
    }
    let kept = store::get(&still_holds.id).expect("row").check_in.expect("kept");
    assert_eq!(kept.ask_again_at, NOW + 3_600, "an answer that still holds is not replaced");
    assert_eq!(store::get(&switched_off.id).expect("row").check_in, None);
    assert_eq!(store::get(&flagged.id).expect("row").check_in, None);
}

#[test]
fn an_agent_without_a_check_in_cannot_check_in() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("codex", "acc-1", token("at", None));

    assert!(matches!(
        check_in_with(&account.id, &settled_provider()),
        Err(AccountError::UnsupportedAgent(_))
    ));
    assert!(set_auto_check_in_with(&account.id, true, &settled_provider()).is_err());
    assert!(!store::get(&account.id).expect("row").auto_check_in);
    assert_eq!(READS.get(), 0);
    assert_eq!(
        crate::list().expect("list")[0].supports_check_in,
        false,
        "no check-in row for an agent that has none"
    );
}

#[test]
fn a_rename_made_while_the_provider_was_busy_survives() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-6", token("at", None));
    let provider = Provider {
        renew: never_needed,
        status: renames_meanwhile,
        claim: claim_ok,
    };

    let view = check_in_with(&account.id, &provider).expect("a view");
    assert_eq!(view.display_name, "Renamed meanwhile");
    let row = store::get(&account.id).expect("row");
    assert_eq!(row.display_name, "Renamed meanwhile");
    assert_eq!(row.created_at, account.created_at);
}

#[test]
fn a_relogin_keeps_the_automatic_choice_and_the_last_answer() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-7", token("at-old", None));
    store::update(&account.id, |row| {
        row.auto_check_in = true;
        row.check_in = Some(CheckInState::settled(CheckInOutcome::Done, Some(100.0), FAR, 1));
        Ok(())
    })
    .expect("on, answered");
    let identity = Identity {
        account_id: Some("u-7".to_string()),
        ..Identity::default()
    };
    let relogin =
        Account::from_login("qoder-cn", &identity, &token("at-new", None), None, 2_000)
            .expect("record");

    let replaced = store::upsert_replacing_identity(relogin).expect("replaced");
    assert!(replaced.auto_check_in);
    assert_eq!(
        replaced.check_in.as_ref().map(|state| state.outcome),
        Some(CheckInOutcome::Done)
    );
    assert_eq!(replaced.tokens().expect("tokens").access_token, "at-new");
}

#[test]
fn a_token_about_to_expire_is_renewed_first_and_that_is_what_the_provider_sees() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-8", token("at-old", Some(1_900)));
    let provider = Provider {
        renew: renews,
        status: already_claimed,
        claim: claim_ok,
    };

    let view = check_in_with(&account.id, &provider).expect("a view");
    assert_eq!(view.check_in.map(|state| state.outcome), Some(CheckInOutcome::Done));
    assert_eq!(RENEWALS.get(), 1);
    assert_eq!(seen_token(), "at-rotated");
    assert_eq!(
        store::get(&account.id)
            .expect("row")
            .tokens()
            .expect("tokens")
            .access_token,
        "at-rotated",
        "the renewed token is persisted at once"
    );
}

#[test]
fn a_rejected_renewal_flags_the_account_and_asks_nothing() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-9", token("at-old", Some(1_900)));
    let provider = Provider {
        renew: renewal_rejected,
        status: already_claimed,
        claim: claim_ok,
    };

    let error = check_in_with(&account.id, &provider).expect_err("no token, no request");
    assert!(matches!(error, AccountError::AuthRequired(_)));
    assert_eq!(READS.get(), 0);
    let row = store::get(&account.id).expect("the row is kept");
    assert!(row.requires_reauth);
    assert_eq!(row.check_in, None, "nothing was asked, so nothing was answered");
}

// ---------------------------------------------------------------------------
// One ask on its own
// ---------------------------------------------------------------------------

#[test]
fn a_read_that_fails_after_a_claim_does_not_undo_it() {
    let mut reads = 0;
    let state = settle(
        None,
        || {
            reads += 1;
            match reads {
                1 => Ok(CheckInStatus::Claimable(offer(100.0))),
                _ => Err(UsageError::Transient("offline".to_string())),
            }
        },
        |_| Ok(None),
        NOW,
    )
    .expect("a state");

    assert_eq!(state.outcome, CheckInOutcome::Claimed);
    assert_eq!(
        state.credit,
        Some(100.0),
        "the claim said nothing, so the listing's amount stands"
    );
    assert_eq!(state.ask_again_at, NOW + RETRY_SECS);
}

#[test]
fn every_allowance_offered_is_claimed_until_the_listing_agrees() {
    let mut reads = 0;
    let mut claims = 0;
    let state = settle(
        None,
        || {
            reads += 1;
            Ok(match reads {
                1 => CheckInStatus::Claimable(offer(100.0)),
                2 => CheckInStatus::Claimable(offer(50.0)),
                _ => CheckInStatus::Claimed(offer(100.0)),
            })
        },
        |_| {
            claims += 1;
            Ok((claims == 1).then_some(25.0))
        },
        NOW,
    )
    .expect("a state");

    assert_eq!((reads, claims), (3, 2));
    assert_eq!(state.outcome, CheckInOutcome::Claimed);
    // 第一份按领取回答的 25，第二份回答没说，按活动里写的 50。
    assert_eq!(state.credit, Some(75.0));
    assert_eq!(state.ask_again_at, FAR);

    // 上游一直说能领：领到上限就停，剩下的等下一次询问（立刻到期）。
    let state = settle(None, || Ok(CheckInStatus::Claimable(offer(1.0))), |_| Ok(Some(1.0)), NOW)
        .expect("a state");
    assert_eq!(state.credit, Some(MAX_CLAIMS as f64));
    assert_eq!(state.ask_again_at, NOW);
}

#[test]
fn an_allowance_that_has_not_opened_waits_for_its_opening() {
    let state = |opens_at: Option<i64>| {
        settle(
            None,
            || Ok(CheckInStatus::NotYet { opens_at }),
            |_| Ok(None),
            NOW,
        )
        .expect("a state")
    };

    assert_eq!(state(Some(NOW + 60)).ask_again_at, NOW + 60);
    assert_eq!(state(Some(NOW + 60)).outcome, CheckInOutcome::NotYet);
    // 开场时刻已经过了还没得领：过一阵再问。
    assert_eq!(state(Some(NOW - 1)).ask_again_at, NOW + RETRY_SECS);
    assert_eq!(state(Some(NOW)).ask_again_at, NOW + RETRY_SECS);
    assert_eq!(state(None).ask_again_at, NOW + RETRY_SECS);
}

#[test]
fn a_listing_emptied_right_after_a_check_in_is_asked_again_soon() {
    let nothing = || Ok(CheckInStatus::Unavailable);
    let just_ended = CheckInState::settled(CheckInOutcome::Done, None, NOW - 60, NOW - 3_600);
    let failed_before = CheckInState::settled(CheckInOutcome::Failed, None, NOW - 1, NOW - 3_600);

    let ask_again = |previous: Option<&CheckInState>| settle(previous, nothing, |_| Ok(None), NOW)
        .expect("a state")
        .ask_again_at;

    assert_eq!(ask_again(Some(&just_ended)), NOW + BETWEEN_SECS);
    assert_eq!(ask_again(Some(&failed_before)), NOW + RETRY_SECS);
    assert_eq!(ask_again(None), NOW + RETRY_SECS);
}

#[test]
fn nothing_open_right_after_a_check_in_ended_is_asked_again_soon_for_a_quarter_hour() {
    // 翻页那几分钟里列表有两种样子：一条签到活动都没挂，或只挂着刚收场的旧活动。
    let nothing_open = [
        CheckInStatus::Unavailable,
        CheckInStatus::NotYet { opens_at: None },
        CheckInStatus::NotYet {
            opens_at: Some(NOW - 86_400),
        },
    ];
    let claimed_yesterday = CheckInState::claimed(100.0, NOW - 1, NOW - 86_400);
    let done_yesterday =
        CheckInState::settled(CheckInOutcome::Done, Some(100.0), NOW - 1, NOW - 86_400);
    for status in &nothing_open {
        for previous in [&claimed_yesterday, &done_yesterday] {
            let state = settle(Some(previous), || Ok(status.clone()), |_| Ok(None), NOW)
                .expect("a state");
            assert_eq!(
                state.ask_again_at,
                NOW + BETWEEN_SECS,
                "{status:?} after {:?}",
                previous.outcome
            );
        }
    }

    // 新的一场已经挂出来、只是还没开场：等它自己说的开场时刻，不按短间隔轮询。
    let announced = settle(
        Some(&claimed_yesterday),
        || Ok(CheckInStatus::NotYet {
            opens_at: Some(NOW + 40),
        }),
        |_| Ok(None),
        NOW,
    )
    .expect("a state");
    assert_eq!(announced.outcome, CheckInOutcome::NotYet);
    assert_eq!(announced.ask_again_at, NOW + 40);

    // 短等待的答案是「刚收场」的延续：一刻钟内接着短问，过了一刻钟回到半小时。
    let short = CheckInState::settled(CheckInOutcome::NotYet, None, NOW + BETWEEN_SECS, NOW);
    let ask_again = |now: i64| {
        settle(Some(&short), || Ok(CheckInStatus::Unavailable), |_| Ok(None), now)
            .expect("a state")
            .ask_again_at
    };
    assert_eq!(ask_again(NOW + BETWEEN_SECS), NOW + 2 * BETWEEN_SECS);
    assert_eq!(
        ask_again(NOW + TURNOVER_SECS - 1),
        NOW + TURNOVER_SECS - 1 + BETWEEN_SECS
    );
    assert_eq!(
        ask_again(NOW + TURNOVER_SECS),
        NOW + TURNOVER_SECS + RETRY_SECS
    );

    // 普通的半小时等待与失败都不是「马上要开场」。
    let ordinary = CheckInState::settled(
        CheckInOutcome::Unavailable,
        None,
        NOW + RETRY_SECS,
        NOW,
    );
    let failed = CheckInState::settled(CheckInOutcome::Failed, None, NOW + RETRY_SECS, NOW);
    for previous in [&ordinary, &failed] {
        let state = settle(
            Some(previous),
            || Ok(CheckInStatus::NotYet { opens_at: None }),
            |_| Ok(None),
            NOW,
        )
        .expect("a state");
        assert_eq!(state.ask_again_at, NOW + RETRY_SECS, "after {:?}", previous.outcome);
    }

    // 这一次自己刚领过、复核时已经没有开场中的活动：照旧半小时后再问。
    let mut reads = 0;
    let state = settle(
        Some(&claimed_yesterday),
        || {
            reads += 1;
            Ok(match reads {
                1 => CheckInStatus::Claimable(offer(100.0)),
                _ => CheckInStatus::NotYet { opens_at: None },
            })
        },
        |_| Ok(Some(100.0)),
        NOW,
    )
    .expect("a state");
    assert_eq!(state.outcome, CheckInOutcome::Claimed);
    assert_eq!(state.ask_again_at, NOW + RETRY_SECS);
}

#[test]
fn a_settled_answer_without_an_end_holds_six_hours() {
    let state = settle(
        None,
        || {
            Ok(CheckInStatus::Claimed(CheckInOffer {
                end_at: None,
                ..offer(100.0)
            }))
        },
        |_| Ok(None),
        NOW,
    )
    .expect("a state");

    assert_eq!(state.outcome, CheckInOutcome::Done);
    assert_eq!(state.credit, Some(100.0));
    assert_eq!(state.ask_again_at, NOW + UNBOUNDED_SECS);
}

#[test]
fn a_streak_the_provider_counts_is_kept_with_the_answer() {
    let streaked = CheckInOffer {
        streak: Some(52),
        ..offer(100.0)
    };

    // 在别处签的，和这次领到的：连签是上游对这一天的数，随答案一起留档。
    let elsewhere = settle(
        None,
        || Ok(CheckInStatus::Claimed(streaked.clone())),
        |_| panic!("already in: nothing to claim"),
        NOW,
    )
    .expect("a state");
    assert_eq!(
        (elsewhere.outcome, elsewhere.streak),
        (CheckInOutcome::Done, Some(52))
    );
    let mut reads = 0;
    let here = settle(
        None,
        || {
            reads += 1;
            Ok(if reads == 1 {
                CheckInStatus::Claimable(streaked.clone())
            } else {
                CheckInStatus::Claimed(streaked.clone())
            })
        },
        |_| Ok(Some(100.0)),
        NOW,
    )
    .expect("a state");
    assert_eq!(
        (here.outcome, here.streak),
        (CheckInOutcome::Claimed, Some(52))
    );
    assert_eq!(
        serde_json::to_value(&here).expect("json")["streak"],
        json!(52)
    );

    // 领到了、确认的那一次读没回来：连签不知道，就不留，也不拿领之前的数顶。
    let mut reads = 0;
    let unconfirmed = settle(
        None,
        || {
            reads += 1;
            if reads == 1 {
                Ok(CheckInStatus::Claimable(streaked.clone()))
            } else {
                Err(UsageError::Transient("busy".to_string()))
            }
        },
        |_| Ok(Some(100.0)),
        NOW,
    )
    .expect("a state");
    assert_eq!(
        (unconfirmed.outcome, unconfirmed.streak),
        (CheckInOutcome::Claimed, None)
    );

    // 上游不数连签的（Qoder CN）：这一键不出现；早先留下的答案读回来也当没有。
    let plain = settle(
        None,
        || Ok(CheckInStatus::Claimed(offer(100.0))),
        |_| panic!("already in: nothing to claim"),
        NOW,
    )
    .expect("a state");
    assert_eq!(plain.streak, None);
    assert!(
        serde_json::to_value(&plain)
            .expect("json")
            .get("streak")
            .is_none()
    );
    let kept_before: CheckInState = serde_json::from_value(json!({
        "outcome": "done", "at": NOW, "credit": 100.0, "askAgainAt": NOW + 3600
    }))
    .expect("an answer kept before streaks were counted");
    assert_eq!(kept_before.streak, None);
}

#[test]
fn a_failed_ask_is_kept_as_a_failure_with_its_reason() {
    let error = settle(
        None,
        || Err(UsageError::Unreadable("HTTP 403 forbidden".to_string())),
        |_| Ok(None),
        NOW,
    )
    .expect_err("failed");

    let state = CheckInState::failed(&error, NOW);
    assert_eq!(state.outcome, CheckInOutcome::Failed);
    assert_eq!(
        state.message.as_deref(),
        Some("usage unavailable: HTTP 403 forbidden")
    );
    assert_eq!(state.ask_again_at, NOW + RETRY_SECS);
    assert_eq!(state.credit, None);
}

// ---------------------------------------------------------------------------
// What is kept and what the card is shown
// ---------------------------------------------------------------------------

#[test]
fn the_state_serialises_the_way_the_card_reads_it() {
    let bare = CheckInState::settled(CheckInOutcome::NotYet, None, NOW + 60, NOW);
    assert_eq!(
        serde_json::to_value(&bare).expect("json"),
        json!({ "outcome": "not_yet", "at": NOW, "askAgainAt": NOW + 60 })
    );
    let failed = CheckInState::failed(&UsageError::Transient("429".to_string()), NOW);
    assert_eq!(
        serde_json::to_value(&failed).expect("json"),
        json!({
            "outcome": "failed",
            "at": NOW,
            "askAgainAt": NOW + RETRY_SECS,
            "message": "provider temporarily unavailable: 429"
        })
    );
}

#[test]
fn a_record_written_before_check_ins_existed_still_reads() {
    let _sandbox = Sandbox::new();
    let account = stored("qoder-cn", "u-old", token("at-old", None));

    let mut older = serde_json::to_value(&account).expect("json");
    let fields = older.as_object_mut().expect("an object");
    fields.remove("autoCheckIn");
    fields.remove("checkIn");
    let older: Account = serde_json::from_value(older).expect("the old record reads");
    assert!(!older.auto_check_in);
    assert_eq!(older.check_in, None);

    let entry = serde_json::to_value(store::IndexEntry::from_account(&account)).expect("json");
    assert_eq!(entry["autoCheckIn"], false);
    assert!(entry.get("checkIn").is_none(), "{entry}");
}

#[test]
fn the_view_carries_the_check_in_and_no_credential() {
    let _sandbox = Sandbox::new();
    reset();
    let account = stored("qoder-cn", "u-10", token("at-secret", None));
    let view = check_in_with(&account.id, &settled_provider()).expect("a view");

    let printed = serde_json::to_value(&view).expect("json");
    assert_eq!(printed["autoCheckIn"], false);
    assert_eq!(printed["checkIn"]["outcome"], "done");
    assert_eq!(printed["supportsCheckIn"], true, "the card shows its check-in row for this agent");
    assert_eq!(printed["checkIn"]["credit"], 100.0);
    let text = printed.to_string();
    assert!(!text.contains("at-secret"), "{text}");

    let listed = serde_json::to_value(crate::list().expect("list")).expect("json");
    assert_eq!(listed[0]["checkIn"]["outcome"], "done");
    assert!(!listed.to_string().contains("at-secret"));
}
