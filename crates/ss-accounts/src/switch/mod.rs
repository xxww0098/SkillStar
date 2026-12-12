//! Writing one account into the client that will serve it.
//!
//! Each agent gets a vertical slice: where the client keeps its credential,
//! what shape it wants, and how to read back who the client is serving. The
//! write is deliberately blunt: write the chosen credential, verify by reading
//! it back. Every writer works on a [ClientSnapshot] captured first, so a
//! refused or unverified write puts the client's previous credential back
//! instead of leaving it logged out or half-switched.

pub mod antigravity;
pub(crate) mod antigravity_credential;
pub(crate) mod antigravity_protobuf;
pub(crate) mod antigravity_wincred;
pub(crate) mod client_restart;
pub mod claude_code;
pub(crate) mod claude_code_store;
pub mod codex;
pub mod cursor;
pub mod deepseek;
pub(crate) mod deepseek_lock;
pub(crate) mod deepseek_store;
pub mod devin;
pub mod grok;
pub mod kiro;
pub(crate) mod kiro_store;
pub mod opencode;
pub(crate) mod opencode_store;
pub(crate) mod vscdb;
pub mod zcode;
pub(crate) mod zcode_store;
pub mod paths;
pub mod qoder_cn;
pub mod workbuddy;
pub(crate) mod workbuddy_build;
pub(crate) mod workbuddy_store;

use std::path::{Path, PathBuf};

use crate::oauth::{Identity, TokenSet};

use crate::error::{AccountError, AccountResult};

pub use client_restart::{RestartOffer, RestartOutcome};
pub use paths::{DesktopOs, PathRoots};

/// A credential usable for quota can still be an incomplete desktop session.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadPurpose {
    Import,
    Live,
}

/// What a client keeps for one agent, as read from disk.
///
/// Tokens never appear here: only the identity the client shows and one-way
/// fingerprints used to answer "is it holding the credential we wrote?".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiveCredential {
    /// A stable identity we can compare (an email, a provider account id).
    pub identity: Option<String>,
    /// User-visible name the client carries locally, when present.
    pub display_name: Option<String>,
    /// Fingerprint of the access token the client holds, when it has one.
    pub access_fingerprint: Option<String>,
    /// Fingerprint of the refresh token the client holds, when it has one.
    pub refresh_fingerprint: Option<String>,
    /// Where it was read from, for error messages.
    pub source: String,
}

/// A client credential read in full, for importing it as an account.
pub struct LocalCredential {
    /// The tokens the client holds right now.
    pub(crate) tokens: TokenSet,
    /// OAuth 令牌还是 API key：客户端的存储里两种都有时（OpenCode），各行自己说。
    pub(crate) credential_kind: crate::CredentialKind,
    /// The identity fields the client surfaces (email, provider account id).
    pub(crate) identity: Identity,
    /// Provider-private context the client's own files also carry (an api
    /// server, an IdC registration, the upstream a login used). Importing it
    /// keeps the account readable without asking the provider again.
    pub(crate) provider_state: Option<serde_json::Value>,
    /// Where it was read from.
    pub source: String,
}

impl std::fmt::Debug for LocalCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalCredential")
            .field("identity", &self.identity)
            .field("credential_kind", &self.credential_kind)
            .field("source", &self.source)
            .field("tokens", &"<redacted>")
            .finish()
    }
}

/// Everything a writer needs about the account it is putting into a client.
pub struct SwitchRequest<'a> {
    /// The ss-skills agent id whose client is written.
    pub agent: &'a str,
    /// The credential to write.
    pub(crate) tokens: &'a TokenSet,
    /// OAuth 令牌还是 API key：同一家客户端两种都收时（OpenCode），写进去的行按它成形。
    pub credential_kind: crate::CredentialKind,
    /// Provider-private state (an IdC registration, a workspace id).
    pub provider_state: Option<&'a serde_json::Value>,
    /// The name the account is shown under; never a credential.
    pub display_name: &'a str,
    /// The provider's own account id, when the record knows it.
    pub account_id: Option<&'a str>,
    /// The account's email, when the record knows it.
    pub email: Option<&'a str>,
}

impl std::fmt::Debug for SwitchRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SwitchRequest")
            .field("agent", &self.agent)
            .field("display_name", &self.display_name)
            .field("account_id", &self.account_id)
            .field("email", &self.email)
            .field("credential_kind", &self.credential_kind)
            .field("tokens", &"<redacted>")
            .finish()
    }
}

/// The client's previous state, kept so a failed switch can put it back.
#[derive(Clone)]
pub enum ClientSnapshot {
    /// A client that keeps one file we own: its bytes, or its absence.
    File {
        path: PathBuf,
        previous: Option<Vec<u8>>,
    },
    /// A client that keeps key/value rows (Cursor's ItemTable): every key we
    /// write, with the value it had before (None: the key did not exist).
    Items {
        path: PathBuf,
        rows: Vec<(String, Option<String>)>,
    },
    /// A client that reads more than one plain file (Kiro and ZCode keep the
    /// tokens and the account binding in separate files): every file this
    /// switch writes, with its previous bytes (None: it did not exist).
    Files {
        entries: Vec<(PathBuf, Option<Vec<u8>>)>,
    },
    /// Antigravity writes one session into a row of its state database, the
    /// macOS Keychain and two files under ~/.gemini; rolling back has to put
    /// all of them back or the client serves a half-switched session.
    Antigravity(Box<antigravity::AntigravitySnapshot>),
    /// Devin writes the CLI's credentials.toml and, when the editor database
    /// is already there, three rows in it. Rolling one back without the other
    /// leaves the CLI and the editor on different accounts.
    Devin(devin::DevinSnapshot),
    /// OpenCode 的凭据是 SQLite 表里的一族行：切号把同 integration 的其他行置为不活跃、
    /// 再写进（或顶起）目标那一行。回滚要把每一行的 `active` 与内容都放回去。
    Opencode(Box<opencode::OpencodeSnapshot>),
}

impl std::fmt::Debug for ClientSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { path, previous } => formatter
                .debug_struct("ClientSnapshot::File")
                .field("path", path)
                .field(
                    "previous",
                    &previous.as_ref().map(|bytes| format!("<{} bytes>", bytes.len())),
                )
                .finish(),
            Self::Items { path, rows } => formatter
                .debug_struct("ClientSnapshot::Items")
                .field("path", path)
                .field(
                    "rows",
                    &rows.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(),
                )
                .finish(),
            Self::Files { entries } => formatter
                .debug_struct("ClientSnapshot::Files")
                .field(
                    "entries",
                    &entries
                        .iter()
                        .map(|(path, previous)| {
                            (path.display().to_string(), previous.as_ref().map(Vec::len))
                        })
                        .collect::<Vec<_>>(),
                )
                .finish(),
            Self::Antigravity(snapshot) => formatter
                .debug_struct("ClientSnapshot::Antigravity")
                .field("snapshot", snapshot)
                .finish(),
            Self::Devin(snapshot) => formatter
                .debug_struct("ClientSnapshot::Devin")
                .field("snapshot", snapshot)
                .finish(),
            Self::Opencode(snapshot) => formatter
                .debug_struct("ClientSnapshot::Opencode")
                .field("snapshot", snapshot)
                .finish(),
        }
    }
}

/// The outcome of switching a client to another account.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchOutcome {
    /// The agent whose client was written.
    pub agent: String,
    /// The account now served, as read back from the client.
    pub live: Option<String>,
    /// Where the client keeps it.
    pub target: String,
}

// ---------------------------------------------------------------------------
// The facade: one environment read, then the agent's own slice.
// ---------------------------------------------------------------------------

/// Where the agent's client keeps its credential, for messages.
pub fn credential_path(agent: &str) -> AccountResult<PathBuf> {
    let roots = PathRoots::from_env();
    credential_path_with(&roots, agent)
}

/// Where the agent's client keeps its credential under an injected environment.
pub fn credential_path_with(roots: &PathRoots, agent: &str) -> AccountResult<PathBuf> {
    let spec = crate::agents::spec(crate::Agent::from_id(agent)?);
    Ok((spec.switch.credential_path)(roots))
}

/// Write the tokens into the agent's client credential store.
pub fn write(request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    write_with(&PathRoots::from_env(), request)
}

/// Write the tokens under an injected environment.
pub fn write_with(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome> {
    let spec = crate::agents::spec(crate::Agent::from_id(request.agent)?);
    (spec.switch.write)(roots, request)
}

/// Refuse a switch into a client SkillStar never writes, before anything is done
/// for it. An agent that can be switched answers `Ok`; one that cannot answers
/// with its own writer's refusal, which is where the reason and the way out are
/// written. That writer only ever refuses, so nothing is touched here.
pub fn check_switchable(agent: &str, display_name: &str) -> AccountResult<()> {
    if crate::Agent::from_id(agent)?.supports_switch() {
        return Ok(());
    }
    let unused = TokenSet::default();
    let request = SwitchRequest {
        agent,
        tokens: &unused,
        credential_kind: crate::CredentialKind::OAuth,
        provider_state: None,
        display_name,
        account_id: None,
        email: None,
    };
    match write(&request) {
        Err(error) => Err(error),
        Ok(_) => Err(AccountError::Client(format!(
            "{agent} cannot be switched to, but its writer accepted a switch"
        ))),
    }
}

/// The agent's desktop client is running the session it loaded at launch, so a
/// switch just made shows up there only after a restart (D-131). `None` when the
/// agent has no such client on this system or it is not running. A read of the
/// process table, nothing more: the switch itself never touches the client.
pub fn restart_offer(agent: &str) -> Option<RestartOffer> {
    client_restart::offer(agent)
}

/// Restart the account's desktop client so it loads the switched account
/// (D-131): the client is asked to quit, the account is checked once nothing of
/// it is running, and it is opened again. Never forced; a client that will not
/// quit is reported and left as it is.
pub fn restart_client(id: &str) -> AccountResult<RestartOutcome> {
    client_restart::restart(id)
}

/// Read who the client for the agent is serving right now.
pub fn live(agent: &str) -> AccountResult<LiveCredential> {
    live_with(&PathRoots::from_env(), agent)
}

/// The agents whose client can always be read in full: there is no identity to
/// fall back to when a read fails.
pub(crate) fn no_identity_without_tokens(_roots: &PathRoots) -> Option<crate::oauth::Identity> {
    None
}

/// Read who the client is serving under an injected environment.
pub fn live_with(roots: &PathRoots, agent: &str) -> AccountResult<LiveCredential> {
    let spec = crate::agents::spec(crate::Agent::from_id(agent)?);
    let source = (spec.switch.credential_path)(roots);
    let read = match (spec.switch.read)(roots, ReadPurpose::Live) {
        Ok(local) => local,
        Err(error) => {
            // 令牌读不出来，但客户端的存储里明文写着在服务谁（WorkBuddy 开着凭据保护、又读不到
            // 主密钥时）：交出这一点身份，没有指纹。对账拿它给「当前」做记号，切号的回读也认它。
            let Some(identity) = (spec.switch.identity_without_tokens)(roots) else {
                return Err(error);
            };
            tracing::debug!(
                target: "accounts",
                agent,
                error = %error,
                "the client's tokens are unreadable; only the account it serves is known"
            );
            Some(LocalCredential {
                tokens: TokenSet::default(),
                credential_kind: crate::CredentialKind::OAuth,
                identity,
                provider_state: None,
                source: source.display().to_string(),
            })
        }
    };
    let Some(local) = read else {
        return Ok(LiveCredential {
            identity: None,
            display_name: None,
            access_fingerprint: None,
            refresh_fingerprint: None,
            source: source.display().to_string(),
        });
    };
    let identity = (spec.switch.live_identity)(&local.identity);
    let display_name = local
        .identity
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    // 令牌读不出来时没有指纹可给：空令牌不冒充一枚。
    let token = |text: &str| (!text.is_empty()).then(|| crate::identity::fingerprint(text));
    Ok(LiveCredential {
        identity,
        display_name,
        access_fingerprint: token(&local.tokens.access_token),
        refresh_fingerprint: local
            .tokens
            .refresh_token
            .as_deref()
            .and_then(token),
        source: local.source,
    })
}

/// Read the client credential in full (this is how "add from this machine"
/// imports an account).
pub fn read(agent: &str) -> AccountResult<LocalCredential> {
    read_with(&PathRoots::from_env(), agent)
}

/// Read the client credential in full under an injected environment.
pub fn read_with(roots: &PathRoots, agent: &str) -> AccountResult<LocalCredential> {
    match read_optional_with(roots, agent)? {
        Some(local) => Ok(local),
        None => {
            let path = credential_path_with(roots, agent)?;
            Err(AccountError::Client(format!(
                "{} has no local credential at {}",
                agent,
                path.display()
            )))
        }
    }
}

fn read_optional_with(
    roots: &PathRoots,
    agent: &str,
) -> AccountResult<Option<LocalCredential>> {
    let spec = crate::agents::spec(crate::Agent::from_id(agent)?);
    (spec.switch.read)(roots, ReadPurpose::Import)
}

/// Capture what the client holds now, so a failed write can be undone.
pub fn snapshot(agent: &str) -> AccountResult<ClientSnapshot> {
    snapshot_with(&PathRoots::from_env(), agent)
}

/// Capture the client's current credential under an injected environment.
pub fn snapshot_with(roots: &PathRoots, agent: &str) -> AccountResult<ClientSnapshot> {
    let spec = crate::agents::spec(crate::Agent::from_id(agent)?);
    (spec.switch.snapshot)(roots)
}

/// Put a captured credential back.
pub fn restore(snapshot: &ClientSnapshot) -> AccountResult<()> {
    match snapshot {
        ClientSnapshot::File { path, previous } => restore_file(path, previous),
        ClientSnapshot::Items { path, rows } => vscdb::restore_items(path, rows),
        // 多文件客户端：按写入的反序放回，先写的最后还原。
        ClientSnapshot::Files { entries } => {
            for (path, previous) in entries.iter().rev() {
                restore_file(path, previous)?;
            }
            Ok(())
        }
        ClientSnapshot::Antigravity(snapshot) => antigravity::restore(snapshot),
        ClientSnapshot::Devin(snapshot) => devin::restore(snapshot),
        ClientSnapshot::Opencode(snapshot) => opencode::restore(snapshot),
    }
}

// ---------------------------------------------------------------------------
// Helpers shared by the file-backed writers (Codex, Claude Code).
// ---------------------------------------------------------------------------

/// Write a credential file atomically, 0600, creating its directory.
pub(crate) fn write_restricted(path: &Path, body: &[u8]) -> AccountResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ss_core::infra::fs_ops::atomic_write(path, body)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Read a JSON credential file; a missing file is None, garbage is an error.
pub(crate) fn read_json_file(path: &Path) -> AccountResult<Option<serde_json::Value>> {
    let body = match std::fs::read(path) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AccountError::Io(error)),
    };
    serde_json::from_slice(&body).map(Some).map_err(|error| {
        AccountError::Client(format!(
            "{} is not a readable credential file: {error}",
            path.display()
        ))
    })
}

/// Capture one file's bytes (None when it does not exist yet).
pub(crate) fn snapshot_file(path: &Path) -> AccountResult<ClientSnapshot> {
    let previous = match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(AccountError::Io(error)),
    };
    Ok(ClientSnapshot::File {
        path: path.to_path_buf(),
        previous,
    })
}

/// Put one file back the way it was (or remove it when it did not exist).
pub(crate) fn restore_file(path: &Path, previous: &Option<Vec<u8>>) -> AccountResult<()> {
    match previous {
        Some(bytes) => write_restricted(path, bytes),
        None => match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(AccountError::Io(error)),
        },
    }
}
