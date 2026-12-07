//! 签到：替账号领取上游每天送的那一份额度。
//!
//! 这是账号域里第一个改上游状态的日常动作（此前只有登录与换令牌）。所以它按账号显式开启
//! （[`record::Account::auto_check_in`]，默认关），只打上游自己的签到接口（D-129）。
//!
//! 「今天」以上游的活动为准，这里不翻日历：每家在 [`CheckInDispatch::status`] 里把上游的活动
//! 归成「现在能领 / 已经领了 / 还没开场 / 没有签到」，本模块只做决定与留档。留下的
//! [`CheckInState`] 带一个 `ask_again_at`——这份答案到什么时候不再作数——后台唤醒只看它：
//! 到点了才再问一遍，没到点不发请求。
//!
//! 编排照 `service::refresh_record_with`：令牌临近过期先换新（轮换串行在每家的
//! [`store::AgentRefreshLock`] 里，HTTP 在锁外），结果经 [`store::update`] 窄写；上游说登录
//! 作废就置 `requires_reauth`，自动签到不再碰这个账号。

pub(crate) mod qoder_cn;
pub(crate) mod workbuddy;

use serde::{Deserialize, Serialize};

use crate::error::{AccountError, AccountResult};
use crate::oauth::{RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::{AccountView, Agent, agents};

/// A failure, or an answer that does not say when to come back, is asked
/// again this soon.
const RETRY_SECS: i64 = 30 * 60;

/// How long a settled answer holds when the provider does not say when the
/// allowance it belongs to ends.
const UNBOUNDED_SECS: i64 = 6 * 3600;

/// How soon nothing open is asked again while the next check-in is expected
/// any minute (see `expecting_opening`).
const BETWEEN_SECS: i64 = 2 * 60;

/// How long after a check-in ended its successor is waited for at that pace
/// (Qoder CN turns over at 10:00, Beijing time, a minute after the previous
/// day's ends); past it, nothing open is an ordinary half-hour wait.
const TURNOVER_SECS: i64 = 15 * 60;

/// How many allowances one ask claims at most; a further one waits for the
/// next ask.
const MAX_CLAIMS: usize = 3;

/// What the last check-in came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckInOutcome {
    /// Claimed by this app just now.
    Claimed,
    /// Already claimed for today, here or in the provider's own app.
    Done,
    /// The provider has a check-in, but none is open now.
    NotYet,
    /// The provider runs no check-in for this account.
    Unavailable,
    /// The provider could not be asked, or refused; asked again later.
    Failed,
}

/// The last check-in answer, kept on the account record the way the quota
/// snapshot is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckInState {
    pub outcome: CheckInOutcome,
    /// Unix seconds.
    pub at: i64,
    /// What a claim gave (or, once done, what the listing says it gives).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<f64>,
    /// Unix seconds when this answer stops counting and the account is asked
    /// again.
    pub ask_again_at: i64,
    /// Why a failure failed, in the provider's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// How many days in a row the provider counts today, when it counts at
    /// all (a `0` it says is kept; the row leaves it out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streak: Option<u64>,
}

/// The allowance one claim gives, as the provider lists it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CheckInOffer {
    /// The provider's own id of the allowance: what a claim is posted to.
    pub(crate) id: String,
    /// Unix seconds. `None` when the provider does not bound it.
    pub(crate) end_at: Option<i64>,
    pub(crate) credit: Option<f64>,
    /// The streak the provider counts for today's check-in; `None` when it
    /// has no such count. Kept with the answer once the day is in.
    pub(crate) streak: Option<u64>,
}

/// What the provider says about today's check-in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CheckInStatus {
    /// Open now and not claimed: [`CheckInDispatch::claim`] takes the offer.
    Claimable(CheckInOffer),
    /// Open now and already claimed.
    Claimed(CheckInOffer),
    /// The provider has a check-in, but none is open now; `opens_at` is the
    /// earliest opening it announced, if any.
    NotYet { opens_at: Option<i64> },
    /// The provider runs no check-in for this account.
    Unavailable,
}

/// 签到能力分派：查今天的状态，以及领取。
pub(crate) struct CheckInDispatch {
    pub(crate) status: fn(&Credentials) -> UsageResult<CheckInStatus>,
    pub(crate) claim: fn(&Credentials, &CheckInOffer) -> UsageResult<Option<f64>>,
}

/// The provider calls one ask runs with, as function pointers so tests can
/// stand in for a provider that is refusing or unavailable.
struct Provider {
    renew: fn(
        &str,
        &TokenSet,
        Option<&serde_json::Value>,
    ) -> Result<RefreshOutcome, crate::oauth::OAuthError>,
    status: fn(&str, &Credentials) -> UsageResult<CheckInStatus>,
    claim: fn(&str, &Credentials, &CheckInOffer) -> UsageResult<Option<f64>>,
}

const LIVE: Provider = Provider {
    renew: crate::oauth::refresh,
    status: read_status,
    claim: send_claim,
};

fn read_status(agent: &str, creds: &Credentials) -> UsageResult<CheckInStatus> {
    (dispatched(agent)?.status)(creds)
}

fn send_claim(
    agent: &str,
    creds: &Credentials,
    offer: &CheckInOffer,
) -> UsageResult<Option<f64>> {
    (dispatched(agent)?.claim)(creds, offer)
}

fn dispatched(agent: &str) -> UsageResult<CheckInDispatch> {
    dispatch_for(agent).map_err(|_| UsageError::UnsupportedAgent(agent.to_string()))
}

fn dispatch_for(agent: &str) -> AccountResult<CheckInDispatch> {
    agents::spec(Agent::from_id(agent)?)
        .check_in
        .ok_or_else(|| AccountError::UnsupportedAgent(format!("{agent} has no check-in")))
}

/// Whether the account is due: it was never answered, or its last answer has
/// run out.
pub(crate) fn due(state: Option<&CheckInState>, now: i64) -> bool {
    state.is_none_or(|state| now >= state.ask_again_at)
}

/// Check the account in now and return its fresh view.
///
/// The provider is asked again even while the last answer still holds: someone
/// pressed the button and wants the fact as it stands, not as it stood.
pub(crate) fn check_in(id: &str) -> AccountResult<AccountView> {
    check_in_with(id, &LIVE)
}

fn check_in_with(id: &str, provider: &Provider) -> AccountResult<AccountView> {
    let updated = ask_record(id, true, crate::service::now_secs(), provider)?
        .ok_or_else(|| AccountError::NotFound(id.to_string()))?;
    Ok(crate::service::view_for(&updated))
}

/// Turn the account's automatic check-in on or off, and return its view.
///
/// Turning it on checks in at once unless the last answer still holds; turning
/// it off only clears the flag.
pub(crate) fn set_auto_check_in(id: &str, enabled: bool) -> AccountResult<AccountView> {
    set_auto_check_in_with(id, enabled, &LIVE)
}

fn set_auto_check_in_with(
    id: &str,
    enabled: bool,
    provider: &Provider,
) -> AccountResult<AccountView> {
    dispatch_for(&store::get(id)?.agent)?;
    store::update(id, |account| {
        account.auto_check_in = enabled;
        Ok(())
    })?;
    if enabled {
        ask_record(id, false, crate::service::now_secs(), provider)?;
    }
    Ok(crate::service::view_for(&store::get(id)?))
}

/// Check in every account whose automatic check-in is on and whose last
/// answer has run out. Returns how many accounts were asked.
///
/// Nothing here notifies: the result is the row on the account card.
pub fn run_due_check_ins() -> AccountResult<usize> {
    run_due_at(crate::service::now_secs(), &LIVE)
}

fn run_due_at(now: i64, provider: &Provider) -> AccountResult<usize> {
    let mut asked = 0;
    for entry in store::index_supported()? {
        if !entry.auto_check_in
            || entry.requires_reauth
            || !due(entry.check_in.as_ref(), now)
            || !Agent::from_id(&entry.agent).is_ok_and(|agent| agent.supports_check_in())
        {
            continue;
        }
        match ask_record(&entry.id, false, now, provider) {
            Ok(Some(account)) => {
                asked += 1;
                tracing::debug!(
                    target: "accounts",
                    agent = %entry.agent,
                    account = %entry.id,
                    outcome = ?account.check_in.map(|state| state.outcome),
                    "automatic check-in"
                );
            }
            // Another writer answered it first.
            Ok(None) => {}
            Err(error) => tracing::warn!(
                target: "accounts",
                agent = %entry.agent,
                account = %entry.id,
                error = %error,
                "automatic check-in failed"
            ),
        }
    }
    Ok(asked)
}

/// Ask the provider for one account and keep what it came to. `force` asks
/// even while the last answer still holds (a press); otherwise only a due
/// account is asked, and `None` means nothing was asked.
fn ask_record(
    id: &str,
    force: bool,
    now: i64,
    provider: &Provider,
) -> AccountResult<Option<Account>> {
    let mut stored = store::get(id)?;
    dispatch_for(&stored.agent)?;
    if !force && !due(stored.check_in.as_ref(), now) {
        return Ok(None);
    }
    let previous = stored.check_in.clone();
    let tokens = live_tokens(id, &mut stored, provider.renew)?;
    let creds = Credentials {
        tokens,
        account_id: stored.account_id.clone(),
        provider_state: stored.provider_state()?,
        needs_identity: false,
        subscription_expires_at: None,
    };
    let agent = stored.agent.clone();
    let answer = settle(
        previous.as_ref(),
        || (provider.status)(&agent, &creds),
        |offer| (provider.claim)(&agent, &creds, offer),
        now,
    );
    Ok(Some(store::update(id, |account| {
        match &answer {
            Ok(state) => account.check_in = Some(state.clone()),
            Err(error) => {
                account.check_in = Some(CheckInState::failed(error, now));
                if matches!(error, UsageError::AuthRequired(_)) {
                    account.requires_reauth = true;
                }
            }
        }
        Ok(())
    })?))
}

/// The account's tokens, renewed first when they are close to expiring. The
/// renewal is serialized under the per-agent lock and persisted at once, the
/// way a quota read renews them (`service::refresh_record_with`), so two reads
/// never rotate one refresh token.
fn live_tokens(
    id: &str,
    stored: &mut Account,
    renew: fn(
        &str,
        &TokenSet,
        Option<&serde_json::Value>,
    ) -> Result<RefreshOutcome, crate::oauth::OAuthError>,
) -> AccountResult<TokenSet> {
    let agent = stored.agent.clone();
    let now = crate::service::now_secs();
    let skew = crate::oauth::refresh_skew_seconds(&agent).max(300);
    let mut tokens = stored.tokens()?;
    if !tokens.needs_refresh(now, skew) {
        return Ok(tokens);
    }
    let _guard = store::AgentRefreshLock::acquire(&agent)?;
    *stored = store::get(id)?;
    tokens = stored.tokens()?;
    if !tokens.needs_refresh(now, skew) {
        return Ok(tokens);
    }
    let state = stored.provider_state()?;
    match renew(&agent, &tokens, state.as_ref()) {
        Ok(outcome) => {
            let renewed = outcome.tokens.clone();
            *stored = store::update(id, |account| {
                account.set_tokens(&outcome.tokens)?;
                account.set_provider_state(outcome.provider_state.as_ref())?;
                Ok(())
            })?;
            Ok(renewed)
        }
        Err(error) => {
            let classified = AccountError::from(error);
            if matches!(classified, AccountError::AuthRequired(_)) {
                crate::service::mark_requires_reauth(id)?;
            }
            Err(classified)
        }
    }
}

/// One ask: read, claim while the provider still offers something, and keep
/// what it came to. A day with one allowance — the only kind seen — is one
/// read, one claim, and a last read that confirms the listing says so.
fn settle(
    previous: Option<&CheckInState>,
    mut status: impl FnMut() -> UsageResult<CheckInStatus>,
    mut claim: impl FnMut(&CheckInOffer) -> UsageResult<Option<f64>>,
    now: i64,
) -> UsageResult<CheckInState> {
    let mut credit = 0.0;
    let mut claims = 0;
    let soon = expecting_opening(previous, now);
    for _ in 0..MAX_CLAIMS {
        let answer = match status() {
            Ok(answer) => answer,
            // Something was claimed already: this read was only the
            // confirmation, and failing it does not undo the claim.
            Err(_) if claims > 0 => return Ok(CheckInState::claimed(credit, now + RETRY_SECS, now)),
            Err(error) => return Err(error),
        };
        match answer {
            CheckInStatus::Claimable(offer) => match claim(&offer) {
                Ok(got) => {
                    claims += 1;
                    credit += got.or(offer.credit).unwrap_or(0.0);
                }
                Err(_) if claims > 0 => {
                    return Ok(CheckInState::claimed(credit, now + RETRY_SECS, now));
                }
                Err(error) => return Err(error),
            },
            CheckInStatus::Claimed(offer) => {
                let (outcome, credit) = match claims {
                    0 => (CheckInOutcome::Done, offer.credit),
                    _ => (CheckInOutcome::Claimed, credited(credit)),
                };
                let mut state = CheckInState::settled(
                    outcome,
                    credit,
                    offer.end_at.unwrap_or(now + UNBOUNDED_SECS),
                    now,
                );
                // The streak goes with the answer that says the day is in: it
                // is the provider's count for today, not for the offer taken.
                state.streak = offer.streak;
                return Ok(state);
            }
            CheckInStatus::NotYet { opens_at } => {
                return Ok(match (claims, opens_at) {
                    (0, Some(opens_at)) if opens_at > now => {
                        CheckInState::settled(CheckInOutcome::NotYet, None, opens_at, now)
                    }
                    (0, _) => CheckInState::settled(
                        CheckInOutcome::NotYet,
                        None,
                        now + if soon { BETWEEN_SECS } else { RETRY_SECS },
                        now,
                    ),
                    _ => CheckInState::claimed(credit, now + RETRY_SECS, now),
                });
            }
            CheckInStatus::Unavailable => {
                return Ok(match claims {
                    0 => CheckInState::settled(
                        CheckInOutcome::Unavailable,
                        None,
                        now + if soon { BETWEEN_SECS } else { RETRY_SECS },
                        now,
                    ),
                    _ => CheckInState::claimed(credit, now + RETRY_SECS, now),
                });
            }
        }
    }
    // Still something to claim: the rest is claimed at the next ask.
    Ok(CheckInState::claimed(credit, now, now))
}

/// Whether the next check-in is expected to open any minute, so that finding
/// nothing open is asked again soon instead of half an hour later. The last
/// answer was a claimed or an already-claimed one, whose `ask_again_at` was
/// that check-in's end, so it has only just run out; or it was itself one of
/// these short waits, and not longer ago than a turnover takes. At a turnover
/// the listing looks either way: no check-in campaign at all yet, or only the
/// one that just ended.
fn expecting_opening(previous: Option<&CheckInState>, now: i64) -> bool {
    previous.is_some_and(|state| match state.outcome {
        CheckInOutcome::Claimed | CheckInOutcome::Done => true,
        CheckInOutcome::NotYet | CheckInOutcome::Unavailable => {
            state.ask_again_at == state.at + BETWEEN_SECS && now < state.at + TURNOVER_SECS
        }
        CheckInOutcome::Failed => false,
    })
}

fn credited(credit: f64) -> Option<f64> {
    (credit > 0.0).then_some(credit)
}

impl CheckInState {
    fn settled(
        outcome: CheckInOutcome,
        credit: Option<f64>,
        ask_again_at: i64,
        now: i64,
    ) -> Self {
        Self {
            outcome,
            at: now,
            credit,
            ask_again_at,
            message: None,
            streak: None,
        }
    }

    fn claimed(credit: f64, ask_again_at: i64, now: i64) -> Self {
        Self::settled(CheckInOutcome::Claimed, credited(credit), ask_again_at, now)
    }

    fn failed(error: &UsageError, now: i64) -> Self {
        Self {
            outcome: CheckInOutcome::Failed,
            at: now,
            credit: None,
            ask_again_at: now + RETRY_SECS,
            message: Some(error.to_string()),
            streak: None,
        }
    }
}

#[cfg(test)]
mod mod_tests;
