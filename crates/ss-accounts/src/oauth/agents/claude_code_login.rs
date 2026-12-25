//! Claude Code's browser login: the CLI's own `claude auth login`, run where it
//! touches nothing of the user's.
//!
//! SkillStar does not speak Claude Code's OAuth itself. The authorize link,
//! the PKCE pair, the loopback listener the browser comes back to and the
//! exchange for tokens are all the official CLI's (`claude auth login
//! --claudeai`), run in a config directory made for this one login, so the
//! user's own `~/.claude` and the sign-in in it are left alone. SkillStar
//! does three things around it:
//!
//! 1. Takes the link the CLI would have opened. The CLI is given a program of
//!    SkillStar's as its `BROWSER`, which only writes the link down. That link
//!    is the one that comes straight back to the CLI's own listener; the one
//!    the CLI prints is for signing in by hand, and is the fallback.
//! 2. Hands the user's paste to the CLI when the browser could not return by
//!    itself: the code the last page shows (`<code>#<state>`), typed into the
//!    CLI as a person would, or the loopback address the browser ended on,
//!    sent to the listener for it.
//! 3. Reads the sign-in back once the CLI has saved it
//!    ([`crate::switch::claude_code_store`]) and takes it out of that
//!    directory again, so the copy in SkillStar's store is the only one.
//!
//! How the CLI is found and the environment it runs with is
//! [`super::claude_code_cli`]; what its link and the user's paste are read as
//! is [`super::claude_code_paste`]. What the CLI prints, how it names its
//! paste prompt and where it keeps the sign-in was read off Claude Code
//! 2.1.337 and checked against it on a real machine up to the point where a
//! person has to sign in.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Started;
use super::claude_code::AGENT_ID;
use super::claude_code_cli::{Launch, OTHER_DOORS};
use super::claude_code_paste::{Link, Paste, link_of, parse_paste};
use crate::oauth::error::{OAuthError, OAuthResult};
use crate::oauth::session::{CancelSignal, LoginFlow, LoginStart, PendingLogin, StartOptions};
use crate::oauth::{Identity, LoginOutcome, now_secs};
use crate::switch::antigravity_credential::CommandRunner;
use crate::switch::claude_code_store;

/// What the CLI is asked to run.
const LOGIN_ARGS: [&str; 3] = ["auth", "login", "--claudeai"];

/// What the CLI is asked once it has logged in and said nothing about whom.
const STATUS_ARGS: [&str; 3] = ["auth", "status", "--json"];

/// How long the CLI has to answer `auth status`.
const STATUS_TIMEOUT: Duration = Duration::from_secs(20);

/// After the CLI is killed, how long before its directory is taken back: a
/// Keychain write it had started is given time to land, so that it is removed
/// too instead of outliving the login.
const AFTER_KILL: Duration = Duration::from_secs(1);

const TICK: Duration = Duration::from_millis(100);

const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// The CLI's output and its error output, each read by a thread of its own.
const STREAMS: usize = 2;

/// Once the CLI is gone, how long its readers get to reach the end of their
/// streams before its last words are read. They end at once, unless something
/// the CLI started still holds them, such as the browser it opened.
const SETTLE: Duration = Duration::from_secs(2);

const OPENED_URL_FILE: &str = ".opened-url";

/// The profile the CLI writes beside the credential when it signs in.
const PROFILE_FILE: &str = ".claude.json";

/// Lines the CLI prints on its way to a link. None of them says why it gave up.
const BANNERS: [&str; 3] = [
    "Opening browser",
    "If the browser didn't open",
    "Paste code here",
];

/// How many of the CLI's lines are kept for when it gives up.
const TAIL_LINES: usize = 6;

const CANCELLED: &str = "登录已取消";

const TIMED_OUT: &str = "等待浏览器完成 Claude Code 登录超时，请重新发起";

const NOTHING_SAVED: &str = "Claude Code 报告登录成功，但没有留下可读的登录。请重新发起，或改用「本地导入」或「Token / JSON」添加账号";

/// What to do about a CLI too old for the flag.
const TOO_OLD: &str = "。本机的 Claude Code 太旧，不认识 `claude auth login --claudeai`：请先升级（`claude update`，或 `npm install -g @anthropic-ai/claude-code@latest`）再试";

/// A config directory made for one login, and what the CLI was told it is.
/// Dropped when the login is over: the Keychain items go first, then the
/// directory with everything the CLI left in it, so the copy in SkillStar's
/// store is the only one.
struct LoginDir {
    path: PathBuf,
    /// Spelled exactly as `CLAUDE_CONFIG_DIR` gave it to the CLI: the Keychain
    /// item is named after these very bytes.
    told: String,
    runner: Arc<dyn CommandRunner + Send + Sync>,
    accounts: Vec<String>,
}

impl LoginDir {
    /// A new directory under the launch's root, open to its owner alone.
    fn make(launch: &Launch) -> io::Result<Self> {
        let mut last = None;
        for _ in 0..8 {
            let name = uuid::Uuid::new_v4().simple().to_string();
            let path = launch
                .scratch_root
                .join(format!("skillstar-claude-login-{}", &name[..12]));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => {
                    return Ok(Self {
                        told: path.to_string_lossy().into_owned(),
                        path,
                        runner: Arc::clone(&launch.runner),
                        accounts: launch.accounts.clone(),
                    });
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => last = Some(error),
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or_else(|| {
            io::Error::other("no free name for a login directory")
        }))
    }
}

impl Drop for LoginDir {
    fn drop(&mut self) {
        if !self.accounts.is_empty()
            && let Err(error) =
                claude_code_store::forget_login(self.runner.as_ref(), &self.told, &self.accounts)
        {
            tracing::warn!(
                target: "accounts",
                %error,
                directory = %self.told,
                "a Claude Code login's Keychain item was left behind"
            );
        }
        if let Err(error) = std::fs::remove_dir_all(&self.path)
            && error.kind() != ErrorKind::NotFound
        {
            tracing::warn!(
                target: "accounts",
                %error,
                directory = %self.told,
                "a Claude Code login's directory was left behind"
            );
        }
    }
}

/// Write the program the CLI is told to open its link with. It writes the link
/// down beside itself and exits; nothing else runs, and no browser opens until
/// SkillStar opens the link for the user.
fn write_browser(dir: &Path) -> io::Result<PathBuf> {
    #[cfg(unix)]
    let (path, text) = (
        dir.join("browser"),
        "#!/bin/sh\nprintf '%s' \"$1\" > \"$(dirname \"$0\")/.opened-url\"\n",
    );
    #[cfg(windows)]
    let (path, text) = (
        dir.join("browser.cmd"),
        "@echo off\r\necho \"%~1\">\"%~dp0.opened-url\"\r\n",
    );
    std::fs::write(&path, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(path)
}

/// Start Claude Code's own login for `login_id`.
pub(crate) fn start(login_id: &str, _opts: &StartOptions) -> OAuthResult<Started> {
    start_with(login_id, &Launch::discover()?)
}

/// The same with the CLI and its working directory given: tests bring a
/// stand-in.
pub(super) fn start_with(login_id: &str, launch: &Launch) -> OAuthResult<Started> {
    let dir = LoginDir::make(launch).map_err(|error| {
        OAuthError::Other(format!("无法为 Claude Code 登录建立临时配置目录: {error}"))
    })?;
    let browser = write_browser(&dir.path).map_err(|error| {
        OAuthError::Other(format!(
            "无法为 Claude Code 登录准备接管链接的程序: {error}"
        ))
    })?;
    let mut child = launch
        .command(&dir.path, &dir.told, Some(&browser), &LOGIN_ARGS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            OAuthError::Other(format!(
                "无法启动 {}（{error}）{OTHER_DOORS}",
                launch.program.display()
            ))
        })?;
    let said = Arc::new(Mutex::new(Said::default()));
    read_streams(&mut child, &said);
    let link = match wait_for_link(
        &mut child,
        &said,
        &dir.path.join(OPENED_URL_FILE),
        launch.link_wait,
        launch.handoff_grace,
        &launch.program,
    ) {
        Ok(link) => link,
        Err(error) => {
            // Taking the CLI back after a failed start; a kill or reap
            // that fails here is left to the operating system.
            child.kill().ok();
            child.wait().ok();
            return Err(error);
        }
    };
    let (pending, channel, pastes) = PendingLogin::pair_text({
        let link = link.clone();
        move |text| parse_paste(text, &link).map(|_| ())
    });
    let running = Running {
        child,
        dir,
        said: Arc::clone(&said),
        link: link.clone(),
        launch: launch.clone(),
    };
    let deadline = Instant::now() + launch.login_timeout;
    std::thread::spawn(move || {
        let outcome = running.finish(&pastes, &channel.cancel, deadline);
        // A closed channel means the result has nowhere to go. Do not fail the login for that.
        if let Err(error) = channel.results.send(outcome) {
            tracing::warn!(
                target: "accounts",
                %error,
                "a Claude Code login finished after nothing was left to take its result"
            );
        }
    });
    Ok(Started {
        start: LoginStart {
            login_id: login_id.to_string(),
            flow: LoginFlow::LocalCallback,
            auth_url: link.url,
            user_code: None,
            verification_uri: None,
            interval_secs: None,
            expires_at: Some(now_secs() + launch.login_timeout.as_secs() as i64),
        },
        pending,
    })
}

/// One login in flight: the CLI, the directory it was given and what it has said.
struct Running {
    child: Child,
    dir: LoginDir,
    said: Arc<Mutex<Said>>,
    link: Link,
    launch: Launch,
}

impl Running {
    /// Wait for the CLI's answer, then read the sign-in it saved. `self` goes
    /// out of scope with the answer returned, which takes the directory back.
    fn finish(
        mut self,
        pastes: &mpsc::Receiver<String>,
        cancel: &CancelSignal,
        deadline: Instant,
    ) -> OAuthResult<LoginOutcome> {
        let status = wait_for_exit(&mut self.child, pastes, cancel, deadline, &self.link)?;
        settle(&self.said);
        if !status.success() {
            return Err(OAuthError::Rejected(format!(
                "Claude Code 没有完成登录：{}",
                last_words(&lock_said(&self.said))
            )));
        }
        read_outcome(&self.launch, &self.dir, &self.said)
    }
}

/// What the CLI has said so far: its link when it prints one, and the last few
/// other lines, for when it gives up.
#[derive(Default)]
struct Said {
    link: Option<String>,
    tail: Vec<String>,
    /// Readers that have reached the end of their stream.
    closed: usize,
}

fn lock_said(said: &Mutex<Said>) -> std::sync::MutexGuard<'_, Said> {
    said.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Let what the CLI wrote arrive. Its being gone does not mean its last lines
/// have been read: on a busy machine a reader can still be behind when the
/// exit is seen, and the reason it gave would be lost.
fn settle(said: &Arc<Mutex<Said>>) {
    let give_up = Instant::now() + SETTLE;
    while lock_said(said).closed < STREAMS && Instant::now() < give_up {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The last thing the CLI said that was not on its way to a link.
fn last_words(said: &Said) -> String {
    said.tail
        .last()
        .cloned()
        .unwrap_or_else(|| "（它没有说明原因）".to_string())
}

/// Whether the CLI's words say it does not have `auth login --claudeai`.
fn too_old(said: &Said) -> bool {
    said.tail.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("unknown option") || line.contains("unknown command")
    })
}

/// Read the CLI's output as it comes, so a full pipe never holds it back.
fn read_streams(child: &mut Child, said: &Arc<Mutex<Said>>) {
    follow(child.stdout.take(), said);
    follow(child.stderr.take(), said);
}

fn follow(stream: Option<impl Read + Send + 'static>, said: &Arc<Mutex<Said>>) {
    let Some(stream) = stream else {
        return;
    };
    let said = Arc::clone(said);
    std::thread::spawn(move || read_lines(BufReader::new(stream), &said));
}

fn read_lines(mut reader: impl BufRead, said: &Arc<Mutex<Said>>) {
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            // The prompt at the end comes with no newline of its own.
            Ok(0) => break,
            Ok(_) => note(&String::from_utf8_lossy(&line), said),
            Err(_) => break,
        }
    }
    lock_said(said).closed += 1;
}

fn note(line: &str, said: &Arc<Mutex<Said>>) {
    let line = strip_ansi(line);
    let line = line.trim();
    if line.is_empty() || BANNERS.iter().any(|banner| line.starts_with(*banner)) {
        return;
    }
    let mut said = lock_said(said);
    if line.starts_with("https://") && said.link.is_none() {
        said.link = Some(line.to_string());
        return;
    }
    said.tail.push(line.to_string());
    if said.tail.len() > TAIL_LINES {
        said.tail.remove(0);
    }
}

/// The CLI's text without terminal colour sequences, which a `FORCE_COLOR` in
/// the environment can add even to a pipe.
pub(crate) fn strip_ansi(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\u{1b}' {
            plain.push(character);
            continue;
        }
        match characters.next() {
            // CSI: up to the final byte.
            Some('[') => {
                characters.by_ref().find(|next| ('@'..='~').contains(next));
            }
            // OSC: up to the bell.
            Some(']') => {
                characters.by_ref().find(|next| *next == '\u{7}');
            }
            Some(other) => plain.push(other),
            None => {}
        }
    }
    plain
}

/// Wait for the CLI's link: the one it hands its browser or, once it has
/// clearly printed one and its browser was not asked, the printed one.
fn wait_for_link(
    child: &mut Child,
    said: &Arc<Mutex<Said>>,
    opened: &Path,
    link_wait: Duration,
    handoff_grace: Duration,
    program: &Path,
) -> OAuthResult<Link> {
    let give_up = Instant::now() + link_wait;
    let mut printed_at: Option<Instant> = None;
    loop {
        if let Ok(text) = std::fs::read_to_string(opened) {
            let text = strip_ansi(&text);
            let text = text.trim().trim_matches('"');
            if !text.is_empty() {
                return link_of(text);
            }
        }
        if child.try_wait().map_err(watch_error)?.is_some() {
            settle(said);
            let mut message = format!(
                "claude auth login 在给出授权链接之前就结束了：{}",
                last_words(&lock_said(said))
            );
            if too_old(&lock_said(said)) {
                message.push_str(TOO_OLD);
                message.push_str(OTHER_DOORS);
            }
            return Err(OAuthError::Other(message));
        }
        if printed_at.is_none() && lock_said(said).link.is_some() {
            printed_at = Some(Instant::now());
        }
        if printed_at.is_some_and(|at| Instant::now() >= at + handoff_grace)
            && let Some(url) = lock_said(said).link.clone()
        {
            return link_of(&url);
        }
        if Instant::now() >= give_up {
            return Err(OAuthError::Other(format!(
                "{} 没有在 {} 秒内给出授权链接。它最后说的是：{}",
                program.display(),
                link_wait.as_secs(),
                last_words(&lock_said(said))
            )));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn watch_error(error: io::Error) -> OAuthError {
    OAuthError::Other(format!("无法确认 claude auth login 是否结束：{error}"))
}

/// Wait for the CLI to finish, handing it the pastes on the way.
fn wait_for_exit(
    child: &mut Child,
    pastes: &mpsc::Receiver<String>,
    cancel: &CancelSignal,
    deadline: Instant,
    link: &Link,
) -> OAuthResult<ExitStatus> {
    let mut stdin = child.stdin.take();
    loop {
        if cancel.is_cancelled() {
            return Err(end_login(child, CANCELLED));
        }
        while let Ok(text) = pastes.try_recv() {
            // Each paste was checked before it was accepted, so one that no
            // longer parses here is dropped rather than refused twice.
            if let Ok(paste) = parse_paste(&text, link) {
                hand(stdin.as_mut(), paste);
            }
        }
        if let Some(status) = child.try_wait().map_err(watch_error)? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(end_login(child, TIMED_OUT));
        }
        std::thread::sleep(TICK);
    }
}

/// Give the CLI one paste, the way a person at its prompt would.
fn hand(stdin: Option<&mut ChildStdin>, paste: Paste) {
    match paste {
        Paste::Code(code) => {
            let Some(stdin) = stdin else {
                return;
            };
            if let Err(error) = writeln!(stdin, "{code}") {
                tracing::debug!(
                    target: "accounts",
                    %error,
                    "Claude Code's login no longer takes a paste"
                );
            }
        }
        Paste::Callback { port, target } => {
            if let Err(error) = send_callback(port, &target) {
                tracing::debug!(
                    target: "accounts",
                    %error,
                    "Claude Code's listener did not take the callback"
                );
            }
        }
    }
}

/// End the CLI where the login ends without its answer: killed, waited for,
/// and given a moment before its directory is taken back.
fn end_login(child: &mut Child, message: &'static str) -> OAuthError {
    // The CLI is being taken back either way; a kill or reap that fails here
    // is left to the operating system.
    child.kill().ok();
    child.wait().ok();
    std::thread::sleep(AFTER_KILL);
    OAuthError::Rejected(message.to_string())
}

/// Send the loopback address to the CLI's listener, as the browser would have.
fn send_callback(port: u16, target: &str) -> io::Result<()> {
    let mut stream = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
    stream.set_write_timeout(Some(REPLY_TIMEOUT))?;
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
    )?;
    // Reading the answer to its end only lets the CLI finish giving it.
    stream.set_read_timeout(Some(REPLY_TIMEOUT))?;
    let mut answer = Vec::new();
    match stream.read_to_end(&mut answer) {
        Ok(_) => Ok(()),
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(()),
        Err(error) => Err(error),
    }
}

/// The sign-in the CLI says it saved, as a finished login.
fn read_outcome(
    launch: &Launch,
    dir: &LoginDir,
    said: &Arc<Mutex<Said>>,
) -> OAuthResult<LoginOutcome> {
    let credential =
        claude_code_store::read_login(launch.runner.as_ref(), &dir.told, &launch.accounts)
            .map_err(|error| OAuthError::Other(error.to_string()))?
            .ok_or_else(|| {
                OAuthError::Other(format!(
                    "{NOTHING_SAVED}（它最后说的是：{}）",
                    last_words(&lock_said(said))
                ))
            })?;
    let mut email = profile_email(&dir.path);
    let mut plan = credential.identity.plan.clone();
    if email.is_none()
        && let Some(status) = ask_status(launch, dir)
    {
        email = status.email;
        if plan.is_none() {
            plan = status.subscription_type;
        }
    }
    Ok(LoginOutcome {
        agent: AGENT_ID.to_string(),
        tokens: credential.tokens,
        identity: Identity {
            email: email.clone(),
            display_name: email,
            plan,
            account_id: None,
        },
        provider_state: credential.provider_state,
    })
}

/// Whom the CLI signed in as, from the profile it wrote beside the credential.
fn profile_email(dir: &Path) -> Option<String> {
    let root: Value = serde_json::from_slice(&std::fs::read(dir.join(PROFILE_FILE)).ok()?).ok()?;
    string_at(root.get("oauthAccount")?, "emailAddress")
}

/// What `auth status` says that is worth keeping.
struct Status {
    email: Option<String>,
    subscription_type: Option<String>,
}

/// Ask the CLI whom it signed in as, for a login that kept no profile. Best
/// effort: a CLI that cannot answer leaves the identity unsaid.
fn ask_status(launch: &Launch, dir: &LoginDir) -> Option<Status> {
    let mut child = launch
        .command(&dir.path, &dir.told, None, &STATUS_ARGS)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Err(error) = stdout.read_to_string(&mut text) {
            tracing::debug!(target: "accounts", error = %error, "the CLI's status output could not be read to the end");
        }
        text
    });
    let deadline = Instant::now() + STATUS_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(TICK),
            _ => {
                // The CLI did not answer in time; a kill or reap that fails
                // here is left to the operating system.
                child.kill().ok();
                child.wait().ok();
                return None;
            }
        }
    }
    let root: Value = serde_json::from_str(&reader.join().ok()?).ok()?;
    Some(Status {
        email: string_at(&root, "email"),
        subscription_type: string_at(&root, "subscriptionType"),
    })
}

fn string_at(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
#[path = "claude_code_login_tests.rs"]
mod claude_code_login_tests;
