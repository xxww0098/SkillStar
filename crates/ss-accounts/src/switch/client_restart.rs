//! Restarting a desktop client that only reads its credential at launch.
//!
//! A switch writes the credential and leaves the client process alone (D-121).
//! For a client that loaded its session when it started that is not enough: it
//! goes on showing the old account, and may write that old session back over
//! the switch. So the page offers a restart right after the switch, and it is
//! done only when the user asks for it (D-131) — never on its own, as D-120
//! did.
//!
//! The restart is one detached script, not a sequence of calls from here. On
//! macOS it is a single `osascript` that asks the client to quit, waits until
//! it is really gone, then waits for SkillStar's go-ahead and opens it again
//! ([`macos`]). This side only follows along: once nothing of the client is
//! running it checks the credential in that quiet window (writing the account
//! again if the client put its old session back), then leaves the marker that
//! lets the script open the client. If this process dies in between, the
//! script still brings the client back once its own grace period runs out.
//!
//! The two do not judge "gone" the same way: the script goes by the window
//! alone, this side by every process of the bundle, since the sidecar is what
//! writes the old session back. So the script's fallback never opens the
//! client before this side has given up waiting, and the credential is looked
//! at only while the process table is empty of the client — never under a
//! client that is starting up.
//!
//! Nothing here ever forces a client out. A refused or stalled quit is reported
//! and the credential stays as the switch wrote it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::agents::DesktopClient;
use crate::error::{AccountError, AccountResult};
use crate::oauth::TokenSet;
use crate::record::Account;
use crate::store;
use crate::switch::{self, SwitchRequest};

#[cfg(target_os = "macos")]
#[path = "client_restart_macos.rs"]
pub(crate) mod macos;

#[cfg(test)]
#[path = "client_restart_tests.rs"]
mod tests;

/// How long a client gets to quit once asked: a confirmation may be open in it.
const QUIT_WAIT: Duration = Duration::from_secs(30);
/// How long a client gets to come back up, per attempt.
const LAUNCH_WAIT: Duration = Duration::from_secs(10);
/// How long the new process has to stay up before it counts as back.
const STAY_UP: Duration = Duration::from_secs(2);
/// How often the process table is read again.
const POLL: Duration = Duration::from_millis(250);
/// How much longer than the script this side waits before it gives up on a quit.
const SLACK: Duration = Duration::from_secs(5);

/// The file whose arrival tells the script it may open the client.
const MARKER: &str = "released";

/// A desktop client is still running the session it loaded at launch, so a
/// switch just made shows up there only after a restart (D-131).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestartOffer {
    /// The agent whose client it is.
    pub agent: String,
    /// What to call the client in a message ("Antigravity").
    pub client: String,
}

/// How a client restart went.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestartOutcome {
    /// The client is back up and stayed up.
    pub restarted: bool,
    /// The client had put its old session back over the switch; the account
    /// was written again before the client came back up.
    pub reapplied: bool,
    /// What did not go as planned; `None` when the client is back up on the
    /// switched account.
    pub warning: Option<String>,
}

/// The client's main process as it is running now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunningClient {
    pub(crate) pid: u32,
    /// The `.app` bundle the process was started from, which is where it is
    /// opened from again.
    pub(crate) bundle: PathBuf,
}

/// What the process table shows for one client.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Look {
    /// Its main process, when it is running.
    pub(crate) main: Option<RunningClient>,
    /// Other processes started from the same bundle (helpers, a sidecar).
    pub(crate) helpers: usize,
}

impl Look {
    /// Nothing of the client is running.
    pub(crate) fn empty(&self) -> bool {
        self.main.is_none() && self.helpers == 0
    }
}

/// How the restart script ended, read once it has. Only the macOS script
/// produces these; every system matches on them.
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "only the macOS restart script constructs these; the other systems answer before a script runs")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScriptEnd {
    /// It opened the client after the go-ahead.
    Restarted,
    /// Nobody gave the go-ahead in time; it opened the client anyway.
    ReleasedByTime,
    /// The client did not quit. Nothing was changed.
    StillRunning,
    /// The quit was refused; the text is the system's reason.
    Refused(String),
    /// Anything else, with the script's output for the message.
    Failed(String),
}

/// Seeing and steering the client's process. The real one is the process table
/// and `osascript`; a test scripts one.
pub(crate) trait ClientProcess {
    /// What is running from the client's bundle right now.
    fn look(&self, client: &DesktopClient) -> AccountResult<Look>;
    /// Start the restart script for a running client and return at once. The
    /// script quits the client, waits, and opens it again once `marker` exists.
    fn begin(
        &self,
        running: &RunningClient,
        marker: &Path,
    ) -> AccountResult<Box<dyn Restarting>>;
    /// Open the client from its bundle. `last_resort` is the way out of a host
    /// that takes a plain open quietly and does nothing.
    fn open(&self, bundle: &Path, last_resort: bool) -> AccountResult<()>;
}

/// A restart script that has been started.
pub(crate) trait Restarting {
    /// How the script ended, or `None` while it is still running.
    fn ended(&self) -> Option<ScriptEnd>;
}

/// Time as the restart waits, so a test can run a 30-second timeout instantly.
pub(crate) trait Wait {
    /// How long has passed since the restart began.
    fn elapsed(&self) -> Duration;
    /// Pause before the next look.
    fn pause(&self);
}

// ---------------------------------------------------------------------------
// The facade: what the page asks for.
// ---------------------------------------------------------------------------

/// The agent's desktop client is running the session it loaded at launch, so a
/// switch just made shows up there only after a restart (D-131). `None` when
/// the agent has no such client on this system or it is not running; a table
/// that cannot be read is simply no offer.
pub(crate) fn offer(agent: &str) -> Option<RestartOffer> {
    if in_sandbox() {
        return None;
    }
    match offer_with(agent, &system()) {
        Ok(offer) => offer,
        Err(error) => {
            tracing::debug!(target: "accounts", agent, error = %error, "no restart offer");
            None
        }
    }
}

/// [`offer`] under an injected process backend.
pub(crate) fn offer_with(
    agent: &str,
    process: &dyn ClientProcess,
) -> AccountResult<Option<RestartOffer>> {
    let client = desktop(agent)?;
    let running = process.look(&client)?.main.is_some();
    Ok(running.then(|| RestartOffer {
        agent: agent.to_owned(),
        client: client.display_name.to_owned(),
    }))
}

/// Restart the account's desktop client so it loads the switched account
/// (D-131). Only ever called because the user asked.
pub(crate) fn restart(id: &str) -> AccountResult<RestartOutcome> {
    let agent = store::get(id)?.agent;
    let client = desktop(&agent)?;
    if in_sandbox() {
        return Err(AccountError::Domain(format!(
            "{} cannot be restarted from a sandbox: a sandbox never touches a desktop process",
            client.display_name
        )));
    }
    restart_with(
        client,
        &agent,
        &system(),
        &RealWait::start(),
        &work_dir()?,
        &|| ensure_serving(id),
    )
}

/// The system's own way with a desktop client.
#[cfg(target_os = "macos")]
fn system() -> macos::MacosClients {
    macos::MacosClients
}

/// This build has no way to see or steer a desktop client (D-131 covers macOS
/// only): every question about one is answered with why.
#[cfg(not(target_os = "macos"))]
fn system() -> NoDesktopClients {
    NoDesktopClients
}

#[cfg(not(target_os = "macos"))]
struct NoDesktopClients;

#[cfg(not(target_os = "macos"))]
impl ClientProcess for NoDesktopClients {
    fn look(&self, client: &DesktopClient) -> AccountResult<Look> {
        Err(unsupported(client))
    }

    fn begin(
        &self,
        _running: &RunningClient,
        _marker: &Path,
    ) -> AccountResult<Box<dyn Restarting>> {
        Err(unsupported(&DesktopClient {
            display_name: "the desktop client",
            macos_bundle: "",
            macos_executable: "",
        }))
    }

    fn open(&self, _bundle: &Path, _last_resort: bool) -> AccountResult<()> {
        Err(unsupported(&DesktopClient {
            display_name: "the desktop client",
            macos_bundle: "",
            macos_executable: "",
        }))
    }
}

#[cfg(not(target_os = "macos"))]
fn unsupported(client: &DesktopClient) -> AccountError {
    AccountError::Domain(format!(
        "{} cannot be restarted on this system: only macOS knows how",
        client.display_name
    ))
}

// ---------------------------------------------------------------------------
// The restart itself.
// ---------------------------------------------------------------------------

/// Restart `client`, following a script that quits it and opens it again.
///
/// `ensure_serving` runs once nothing of the client is running, and only if
/// that is still so by the time the refresh turn is held; it says whether the
/// account had to be written again. `lock` is the agent whose turn that write
/// waits for.
pub(crate) fn restart_with(
    client: DesktopClient,
    lock: &str,
    process: &dyn ClientProcess,
    wait: &dyn Wait,
    work: &Path,
    ensure_serving: &dyn Fn() -> AccountResult<bool>,
) -> AccountResult<RestartOutcome> {
    std::fs::create_dir_all(work)?;
    // The marker and the script's output live and die with this one restart.
    let _work = RemoveOnDrop(work.to_path_buf());
    let name = client.display_name;

    // 1. Ask, then wait until nothing of the client is running. Its credential
    //    is not touched before that: what is still running can write back.
    let (script, bundle, mut quiet) = match process.look(&client)?.main {
        Some(running) => {
            let script = process.begin(&running, &work.join(MARKER))?;
            let out = wait_until_out(process, &*script, &running, &client, wait)?;
            (Some(script), running.bundle, out == Out::Quiet)
        }
        // Already closed: the user got ahead of the button. Open it where it is
        // installed.
        None => (None, known_bundle(&client), true),
    };

    // 2. The quiet window. A check that fails is reported, never a reason to
    //    leave the client closed.
    let mut warning = None;
    let mut reapplied = false;
    if quiet {
        let _turn = store::AgentRefreshLock::acquire(lock)?;
        // Waiting for the turn can take a while, and the script opens the
        // client by itself once its grace runs out: the credential is looked
        // at only while nothing of the client is running.
        quiet = process.look(&client)?.empty();
    }
    if quiet {
        match ensure_serving() {
            Ok(again) => reapplied = again,
            Err(error) => {
                warning = Some(format!(
                    "it no longer serves this account and writing it again failed: {error}"
                ))
            }
        }
    } else {
        warning = Some(
            "it was opened again before its account could be checked; if it still shows the old account, restart it yourself"
                .to_owned(),
        );
    }

    // 3. Let it come back.
    let mut notes = Vec::new();
    match &script {
        Some(_) => {
            if let Err(error) = std::fs::write(work.join(MARKER), MARKER) {
                notes.push(format!(
                    "the restart script could not be told to go on ({error})"
                ));
                if let Err(error) = process.open(&bundle, false) {
                    notes.push(format!("opening the client here failed too: {error}"));
                }
            }
        }
        None => process.open(&bundle, false)?,
    }
    let mut back = wait_until_up(process, &client, wait);
    if back.is_none() {
        // The last resort D-120 kept: a host that takes a quiet `open` and does
        // nothing with it still lets Finder open the bundle.
        if let Err(error) = process.open(&bundle, true) {
            notes.push(format!("opening it through Finder failed too: {error}"));
        }
        back = wait_until_up(process, &client, wait);
    }

    // 4. It has to come up and stay up.
    let (restarted, mut problems) = match back {
        Some(running) if stays_up(process, &client, wait, running.pid) => (true, Vec::new()),
        Some(_) => (
            false,
            vec!["it came back up but did not stay up".to_owned()],
        ),
        None => (false, vec!["it quit but did not come back".to_owned()]),
    };
    let warning = if restarted {
        // Back up, with or without something to say about the credential.
        warning.map(|text| format!("{name} is back up, but {text}"))
    } else {
        problems.extend(warning);
        problems.extend(notes);
        problems.push("open it yourself".to_owned());
        Some(format!("{name} {}", problems.join("; ")))
    };
    tracing::info!(
        target: "accounts",
        client = name,
        restarted,
        reapplied,
        warning = warning.as_deref().unwrap_or(""),
        "client restart finished"
    );
    Ok(RestartOutcome {
        restarted,
        reapplied,
        warning,
    })
}

/// How the wait for the client to go out ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    /// Nothing of the client is running: its credential can be looked at.
    Quiet,
    /// The client is running again, and not because it was released: the
    /// script's own fallback got there first, or the user opened it. Nothing
    /// is checked then.
    BackUnchecked,
}

/// Wait until nothing of the client that was running as `was` is left.
fn wait_until_out(
    process: &dyn ClientProcess,
    script: &dyn Restarting,
    was: &RunningClient,
    client: &DesktopClient,
    wait: &dyn Wait,
) -> AccountResult<Out> {
    loop {
        let look = process.look(client)?;
        if look.empty() {
            return Ok(Out::Quiet);
        }
        if look.main.as_ref().is_some_and(|running| running.pid != was.pid) {
            return Ok(Out::BackUnchecked);
        }
        if let Some(end) = script.ended() {
            match end {
                // It says it opened the client. The table decides whether that
                // shows: it is looked at again before anything else happens.
                ScriptEnd::Restarted | ScriptEnd::ReleasedByTime => {}
                ScriptEnd::Refused(reason) => return Err(refused_to_quit(client, &reason)),
                ScriptEnd::StillRunning => return Err(did_not_quit(client)),
                ScriptEnd::Failed(text) => {
                    return Err(AccountError::Domain(format!(
                        "the restart script stopped before {} quit: {}",
                        client.display_name,
                        text.trim()
                    )));
                }
            }
        }
        if wait.elapsed() >= QUIT_WAIT + SLACK {
            return Err(if look.main.is_some() {
                did_not_quit(client)
            } else {
                processes_linger(client)
            });
        }
        wait.pause();
    }
}

/// Wait for the client's main process to show up.
fn wait_until_up(
    process: &dyn ClientProcess,
    client: &DesktopClient,
    wait: &dyn Wait,
) -> Option<RunningClient> {
    let since = wait.elapsed();
    loop {
        if let Ok(look) = process.look(client)
            && let Some(running) = look.main
        {
            return Some(running);
        }
        if wait.elapsed().saturating_sub(since) >= LAUNCH_WAIT {
            return None;
        }
        wait.pause();
    }
}

/// Whether the process first seen as `pid` is still the client `STAY_UP` later.
fn stays_up(process: &dyn ClientProcess, client: &DesktopClient, wait: &dyn Wait, pid: u32) -> bool {
    let since = wait.elapsed();
    loop {
        let still_there = || {
            process
                .look(client)
                .is_ok_and(|look| look.main.is_some_and(|running| running.pid == pid))
        };
        if wait.elapsed().saturating_sub(since) >= STAY_UP {
            return still_there();
        }
        if !still_there() {
            return false;
        }
        wait.pause();
    }
}

fn refused_to_quit(client: &DesktopClient, reason: &str) -> AccountError {
    let reason = reason.trim();
    // The system said no: it is asking the user, once, whether SkillStar may
    // control this client at all.
    let hint = if reason.contains("(-1743)") {
        "; allow SkillStar to control it under System Settings > Privacy & Security > Automation"
    } else {
        ""
    };
    AccountError::Domain(format!(
        "{} refused to quit: {reason}{hint}",
        client.display_name
    ))
}

fn did_not_quit(client: &DesktopClient) -> AccountError {
    AccountError::Domain(format!(
        "{} did not quit within {} seconds (a confirmation may be open in it); the account is switched, so restart it yourself when you are ready",
        client.display_name,
        QUIT_WAIT.as_secs()
    ))
}

/// Its window is gone but something from its bundle is not: the sidecar is
/// the piece that writes the old session back, so the account is not checked.
/// The script goes by the window alone, so it opens the client regardless.
fn processes_linger(client: &DesktopClient) -> AccountError {
    AccountError::Domain(format!(
        "{} closed, but some of its processes are still running after {} seconds, so the account was not checked; the client is opened again without that check — if it does not come back, or shows the old account, restart it yourself",
        client.display_name,
        QUIT_WAIT.as_secs()
    ))
}

fn desktop(agent: &str) -> AccountResult<DesktopClient> {
    crate::agents::spec(crate::Agent::from_id(agent)?)
        .desktop
        .ok_or_else(|| {
            AccountError::Domain(format!(
                "{agent} has no desktop client that needs a restart (D-131)"
            ))
        })
}

/// Where a client that is not running is opened from: the user's own
/// `Applications`, then the system's. The system's is spelled as text, not
/// joined: a joined path comes out with the host's separators, and the tests
/// that script a client run on every system.
fn known_bundle(client: &DesktopClient) -> PathBuf {
    let own = ss_core::infra::paths::home_dir()
        .join("Applications")
        .join(client.macos_bundle);
    let system = PathBuf::from(format!("/Applications/{}", client.macos_bundle));
    if own.is_dir() { own } else { system }
}

/// A test sandbox (`SKILLSTAR_TOOL_SYNC_HOME`) never touches a desktop process,
/// the same way it never launches the Claude CLI.
fn in_sandbox() -> bool {
    ss_core::infra::paths::tool_sync_home_override().is_some()
}

/// One directory per restart in flight under `runtime/client-restart/`.
fn work_dir() -> AccountResult<PathBuf> {
    let root = ss_core::infra::paths::client_restart_runtime_dir();
    std::fs::create_dir_all(&root)?;
    Ok(root.join(format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis()),
        std::process::id()
    )))
}

/// Real time: the pause is a sleep.
pub(crate) struct RealWait {
    started: std::time::Instant,
}

impl RealWait {
    pub(crate) fn start() -> Self {
        Self {
            started: std::time::Instant::now(),
        }
    }
}

impl Wait for RealWait {
    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn pause(&self) {
        std::thread::sleep(POLL);
    }
}

/// Removes the directory when the restart that owns it ends, however it ends.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::debug!(target: "accounts", path = %self.0.display(), error = %error, "the restart's working directory was left behind");
        }
    }
}

// ---------------------------------------------------------------------------
// The credential, checked while nothing of the client is running.
// ---------------------------------------------------------------------------

/// The client is down: make sure its credential is still the account's. The
/// client may have put the session it was running with back on its way out,
/// over the switch. Returns whether the account had to be written again.
fn ensure_serving(id: &str) -> AccountResult<bool> {
    let account = store::get(id)?;
    let tokens = account.tokens()?;
    if let Ok(live) = switch::live(&account.agent)
        && crate::service::serves(&live, &tokens, &account)
    {
        return Ok(false);
    }
    write_again(&account, &tokens)?;
    Ok(true)
}

/// The switch's own write, step for step: refuse what the switch would refuse,
/// keep what the client holds now, write, read it back, and put that back when
/// the write is refused or does not take (the same steps, and the same
/// rollback, as `service::activate_with`).
fn write_again(account: &Account, tokens: &TokenSet) -> AccountResult<()> {
    let agent = account.agent.as_str();
    if agent == crate::Agent::Cursor.id() {
        switch::cursor::writable_tokens(tokens)?;
    }
    let state = account.provider_state()?;
    let snapshot = switch::snapshot(agent)?;
    let request = SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent,
        tokens,
        provider_state: state.as_ref(),
        display_name: &account.display_name,
        account_id: account.account_id.as_deref(),
        email: account.email.as_deref(),
    };
    let written = switch::write(&request).and_then(|_| {
        let live = switch::live(agent)?;
        if crate::service::serves(&live, tokens, account) {
            return Ok(());
        }
        Err(AccountError::Client(format!(
            "{agent} did not start serving this account after being written again (the client shows {:?})",
            live.identity
        )))
    });
    written.map_err(|error| crate::service::roll_back(&snapshot, error))
}
