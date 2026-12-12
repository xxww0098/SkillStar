//! 订阅到期日的请求节流：读到了、还没到期，刷新时不再为它多打一次接口；到了期才
//! 每读一次都再问。问不问的规则在 `usage::fetch::subscription_end_at`，这里钉的是
//! 账号层把它接起来的整条线：上一次读到的日期随凭据交给读取，读回的日期存回快照。
//! 读取与令牌刷新都注入，不碰网络，不写真实的 $HOME。

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{now_secs, refresh_with};
use crate::oauth::{Identity, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::test_support::Sandbox;
use crate::usage::fetch::subscription_end_at;
use crate::usage::{Credentials, UsageError, UsageOutcome, UsageSnapshot};

/// 那一次「真请求」发出的次数。
static ASKS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// 这一次「真请求」读回的日期：`None` 当上游没给。
    static ANSWER: Cell<Option<i64>> = const { Cell::new(None) };
}

fn asks() -> usize {
    ASKS.load(Ordering::SeqCst)
}

fn answer(end: Option<i64>) {
    ANSWER.with(|cell| cell.set(end));
}

// ---------------------------------------------------------------------------
// 注入的读取
// ---------------------------------------------------------------------------

fn unused_oauth(
    _agent: &str,
    _tokens: &TokenSet,
    _state: Option<&serde_json::Value>,
) -> Result<RefreshOutcome, crate::oauth::OAuthError> {
    panic!("the tokens are an hour from expiring: nothing to refresh")
}

/// 一个为到期日多打一次接口的抓取器（Codex / ZCode 的样子）：问不问由
/// `subscription_end_at` 按上一次读到的日期决定，问了才算一次请求。
fn fetcher_that_asks_for_the_plan_end(
    _agent: &str,
    creds: &Credentials,
) -> Result<UsageOutcome, UsageError> {
    let end = subscription_end_at(creds.subscription_expires_at, now_secs(), || {
        ASKS.fetch_add(1, Ordering::SeqCst);
        ANSWER.with(Cell::get)
    });
    Ok(UsageOutcome {
        snapshot: snapshot(end),
        tokens: creds.tokens.clone(),
        provider_state: None,
        identity: None,
    })
}

// ---------------------------------------------------------------------------
// 夹具
// ---------------------------------------------------------------------------

fn snapshot(subscription_expires_at: Option<i64>) -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: now_secs(),
        windows: vec![],
        plan: Some("pro".to_string()),
        credits: None,
        error: None,
        gcp_tos: None,
        reset_credits: None,
        reset_credits_expires_at: None,
        reset_credit_kinds: None,
        subscription_expires_at,
        action: None,
        money_readings: Vec::new(),
    }
}

fn store_account(expires_at: i64) -> Account {
    let account = Account::from_login(
        "codex",
        &Identity {
            account_id: Some("acc-1".to_string()),
            ..Identity::default()
        },
        &TokenSet {
            access_token: "at-codex".to_string(),
            refresh_token: Some("rt-codex".to_string()),
            id_token: None,
            expires_at: Some(expires_at),
            token_type: "Bearer".to_string(),
        },
        None,
        1_000,
    )
    .expect("record");
    store::upsert(&account).expect("store");
    account
}

/// 把存着的到期日拨到此刻之前：等价于时间走到了期。
fn the_date_runs_out(id: &str, at: i64) {
    store::update(id, |account| {
        account
            .usage
            .as_mut()
            .expect("a stored snapshot")
            .subscription_expires_at = Some(at);
        Ok(())
    })
    .expect("wind the date back");
}

fn plan_end(view: &crate::AccountView) -> Option<i64> {
    view.usage
        .as_ref()
        .and_then(|usage| usage.subscription_expires_at)
}

fn refresh(id: &str) -> crate::AccountView {
    refresh_with(id, unused_oauth, fetcher_that_asks_for_the_plan_end).expect("refresh")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn the_plan_end_is_asked_for_once_then_again_only_after_it_has_run_out() {
    let _sandbox = Sandbox::new();
    let now = now_secs();
    let month = 30 * 86_400;
    let account = store_account(now + 3_600);
    assert_eq!(asks(), 0, "a fresh test process starts at no request");

    // 从没读到过：真请求一次，读到的日期存进快照。
    answer(Some(now + month));
    let view = refresh(&account.id);
    assert_eq!(plan_end(&view), Some(now + month));
    assert_eq!(asks(), 1);

    // 还没到期：接着刷新不再为它发请求，日期原样沿用。
    for _ in 0..3 {
        assert_eq!(plan_end(&refresh(&account.id)), Some(now + month));
    }
    assert_eq!(asks(), 1, "a date still ahead is not asked for again");

    // 到了期：下一次刷新重新真请求，读到新一期的日期，之后再沿用它。
    the_date_runs_out(&account.id, now - 60);
    answer(Some(now + 2 * month));
    assert_eq!(plan_end(&refresh(&account.id)), Some(now + 2 * month));
    assert_eq!(asks(), 2, "a date that has run out is asked for again");
    assert_eq!(plan_end(&refresh(&account.id)), Some(now + 2 * month));
    assert_eq!(asks(), 2);

    // 到期后那一次没读到（接口抖动）：不带已经过了的旧日期，下一次读取接着问，问到为止。
    the_date_runs_out(&account.id, now - 60);
    answer(None);
    assert_eq!(plan_end(&refresh(&account.id)), None);
    assert_eq!(asks(), 3);
    assert_eq!(plan_end(&refresh(&account.id)), None);
    assert_eq!(asks(), 4, "every read keeps asking until the plan is dated again");
    answer(Some(now + 3 * month));
    assert_eq!(plan_end(&refresh(&account.id)), Some(now + 3 * month));
    assert_eq!(asks(), 5);
    assert_eq!(plan_end(&refresh(&account.id)), Some(now + 3 * month));
    assert_eq!(asks(), 5);
}
