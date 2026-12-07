//! How the Claude Code CLI is found for a login, and the environment one login
//! runs it with.
//!
//! The login itself is [`super::claude_code_login`]. The CLI is taken from
//! `SKILLSTAR_CLAUDE_CLI` when that is set, else looked up on the PATH a
//! desktop app can see. It runs with SkillStar's own environment minus
//! everything that would point the sign-in at another account's tokens,
//! another OAuth server, or a config directory of the user's, plus what says
//! where this one login keeps itself.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use crate::oauth::error::{OAuthError, OAuthResult};
use crate::switch::antigravity_credential::{CommandRunner, SystemRunner};
use crate::switch::claude_code_store;

/// Where to find the CLI instead of the PATH (for a build whose PATH does not
/// know it, and for a test that must never start the real one).
pub(super) const CLI_OVERRIDE_ENV: &str = "SKILLSTAR_CLAUDE_CLI";

/// How long the CLI has to come up with its link.
const LINK_WAIT: Duration = Duration::from_secs(30);

/// Once the CLI has printed a link, how long its browser still has to be heard
/// from before the printed one is taken instead.
const HANDOFF_GRACE: Duration = Duration::from_secs(3);

/// How long a person has to finish signing in.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(600);

const NO_CLI: &str = "没有找到 claude 命令。Claude Code 的浏览器登录要借它自己的 `claude auth login`：请先安装 Claude Code，并确认 `claude` 在 PATH 里";

pub(super) const OTHER_DOORS: &str = "；也可以改用「本地导入」或「Token / JSON」添加账号";

/// What must not reach the CLI from SkillStar's own environment. Each of these
/// would point the sign-in at another account's tokens, another OAuth server
/// or client, or a config directory of the user's (and the Keychain item named
/// after it).
pub(super) const WIRED_ENV: [&str; 18] = [
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_SECURESTORAGE_CONFIG_DIR",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "BROWSER",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_API_KEY",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_REFRESH_TOKEN",
    "CLAUDE_CODE_OAUTH_SCOPES",
    "CLAUDE_CODE_OAUTH_CLIENT_ID",
    "CLAUDE_CODE_CUSTOM_OAUTH_URL",
    "USE_LOCAL_OAUTH",
    "USE_STAGING_OAUTH",
    "CLAUDE_LOCAL_OAUTH_API_BASE",
    "CLAUDE_CODE_FORCE_WINDOWS_CREDMAN",
    "CLAUDE_CODE_FULL_SIGN_IN_LINK",
];

/// Taken out of the inherited environment because the login sets its own.
const OWN_ENV: [&str; 2] = ["PATH", "DISABLE_AUTOUPDATER"];

/// How to reach the CLI and what one login may use. Production reads it off
/// the machine; tests bring a stand-in for the CLI and keep the login out of
/// the Keychain.
#[derive(Clone)]
pub(super) struct Launch {
    pub(super) program: PathBuf,
    /// Where a login makes the config directory it runs the CLI in.
    pub(super) scratch_root: PathBuf,
    /// The PATH the CLI runs with.
    pub(super) path: OsString,
    /// What answers `security` for the login's Keychain items.
    pub(super) runner: Arc<dyn CommandRunner + Send + Sync>,
    /// The accounts the CLI may write its Keychain item under: on a Mac, where
    /// the CLI keeps a sign-in in the Keychain; empty elsewhere, where it keeps
    /// a file. A test that brings a stand-in CLI leaves them empty too, and so
    /// never touches the machine's Keychain.
    pub(super) accounts: Vec<String>,
    pub(super) link_wait: Duration,
    pub(super) handoff_grace: Duration,
    pub(super) login_timeout: Duration,
    /// Variables for a stand-in CLI to know what to pretend. Production adds none.
    pub(super) extra_env: Vec<(OsString, OsString)>,
}

impl Launch {
    /// The real CLI on this machine, logins kept in the system temp directory.
    pub(super) fn discover() -> OAuthResult<Self> {
        // Where the CLI keeps the sign-in is the platform's to decide, not
        // SkillStar's: on a Mac it is the Keychain, under `$USER` when it can
        // use that name and under its own fallback otherwise.
        let accounts = if cfg!(target_os = "macos") {
            claude_code_store::keychain_accounts(std::env::var("USER").ok().as_deref())
        } else {
            Vec::new()
        };
        Ok(Self {
            program: cli_program()?,
            scratch_root: std::env::temp_dir(),
            path: ss_core::infra::path_env::enriched_path().into(),
            runner: Arc::new(SystemRunner),
            accounts,
            link_wait: LINK_WAIT,
            handoff_grace: HANDOFF_GRACE,
            login_timeout: LOGIN_TIMEOUT,
            extra_env: Vec::new(),
        })
    }

    /// The CLI as a child process for one login: run inside the login's
    /// directory, told to keep everything there, and given `browser` as the
    /// one to open its link with.
    pub(super) fn command(
        &self,
        dir: &Path,
        told: &str,
        browser: Option<&Path>,
        args: &[&str],
    ) -> Command {
        let mut command = Command::new(&self.program);
        command.args(args).current_dir(dir);
        for (key, value) in login_env(
            std::env::vars_os(),
            OsStr::new(told),
            browser.map(|path| path.as_os_str()),
            &self.path,
            self.accounts.first().map(OsStr::new),
            &self.extra_env,
        ) {
            command.env(key, value);
        }
        command
    }
}

/// The CLI to run: the override when it is set, else the first `claude` on the
/// PATH a desktop app can see.
fn cli_program() -> OAuthResult<PathBuf> {
    if let Some(configured) = std::env::var_os(CLI_OVERRIDE_ENV).filter(|value| !value.is_empty()) {
        let path = PathBuf::from(configured);
        return if is_runnable(&path) {
            Ok(path)
        } else {
            Err(OAuthError::Other(format!(
                "{CLI_OVERRIDE_ENV} 指向的文件不可执行：{}{OTHER_DOORS}",
                path.display()
            )))
        };
    }
    let names: &[&str] = if cfg!(windows) {
        &["claude.exe", "claude.cmd", "claude.bat"]
    } else {
        &["claude"]
    };
    find_on_path(&ss_core::infra::path_env::enriched_path(), names)
        .ok_or_else(|| OAuthError::Other(format!("{NO_CLI}{OTHER_DOORS}")))
}

/// The first runnable `names` hit across `path`, directory by directory.
pub(super) fn find_on_path(path: &str, names: &[&str]) -> Option<PathBuf> {
    const LIST_SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };
    path.split(LIST_SEPARATOR)
        .filter(|directory| !directory.is_empty())
        .map(Path::new)
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| is_runnable(candidate))
}

/// A file that can be run as it is.
fn is_runnable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// The environment one login runs the CLI with: SkillStar's own without the
/// wiring that would point the sign-in elsewhere, and with everything that
/// says where this login keeps itself.
pub(super) fn login_env(
    inherited: impl IntoIterator<Item = (OsString, OsString)>,
    told: &OsStr,
    browser: Option<&OsStr>,
    path: &OsStr,
    user: Option<&OsStr>,
    extra: &[(OsString, OsString)],
) -> Vec<(OsString, OsString)> {
    // The CLI reads its Keychain account off `$USER`. It is told the name
    // rather than left to find one, so the item is known to be found again.
    let names_user = user.is_some();
    let keep = |key: &OsString| {
        let key = key.to_string_lossy();
        !is_listed(&WIRED_ENV, &key)
            && !is_listed(&OWN_ENV, &key)
            && !(names_user && key.eq_ignore_ascii_case("USER"))
    };
    let mut env: Vec<(OsString, OsString)> =
        inherited.into_iter().filter(|(key, _)| keep(key)).collect();
    let mut set = |key: &str, value: &OsStr| {
        env.push((OsString::from(key), value.to_os_string()));
    };
    set("PATH", path);
    set("DISABLE_AUTOUPDATER", OsStr::new("1"));
    set("CLAUDE_CONFIG_DIR", told);
    if let Some(browser) = browser {
        set("BROWSER", browser);
    }
    if let Some(user) = user {
        set("USER", user);
    }
    env.extend_from_slice(extra);
    env
}

fn is_listed(list: &[&str], key: &str) -> bool {
    list.iter().any(|listed| listed.eq_ignore_ascii_case(key))
}
