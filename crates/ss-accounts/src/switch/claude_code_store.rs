//! What Claude Code keeps in a config directory of SkillStar's making, and how
//! the sign-in comes back out of it.
//!
//! The browser login is the CLI's own `claude auth login`, run in a config
//! directory SkillStar makes for it (see `oauth::agents::claude_code_login`).
//! Where the CLI then keeps the sign-in it just made is its own business: on a
//! Mac a Keychain item named after that directory, everywhere else the
//! credentials file beside it. Either holds the same credentials document
//! [`super::claude_code`] reads, so the same parser reads them.
//!
//! The item's name is the CLI's rule (read off 2.1.337): with
//! `CLAUDE_CONFIG_DIR` set, the service is `Claude Code-credentials-<8 hex>`,
//! the first eight hex digits of SHA-256 over the directory spelled exactly as
//! the variable gave it, under the login name the CLI goes by (`$USER`). It is
//! only ever computed for a directory SkillStar made itself, so the user's own
//! `Claude Code-credentials` item is never named here: not read, not deleted.

use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::antigravity_credential::CommandRunner;
use super::LocalCredential;
use crate::error::{AccountError, AccountResult};

/// The service the user's own sign-in lives under, and the stem of the item
/// that belongs to a config directory SkillStar made.
const SERVICE_STEM: &str = "Claude Code-credentials";
/// The account the CLI keeps the sign-in under when the login name is not one
/// it will use.
const FALLBACK_ACCOUNT: &str = "claude-code-user";
/// macOS 上跑 Keychain 命令的可执行文件。
const SECURITY_PROGRAM: &str = "/usr/bin/security";
/// `security` reports "no such item" with this exit code.
const NOT_FOUND: i32 = 44;
/// The file the CLI keeps the sign-in in where there is no Keychain.
pub(crate) const CREDENTIALS_FILE: &str = ".credentials.json";
/// A sign-in split over more than one item is sealed (AES-GCM) in the extra
/// ones; a login SkillStar made never needs that, and cannot be read across.
const SPILLED_OVER: &str = "Claude Code 把这次登录拆进了多个钥匙串条目，SkillStar 读不出其中密封的部分";

/// The Keychain accounts the CLI may have written under: the login name when
/// it is one the CLI will use, and its own fallback besides, which is where it
/// writes when it cannot use the name.
pub(crate) fn keychain_accounts(user: Option<&str>) -> Vec<String> {
    let named = user.filter(|name| usable_account(name));
    let mut accounts: Vec<String> = named.map(str::to_string).into_iter().collect();
    if named != Some(FALLBACK_ACCOUNT) {
        accounts.push(FALLBACK_ACCOUNT.to_string());
    }
    accounts
}

/// The CLI uses a login name made of letters, digits, dot, underscore and
/// hyphen, and falls back on its own for any other.
fn usable_account(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'))
}

/// The service of the Keychain item for the sign-in the CLI keeps in a config
/// directory spelled `told`, exactly as `CLAUDE_CONFIG_DIR` gave it to the CLI.
pub(crate) fn keychain_service(told: &str) -> String {
    let digest = Sha256::digest(told.as_bytes());
    let suffix: String = digest
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{SERVICE_STEM}-{suffix}")
}

/// Every item that belongs to that sign-in: the item itself, and the two a
/// credential set too large for one item spills into.
fn services(told: &str) -> [String; 3] {
    let service = keychain_service(told);
    [
        service.clone(),
        format!("{service}-overflow-a"),
        format!("{service}-overflow-b"),
    ]
}

/// The credentials document inside a Keychain item. The CLI writes the item as
/// hex (`security … -X`), which `security` hands back as the text it encodes;
/// one written some other way may still come back as hex, so both are read.
pub(crate) fn decode_item(raw: &str) -> AccountResult<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return Ok(trimmed.to_string());
    }
    let decoded = unhex(trimmed).ok_or_else(|| {
        AccountError::Client("Claude Code 存进钥匙串的登录不是可读的凭据".to_string())
    })?;
    String::from_utf8(decoded).map_err(|_| {
        AccountError::Client("Claude Code 存进钥匙串的登录不是有效 UTF-8".to_string())
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// The sign-in the CLI kept for one login: the Keychain item first, where the
/// CLI looks first on a Mac (`accounts` names the ones it may have written
/// under; none elsewhere), then the credentials file beside it. `None` when
/// neither holds a sign-in. An item that is there but emptied counts as
/// found: the CLI reads no file beside it, so neither does this.
pub(crate) fn read_login(
    runner: &dyn CommandRunner,
    told: &str,
    accounts: &[String],
) -> AccountResult<Option<LocalCredential>> {
    if !accounts.is_empty() {
        let service = keychain_service(told);
        for account in accounts {
            let Some(raw) = find_item(runner, &service, account)? else {
                continue;
            };
            let document = decode_item(&raw)?;
            let root: Value = serde_json::from_str(&document).map_err(|_| {
                AccountError::Client("Claude Code 存进钥匙串的登录不是合法 JSON".to_string())
            })?;
            if root.get("keychainOverflow").is_some() {
                return Err(AccountError::Client(SPILLED_OVER.to_string()));
            }
            return Ok(super::claude_code::credential_in(
                &root,
                &format!("Claude Code Keychain {account}"),
            ));
        }
    }
    let path = Path::new(told).join(CREDENTIALS_FILE);
    let Some(root) = super::read_json_file(&path)? else {
        return Ok(None);
    };
    Ok(super::claude_code::credential_in(
        &root,
        &path.display().to_string(),
    ))
}

/// Take the sign-in back out of the Keychain, so the copy SkillStar stored is
/// the only one. The directory itself is the caller's to remove. An item that
/// is already gone counts as removed; another refusal is reported once every
/// item has been tried.
pub(crate) fn forget_login(
    runner: &dyn CommandRunner,
    told: &str,
    accounts: &[String],
) -> AccountResult<()> {
    let mut refusal = None;
    for service in services(told) {
        for account in accounts {
            if let Err(error) = delete_item(runner, &service, account) {
                refusal.get_or_insert(error);
            }
        }
    }
    match refusal {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn find_item(
    runner: &dyn CommandRunner,
    service: &str,
    account: &str,
) -> AccountResult<Option<String>> {
    let output = runner
        .run(
            SECURITY_PROGRAM,
            &[
                "find-generic-password",
                "-a",
                account,
                "-s",
                service,
                "-w",
            ],
        )
        .map_err(|error| {
            AccountError::Client(format!("执行 macOS Keychain 读取失败: {error}"))
        })?;
    if output.status.success() {
        let raw = String::from_utf8(output.stdout).map_err(|_| {
            AccountError::Client("Claude Code 的钥匙串条目不是有效 UTF-8".to_string())
        })?;
        return Ok(Some(raw));
    }
    if output.status.code() == Some(NOT_FOUND) {
        return Ok(None);
    }
    Err(AccountError::Client(format!(
        "读取 Claude Code 登录的钥匙串条目失败: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

fn delete_item(runner: &dyn CommandRunner, service: &str, account: &str) -> AccountResult<()> {
    let output = runner
        .run(
            SECURITY_PROGRAM,
            &["delete-generic-password", "-a", account, "-s", service],
        )
        .map_err(|error| {
            AccountError::Client(format!("执行 macOS Keychain 删除失败: {error}"))
        })?;
    if output.status.success() || output.status.code() == Some(NOT_FOUND) {
        return Ok(());
    }
    Err(AccountError::Client(format!(
        "删除 Claude Code 登录的钥匙串条目失败: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

#[cfg(test)]
#[path = "claude_code_store_tests.rs"]
mod claude_code_store_tests;
