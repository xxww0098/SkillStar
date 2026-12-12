//! 借官方客户端自己那套会话：这条记录手里的令牌坏了或被拒时，看客户端是不是还拿着同一个
//! 账号的另一套。只在这条记录已经不中用的时候才去看——绝不为了「可能更新」换掉手里这套。
//!
//! WorkBuddy 的那一处挂在注册表的刷新上（两边共用一套会话时刷新即轮换，见
//! `switch::workbuddy` 与 D-130），不在这里。

use super::{
    Account, Agent, Credentials, TokenSet, UsageError, UsageOutcome, UsageRead, now_secs, switch,
};

pub(super) fn heal_cursor_tokens_from_local(stored: &Account, tokens: &mut TokenSet) {
    if stored.agent != Agent::Cursor.id() {
        return;
    }
    if tokens
        .refresh_token
        .as_deref()
        .is_some_and(switch::cursor::is_safe_storage_ciphertext)
    {
        tokens.refresh_token = None;
    }
    let needs_heal = switch::cursor::is_safe_storage_ciphertext(&tokens.access_token)
        || (tokens.refresh_token.is_none()
            && tokens.needs_refresh(now_secs(), crate::oauth::refresh_skew_seconds(&stored.agent)));
    if !needs_heal {
        return;
    }
    let Ok(local) = switch::read(Agent::Cursor.id()) else {
        return;
    };
    let same_email = crate::identity::same_identity(
        local.identity.email.as_deref(),
        stored.email.as_deref(),
    );
    let same_account = crate::identity::same_identity(
        local.identity.account_id.as_deref(),
        stored.account_id.as_deref(),
    );
    if same_email || same_account {
        *tokens = local.tokens;
    }
}

/// ZCode 的业务令牌没有可走的刷新：上游一拒，这条记录原先只剩重新导入一条路。
///
/// 读失败是被拒、或只读回 JWT 那一半（`snapshot.error` 带着话）时，看官方客户端
/// 是不是还拿着同一个账号的另一套令牌；是就拿它再读一次。再读成功才替换 `read`
/// 并把那套会话交回去，读不回来保持原样——绝不为了"可能更新"换掉手里这套。
pub(super) fn reread_with_the_clients_zcode_session(
    agent: &str,
    stored: &Account,
    tokens: &TokenSet,
    credentials: &Credentials,
    read: &mut Result<UsageOutcome, UsageError>,
    read_usage: UsageRead,
) -> Option<switch::LocalCredential> {
    if agent != Agent::Zcode.id() {
        return None;
    }
    let rejected = match read {
        Err(error) => matches!(error, UsageError::AuthRequired(_)),
        Ok(outcome) => outcome.snapshot.error.is_some(),
    };
    if !rejected {
        return None;
    }
    let local = switch::zcode::local_replacement(
        stored.account_id.as_deref(),
        stored.email.as_deref(),
        tokens,
    )
    .ok()??;
    let retry = Credentials {
        tokens: local.tokens.clone(),
        credential_kind: credentials.credential_kind,
        account_id: credentials.account_id.clone(),
        provider_state: local.provider_state.clone(),
        needs_identity: credentials.needs_identity,
        // 同一个账号的另一套令牌：上一份快照的到期日照样算数。
        subscription_expires_at: credentials.subscription_expires_at,
    };
    match read_usage(agent, &retry) {
        Ok(outcome) => {
            *read = Ok(outcome);
            Some(local)
        }
        Err(_) => None,
    }
}
