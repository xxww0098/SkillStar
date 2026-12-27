//! OAuth 登录凭证保活：到期的账号由自适应 GUI wake 叫到这里（有尝试后 60 秒，无事 10 分钟）。
//!
//! 与额度刷新分开的一步：只换 token（`service::refresh_tokens_if_due_with`，同一个
//! AgentRefreshLock 闸门、锁内重读重判、AuthRequired 的同一套后果），不读额度。
//! 提前量 15 分钟（`oauth::TOKEN_REFRESH_LEAD_SECONDS`），每次每个 agent 最多试
//! 3 个账号，失败 15 分钟后再试（都在本进程内存，不落盘）。
//!
//! 不覆盖 Devin Desktop：它的 refresh 会作废客户端手里的那套会话（usage::fetch::devin 的
//! 注释），只允许用户主动刷新。API key 和 requires_reauth 的账号也跳过。
//!
//! 刷新成功后，若客户端仍拿着刷新前的同一份会话且该账号是当前账号，就把新令牌写回
//! 客户端（`same_session` + `switch::write`，失败只 warn）。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::error::AccountResult;
use crate::oauth::TokenSet;
use crate::record::Account;
use crate::store;

/// 每轮每个 agent 最多试几个账号：够数就留到下一拍，别让一个平台挤占整轮。
const MAX_PER_AGENT_PER_TICK: usize = 3;

/// 一个账号刷新失败后，隔多久才再试。成功就清掉。
const FAILURE_BACKOFF_SECONDS: i64 = 15 * 60;

/// 进程内存里的下一可试时刻：key 是账号 id。只有失败/成功影响它；不持久化。
#[derive(Default)]
struct KeeperState {
    next_attempt_at: HashMap<String, i64>,
}

/// What one token-keeper tick did: how many accounts actually got fresh tokens,
/// and how many were attempted (a failed attempt still means "come back soon").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenKeeperOutcome {
    pub refreshed: usize,
    pub attempted: usize,
}

fn global_state() -> &'static Mutex<KeeperState> {
    static STATE: OnceLock<Mutex<KeeperState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(KeeperState::default()))
}

/// 扫所有账号，把快到期（`expires_at <= now + lead`）的 OAuth 账号的 token 换新。
/// `refreshed` 是有多少个账号拿到了新令牌（含被拒后顶上客户端会话的 WorkBuddy），
/// `attempted` 是本轮交给刷新闸门的账号数（失败也算，唤醒据此决定快点回来）。
/// GUI 的 `token_keeper_wake` 按自适应节奏调（有尝试后 60 秒、无事 10 分钟）。
pub fn run_due_token_refreshes() -> AccountResult<TokenKeeperOutcome> {
    let now = crate::service::now_secs();
    let mut state = global_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    run_due_at_outcome(now, crate::oauth::refresh, &mut state)
}

fn run_due_at_outcome(
    now: i64,
    refresh_tokens: crate::service::OAuthRefresh,
    state: &mut KeeperState,
) -> AccountResult<TokenKeeperOutcome> {
    let mut due: Vec<(i64, Account, TokenSet)> = Vec::new();
    for entry in store::index_supported()? {
        if entry.requires_reauth || entry.credential_kind != crate::CredentialKind::OAuth {
            continue;
        }
        if entry.agent == crate::Agent::DevinDesktop.id() {
            continue;
        }
        if state
            .next_attempt_at
            .get(&entry.id)
            .is_some_and(|not_before| now < *not_before)
        {
            continue;
        }
        if entry.token_meta_indexed {
            if entry.refresh_fingerprint.is_none() {
                continue;
            }
            let lead = crate::oauth::token_refresh_lead_seconds(&entry.agent);
            match entry.token_expires_at {
                Some(expires_at) if expires_at <= now.saturating_add(lead) => {}
                _ => continue,
            }
        }
        let Ok(account) = store::get(&entry.id) else {
            continue;
        };
        let tokens = match account.tokens() {
            Ok(tokens) => tokens,
            Err(error) => {
                tracing::warn!(
                    target: "account_token_keeper",
                    account = %account.id,
                    error = %error,
                    "cannot read the account's tokens; skipping this tick"
                );
                continue;
            }
        };
        if tokens.refresh_token.is_none() {
            continue;
        }
        // `needs_refresh` is false for `None`; a token without an expiry is not
        // ours to prod (API-key-shaped credentials, providers that never say).
        if let Some(expires_at) = tokens.expires_at
            && expires_at
                <= now.saturating_add(crate::oauth::token_refresh_lead_seconds(&account.agent))
        {
            due.push((expires_at, account, tokens));
        }
    }
    due.sort_by_key(|(expires_at, _, _)| *expires_at);

    let mut attempted: HashMap<String, usize> = HashMap::new();
    let mut refreshed = 0usize;
    let mut attempts = 0usize;
    for (_, account, old_tokens) in due {
        if attempted.get(&account.agent).copied().unwrap_or(0) >= MAX_PER_AGENT_PER_TICK {
            continue;
        }
        *attempted.entry(account.agent.clone()).or_default() += 1;
        attempts += 1;
        let was_current = crate::reconcile::live_for_agent(&account.agent)
            .is_some_and(|live| live.account_id.as_deref() == Some(account.id.as_str()));
        match crate::service::refresh_tokens_if_due_with(&account.id, refresh_tokens) {
            Ok(true) => {
                state.next_attempt_at.remove(&account.id);
                refreshed += 1;
                tracing::debug!(
                    target: "account_token_keeper",
                    agent = %account.agent,
                    account = %account.id,
                    "automatic token refresh succeeded"
                );
                if was_current {
                    write_back_if_same_session(&account, &old_tokens);
                }
            }
            Ok(false) => {
                state.next_attempt_at.remove(&account.id);
            }
            Err(error) => {
                let failed_at = crate::service::now_secs();
                state
                    .next_attempt_at
                    .insert(account.id.clone(), failed_at + FAILURE_BACKOFF_SECONDS);
                tracing::warn!(
                    target: "account_token_keeper",
                    agent = %account.agent,
                    account = %account.id,
                    error = %error,
                    "automatic token refresh failed"
                );
            }
        }
    }
    Ok(TokenKeeperOutcome {
        refreshed,
        attempted: attempts,
    })
}

#[cfg(test)]
fn run_due_at(
    now: i64,
    refresh_tokens: crate::service::OAuthRefresh,
    state: &mut KeeperState,
) -> AccountResult<usize> {
    run_due_at_outcome(now, refresh_tokens, state).map(|outcome| outcome.refreshed)
}

/// Whether the client still holds the exact session the refresh consumed.
///
/// Only fingerprints are available from a live read: an equal access fingerprint
/// is required, and when both sides show one, the refresh fingerprint must match
/// too (a client that rotated the session itself is a different session).
fn same_session(live: &crate::switch::LiveCredential, old_tokens: &TokenSet) -> bool {
    let old_access = old_tokens.access_token.trim();
    let old_refresh = old_tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let old_refresh_fp = old_refresh.map(crate::identity::fingerprint);
    let live_access = live
        .access_fingerprint
        .as_deref()
        .filter(|fingerprint| !fingerprint.is_empty());
    let live_refresh = live
        .refresh_fingerprint
        .as_deref()
        .filter(|fingerprint| !fingerprint.is_empty());

    if old_access.is_empty() || live_access.is_none() {
        return old_access.is_empty()
            && live_access.is_none()
            && old_refresh.is_some()
            && old_refresh_fp.as_deref() == live_refresh;
    }
    if live_access != Some(crate::identity::fingerprint(old_access).as_str()) {
        return false;
    }
    match (old_refresh_fp.as_deref(), live_refresh) {
        (Some(old), Some(live)) => old == live,
        _ => true,
    }
}

/// After a successful refresh, hand the new tokens to the client only when it
/// still holds the session that was just rotated. Otherwise the user already
/// switched accounts (or the client rotated it on its own) and its credential
/// is not ours to touch. WorkBuddy already has its own handback in oauth::refresh.
fn write_back_if_same_session(account: &Account, old_tokens: &TokenSet) {
    if account.agent == crate::Agent::Workbuddy.id() {
        return;
    }
    let _guard = match store::AgentRefreshLock::acquire(&account.agent) {
        Ok(guard) => guard,
        Err(error) => {
            tracing::warn!(
                target: "account_token_keeper",
                agent = %account.agent,
                account = %account.id,
                error = %error,
                "cannot lock the client session for write-back"
            );
            return;
        }
    };
    let live = match crate::switch::live(&account.agent) {
        Ok(live) => live,
        Err(error) => {
            tracing::debug!(
                target: "account_token_keeper",
                agent = %account.agent,
                error = %error,
                "the client session is unreadable; no write-back"
            );
            return;
        }
    };
    if !same_session(&live, old_tokens) {
        return;
    }
    let fresh = match store::get(&account.id) {
        Ok(fresh) => fresh,
        Err(error) => {
            tracing::warn!(target: "account_token_keeper", account = %account.id, error = %error, "cannot re-read the refreshed account for write-back");
            return;
        }
    };
    let fresh_tokens = match fresh.tokens() {
        Ok(tokens) => tokens,
        Err(error) => {
            tracing::warn!(target: "account_token_keeper", account = %account.id, error = %error, "cannot read the refreshed tokens for write-back");
            return;
        }
    };
    if fresh.agent == crate::Agent::Cursor.id()
        && let Err(error) = crate::switch::cursor::writable_tokens(&fresh_tokens)
    {
        tracing::warn!(target: "account_token_keeper", account = %account.id, error = %error, "the refreshed Cursor tokens cannot be written back");
        return;
    }
    let state = match fresh.provider_state() {
        Ok(state) => state,
        Err(error) => {
            tracing::warn!(target: "account_token_keeper", account = %account.id, error = %error, "cannot read the provider state for write-back");
            return;
        }
    };
    let snapshot = match crate::switch::snapshot(&account.agent) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            tracing::warn!(target: "account_token_keeper", agent = %account.agent, error = %error, "cannot snapshot the client before write-back");
            return;
        }
    };
    let request = crate::switch::SwitchRequest {
        agent: &account.agent,
        tokens: &fresh_tokens,
        credential_kind: fresh.credential_kind,
        provider_state: state.as_ref(),
        display_name: &fresh.display_name,
        account_id: fresh.account_id.as_deref(),
        email: fresh.email.as_deref(),
    };
    match crate::switch::write(&request) {
        Ok(_) => match crate::switch::live(&account.agent) {
            Ok(live) if same_session(&live, &fresh_tokens) => tracing::debug!(
                target: "account_token_keeper",
                agent = %account.agent,
                account = %account.id,
                "refreshed tokens written back to the client's current session"
            ),
            Ok(_) => {
                let error = crate::error::AccountError::Client(
                    "the client did not read back the refreshed tokens".to_string(),
                );
                let error = crate::service::roll_back(&snapshot, error);
                tracing::warn!(
                    target: "account_token_keeper",
                    agent = %account.agent,
                    account = %account.id,
                    error = %error,
                    "write-back was not visible in the client; rolled back"
                );
            }
            Err(error) => {
                let error = crate::service::roll_back(&snapshot, error);
                tracing::warn!(
                    target: "account_token_keeper",
                    agent = %account.agent,
                    account = %account.id,
                    error = %error,
                    "cannot read the client back after write-back; rolled back"
                );
            }
        },
        Err(error) => {
            let error = crate::service::roll_back(&snapshot, error);
            tracing::warn!(
                target: "account_token_keeper",
                agent = %account.agent,
                account = %account.id,
                error = %error,
                "writing the refreshed tokens back to the client failed"
            );
        }
    }
}

#[cfg(test)]
#[path = "token_keeper_tests.rs"]
mod token_keeper_tests;
