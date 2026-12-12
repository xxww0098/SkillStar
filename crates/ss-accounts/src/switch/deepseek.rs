//! DeepSeek Harness（官方客户端）的登录：`~/.dsh/.credentials.yaml`（`DSH_HOME` 可覆盖）里
//! 的一条记录。
//!
//! 文件的形状、只改那一条记录的改法与写前核对在 [`deepseek_store`]；锁与落盘照官方客户端
//! 的约定，在 [`deepseek_lock`]。这里只把它们接成切号要的四个入口。
//!
//! 这份文件里只有令牌，没有身份：导入进来的账号一开始没有名字与邮箱，读额度时问平台补上
//! （`usage::fetch::deepseek`）；「客户端在服务谁」靠令牌指纹对上。官方客户端监视着这份
//! 文件、防抖后重读，所以切号写完就生效，这一家不登记要重启的桌面客户端。

use std::path::{Path, PathBuf};

use super::deepseek_lock::{self, FileLock};
use super::deepseek_store;
use super::paths::{self, PathRoots};
use super::{ClientSnapshot, LocalCredential, SwitchOutcome, SwitchRequest, snapshot_file};
use crate::error::{AccountError, AccountResult};
use crate::oauth::agents::deepseek;
use crate::oauth::{Identity, TokenSet};

/// The file DeepSeek Harness reads its DeepSeek login from.
pub fn credential_path(roots: &PathRoots) -> PathBuf {
    paths::dsh_credentials_path(roots)
}

/// Write the DeepSeek login into DeepSeek Harness's credential file.
pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let path = credential_path(roots);
    let token = request.tokens.access_token.trim();
    if token.is_empty() {
        return Err(AccountError::Client(
            "这个账号没有 DeepSeek 令牌，写不进 DeepSeek Harness".to_string(),
        ));
    }
    deepseek_lock::ensure_private_dir(&path)?;
    // 读完、改完、写完都在官方客户端那把锁里：它同时也在写时，两边不会互相盖。
    let lock = FileLock::acquire(&path, deepseek_lock::LOCK_WAIT)?;
    let before = read_text(&path)?;
    let after = deepseek_store::render(before.as_deref(), token)
        .map_err(|reason| AccountError::Client(format!("{} 没有被改动：{reason}", path.display())))?;
    deepseek_lock::write_private(&path, after.as_bytes())?;
    drop(lock);

    // 回读：写不进去（或写进去的是别的令牌）必须让切换失败。
    let stored = read_text(&path)?
        .map(|text| deepseek_store::parse(&path, &text))
        .transpose()?
        .and_then(|document| deepseek_store::token_in(&document));
    if stored.as_deref() != Some(token) {
        return Err(AccountError::Client(format!(
            "{} 没留住这次写入的 DeepSeek 登录：读回来的不是同一枚令牌",
            path.display()
        )));
    }
    Ok(SwitchOutcome {
        agent: deepseek::AGENT_ID.to_string(),
        live: None,
        target: path.display().to_string(),
    })
}

/// Read the DeepSeek login DeepSeek Harness holds (this is how "add from this
/// machine" imports it).
pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>> {
    let path = credential_path(roots);
    let Some(text) = read_text(&path)? else {
        return Ok(None);
    };
    let document = deepseek_store::parse(&path, &text)?;
    let Some(token) = deepseek_store::token_in(&document) else {
        return Ok(None);
    };
    Ok(Some(LocalCredential {
        tokens: TokenSet {
            access_token: token,
            refresh_token: None,
            id_token: None,
            expires_at: None,
            token_type: "Bearer".to_string(),
        },
        credential_kind: crate::CredentialKind::OAuth,
        identity: Identity::default(),
        provider_state: None,
        source: path.display().to_string(),
    }))
}

/// 这份文件不写身份；哪天写了，稳定账号 id 优先，其次邮箱。
pub(crate) fn live_identity(identity: &Identity) -> Option<String> {
    identity
        .account_id
        .clone()
        .or_else(|| identity.email.clone())
}

/// Capture the credential file so a failed switch can put it back.
pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot> {
    snapshot_file(&credential_path(roots))
}

/// 这份文件的文本；文件还不存在时是 `None`。
fn read_text(path: &Path) -> AccountResult<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AccountError::Io(error)),
    }
}

#[cfg(test)]
#[path = "deepseek_tests.rs"]
mod deepseek_tests;
