//! 一次用户动作（签到、花一张重置卡）跑之前先把账号的令牌备好：临近过期就先换新。
//!
//! 换新串行在每家的 [`store::AgentRefreshLock`] 里，换到的新令牌当场落库——与额度读取的
//! 换新（`service::refresh_record_with`）同一个口径，两次动作不会轮换同一把 refresh token；
//! HTTP 一律在锁外。被拒的换新把账号标成需要重新登录。

use crate::error::{AccountError, AccountResult};
use crate::oauth::{OAuthError, RefreshOutcome, TokenSet};
use crate::record::Account;
use crate::store;

/// The OAuth refresh the actions use, as a function pointer so tests can stand
/// in for a provider that is rejecting or unavailable.
pub(crate) type Renew = fn(
    &str,
    &TokenSet,
    Option<&serde_json::Value>,
) -> Result<RefreshOutcome, OAuthError>;

/// The account's tokens, renewed first when they are close to expiring. The
/// renewal is serialized under the per-agent lock and persisted at once, the
/// way a quota read renews them, so two actions never rotate one refresh token.
pub(crate) fn renewed(id: &str, stored: &mut Account, renew: Renew) -> AccountResult<TokenSet> {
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
