//! The facade's orchestration: tokens through the OAuth module, quota through
//! the usage module, and the one place that decides what a failed read means
//! for a row.
//!
//! Two rules shape this file. A refresh writes narrowly - tokens, provider
//! state, quota, the reauth flag - so a rename the user made while the network
//! was busy survives. A switch verifies against the client's own disk before it
//! moves anything, so a client that refuses or ignores the write stays on the
//! account it was already serving. A switch never touches the client process:
//! only the stored credential is rewritten, and restarting the client to pick it
//! up is the user's call (D-121).

use crate::oauth::{RefreshOutcome, TokenSet};
use crate::usage::{Credentials, UsageError, UsageOutcome};

use crate::error::{AccountError, AccountResult};
use crate::record::Account;
use crate::reconcile::{self, AgentLive};
use crate::store::{self, IndexEntry};
use crate::switch::{self, ClientSnapshot, SwitchRequest};
use crate::token_import::ImportedToken;
use crate::{AccountView, ActivateOutcome, Agent};

/// The OAuth refresh the facade uses, as a function pointer so tests can stand
/// in for a provider that is rejecting or unavailable.
pub(crate) type OAuthRefresh = fn(
    &str,
    &TokenSet,
    Option<&serde_json::Value>,
) -> Result<RefreshOutcome, crate::oauth::OAuthError>;

/// The quota read the facade uses, for the same reason.
pub(crate) type UsageRead = fn(&str, &Credentials) -> Result<UsageOutcome, crate::usage::UsageError>;

/// Now, in unix seconds.
pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or_default()
}

/// Supported stored accounts, oldest first, with the client's truth already applied.
///
/// Reading the list is also the moment a retired client's rows go away: this
/// build cannot log in, read quota for, or switch those agents any more, so
/// their records are deleted instead of lingering as unreadable leftovers
/// (D-119).
pub fn list() -> AccountResult<Vec<AccountView>> {
    Ok(list_with_live()?.accounts)
}

pub fn list_with_live() -> AccountResult<crate::AccountSnapshot> {
    let entries = store::index_supported()?;
    let live = reconcile::live_all_with(&entries);
    let accounts = entries
        .iter()
        .filter(|entry| Agent::from_id(&entry.agent).is_ok())
        .map(|entry| view_from_entry(entry, &live))
        .collect();
    Ok(crate::AccountSnapshot { accounts, live })
}

/// Refresh one account's tokens and quota, then return its fresh view.
pub fn refresh(id: &str) -> AccountResult<AccountView> {
    refresh_with(id, crate::oauth::refresh, crate::usage::read)
}

/// Refresh with injectable provider calls.
pub(crate) fn refresh_with(
    id: &str,
    refresh_tokens: OAuthRefresh,
    read_usage: UsageRead,
) -> AccountResult<AccountView> {
    let updated = refresh_record_with(id, refresh_tokens, read_usage)?;
    Ok(view_for(&updated))
}

/// Refresh with injectable provider calls, as the record it stored: the one
/// read every action that changed something upstream makes afterwards
/// (a reset card spent, `reset_card`).
pub(crate) fn refresh_record_with(
    id: &str,
    refresh_tokens: OAuthRefresh,
    read_usage: UsageRead,
) -> AccountResult<Account> {
    let TokenReadiness {
        stored,
        mut tokens,
        mut state,
        mut tokens_changed,
        mut state_changed,
        ..
    } = prepare_tokens(id, refresh_tokens)?;
    let agent = stored.agent.clone();

    let local_identity = if agent == Agent::Grok.id() {
        switch::live(&agent)
            .ok()
            .filter(|live| serves(live, &tokens, &stored))
            .and_then(|live| live.display_name)
            .map(|name| crate::oauth::Identity {
                display_name: Some(name),
                ..crate::oauth::Identity::default()
            })
    } else {
        None
    };

    let previous_usage = clean_usage(&agent, stored.usage.clone());
    let credentials = Credentials {
        tokens: tokens.clone(),
        credential_kind: stored.credential_kind,
        account_id: stored.account_id.clone(),
        provider_state: state.clone(),
        needs_identity: needs_profile_identity(&stored),
        // The date the previous read of this account reported: a fetcher that
        // spends a second request on it skips that request while it is still
        // ahead, and asks again once it has passed.
        subscription_expires_at: previous_usage
            .as_ref()
            .and_then(|usage| usage.subscription_expires_at),
    };
    let mut usage = previous_usage;
    let mut requires_reauth = stored.requires_reauth;
    let mut discovered_identity = None;
    let mut read = read_usage(&agent, &credentials);
    let adopted = sessions::reread_with_the_clients_zcode_session(
        &agent,
        &stored,
        &tokens,
        &credentials,
        &mut read,
        read_usage,
    );
    match read {
        Ok(outcome) => {
            if outcome.tokens != credentials.tokens {
                tokens = outcome.tokens;
                tokens_changed = true;
            }
            if outcome.provider_state.is_some() && outcome.provider_state != credentials.provider_state {
                state = outcome.provider_state;
                state_changed = true;
            }
            // 采用的是客户端那套令牌：上游是哪一个（zai / bigmodel）也跟着客户端。
            if let Some(local) = adopted {
                state = local.provider_state;
                state_changed = true;
            }
            discovered_identity = outcome.identity;
            usage = Some(retain_antigravity_plan(&agent, outcome.snapshot, usage.as_ref()));
            requires_reauth = false;
        }
        Err(error) => {
            // 建过项的失败把学到的状态带回来了：跟着失败一起落盘，下一次不再建。
            if let Some(learned) = error.learned_state()
                && state.as_ref() != Some(learned)
            {
                state = Some(learned.clone());
                state_changed = true;
            }
            let action = error.action().cloned();
            let classified = AccountError::from(error);
            if matches!(classified, AccountError::AuthRequired(_)) {
                mark_requires_reauth(id)?;
                return Err(classified);
            }
            // Transient, unreadable or not wired up yet: keep the last good
            // snapshot and say why it is stale.
            tracing::warn!(
                target: "accounts",
                agent = %agent,
                account = %id,
                error = %classified,
                "quota read failed; keeping the last snapshot"
            );
            if let Some(previous) = usage.as_mut() {
                previous.error = Some(classified.to_string());
                previous.action = action;
            } else {
                usage = Some(crate::usage::UsageSnapshot {
                    fetched_at: now_secs(),
                    error: Some(classified.to_string()),
                    action,
                    ..Default::default()
                });
            }
        }
    }

    let token_identity = identity_from_tokens(&tokens);
    store::update(id, |account| {
        if tokens_changed {
            account.set_tokens(&tokens)?;
        }
        if state_changed {
            account.set_provider_state(state.as_ref())?;
        }
        if let Some(identity) = discovered_identity.as_ref() {
            apply_discovered_identity(account, identity);
        }
        apply_discovered_identity(account, &token_identity);
        if let Some(identity) = local_identity.as_ref() {
            apply_discovered_identity(account, identity);
        }
        account.usage = usage;
        account.requires_reauth = requires_reauth;
        Ok(())
    })
}

/// The account after the token half of a refresh. `tokens_changed` and
/// `state_changed` say whether the caller's final narrow write still has
/// something to store (a local-session heal is the path that changes tokens
/// without a provider refresh).
struct TokenReadiness {
    stored: Account,
    tokens: TokenSet,
    state: Option<serde_json::Value>,
    tokens_changed: bool,
    state_changed: bool,
    refreshed: bool,
}

/// Apply the token gate: heal a local Cursor session, take the per-agent
/// refresh lock, re-read and re-check under it, then rotate and store the new
/// tokens. This is the shared token half of `refresh_record_with` and the
/// token keeper. The lock is held only around rotation and persistence, never
/// around a quota HTTP call.
fn prepare_tokens(id: &str, refresh_tokens: OAuthRefresh) -> AccountResult<TokenReadiness> {
    let mut stored = store::get(id)?;
    let agent = stored.agent.clone();
    Agent::from_id(&agent)?;
    let disk_tokens = stored.tokens()?;
    let mut tokens = disk_tokens.clone();
    let disk_state = stored.provider_state()?;
    let mut state = disk_state.clone();
    sessions::heal_cursor_tokens_from_local(&stored, &mut tokens);
    let mut tokens_changed = tokens != disk_tokens;
    let mut state_changed = false;
    let mut refreshed = false;

    // Keep the pre-refresh window aligned with usage::fetch::tokens_for_read
    // (same 15-minute lead) so rotation stays serialized under AgentRefreshLock
    // and never leaks into the unlocked quota-HTTP phase.
    let refresh_skew = crate::oauth::token_refresh_lead_seconds(&agent);

    if tokens.needs_refresh(now_secs(), refresh_skew) {
        // Hold per-agent lock ONLY around token rotation + persistence so slow
        // quota HTTP calls never block activate() or other accounts' refreshes.
        let _refresh_guard = store::AgentRefreshLock::acquire(&agent)?;
        stored = store::get(id)?;
        let locked_disk_tokens = stored.tokens()?;
        tokens = locked_disk_tokens.clone();
        let locked_disk_state = stored.provider_state()?;
        state = locked_disk_state.clone();
        sessions::heal_cursor_tokens_from_local(&stored, &mut tokens);
        tokens_changed = tokens != locked_disk_tokens;
        state_changed = false;
        if tokens.needs_refresh(now_secs(), refresh_skew) {
            match refresh_tokens(&agent, &tokens, state.as_ref()) {
                Ok(outcome) => {
                    tokens = outcome.tokens;
                    if outcome.provider_state.is_some() {
                        state = outcome.provider_state;
                    }
                    stored = store::update(id, |account| {
                        account.set_tokens(&tokens)?;
                        account.set_provider_state(state.as_ref())?;
                        Ok(())
                    })?;
                    tokens_changed = false;
                    state_changed = false;
                    refreshed = true;
                }
                Err(error) => {
                    let classified = AccountError::from(error);
                    if !matches!(classified, AccountError::AuthRequired(_)) {
                        return Err(classified);
                    }
                    // WorkBuddy（D-130）：被拒多半是客户端已经换过这套会话。它在服务同一个
                    // 账号时，拿它文件里的那一套顶上；顶得上就不算登录失效。
                    match switch::workbuddy::tokens_after_a_rejection(
                        &stored,
                        &tokens,
                        refresh_tokens,
                        now_secs(),
                        refresh_skew,
                    ) {
                        Some(Ok(fresher)) => {
                            tokens = fresher;
                            tokens_changed = true;
                            refreshed = true;
                        }
                        _ => {
                            mark_requires_reauth(id)?;
                            return Err(classified);
                        }
                    }
                }
            }
        }
    }

    Ok(TokenReadiness {
        stored,
        tokens,
        state,
        tokens_changed,
        state_changed,
        refreshed,
    })
}

/// Rotate an account's OAuth tokens when they are inside the refresh lead,
/// without reading its quota. Returns `true` when a fresh token set was
/// stored, `false` when another writer had already refreshed it. The provider
/// call is injectable for tests; the token keeper passes `crate::oauth::refresh`.
pub(crate) fn refresh_tokens_if_due_with(
    id: &str,
    refresh_tokens: OAuthRefresh,
) -> AccountResult<bool> {
    let ready = prepare_tokens(id, refresh_tokens)?;
    if ready.tokens_changed || ready.state_changed {
        store::update(id, |account| {
            account.set_tokens(&ready.tokens)?;
            account.set_provider_state(ready.state.as_ref())?;
            Ok(())
        })?;
    }
    Ok(ready.refreshed)
}

/// Make the account's client serve it.
pub fn activate(id: &str) -> AccountResult<ActivateOutcome> {
    let mut outcome = activate_with(id, crate::oauth::refresh, crate::usage::read)?;
    // The switch is done whatever a client is doing; this only tells the page
    // whether to offer a restart (D-131).
    outcome.client_restart = switch::restart_offer(&outcome.account.agent);
    Ok(outcome)
}

/// Activate with injectable provider calls.
pub(crate) fn activate_with(
    id: &str,
    refresh_tokens: OAuthRefresh,
    read_usage: UsageRead,
) -> AccountResult<ActivateOutcome> {
    // 0. A client SkillStar never writes is refused before one token is refreshed
    //    for it: there is no switch to prepare (no agent is in that state today;
    //    the registry bit and this check stay as the mechanism).
    let stored = store::get(id)?;
    switch::check_switchable(&stored.agent, &stored.display_name)?;

    // 1. The credential has to work before the client is touched at all.
    let refreshed = refresh_record_with(id, refresh_tokens, read_usage)?;
    let agent = refreshed.agent.clone();
    let _switch_guard = store::AgentRefreshLock::acquire(&agent)?;
    let account = store::get(id)?;
    let tokens = account.tokens()?;
    // Refuse an access-only Grok Build account before rollback could rewrite the editor's rows.
    if agent == Agent::Cursor.id() {
        switch::cursor::writable_tokens(&tokens)?;
    }
    let previous = live_account_id(&agent);
    let state = account.provider_state()?;

    // 2. Whatever the client holds now, so any failure below can put it back.
    let snapshot = switch::snapshot(&agent)?;
    let request = SwitchRequest {
        agent: &agent,
        tokens: &tokens,
        credential_kind: account.credential_kind,
        provider_state: state.as_ref(),
        display_name: &account.display_name,
        account_id: account.account_id.as_deref(),
        email: account.email.as_deref(),
    };
    let outcome = match switch::write(&request) {
        Ok(outcome) => outcome,
        Err(error) => return Err(roll_back(&snapshot, error)),
    };

    // 3. Read the client back: the disk decides, not the writer.
    let live_display_name = match switch::live(&agent) {
        Ok(live) if serves(&live, &tokens, &account) => live.display_name,
        Ok(live) => {
            let error = AccountError::Client(format!(
                "{} did not start serving this account (the client shows {:?})",
                outcome.target, live.identity
            ));
            return Err(roll_back(&snapshot, error));
        }
        Err(error) => return Err(roll_back(&snapshot, error)),
    };

    // 4. Only a verified switch moves the row.
    let updated = store::update(id, |account| {
        account.last_used_at = Some(now_secs());
        Ok(())
    })?;
    // 5. 客户端进程不动：切号只写凭据。客户端要重启才读到新会话时，由用户自己
    //    决定什么时候重启（D-121）；要不要给「重启客户端」的入口，由 `activate`
    //    在切号成功后另看一眼进程表（D-131），切号事务自己不探测。
    Ok(ActivateOutcome {
        account: view_for_with(&updated, Some(updated.id.as_str()), live_display_name.as_deref()),
        previous,
        target: outcome.target,
        client_restart: None,
    })
}

/// Forget one account (the client is left as it is).
pub fn remove(id: &str) -> AccountResult<()> {
    store::remove(id)
}

/// Add an account from a pasted token or credential JSON.
pub fn add_from_token(agent: &str, payload: &str) -> AccountResult<AccountView> {
    add_from_token_with(agent, payload, crate::usage::read)
}

/// Add a pasted credential with an injectable quota read.
pub(crate) fn add_from_token_with(
    agent: &str,
    payload: &str,
    read_usage: UsageRead,
) -> AccountResult<AccountView> {
    let agent = Agent::from_id(agent)?;
    let imported = crate::token_import::parse(agent.id(), payload)?;
    store_new(agent.id(), imported, read_usage)
}

/// Add an account from the machine's own client credential.
pub fn add_from_local(agent: &str) -> AccountResult<AccountView> {
    add_from_local_with(agent, crate::usage::read)
}

/// Import the machine's credential with an injectable quota read.
pub(crate) fn add_from_local_with(
    agent: &str,
    read_usage: UsageRead,
) -> AccountResult<AccountView> {
    let agent = Agent::from_id(agent)?;
    let local = switch::read(agent.id())?;
    store_new(
        agent.id(),
        ImportedToken {
            tokens: local.tokens,
            credential_kind: local.credential_kind,
            identity: local.identity,
            provider_state: local.provider_state,
        },
        read_usage,
    )
}

/// Finish a pending login and store the account; an existing row for the same
/// agent + identity is replaced in place.
pub fn finish_login(login_id: &str) -> AccountResult<AccountView> {
    let outcome = crate::oauth::complete(login_id)?;
    let agent = Agent::from_id(&outcome.agent)?;
    let mut account = Account::from_login(
        agent.id(),
        &outcome.identity,
        &outcome.tokens,
        outcome.provider_state.as_ref(),
        now_secs(),
    )?;
    // The first reading is a courtesy at login: one that cannot be read is
    // fetched again on the account's next refresh.
    if let Err(error) = verify_usage(&mut account, crate::usage::read) {
        tracing::debug!(target: "accounts", agent = agent.id(), error = %error, "the first usage reading after a login was not read");
    }
    let stored = store::upsert_replacing_identity(account)?;
    Ok(view_for(&stored))
}

// ---------------------------------------------------------------------------
// Internals
// ---------------------------------------------------------------------------

/// Store a credential that was read, not logged in: a paste, the machine's own
/// client file, or a row of a credential pool ([`crate::pool`]). The quota is
/// read once first, so a token the provider already rejects is never stored.
pub(crate) fn store_new(
    agent: &str,
    imported: ImportedToken,
    read_usage: UsageRead,
) -> AccountResult<AccountView> {
    let mut account = Account::from_credential(
        agent,
        &imported.identity,
        &imported.tokens,
        imported.provider_state.as_ref(),
        imported.credential_kind,
        now_secs(),
    )?;
    verify_usage(&mut account, read_usage)?;
    let stored = store::upsert_replacing_identity(account)?;
    Ok(view_for(&stored))
}

/// Read the quota once, so a token the provider already rejects is not stored
/// at all. A transient failure still stores the credential: the token may be
/// fine and the endpoint busy.
fn verify_usage(account: &mut Account, read_usage: UsageRead) -> AccountResult<()> {
    let credentials = Credentials {
        tokens: account.tokens()?,
        credential_kind: account.credential_kind,
        account_id: account.account_id.clone(),
        provider_state: account.provider_state()?,
        needs_identity: needs_profile_identity(account),
        // A credential being checked is dated by this read alone.
        subscription_expires_at: None,
    };
    let token_identity = identity_from_tokens(&credentials.tokens);
    match read_usage(&account.agent, &credentials) {
        Ok(outcome) => {
            account.set_tokens(&outcome.tokens)?;
            if outcome.provider_state.is_some() {
                account.set_provider_state(outcome.provider_state.as_ref())?;
            }
            if let Some(identity) = outcome.identity.as_ref() {
                apply_discovered_identity(account, identity);
            }
            apply_discovered_identity(account, &identity_from_tokens(&outcome.tokens));
            account.usage = Some(outcome.snapshot);
            account.requires_reauth = false;
            Ok(())
        }
        Err(error) => {
            let learned = error.learned_state().cloned();
            let action = error.action().cloned();
            // An unreadable answer, or a step the user has to take first, is
            // durable, so the reason is kept on the row and the card can say
            // why the quota is missing. Transient and unwired agents stay
            // quiet: the next refresh retries them. What a failed read learned
            // on the way is not a kind of failure: classify what it wrapped.
            let diagnostic = matches!(
                error.cause(),
                UsageError::Unreadable(_) | UsageError::ActionRequired { .. }
            );
            let classified = AccountError::from(error);
            if let AccountError::AuthRequired(message) = classified {
                return Err(AccountError::AuthRequired(message));
            }
            if let Some(state) = learned {
                account.set_provider_state(Some(&state))?;
            }
            apply_discovered_identity(account, &token_identity);
            tracing::warn!(
                target: "accounts",
                agent = %account.agent,
                error = %classified,
                "quota read failed; storing the credential without a snapshot"
            );
            if diagnostic {
                account.usage = Some(crate::usage::UsageSnapshot {
                    fetched_at: now_secs(),
                    error: Some(classified.to_string()),
                    action,
                    ..Default::default()
                });
            }
            account.requires_reauth = false;
            Ok(())
        }
    }
}

/// Antigravity 这次没带回档位时，留下账号上一次确认的套餐。
fn retain_antigravity_plan(
    agent: &str,
    mut snapshot: crate::usage::UsageSnapshot,
    previous: Option<&crate::usage::UsageSnapshot>,
) -> crate::usage::UsageSnapshot {
    if agent == Agent::Antigravity.id() {
        snapshot.plan = crate::usage::fetch::antigravity::confirmed_plan(
            snapshot.plan.take(),
            previous.and_then(|snap| snap.plan.as_deref()),
        );
    }
    snapshot
}

pub(crate) fn mark_requires_reauth(id: &str) -> AccountResult<()> {
    store::update(id, |account| {
        account.requires_reauth = true;
        Ok(())
    })
    .map(|_| ())
}

/// Whether a client read-back is the account that was just written: the token
/// fingerprint first (a switch wrote that exact access token), then identity.
pub(crate) fn serves(live: &switch::LiveCredential, tokens: &TokenSet, account: &Account) -> bool {
    if live.access_fingerprint.as_deref() == Some(crate::identity::fingerprint(&tokens.access_token).as_str()) {
        return true;
    }
    let identity = live.identity.as_deref();
    crate::identity::same_identity(identity, account.account_id.as_deref())
        || crate::identity::same_identity(identity, account.email.as_deref())
}

/// Put the client's previous credential back and keep the original failure as
/// the one the user sees (an addendum is appended when the rollback also fails).
pub(crate) fn roll_back(snapshot: &ClientSnapshot, cause: AccountError) -> AccountError {
    match switch::restore(snapshot) {
        Ok(()) => cause,
        Err(rollback) => {
            tracing::error!(
                target: "accounts",
                cause = %cause,
                error = %rollback,
                "putting the client's previous credential back failed"
            );
            AccountError::Client(format!("{cause}; the previous credential could not be restored either: {rollback}"))
        }
    }
}

/// The account the agent's client is serving, read from the client itself.
fn live_for(agent: &str) -> Option<AgentLive> {
    reconcile::live_for_agent(agent)
}

fn live_account_id(agent: &str) -> Option<String> {
    live_for(agent).and_then(|live| live.account_id)
}

fn needs_profile_identity(account: &Account) -> bool {
    let name = account.display_name.trim();
    let email = account.email.as_deref().unwrap_or("").trim();
    (account.agent == Agent::Antigravity.id()
        || account.agent == Agent::Cursor.id()
        || account.agent == Agent::QoderCn.id()
        || account.agent == Agent::Opencode.id()
        || account.agent == Agent::Deepseek.id())
        && (email.is_empty()
            || name.is_empty()
            || name.eq_ignore_ascii_case(&account.agent)
            || name.eq_ignore_ascii_case(email))
}

fn identity_from_tokens(tokens: &TokenSet) -> crate::oauth::Identity {
    let claim = |key| {
        tokens
            .id_token
            .as_deref()
            .and_then(|token| crate::identity::jwt_claim(token, key))
            .or_else(|| crate::identity::jwt_claim(&tokens.access_token, key))
    };
    crate::oauth::Identity {
        display_name: claim("name").or_else(|| claim("preferred_username")),
        email: claim("email"),
        ..crate::oauth::Identity::default()
    }
}

fn apply_discovered_identity(account: &mut Account, identity: &crate::oauth::Identity) {
    let current = account.display_name.trim();
    let is_placeholder = current.is_empty()
        || current.eq_ignore_ascii_case(&account.agent)
        || account
            .email
            .as_deref()
            .is_some_and(|email| current.eq_ignore_ascii_case(email.trim()))
        || identity
            .email
            .as_deref()
            .is_some_and(|email| current.eq_ignore_ascii_case(email.trim()));
    if is_placeholder {
        let candidate = identity
            .display_name
            .as_deref()
            .or(identity.email.as_deref())
            .map(str::trim)
            .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case(&account.agent));
        if let Some(name) = candidate {
            account.display_name = name.to_string();
        }
    }
    if account
        .email
        .as_deref()
        .is_none_or(|email| email.trim().is_empty())
        && let Some(email) = identity
            .email
            .as_deref()
            .map(str::trim)
            .filter(|email| !email.is_empty())
    {
        account.email = Some(email.to_string());
    }
    if account.account_id.is_none()
        && let Some(account_id) = identity
            .account_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
    {
        account.account_id = Some(account_id.to_string());
    }
}

fn public_account_id(account_id: Option<&str>) -> Option<String> {
    let raw = account_id?.trim();
    if raw.is_empty() {
        return None;
    }
    Some(raw.to_string())
}

fn effective_display_name(
    agent: &str,
    stored_name: &str,
    email: Option<&str>,
    is_active: bool,
    live_name: Option<&str>,
) -> String {
    let trimmed = stored_name.trim();
    if (trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case(agent)
        || email.is_some_and(|email| trimmed.eq_ignore_ascii_case(email.trim())))
        && is_active
        && let Some(name) = live_name
            .map(str::trim)
            .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case(agent))
    {
        return name.to_string();
    }
    stored_name.to_string()
}

fn clean_usage(
    agent: &str,
    usage: Option<crate::usage::UsageSnapshot>,
) -> Option<crate::usage::UsageSnapshot> {
    let mut usage = usage?;
    if agent == Agent::Grok.id() {
        usage.windows.retain(|window| window.key != "month");
    }
    Some(usage)
}

pub(crate) fn view_for(account: &Account) -> AccountView {
    let live = live_for(&account.agent);
    view_for_with(
        account,
        live.as_ref().and_then(|item| item.account_id.as_deref()),
        live.as_ref().and_then(|item| item.display_name.as_deref()),
    )
}

fn view_for_with(
    account: &Account,
    active: Option<&str>,
    live_display_name: Option<&str>,
) -> AccountView {
    let is_active = active == Some(account.id.as_str());
    AccountView {
        id: account.id.clone(),
        agent: account.agent.clone(),
        display_name: effective_display_name(
            &account.agent,
            &account.display_name,
            account.email.as_deref(),
            is_active,
            live_display_name,
        ),
        email: account.email.clone(),
        account_id: public_account_id(account.account_id.as_deref()),
        plan: account
            .plan
            .clone()
            .or_else(|| account.usage.as_ref().and_then(|usage| usage.plan.clone())),
        created_at: account.created_at,
        last_used_at: account.last_used_at,
        requires_reauth: account.requires_reauth,
        is_active,
        usage: clean_usage(&account.agent, account.usage.clone()),
        auto_check_in: account.auto_check_in,
        check_in: account.check_in.clone(),
        supports_check_in: supports_check_in(&account.agent),
        supports_switch: supports_switch(&account.agent),
        supports_reset_card: supports_reset_card(&account.agent),
        credential_kind: account.credential_kind,
    }
}

/// 借官方客户端自己那套会话的几处（Cursor 的修好、ZCode 的回读）。
#[path = "service_sessions.rs"]
mod sessions;

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;

#[cfg(test)]
#[path = "service_zcode_tests.rs"]
mod zcode_heal_tests;

#[cfg(test)]
#[path = "service_subscription_tests.rs"]
mod subscription_end_tests;

fn view_from_entry(entry: &IndexEntry, lives: &[AgentLive]) -> AccountView {
    let live = lives.iter().find(|live| live.agent == entry.agent);
    let active = live.and_then(|live| live.account_id.as_deref());
    let is_active = active == Some(entry.id.as_str());
    AccountView {
        id: entry.id.clone(),
        agent: entry.agent.clone(),
        display_name: effective_display_name(
            &entry.agent,
            &entry.display_name,
            entry.email.as_deref(),
            is_active,
            live.and_then(|live| live.display_name.as_deref()),
        ),
        email: entry.email.clone(),
        account_id: public_account_id(entry.account_id.as_deref()),
        plan: entry
            .plan
            .clone()
            .or_else(|| entry.usage.as_ref().and_then(|usage| usage.plan.clone())),
        created_at: entry.created_at,
        last_used_at: entry.last_used_at,
        requires_reauth: entry.requires_reauth,
        is_active,
        usage: clean_usage(&entry.agent, entry.usage.clone()),
        auto_check_in: entry.auto_check_in,
        check_in: entry.check_in.clone(),
        supports_check_in: supports_check_in(&entry.agent),
        supports_switch: supports_switch(&entry.agent),
        supports_reset_card: supports_reset_card(&entry.agent),
        credential_kind: entry.credential_kind,
    }
}

fn supports_check_in(agent: &str) -> bool {
    Agent::from_id(agent).is_ok_and(|agent| agent.supports_check_in())
}

fn supports_reset_card(agent: &str) -> bool {
    Agent::from_id(agent).is_ok_and(|agent| agent.supports_reset_card())
}

fn supports_switch(agent: &str) -> bool {
    Agent::from_id(agent).is_ok_and(|agent| agent.supports_switch())
}
