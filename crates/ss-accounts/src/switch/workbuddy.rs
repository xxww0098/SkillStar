//! WorkBuddy（腾讯，国内版）客户端的登录文件：读它的信封，按它的形状写回去。
//!
//! 客户端把登录存在 `auth/workbuddy-desktop.info`（落点见 [`paths::workbuddy_auth_path`]）：
//! `{auth, account, accounts, allAccounts}`。`auth{accessToken, refreshToken, tokenType,
//! domain, lastRefreshTime, expiresAt, …}`；`account` 是当前账号的资料，`accounts` 是其中
//! 开了插件的那几个，`allAccounts` 是全部。`expiresAt` / `refreshExpiresAt` 是毫秒。
//! 形状按本机 WorkBuddy 5.12.3 的文件与它的源码核对（2026-12-06 / 07）。
//!
//! **凭据保护。**客户端开启凭据保护时，令牌、昵称、手机号、部门这些受保护字段存成
//! `$wbEncrypted` 信封，由它自己的主密钥加密。那把主密钥从用户自己装的客户端程序里读
//! （见 [`super::workbuddy_build`]）：读得到就开信封；读不到（没装、换了架构或混淆方式）
//! 读就如实报错，不交出半个登录——只把文件里明文写着的 uid 交给对账去给「当前」做记号
//! （[`sealed_identity`]）。
//!
//! **写回跟着客户端的规矩**（D-130）：
//!
//! * 要有账号资料。客户端自己登录后会向 `/v2/plugin/accounts` 取一份再存进文件；这里用
//!   读额度时顺手带回来的那一份（`provider_state.clientProfile`）。
//! * 受保护字段能封就封：读得到主密钥、并且这份文件现在就是它封的（或还没有文件）就写
//!   信封；读不到、或文件现在是明文，就写明文——客户端读到明文会自己封好再写回。
//! * 走客户端同一把写锁、同样原子地写，写完读回核对；换了登录要撤掉它的登出标记。
//!
//! **令牌各用各的，共用的一套才联动**（D-130）。这一家的 refresh token 刷新即轮换：两边
//! 拿着同一套会话时，谁刷新了，另一边手里的就作废。所以 SkillStar 刷新之后，客户端文件里
//! 若正是被换掉的那把，就把新令牌交还给它（[`hand_back`]，挂在注册表的刷新上）；记录自己
//! 的刷新被拒、而客户端在服务同一个账号时，拿它文件里的那一套顶上
//! （[`tokens_after_a_rejection`]）。其余时候两边互不打扰：记录自己的令牌能用，就绝不去动
//! 客户端的会话。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::paths::{self, PathRoots};
use super::workbuddy_build::AtRestKey;
use super::workbuddy_store::{self, EnvelopeError};
use super::{ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest};
use crate::error::{AccountError, AccountResult};
use crate::oauth::agents::workbuddy::{self, WorkbuddyState};
use crate::oauth::error::OAuthResult;
use crate::oauth::{Identity, TokenSet};
use crate::record::Account;
use crate::service::OAuthRefresh;

pub(crate) use super::workbuddy_store::is_sealed;

/// The file the WorkBuddy client reads its login from.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::workbuddy_auth_path(roots)
}

/// Write the WorkBuddy login.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    // 读不到主密钥不在这里报错：客户端认明文，写明文它自己会封好。
    let key = match workbuddy_store::at_rest_key(roots) {
        Ok(key) => key,
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "WorkBuddy's at-rest key is unreadable; the login is written in plaintext and the client seals it"
            );
            None
        }
    };
    write_with_key(roots, request, key.as_deref())
}

/// [`write`]，主密钥由调用方给（测试沙箱里没有客户端可读）。
pub(crate) fn write_with_key(
    roots: &PathRoots,
    request: &SwitchRequest<'_>,
    key: Option<&AtRestKey>,
) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    // 先把要写的那一份拼完整：资料不齐在这里就拒，文件一个字节都不动。
    let login = session_document(request, now_ms())?;
    with_login_file(&path, |existing| {
        // 封不封跟着客户端现在那一份走：它现在是明文就写明文，还没有文件才封上。
        let key = key.filter(|key| {
            existing
                .as_ref()
                .is_none_or(|document| workbuddy_store::sealed_with(document, key))
        });
        let mut document = login.document.clone();
        if let Some(key) = key {
            workbuddy_store::protect(&mut document, key).map_err(sealing)?;
        }
        let body = serde_json::to_vec_pretty(&document)?;
        write_and_check(&path, &body, &login.access_token, Some(&login.refresh_token), || {
            tokens_in(&path, key)
        })?;
        // 登出标记是客户端自己登出时留下的：换了登录就得撤掉，否则它不认这份登录。
        remove_marker(&path)?;
        Ok(SwitchOutcome {
            agent: request.agent.to_string(),
            live: live_identity(&login.identity),
            target: path.display().to_string(),
        })
    })
}

/// 注册表里的 WorkBuddy 刷新：换到新令牌之后，客户端若正拿着刚被换掉的那套会话，把新
/// 令牌交给它（[`hand_back`]）。这一家的 refresh token 刷新即轮换，不交还的话客户端下一次
/// 刷新就会被拒。每一条刷新 WorkBuddy 令牌的路径都从这里过。
pub(crate) fn refresh(
    tokens: &TokenSet,
    provider_state: Option<&Value>,
) -> OAuthResult<TokenSet> {
    refresh_handing_back(tokens, provider_state, workbuddy::refresh, hand_back)
}

/// [`refresh`] 的两步，分开来写：先向上游换新令牌，换到了就把「用哪把换的、换到了什么」
/// 交给 `hand_back`。上游没换到、或手里本来就没有 refresh token（无从轮换），不交。
fn refresh_handing_back(
    tokens: &TokenSet,
    provider_state: Option<&Value>,
    provider: impl FnOnce(&TokenSet, Option<&Value>) -> OAuthResult<TokenSet>,
    hand_back: impl FnOnce(&PathRoots, &str, &TokenSet),
) -> OAuthResult<TokenSet> {
    let fresh = provider(tokens, provider_state)?;
    if let Some(consumed) = tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        hand_back(&PathRoots::from_env(), consumed, &fresh);
    }
    Ok(fresh)
}

/// SkillStar 刚用 `consumed` 这把 refresh token 换到 `fresh`。客户端的登录文件里若也是这把，
/// 它那套会话已经随之作废：把新令牌写进它的文件。客户端拿着别的会话时什么都不写。
///
/// 尽力而为：交不上只记一笔——新令牌在 SkillStar 这边已经生效，客户端下一次刷新会被拒、
/// 要重新登录。
pub(crate) fn hand_back(roots: &PathRoots, consumed: &str, fresh: &TokenSet) {
    let key = workbuddy_store::at_rest_key(roots).ok().flatten();
    match hand_back_with_key(roots, consumed, fresh, key.as_deref()) {
        Ok(true) => tracing::debug!(
            target: "accounts",
            "WorkBuddy was handed the tokens SkillStar just refreshed"
        ),
        Ok(false) => {}
        Err(error) => tracing::warn!(
            target: "accounts",
            error = %error,
            path = %credential_path(roots).display(),
            "WorkBuddy keeps a refresh token SkillStar just rotated; it will have to sign in again"
        ),
    }
}

/// [`hand_back`]，主密钥由调用方给（测试沙箱里没有客户端可读）。
pub(crate) fn hand_back_with_key(
    roots: &PathRoots,
    consumed: &str,
    fresh: &TokenSet,
    key: Option<&AtRestKey>,
) -> AccountResult<bool> {
    let path = credential_path(roots);
    with_login_file(&path, |existing| {
        let Some(mut document) = existing else {
            return Ok(false);
        };
        let holds = tokens_in(&path, key)?
            .and_then(|stored| stored.refresh_token)
            .is_some_and(|stored| stored.trim() == consumed.trim());
        if !holds {
            return Ok(false);
        }
        // 原来是信封的还写信封；原来是明文、或读不到主密钥的写明文。
        let sealing = key.filter(|key| workbuddy_store::sealed_with(&document, key));
        put_tokens(&mut document, sealing, fresh, now_ms())?;
        let body = serde_json::to_vec_pretty(&document)?;
        write_and_check(
            &path,
            &body,
            &fresh.access_token,
            fresh.refresh_token.as_deref(),
            || tokens_in(&path, sealing),
        )?;
        Ok(true)
    })
}

/// 这条记录的刷新被拒了。客户端在服务同一个账号时，它文件里的那一套可能还是好的——两
/// 边共用过一套会话，客户端先刷新了，这边手里的已经作废。能用就直接用它那一套，要刷新
/// 就刷它那一把（刷完由 [`refresh`] 交还给客户端）。
///
/// 只有读得到、并且和被拒的那一套不同才算数。回 `None` 是没有可顶替的；`Some(Err)` 是
/// 顶替的那一套也刷新不了。
pub(crate) fn tokens_after_a_rejection(
    stored: &Account,
    rejected: &TokenSet,
    refresh_tokens: OAuthRefresh,
    now: i64,
    skew: i64,
) -> Option<AccountResult<TokenSet>> {
    if stored.agent != workbuddy::AGENT_ID {
        return None;
    }
    let local = read(&PathRoots::from_env()).ok()??;
    let same_account = crate::identity::same_identity(
        local.identity.account_id.as_deref(),
        stored.account_id.as_deref(),
    );
    if !same_account || local.tokens == *rejected {
        return None;
    }
    if !local.tokens.needs_refresh(now, skew) {
        return Some(Ok(local.tokens));
    }
    let state = stored.provider_state().ok().flatten();
    Some(
        refresh_tokens(workbuddy::AGENT_ID, &local.tokens, state.as_ref())
            .map(|outcome| outcome.tokens)
            .map_err(AccountError::from),
    )
}

/// Read the WorkBuddy login (this is how "add from this machine" works).
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    read_with_key(roots, None)
}

/// [`read`]，主密钥由调用方给（测试沙箱里没有客户端可读）；没给就去用户装的客户端里读。
pub(crate) fn read_with_key(
    roots: &PathRoots,
    key: Option<&AtRestKey>,
) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    let Some(mut document) = super::read_json_file(&path)? else {
        return Ok(None);
    };
    let sealed = ["accessToken", "refreshToken"]
        .into_iter()
        .any(|field| is_sealed(&document["auth"][field]));
    if sealed {
        let derived;
        let key: &AtRestKey = match key {
            Some(key) => key,
            None => {
                derived = opening_key(roots, &path)?;
                &derived
            }
        };
        workbuddy_store::unprotect(&mut document, key).map_err(sealing)?;
    }
    local_credential(document, &path)
}

/// 粘贴进来的客户端文件（`token_import`）：WorkBuddy 开着凭据保护时，里面受保护的字段是
/// 信封。用本机客户端的主密钥开；别的 agent、或文件本来就是明文，原样放过。
pub(crate) fn open_pasted(agent: &str, document: &mut Value) -> AccountResult<()> {
    if agent != workbuddy::AGENT_ID || !workbuddy_store::carries_envelopes(document) {
        return Ok(());
    }
    let key = workbuddy_store::at_rest_key(&PathRoots::from_env()).ok().flatten();
    open_pasted_with(document, key.as_deref())
}

/// [`open_pasted`]，主密钥由调用方给（测试沙箱里没有客户端可读）。
pub(crate) fn open_pasted_with(document: &mut Value, key: Option<&AtRestKey>) -> AccountResult<()> {
    let Some(key) = key else {
        return Err(client(
            "粘贴的 WorkBuddy 凭据是客户端凭据保护的加密信封（$wbEncrypted），这台机器上读不出 \
             WorkBuddy 程序里的主密钥，解不开：请改用 OAuth 授权在浏览器里登录，或粘贴明文令牌"
                .to_string(),
        ));
    };
    workbuddy_store::unprotect(document, key).map_err(sealing)
}

/// 令牌封着、这次又解不开时，文件里明文写着的「在服务谁」：只有 uid，没有名字。对账拿它
/// 给「当前」做记号；导入不走这里（导入要完整的令牌）。
pub fn sealed_identity(roots: &PathRoots) -> Option<Identity> {
    let document = super::read_json_file(&credential_path(roots)).ok()??;
    let uid = document
        .get("account")
        .and_then(|account| account.get("uid"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|uid| !uid.is_empty())?;
    Some(Identity {
        account_id: Some(uid.to_string()),
        ..Identity::default()
    })
}

/// The client's previous login and logout marker, so a failed switch can put both back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    let path = credential_path(roots);
    let marker = workbuddy_store::logout_marker(&path);
    let marker_before = optional_bytes(&marker)?;
    let login_before = optional_bytes(&path)?;
    // 还原是反着来的：先放回登录文件，再放回标记。
    Ok(ClientSnapshot::Files {
        entries: vec![(marker, marker_before), (path, login_before)],
    })
}

/// The identity a live WorkBuddy client is serving: the account's uid.
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity
        .account_id
        .clone()
        .or_else(|| identity.email.clone())
}

// ---------------------------------------------------------------------------
// 要写的那一份
// ---------------------------------------------------------------------------

/// 一份拼好的登录：明文文档，加上回读核对要用的几样。
struct Login {
    document: Value,
    access_token: String,
    refresh_token: String,
    identity: Identity,
}

/// 照客户端自己登录后的存法拼一份登录文件。令牌来自账号记录，账号资料来自读额度时带
/// 回来的那一份；缺哪样都在这里拒，不碰文件。
fn session_document(request: &SwitchRequest<'_>, now_ms: i64) -> AccountResult<Login> {
    let name = || {
        let name = request.display_name.trim();
        if name.is_empty() {
            "这个账号".to_string()
        } else {
            name.to_string()
        }
    };
    fn non_empty(text: &str) -> Option<&str> {
        let text = text.trim();
        (!text.is_empty()).then_some(text)
    }
    let access_token = non_empty(&request.tokens.access_token).ok_or_else(|| {
        client(format!(
            "{} 没有 WorkBuddy 的 access token，切不了：在 SkillStar 里重新登录一次",
            name()
        ))
    })?;
    let refresh_token = request
        .tokens
        .refresh_token
        .as_deref()
        .and_then(non_empty)
        .ok_or_else(|| {
            client(format!(
                "{} 没有 WorkBuddy 的 refresh token；客户端的登录要两样令牌都有，切不了：\
                 在 SkillStar 里重新登录一次",
                name()
            ))
        })?;

    let state = WorkbuddyState::parse(request.provider_state);
    let uid = request
        .account_id
        .and_then(non_empty)
        .or_else(|| state.uid.as_deref().and_then(non_empty))
        .ok_or_else(|| {
            client(format!(
                "{} 还不知道自己在 WorkBuddy 的 uid，切不了：先刷新一次它的额度",
                name()
            ))
        })?;
    let (account, accounts) = account_entry(&state, uid).ok_or_else(|| {
        client(format!(
            "还没有 {} 在 WorkBuddy 能用的账号资料，切不了：先刷新一次它的额度",
            name()
        ))
    })?;
    let enabled: Vec<&Value> = accounts
        .iter()
        .filter(|item| item.get("pluginEnabled") == Some(&Value::Bool(true)))
        .collect();
    Ok(Login {
        access_token: access_token.to_string(),
        refresh_token: refresh_token.to_string(),
        identity: workbuddy::identity_of(account),
        document: json!({
            "auth": auth_object(request.tokens, &state, now_ms),
            "account": account,
            "accounts": enabled,
            "allAccounts": accounts,
        }),
    })
}

/// 手里的账号资料够不够写一份登录（[`profile_is_usable`]）；够就交出这个账号在清单里的
/// 那一项，和整张清单。
pub(crate) fn account_entry<'a>(
    state: &'a WorkbuddyState,
    uid: &str,
) -> Option<(&'a Value, &'a [Value])> {
    if !state.has_profile_for(Some(uid)) {
        return None;
    }
    let accounts = state.client_profile.as_ref()?.get("accounts")?.as_array()?;
    let account = accounts
        .iter()
        .find(|item| item.get("uid").and_then(Value::as_str) == Some(uid))?;
    // 客户端读文件时会对 type 做 trim()：不是字符串就存不进去。
    account.get("type").and_then(Value::as_str)?;
    Some((account, accounts))
}

/// 账号资料能不能照着写登录：是这个账号的，清单里有它这一项，这一项客户端读得了。读额度
/// 时只在这还不成立的时候才去问上游（`usage::fetch::workbuddy`）。
pub(crate) fn profile_is_usable(state: &WorkbuddyState, uid: Option<&str>) -> bool {
    uid.is_some_and(|uid| account_entry(state, uid).is_some())
}

/// `auth` 那一块：令牌、类型、域名、本次刷新时刻；知道到期时刻才写 `expiresAt`。
fn auth_object(tokens: &TokenSet, state: &WorkbuddyState, now_ms: i64) -> Value {
    Value::Object(auth_map(tokens, state, now_ms))
}

/// [`auth_object`] 的字段本身，给要往现成的对象里合并的调用方。
fn auth_map(tokens: &TokenSet, state: &WorkbuddyState, now_ms: i64) -> Map<String, Value> {
    let mut auth = Map::new();
    auth.insert(
        "accessToken".to_string(),
        Value::String(tokens.access_token.trim().to_string()),
    );
    if let Some(refresh) = tokens.refresh_token.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        auth.insert("refreshToken".to_string(), Value::String(refresh.to_string()));
    }
    let token_type = tokens.token_type.trim();
    auth.insert(
        "tokenType".to_string(),
        Value::String(if token_type.is_empty() {
            "Bearer".to_string()
        } else {
            token_type.to_string()
        }),
    );
    auth.insert(
        "domain".to_string(),
        Value::String(workbuddy::domain_of(state.domain.as_deref())),
    );
    auth.insert("lastRefreshTime".to_string(), json!(now_ms));
    if let Some(secs) = tokens.expires_at {
        auth.insert("expiresAt".to_string(), json!(secs * 1000));
    }
    auth
}

/// 往一份已有的文档里换令牌：原来是信封的字段还写信封，原来是明文（或读不到主密钥）
/// 的写明文。别的字段一个不动。
fn put_tokens(
    document: &mut Value,
    key: Option<&AtRestKey>,
    tokens: &TokenSet,
    now_ms: i64,
) -> AccountResult<()> {
    // 下标赋值只对对象成立：登录文件的根或 `auth` 块坏了就报写不进去，不 panic。
    if !document.is_object() {
        return Err(AccountError::Client(
            "the login file root is not a JSON object".to_string(),
        ));
    }
    if !document.get("auth").is_some_and(Value::is_object) {
        document["auth"] = json!({});
    }
    let fresh = auth_map(tokens, &WorkbuddyState::default(), now_ms);
    let Some(Value::Object(auth)) = document.get_mut("auth") else {
        return Err(AccountError::Client(
            "the login file `auth` block is not a JSON object".to_string(),
        ));
    };
    for field in ["accessToken", "refreshToken", "lastRefreshTime", "expiresAt"] {
        let Some(value) = fresh.get(field) else {
            continue;
        };
        let value = match (key, value.as_str()) {
            (Some(key), Some(text)) => workbuddy_store::seal(key, text).map_err(sealing)?,
            _ => value.clone(),
        };
        auth.insert(field.to_string(), value);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 读写与核对
// ---------------------------------------------------------------------------

/// 按客户端的写法换一次登录文件：建目录、持它的写锁、读现有那一份，再由 `action` 决定
/// 写什么。锁一直持到 `action` 回来。
fn with_login_file<T>(
    path: &Path,
    action: impl FnOnce(Option<Value>) -> AccountResult<T>,
) -> AccountResult<T> {
    let _lock = workbuddy_store::lock_login_file(path)
        .map_err(|error| AccountError::Client(error.to_string()))?;
    let existing = super::read_json_file(path)?;
    action(existing)
}

/// 读回文件里的令牌；信封用同一把主密钥开。
fn tokens_in(path: &Path, key: Option<&AtRestKey>) -> AccountResult<Option<TokenSet>> {
    let Some(mut document) = super::read_json_file(path)? else {
        return Ok(None);
    };
    if let Some(key) = key {
        workbuddy_store::unprotect(&mut document, key).map_err(sealing)?;
    }
    let Some(auth) = document.get("auth").filter(|auth| auth.is_object()) else {
        return Ok(None);
    };
    Ok(workbuddy::tokens_of(auth, crate::oauth::now_secs()))
}

/// 写进去，再读回来核对（怎么读由调用方给）：读回的必须就是这两样令牌，否则报「没有
/// 留住」——磁盘说了算，不是写的人说了算。调用方拿它当切换失败，照快照放回原样。
fn write_and_check(
    path: &Path,
    body: &[u8],
    access: &str,
    refresh: Option<&str>,
    read_back: impl FnOnce() -> AccountResult<Option<TokenSet>>,
) -> AccountResult<()> {
    super::write_restricted(path, body)?;
    let kept = read_back()?.is_some_and(|stored| same_tokens(&stored, access, refresh));
    if !kept {
        return Err(did_not_keep(path));
    }
    Ok(())
}

/// 文件里读回的就是这两样令牌（两头空白不算）。
fn same_tokens(stored: &TokenSet, access: &str, refresh: Option<&str>) -> bool {
    let same = |left: &str, right: &str| left.trim() == right.trim();
    same(&stored.access_token, access)
        && match (stored.refresh_token.as_deref(), refresh) {
            (Some(stored), Some(refresh)) => same(stored, refresh),
            (None, None) => true,
            _ => false,
        }
}

fn local_credential(document: Value, path: &Path) -> AccountResult<Option<LocalCredential>> {
    let Some(auth) = document.get("auth").filter(|auth| auth.is_object()) else {
        return Ok(None);
    };
    let Some(tokens) = workbuddy::tokens_of(auth, crate::oauth::now_secs()) else {
        return Ok(None);
    };
    if tokens.access_token.is_empty() {
        return Ok(None);
    }
    // 昵称与手机号在凭据保护下同样是信封：读不出就是没有，不连累令牌。
    let identity = workbuddy::identity_of(document.get("account").unwrap_or(&Value::Null));
    let state = WorkbuddyState {
        uid: identity.account_id.clone(),
        domain: workbuddy::domain_in(auth),
        client_profile: None,
    };
    Ok(Some(LocalCredential {
        credential_kind: crate::CredentialKind::OAuth,
        tokens,
        identity,
        provider_state: state.to_value(),
        source: path.display().to_string(),
    }))
}

/// 开这份文件要用的主密钥；拿不到就把原因说清楚。
fn opening_key(roots: &PathRoots, path: &Path) -> AccountResult<Arc<AtRestKey>> {
    let reason = match workbuddy_store::at_rest_key(roots) {
        Ok(Some(key)) => return Ok(key),
        Ok(None) => "本机没有装 WorkBuddy，或者这台机器读不出它程序里的主密钥".to_string(),
        Err(error) => error.to_string(),
    };
    Err(client(format!(
        "WorkBuddy 客户端开着凭据保护，{} 里的令牌是加密信封，这次解不开（{reason}）：\
         请在 WorkBuddy 里登录后用「OAuth 授权」添加这个账号，或粘贴令牌",
        path.display()
    )))
}

fn remove_marker(path: &Path) -> AccountResult<()> {
    let marker = workbuddy_store::logout_marker(path);
    match std::fs::remove_file(&marker) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AccountError::Io(error)),
    }
}

fn optional_bytes(path: &Path) -> AccountResult<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AccountError::Io(error)),
    }
}

fn did_not_keep(path: &Path) -> AccountError {
    client(format!(
        "{} 没有留住 WorkBuddy 的登录：读回来的不是这份令牌",
        path.display()
    ))
}

fn sealing(error: EnvelopeError) -> AccountError {
    client(error.to_string())
}

fn client(message: String) -> AccountError {
    AccountError::Client(message)
}

fn now_ms() -> i64 {
    crate::oauth::now_secs() * 1000
}

#[cfg(test)]
#[path = "workbuddy_tests.rs"]
mod workbuddy_tests;
