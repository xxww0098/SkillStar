//! 把第三方凭据池里已经登过的账号收进账号库（D-143）。
//!
//! 两家：CLIProxyAPI 的凭据目录（[`cli_proxy_api`]）与 sub2api 的账号导出
//! （[`sub2api`]）。各走各的正规通道——读那边的文件，不调它们的管理 API，也不碰
//! sub2api 的数据库。
//!
//! 三条规矩：
//!
//! 1. **只读、只拷贝**。那边的文件不写、不改名、不删；令牌按账号库既有的方式加密落盘。
//!    反方向不做：这里没有任何出口把账号库写成池子认的格式。
//! 2. **落到哪一家由池子自己的类型说了算**。对不上的不硬凑，数一数报给界面
//!    （[`PoolSkipped`]）。
//! 3. **与「粘贴令牌」同一条路**。导入走 [`crate::token_import::build`] →
//!    [`crate::service::store_new`]：落库前核验一次额度，上游已经拒了的不落库，同一 agent
//!    同一身份的旧行原地替换。
//!
//! 扫描与导入分两步，中间只有句柄（`key`）过界：扫描交出去的 [`PoolCandidate`] 不带
//! 令牌，导入按句柄把池子重新读一遍——拿到的是那一刻的最新令牌，而不是扫描时的旧拷贝。

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::credential::CredentialKind;
use crate::error::{AccountError, AccountResult};
use crate::service::UsageRead;
use crate::store::IndexEntry;
use crate::switch::{LiveCredential, PathRoots};
use crate::token_import::ImportedToken;
use crate::{AccountView, Agent, agents, identity, reconcile, service};

mod cli_proxy_api;
mod sub2api;

/// 一个凭据池。桥上以 [`PoolSource::as_str`] 的拼写过界。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PoolSource {
    /// CLIProxyAPI：读它 auth-dir 里的凭据文件。
    #[serde(rename = "cli-proxy-api")]
    CliProxyApi,
    /// sub2api：读它后台「导出账号数据」的 JSON。
    #[serde(rename = "sub2api")]
    Sub2Api,
}

impl PoolSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CliProxyApi => "cli-proxy-api",
            Self::Sub2Api => "sub2api",
        }
    }

    /// 认不出的拼写是 `None`，不落缺省。
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "cli-proxy-api" => Some(Self::CliProxyApi),
            "sub2api" => Some(Self::Sub2Api),
            _ => None,
        }
    }
}

/// 池子里的一条，令牌在内：只在 crate 里活着，不出去。
#[derive(Debug)]
pub(crate) struct PoolEntry {
    /// 句柄：导入时凭它在同一个池子里再找到这一条。不含令牌。
    pub(crate) key: String,
    /// 在池子里的位置，给清单与报错看：CPA 的文件名，sub2api 的账号名。
    pub(crate) origin: String,
    pub(crate) agent: Agent,
    pub(crate) imported: ImportedToken,
    /// 池子里写着的档位，只给清单显示；落库那一份照旧由额度读取说了算。
    pub(crate) plan: Option<String>,
}

/// 一次读取的结果：能导入的，和带不进来的。
#[derive(Debug, Default)]
pub(crate) struct PoolRead {
    pub(crate) entries: Vec<PoolEntry>,
    pub(crate) skipped: Vec<PoolSkipped>,
}

/// 清单里的一行。没有令牌、没有指纹：它能整个交给界面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolCandidate {
    /// 带回 [`import_pool`] 的句柄，只在这一份输入（同一个目录、同一份导出）下有意义。
    pub key: String,
    pub source: PoolSource,
    /// The ss-skills agent id (the account's agent field).
    pub agent: String,
    /// 邮箱，没有就是账号名；再没有就空着，由界面拿客户端名顶上。
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    pub credential_kind: CredentialKind,
    /// 账号库里已经有同一个登录了（判据同 [`reconcile`]：同一 agent 下账号 id 或邮箱对得上，
    /// 或者令牌的指纹相同）。已导入的默认不勾。
    pub already_imported: bool,
    /// 在池子里的位置：CPA 的文件名，sub2api 的账号名。
    pub origin: String,
}

/// 带不进来的一条：只数得清，不逐个列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolSkipped {
    pub origin: String,
    pub reason: PoolSkipReason,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PoolSkipReason {
    /// 池子里的这一家 SkillStar 没有对应的客户端：CPA 的 `gemini`、`kimi`。
    UnsupportedAgent,
    /// 客户端对得上，凭据的种类导不了：sub2api 的 `setup-token`、别家供应商的 API key。
    UnsupportedKind,
    /// 文件读不出来，或者里面没有令牌。
    Unreadable,
}

/// 扫描一个池子的结果。候选按 `Agent::supported()` 的顺序排，其次按名字。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolScan {
    pub source: PoolSource,
    pub candidates: Vec<PoolCandidate>,
    pub skipped: Vec<PoolSkipped>,
}

pub(crate) fn scan(
    roots: &PathRoots,
    source: PoolSource,
    input: &str,
    entries: &[IndexEntry],
) -> AccountResult<PoolScan> {
    let mut read = read_pool(roots, source, input)?;
    read.entries.sort_by_cached_key(|entry| {
        (
            agent_rank(entry.agent),
            label_of(&entry.imported).to_lowercase(),
            entry.origin.clone(),
        )
    });
    let mut by_agent: std::collections::HashMap<&str, Vec<IndexEntry>> =
        std::collections::HashMap::new();
    for entry in entries {
        by_agent
            .entry(entry.agent.as_str())
            .or_default()
            .push(entry.clone());
    }
    let candidates = read
        .entries
        .into_iter()
        .map(|entry| {
            let subset = by_agent
                .get(entry.agent.id())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            candidate_of(entry, source, subset)
        })
        .collect();
    Ok(PoolScan {
        source,
        candidates,
        skipped: read.skipped,
    })
}

pub(crate) fn import(
    roots: &PathRoots,
    source: PoolSource,
    input: &str,
    key: &str,
    read_usage: UsageRead,
) -> AccountResult<AccountView> {
    let entry = match source {
        PoolSource::CliProxyApi => cli_proxy_api::read_one(roots, input, key)?,
        PoolSource::Sub2Api => sub2api::read_one(roots, input, key)?,
    }
    .ok_or_else(|| {
        AccountError::Client(format!(
            "{} 里已经没有这一条了，请重新扫描",
            source.as_str()
        ))
    })?;
    service::store_new(entry.agent.id(), entry.imported, read_usage)
}

fn read_pool(roots: &PathRoots, source: PoolSource, input: &str) -> AccountResult<PoolRead> {
    match source {
        PoolSource::CliProxyApi => cli_proxy_api::read(roots, input),
        PoolSource::Sub2Api => sub2api::read(roots, input),
    }
}

fn candidate_of(entry: PoolEntry, source: PoolSource, entries: &[IndexEntry]) -> PoolCandidate {
    let imported = &entry.imported;
    let live = LiveCredential {
        identity: (agents::spec(entry.agent).switch.live_identity)(&imported.identity),
        display_name: imported.identity.display_name.clone(),
        access_fingerprint: Some(identity::fingerprint(&imported.tokens.access_token)),
        refresh_fingerprint: imported
            .tokens
            .refresh_token
            .as_deref()
            .map(identity::fingerprint),
        source: entry.origin.clone(),
    };
    PoolCandidate {
        already_imported: reconcile::match_live(entries, entry.agent.id(), &live).is_some(),
        key: entry.key,
        source,
        agent: entry.agent.id().to_string(),
        label: label_of(imported),
        plan: entry.plan,
        credential_kind: imported.credential_kind,
        origin: entry.origin,
    }
}

/// 清单上的名字：邮箱优先，其次账号名，再次上游的账号 id（卡片标题是同一个口径）。
fn label_of(imported: &ImportedToken) -> String {
    imported
        .identity
        .email
        .clone()
        .filter(|label| !label.trim().is_empty())
        .or_else(|| {
            imported
                .identity
                .display_name
                .clone()
                .filter(|label| !label.trim().is_empty())
        })
        .or_else(|| imported.identity.account_id.clone())
        .unwrap_or_default()
}

fn agent_rank(agent: Agent) -> usize {
    Agent::supported()
        .iter()
        .position(|supported| *supported == agent)
        .unwrap_or(usize::MAX)
}

/// 输入框里的 `~`：沙箱优先，然后主目录。
pub(crate) fn expand_tilde(roots: &PathRoots, input: &str) -> PathBuf {
    let trimmed = input.trim();
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| (trimmed == "~").then_some(""))
    {
        return roots.tool_home().join(rest);
    }
    PathBuf::from(trimmed)
}

/// 读一个不超过 `max_bytes` 的文件。真实凭据只有几 KB；超出的一律当作指错了地方，
/// 不读进内存。
pub(crate) fn read_limited(path: &Path, max_bytes: u64) -> AccountResult<Vec<u8>> {
    use std::io::Read;

    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() > max_bytes {
        return Err(AccountError::Client(format!(
            "{} 超过 {} 字节，不像一份凭据",
            path.display(),
            max_bytes
        )));
    }
    let mut bytes = Vec::new();
    // 上限之内再多读一个字节：文件在读的过程中被写大也不会超出上限。
    file.take(max_bytes + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn skipped(
    origin: impl Into<String>,
    reason: PoolSkipReason,
    detail: impl Into<String>,
) -> PoolSkipped {
    PoolSkipped {
        origin: origin.into(),
        reason,
        detail: detail.into(),
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
