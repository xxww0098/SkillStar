//! Where each client keeps the credential it serves, as pure functions over an
//! injected environment.
//!
//! Nothing here reads the real home directory: PathRoots::from_env is the only
//! function that looks at the process environment, and
//! SKILLSTAR_TOOL_SYNC_HOME always wins over every client's own override, so a
//! test can never read or write a developer's real ~/.codex, ~/.claude or
//! Cursor database. The path table itself is host-independent: the tests
//! construct every platform variant.

use std::path::PathBuf;

use ss_core::infra::paths::{home_dir, tool_sync_home_override};

/// Which desktop layout the paths follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    Macos,
    Windows,
    Linux,
}

/// The OS this binary was built for.
pub fn current_desktop_os() -> DesktopOs {
    #[cfg(target_os = "macos")]
    {
        DesktopOs::Macos
    }
    #[cfg(target_os = "windows")]
    {
        DesktopOs::Windows
    }
    #[cfg(target_os = "linux")]
    {
        DesktopOs::Linux
    }
}

/// Everything the client paths are resolved against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRoots {
    /// SKILLSTAR_TOOL_SYNC_HOME: the sandbox root that replaces the home
    /// directory for external tool config. Always wins.
    pub sandbox_home: Option<PathBuf>,
    /// The user's home directory.
    pub home: PathBuf,
    /// CODEX_HOME, when the Codex CLI was told to keep its state elsewhere.
    pub codex_home: Option<PathBuf>,
    /// CLAUDE_CONFIG_DIR, when Claude Code was told to keep its state elsewhere.
    pub claude_config_dir: Option<PathBuf>,
    /// GROK_HOME, when the Grok CLI was told to keep its state elsewhere.
    pub grok_home: Option<PathBuf>,
    /// The Qoder CN CLI's config directory, resolved the way that CLI
    /// resolves it (see [`qoder_cn_config_dir`]).
    pub qoder_cn_config_dir: Option<PathBuf>,
    /// APPDATA (Windows only; absence falls back to <home>/AppData/Roaming).
    pub app_data: Option<PathBuf>,
    /// XDG_CONFIG_HOME (Linux only; absence falls back to <home>/.config).
    pub xdg_config_home: Option<PathBuf>,
    /// XDG_DATA_HOME. The devin CLI reads it on macOS and Linux; absence
    /// falls back to <home>/.local/share. The sandbox still wins.
    pub xdg_data_home: Option<PathBuf>,
    /// OPENCODE_DB，官方客户端被告知把凭据库放到别处时：一个文件名（落在它自己的数据
    /// 目录里），或一条完整路径。测试沙箱不认它，它可能指到开发机的真库。
    pub opencode_db: Option<PathBuf>,
    /// DSH_HOME，官方客户端 DeepSeek Harness 被告知把它的状态放到别处时。沙箱不认它。
    pub dsh_home: Option<PathBuf>,
    /// Which platform layout to follow.
    pub os: DesktopOs,
}

impl PathRoots {
    /// Resolve from the process environment.
    pub fn from_env() -> Self {
        let home = home_dir();
        Self {
            sandbox_home: tool_sync_home_override(),
            qoder_cn_config_dir: qoder_cn_config_dir_from_env(
                non_empty_env("QODERCN_CONFIG_DIR"),
                non_empty_env("QODERCN_CLI_HOME"),
                non_empty_var("QODERCN_CONFIG_DIR_NAME"),
                &home,
            ),
            home,
            codex_home: non_empty_env("CODEX_HOME"),
            claude_config_dir: non_empty_env("CLAUDE_CONFIG_DIR"),
            grok_home: non_empty_env("GROK_HOME"),
            app_data: non_empty_env("APPDATA"),
            xdg_config_home: non_empty_env("XDG_CONFIG_HOME"),
            xdg_data_home: non_empty_env("XDG_DATA_HOME"),
            opencode_db: non_empty_env("OPENCODE_DB"),
            dsh_home: non_empty_env("DSH_HOME"),
            os: current_desktop_os(),
        }
    }

    /// Roots for one platform and home, with no overrides at all.
    pub fn for_os(os: DesktopOs, home: impl Into<PathBuf>) -> Self {
        Self {
            sandbox_home: None,
            qoder_cn_config_dir: None,
            home: home.into(),
            codex_home: None,
            claude_config_dir: None,
            grok_home: None,
            app_data: None,
            xdg_config_home: None,
            xdg_data_home: None,
            opencode_db: None,
            dsh_home: None,
            os,
        }
    }

    /// The home directory client config is resolved under: the sandbox when it
    /// is set, the real home otherwise.
    pub(crate) fn tool_home(&self) -> &std::path::Path {
        self.sandbox_home.as_deref().unwrap_or(self.home.as_path())
    }
}

fn non_empty_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The Codex CLI's home: sandbox, then CODEX_HOME, then ~/.codex.
pub fn codex_home(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots.tool_home().join(".codex");
    }
    if let Some(codex_home) = &roots.codex_home {
        return codex_home.clone();
    }
    roots.home.join(".codex")
}

/// The file Codex reads its OAuth credential from.
pub fn codex_auth_path(roots: &PathRoots) -> PathBuf {
    codex_home(roots).join("auth.json")
}

/// Claude Code's config directory: sandbox, then CLAUDE_CONFIG_DIR, then
/// ~/.claude.
pub fn claude_config_dir(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots.tool_home().join(".claude");
    }
    if let Some(config_dir) = &roots.claude_config_dir {
        return config_dir.clone();
    }
    roots.home.join(".claude")
}

/// The file Claude Code reads its OAuth credential from.
pub fn claude_credentials_path(roots: &PathRoots) -> PathBuf {
    claude_config_dir(roots).join(".credentials.json")
}

/// The Grok CLI's home: sandbox, then GROK_HOME, then ~/.grok.
///
/// The CLI honours GROK_HOME itself, so a user who moved it must be followed;
/// the test sandbox still wins over both, or a test would write into it.
pub fn grok_home(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots.tool_home().join(".grok");
    }
    if let Some(grok_home) = &roots.grok_home {
        return grok_home.clone();
    }
    roots.home.join(".grok")
}

/// The file the Grok CLI reads its OAuth login from.
pub fn grok_auth_path(roots: &PathRoots) -> PathBuf {
    grok_home(roots).join("auth.json")
}

/// The Qoder CN CLI's config directory: sandbox, then what the CLI's own
/// overrides resolve to, then ~/.qoder-cn.
///
/// The CLI honours its overrides itself, so a user who moved the directory
/// must be followed; the test sandbox still wins over all of them.
pub fn qoder_cn_config_dir(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots.tool_home().join(".qoder-cn");
    }
    roots
        .qoder_cn_config_dir
        .clone()
        .unwrap_or_else(|| roots.home.join(".qoder-cn"))
}

/// The Qoder CN CLI's plain login store: the file its device sign-in reads
/// and writes (it keeps a second, encrypted store under `.auth`, which is
/// not ours to touch).
pub fn qoder_cn_credentials_path(roots: &PathRoots) -> PathBuf {
    qoder_cn_config_dir(roots).join("qoder_oauth_creds.json")
}

/// The Qoder CN CLI's config directory from its three overrides, in the
/// CLI's own order: `QODERCN_CONFIG_DIR` replaces the whole directory; else
/// `QODERCN_CLI_HOME` (the home by default) joined with
/// `QODERCN_CONFIG_DIR_NAME` (`.qoder-cn` by default). Pure, so the chain is
/// tested without the environment.
fn qoder_cn_config_dir_from_env(
    config_dir: Option<PathBuf>,
    cli_home: Option<PathBuf>,
    dir_name: Option<String>,
    home: &std::path::Path,
) -> Option<PathBuf> {
    if config_dir.is_some() {
        return config_dir;
    }
    Some(
        cli_home
            .unwrap_or_else(|| home.to_path_buf())
            .join(dir_name.unwrap_or_else(|| ".qoder-cn".to_string())),
    )
}

fn non_empty_var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// An Electron/VS Code-derived app's user-data directory under the platform's
/// app-data root, with the sandbox always winning.
fn ide_user_data_dir(roots: &PathRoots, app_dir: &str) -> PathBuf {
    match roots.os {
        DesktopOs::Macos => roots
            .tool_home()
            .join("Library")
            .join("Application Support")
            .join(app_dir),
        DesktopOs::Windows => match (&roots.sandbox_home, &roots.app_data) {
            (None, Some(app_data)) => app_data.join(app_dir),
            _ => roots
                .tool_home()
                .join("AppData")
                .join("Roaming")
                .join(app_dir),
        },
        DesktopOs::Linux => match (&roots.sandbox_home, &roots.xdg_config_home) {
            (None, Some(xdg)) => xdg.join(app_dir),
            _ => roots.tool_home().join(".config").join(app_dir),
        },
    }
}

/// Devin Desktop's state database.
///
/// The 2026-06 rebrand moved the Electron user-data directory from `Windsurf`
/// to `Devin`; an installation that has not taken the OTA update still keeps
/// the old directory, so an existing database wins over the new name and a
/// fresh machine gets the new name.
pub fn devin_desktop_state_db_path(roots: &PathRoots) -> PathBuf {
    let devin = ide_user_data_dir(roots, "Devin")
        .join("User")
        .join("globalStorage")
        .join("state.vscdb");
    let legacy = ide_user_data_dir(roots, "Windsurf")
        .join("User")
        .join("globalStorage")
        .join("state.vscdb");
    if devin.is_file() {
        return devin;
    }
    if legacy.is_file() {
        return legacy;
    }
    devin
}

/// The directory the `devin` CLI keeps its own sign-in in.
///
/// The CLI resolves this the same way on macOS and Linux: `$XDG_DATA_HOME/devin`,
/// else `~/.local/share/devin`. Windows is `%APPDATA%\devin`. A test sandbox
/// replaces the home and ignores both overrides, so a test cannot write the
/// developer's real credentials.toml.
pub fn devin_cli_data_dir(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots
            .tool_home()
            .join(".local")
            .join("share")
            .join("devin");
    }
    match roots.os {
        DesktopOs::Windows => match &roots.app_data {
            Some(app_data) => app_data.join("devin"),
            None => roots
                .tool_home()
                .join("AppData")
                .join("Roaming")
                .join("devin"),
        },
        DesktopOs::Macos | DesktopOs::Linux => match &roots.xdg_data_home {
            Some(xdg) => xdg.join("devin"),
            None => roots
                .tool_home()
                .join(".local")
                .join("share")
                .join("devin"),
        },
    }
}

/// `credentials.toml` as `devin auth login` writes it.
pub fn devin_cli_credentials_path(roots: &PathRoots) -> PathBuf {
    devin_cli_data_dir(roots).join("credentials.toml")
}

/// OpenCode's data directory: `$XDG_DATA_HOME/opencode`, else `~/.local/share/opencode`,
/// the same on every platform (the official client does not read APPDATA). The
/// sandbox still wins.
pub fn opencode_data_dir(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots
            .tool_home()
            .join(".local")
            .join("share")
            .join("opencode");
    }
    match &roots.xdg_data_home {
        Some(xdg) => xdg.join("opencode"),
        None => roots.home.join(".local").join("share").join("opencode"),
    }
}

/// OpenCode's credential database: `opencode.db` in its data directory, unless
/// `OPENCODE_DB` names another file. Resolved the way the official client
/// resolves it: a bare file name lands in the data directory, a full path is
/// itself. The sandbox ignores the override.
pub fn opencode_db_path(roots: &PathRoots) -> PathBuf {
    let data_dir = opencode_data_dir(roots);
    if roots.sandbox_home.is_some() {
        return data_dir.join("opencode.db");
    }
    match &roots.opencode_db {
        Some(name) if !name.is_absolute() => data_dir.join(name),
        Some(path) => path.clone(),
        None => data_dir.join("opencode.db"),
    }
}

/// Kiro's Electron user-data directory: sandbox, then the platform's app-data
/// root (the same layout every VS Code-derived app uses).
pub fn kiro_user_data_dir(roots: &PathRoots) -> PathBuf {
    ide_user_data_dir(roots, "Kiro")
}

/// DeepSeek Harness（官方客户端）的主目录：沙箱，然后 `DSH_HOME`，然后 `~/.dsh`。各平台都
/// 在主目录下，不看 APPDATA。官方客户端自己认 `DSH_HOME`，挪过目录的用户要跟过去；测试
/// 沙箱压过它。
pub fn dsh_home(roots: &PathRoots) -> PathBuf {
    if roots.sandbox_home.is_some() {
        return roots.tool_home().join(".dsh");
    }
    roots
        .dsh_home
        .clone()
        .unwrap_or_else(|| roots.home.join(".dsh"))
}

/// The file DeepSeek Harness keeps its logins and saved API keys in.
pub fn dsh_credentials_path(roots: &PathRoots) -> PathBuf {
    dsh_home(roots).join(".credentials.yaml")
}

/// Kiro's own profile file: the identity its window shows.
pub fn kiro_profile_path(roots: &PathRoots) -> PathBuf {
    kiro_user_data_dir(roots).join("profile.json")
}

/// The editor database Kiro caches its usage panel in.
pub fn kiro_state_db_path(roots: &PathRoots) -> PathBuf {
    kiro_user_data_dir(roots)
        .join("User")
        .join("globalStorage")
        .join("state.vscdb")
}

/// The AWS SSO cache Kiro keeps its login in (`~/.aws/sso/cache` on every OS).
///
/// Kiro keeps `kiro-auth-token.json` here, not in the app-data directory,
/// so this is the file a switch has to own.
pub fn aws_sso_cache_dir(roots: &PathRoots) -> PathBuf {
    roots.tool_home().join(".aws").join("sso").join("cache")
}

/// The single global Kiro login file.
pub fn kiro_auth_token_path(roots: &PathRoots) -> PathBuf {
    aws_sso_cache_dir(roots).join("kiro-auth-token.json")
}

/// CLIProxyAPI 的凭据目录（它的 `auth-dir`）：沙箱，然后 `~/.cli-proxy-api`，各平台都在
/// 主目录下。这是 CPA 自己的默认值；它的 `config.yaml` 没有固定位置也没有环境变量，自定义过
/// `auth-dir` 的由用户在页签里把目录填进来，这里不猜。只读，见 `crate::pool`。
pub fn cli_proxy_api_auth_dir(roots: &PathRoots) -> PathBuf {
    roots.tool_home().join(".cli-proxy-api")
}

/// ZCode's data root: sandbox, then the `dataBaseDir` its setting.json names
/// (a replacement home, so the root becomes `{dataBaseDir}/.zcode`), then ~/.zcode.
///
/// The default lives under the home on every platform: ZCode is not an
/// app-data application.
pub fn zcode_home(roots: &PathRoots) -> PathBuf {
    let default = roots.tool_home().join(".zcode");
    if roots.sandbox_home.is_some() {
        return default;
    }
    read_zcode_data_base_dir(&default)
        .map(|dir| dir.join(".zcode"))
        .unwrap_or(default)
}

/// ZCode's credentials file: every value in it is an `enc:v1` blob.
pub fn zcode_credentials_path(roots: &PathRoots) -> PathBuf {
    zcode_home(roots).join("v2").join("credentials.json")
}

/// ZCode's settings file (`v2/setting.json`): the provider family modes live here.
pub fn zcode_settings_path(roots: &PathRoots) -> PathBuf {
    zcode_home(roots).join("v2").join("setting.json")
}

/// ZCode's telemetry state: the official client's `deviceMid` sits here.
pub fn zcode_telemetry_path(roots: &PathRoots) -> PathBuf {
    zcode_home(roots).join("v2").join("telemetry-state.json")
}

/// `dataBaseDir` from a ZCode setting.json, when it is a non-empty string.
fn read_zcode_data_base_dir(home: &std::path::Path) -> Option<PathBuf> {
    let body = std::fs::read_to_string(home.join("v2").join("setting.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&body).ok()?;
    let dir = value.get("dataBaseDir")?.as_str()?.trim();
    (!dir.is_empty()).then(|| PathBuf::from(dir))
}

/// Cursor's user-data directory: sandbox, then the platform's app-data root.
pub fn cursor_user_data_dir(roots: &PathRoots) -> PathBuf {
    ide_user_data_dir(roots, "Cursor")
}

/// The SQLite database Cursor keeps its session in.
pub fn cursor_state_db_path(roots: &PathRoots) -> PathBuf {
    cursor_user_data_dir(roots)
        .join("User")
        .join("globalStorage")
        .join("state.vscdb")
}

/// Antigravity's user-data directory: sandbox, then the platform's app-data
/// root. The IDE keeps its editor state there, the same layout VS Code uses.
pub fn antigravity_user_data_dir(roots: &PathRoots) -> PathBuf {
    ide_user_data_dir(roots, "Antigravity IDE")
}

/// The database Antigravity keeps its OAuth session in (the legacy IDE store).
pub fn antigravity_state_db_path(roots: &PathRoots) -> PathBuf {
    antigravity_user_data_dir(roots)
        .join("User")
        .join("globalStorage")
        .join("state.vscdb")
}

/// The Gemini home Antigravity's newer builds also read a token file from:
/// sandbox, then ~/.gemini.
pub fn antigravity_gemini_dir(roots: &PathRoots) -> PathBuf {
    roots.tool_home().join(".gemini")
}

/// WorkBuddy 客户端（`CodeBuddyExtension`）的登录文件，官方 `getSharedAuthDirectory`
/// 的落点：各平台的本地数据根，不是 app-data 根（Windows 在 `AppData\Local` 而不是
/// `Roaming`）。文件名是产品的 `authentication.id`，国内版桌面端是
/// `workbuddy-desktop`。
///
/// 凭据保护关闭时文件里是明文令牌；开启时受保护的字段是 `$wbEncrypted` 信封，主密钥从
/// 用户装的客户端程序里读（见 `switch::workbuddy`）。
pub fn workbuddy_auth_path(roots: &PathRoots) -> PathBuf {
    let local_data = match roots.os {
        DesktopOs::Macos => roots.tool_home().join("Library").join("Application Support"),
        DesktopOs::Windows => roots.tool_home().join("AppData").join("Local"),
        DesktopOs::Linux => roots.tool_home().join(".local").join("share"),
    };
    local_data
        .join("CodeBuddyExtension")
        .join("Data")
        .join("Public")
        .join("auth")
        .join("workbuddy-desktop.info")
}

/// WorkBuddy 客户端的 Electron Framework：凭据保护的主密钥从它这里读（见
/// `switch::workbuddy_build`）。沙箱里只认沙箱里的那一份；否则先看用户目录下自己装的，
/// 再看 `/Applications`。读得出密钥包的只有 arm64 的 macOS 程序，别的平台没有可读的。
pub(super) fn workbuddy_framework(roots: &PathRoots) -> Option<PathBuf> {
    const INSIDE_BUNDLE: &str =
        "Contents/Frameworks/Electron Framework.framework/Versions/A/Electron Framework";
    let bundle = |base: PathBuf| base.join("Applications").join("WorkBuddy.app").join(INSIDE_BUNDLE);
    let candidates: Vec<PathBuf> = match &roots.sandbox_home {
        Some(_) => vec![bundle(roots.tool_home().to_path_buf())],
        None if cfg!(target_os = "macos") => vec![bundle(roots.home.clone()), bundle(PathBuf::from("/"))],
        None => Vec::new(),
    };
    candidates
        .into_iter()
        .find(|candidate| std::fs::metadata(candidate).is_ok_and(|metadata| metadata.is_file()))
}

#[cfg(test)]
mod tests {
    use super::{
        DesktopOs, PathRoots, antigravity_gemini_dir, antigravity_state_db_path,
        antigravity_user_data_dir, aws_sso_cache_dir, claude_config_dir, claude_credentials_path,
        codex_auth_path, codex_home, cursor_state_db_path, cursor_user_data_dir,
        cli_proxy_api_auth_dir, devin_cli_credentials_path, devin_desktop_state_db_path,
        dsh_credentials_path,
        grok_auth_path, grok_home, kiro_auth_token_path, kiro_profile_path, kiro_state_db_path,
        opencode_db_path, qoder_cn_config_dir, qoder_cn_config_dir_from_env,
        qoder_cn_credentials_path, workbuddy_auth_path, zcode_credentials_path, zcode_home,
        zcode_settings_path,
    };
    use std::path::PathBuf;

    fn roots(os: DesktopOs) -> PathRoots {
        PathRoots::for_os(os, PathBuf::from("/home/dev"))
    }

    #[test]
    fn codex_prefers_the_sandbox_then_its_own_override_then_home() {
        let mut plain = roots(DesktopOs::Macos);
        assert_eq!(codex_home(&plain), PathBuf::from("/home/dev/.codex"));
        assert_eq!(
            codex_auth_path(&plain),
            PathBuf::from("/home/dev/.codex/auth.json")
        );

        plain.codex_home = Some(PathBuf::from("/opt/codex"));
        assert_eq!(codex_home(&plain), PathBuf::from("/opt/codex"));
        assert_eq!(
            codex_auth_path(&plain),
            PathBuf::from("/opt/codex/auth.json")
        );

        // The test sandbox wins over CODEX_HOME: a developer who exported
        // CODEX_HOME must still never see a test write into it.
        plain.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(codex_home(&plain), PathBuf::from("/sandbox/.codex"));
    }

    #[test]
    fn claude_prefers_the_sandbox_then_its_own_override_then_home() {
        let mut plain = roots(DesktopOs::Linux);
        assert_eq!(
            claude_credentials_path(&plain),
            PathBuf::from("/home/dev/.claude/.credentials.json")
        );

        plain.claude_config_dir = Some(PathBuf::from("/opt/claude"));
        assert_eq!(
            claude_credentials_path(&plain),
            PathBuf::from("/opt/claude/.credentials.json")
        );

        plain.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(claude_config_dir(&plain), PathBuf::from("/sandbox/.claude"));
    }

    #[test]
    fn cursor_follows_each_platform_app_data_root() {
        assert_eq!(
            cursor_state_db_path(&roots(DesktopOs::Macos)),
            PathBuf::from("/home/dev/Library/Application Support/Cursor/User/globalStorage/state.vscdb")
        );

        let mut windows = roots(DesktopOs::Windows);
        assert_eq!(
            cursor_user_data_dir(&windows),
            PathBuf::from("/home/dev/AppData/Roaming/Cursor")
        );
        windows.app_data = Some(PathBuf::from("C:/Users/dev/AppData/Roaming"));
        assert_eq!(
            cursor_user_data_dir(&windows),
            PathBuf::from("C:/Users/dev/AppData/Roaming/Cursor")
        );

        let mut linux = roots(DesktopOs::Linux);
        assert_eq!(
            cursor_user_data_dir(&linux),
            PathBuf::from("/home/dev/.config/Cursor")
        );
        linux.xdg_config_home = Some(PathBuf::from("/xdg"));
        assert_eq!(cursor_user_data_dir(&linux), PathBuf::from("/xdg/Cursor"));
        assert_eq!(
            cursor_state_db_path(&linux),
            PathBuf::from("/xdg/Cursor/User/globalStorage/state.vscdb")
        );
    }

    #[test]
    fn antigravity_follows_each_platform_app_data_root() {
        assert_eq!(
            antigravity_state_db_path(&roots(DesktopOs::Macos)),
            PathBuf::from(
                "/home/dev/Library/Application Support/Antigravity IDE/User/globalStorage/state.vscdb"
            )
        );
        assert_eq!(
            antigravity_gemini_dir(&roots(DesktopOs::Macos)),
            PathBuf::from("/home/dev/.gemini")
        );

        let mut windows = roots(DesktopOs::Windows);
        assert_eq!(
            antigravity_user_data_dir(&windows),
            PathBuf::from("/home/dev/AppData/Roaming/Antigravity IDE")
        );
        windows.app_data = Some(PathBuf::from("C:/Users/dev/AppData/Roaming"));
        assert_eq!(
            antigravity_user_data_dir(&windows),
            PathBuf::from("C:/Users/dev/AppData/Roaming/Antigravity IDE")
        );

        let mut linux = roots(DesktopOs::Linux);
        assert_eq!(
            antigravity_user_data_dir(&linux),
            PathBuf::from("/home/dev/.config/Antigravity IDE")
        );
        linux.xdg_config_home = Some(PathBuf::from("/xdg"));
        assert_eq!(
            antigravity_state_db_path(&linux),
            PathBuf::from("/xdg/Antigravity IDE/User/globalStorage/state.vscdb")
        );
        assert_eq!(
            antigravity_gemini_dir(&linux),
            PathBuf::from("/home/dev/.gemini"),
            "the Gemini home is not a config root; it always sits under the home"
        );
    }

    #[test]
    fn devin_desktop_prefers_an_existing_database_and_then_the_new_name() {
        let temp = tempfile::tempdir().expect("temp");
        let mut roots = PathRoots::for_os(DesktopOs::Macos, temp.path().join("home"));
        let devin = temp
            .path()
            .join("home/Library/Application Support/Devin/User/globalStorage/state.vscdb");
        let legacy = temp
            .path()
            .join("home/Library/Application Support/Windsurf/User/globalStorage/state.vscdb");
        // 两个都没有：用新名字（不猜）。
        assert_eq!(devin_desktop_state_db_path(&roots), devin);

        // 只有旧目录（没升 OTA）：用旧的。
        std::fs::create_dir_all(legacy.parent().expect("dir")).expect("dir");
        std::fs::write(&legacy, b"").expect("legacy db");
        assert_eq!(devin_desktop_state_db_path(&roots), legacy);

        // 两个都在：新的优先。
        std::fs::create_dir_all(devin.parent().expect("dir")).expect("dir");
        std::fs::write(&devin, b"").expect("devin db");
        assert_eq!(devin_desktop_state_db_path(&roots), devin);

        // 沙箱压住一切。
        roots.sandbox_home = Some(temp.path().join("sandbox"));
        assert!(
            devin_desktop_state_db_path(&roots).starts_with(temp.path().join("sandbox")),
            "the sandbox must win"
        );
    }

    #[test]
    fn devin_cli_credentials_follow_xdg_then_home_and_the_sandbox_wins() {
        let mut macos = roots(DesktopOs::Macos);
        assert_eq!(
            devin_cli_credentials_path(&macos),
            PathBuf::from("/home/dev/.local/share/devin/credentials.toml")
        );
        macos.xdg_data_home = Some(PathBuf::from("/xdg"));
        assert_eq!(
            devin_cli_credentials_path(&macos),
            PathBuf::from("/xdg/devin/credentials.toml")
        );
        macos.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(
            devin_cli_credentials_path(&macos),
            PathBuf::from("/sandbox/.local/share/devin/credentials.toml")
        );

        let mut linux = roots(DesktopOs::Linux);
        linux.xdg_data_home = Some(PathBuf::from("/xdg-data"));
        assert_eq!(
            devin_cli_credentials_path(&linux),
            PathBuf::from("/xdg-data/devin/credentials.toml")
        );

        let mut windows = roots(DesktopOs::Windows);
        assert_eq!(
            devin_cli_credentials_path(&windows),
            PathBuf::from("/home/dev/AppData/Roaming/devin/credentials.toml")
        );
        windows.app_data = Some(PathBuf::from("/appdata"));
        windows.xdg_data_home = Some(PathBuf::from("/xdg-ignored-on-windows"));
        assert_eq!(
            devin_cli_credentials_path(&windows),
            PathBuf::from("/appdata/devin/credentials.toml")
        );
    }

    #[test]
    fn zcode_follows_its_own_setting_json_and_the_sandbox_wins() {
        let temp = tempfile::tempdir().expect("temp");
        let mut roots = PathRoots::for_os(DesktopOs::Macos, temp.path().join("home"));
        assert_eq!(zcode_home(&roots), temp.path().join("home/.zcode"));
        assert_eq!(
            zcode_credentials_path(&roots),
            temp.path().join("home/.zcode/v2/credentials.json")
        );

        // dataBaseDir 是一个"替代 home"，所以根变成 {dataBaseDir}/.zcode。
        let base = temp.path().join("elsewhere");
        let setting = temp.path().join("home/.zcode/v2/setting.json");
        std::fs::create_dir_all(setting.parent().expect("dir")).expect("dir");
        // serde_json 转义 Windows 路径里的反斜杠；手拼的 JSON 在那里不是合法转义。
        std::fs::write(
            &setting,
            serde_json::json!({ "dataBaseDir": base }).to_string(),
        )
        .expect("setting");
        assert_eq!(zcode_home(&roots), base.join(".zcode"));
        assert_eq!(
            zcode_settings_path(&roots),
            base.join(".zcode/v2/setting.json")
        );

        // 沙箱压过 dataBaseDir：测试不许被 JSON 拽出沙箱。
        roots.sandbox_home = Some(temp.path().join("sandbox"));
        assert_eq!(
            zcode_home(&roots),
            temp.path().join("sandbox/.zcode")
        );
    }

    #[test]
    fn kiro_keeps_its_login_in_the_aws_cache_and_its_profile_in_app_data() {
        let macos = roots(DesktopOs::Macos);
        assert_eq!(
            kiro_auth_token_path(&macos),
            PathBuf::from("/home/dev/.aws/sso/cache/kiro-auth-token.json")
        );
        assert_eq!(
            aws_sso_cache_dir(&macos),
            PathBuf::from("/home/dev/.aws/sso/cache")
        );
        assert_eq!(
            kiro_profile_path(&macos),
            PathBuf::from("/home/dev/Library/Application Support/Kiro/profile.json")
        );
        assert_eq!(
            kiro_state_db_path(&macos),
            PathBuf::from(
                "/home/dev/Library/Application Support/Kiro/User/globalStorage/state.vscdb"
            )
        );

        let mut sandboxed = roots(DesktopOs::Windows);
        sandboxed.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(
            kiro_auth_token_path(&sandboxed),
            PathBuf::from("/sandbox/.aws/sso/cache/kiro-auth-token.json")
        );
        assert_eq!(
            kiro_profile_path(&sandboxed),
            PathBuf::from("/sandbox/AppData/Roaming/Kiro/profile.json")
        );
    }

    #[test]
    fn workbuddy_keeps_its_login_in_the_local_data_root_of_each_platform() {
        assert_eq!(
            workbuddy_auth_path(&roots(DesktopOs::Macos)),
            PathBuf::from(
                "/home/dev/Library/Application Support/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info"
            )
        );
        // Windows 在 Local 而不是 Roaming：官方按 os.homedir() 拼，不看 APPDATA。
        let mut windows = roots(DesktopOs::Windows);
        windows.app_data = Some(PathBuf::from("C:/Users/dev/AppData/Roaming"));
        assert_eq!(
            workbuddy_auth_path(&windows),
            PathBuf::from(
                "/home/dev/AppData/Local/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info"
            )
        );
        assert_eq!(
            workbuddy_auth_path(&roots(DesktopOs::Linux)),
            PathBuf::from(
                "/home/dev/.local/share/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info"
            )
        );
    }

    #[test]
    fn grok_prefers_the_sandbox_then_grok_home_then_the_dot_grok_dir() {
        let mut roots = roots(DesktopOs::Macos);
        assert_eq!(grok_home(&roots), PathBuf::from("/home/dev/.grok"));
        assert_eq!(
            grok_auth_path(&roots),
            PathBuf::from("/home/dev/.grok/auth.json")
        );

        roots.grok_home = Some(PathBuf::from("/opt/grok"));
        assert_eq!(grok_auth_path(&roots), PathBuf::from("/opt/grok/auth.json"));

        // 沙箱压过 GROK_HOME：导出了 GROK_HOME 的开发者也不该被测试写进去。
        roots.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(grok_auth_path(&roots), PathBuf::from("/sandbox/.grok/auth.json"));
    }

    #[test]
    fn qoder_cn_prefers_the_sandbox_then_its_own_override_then_the_dot_qoder_cn_dir() {
        let mut roots = roots(DesktopOs::Windows);
        assert_eq!(
            qoder_cn_config_dir(&roots),
            PathBuf::from("/home/dev/.qoder-cn")
        );
        assert_eq!(
            qoder_cn_credentials_path(&roots),
            PathBuf::from("/home/dev/.qoder-cn/qoder_oauth_creds.json")
        );

        roots.qoder_cn_config_dir = Some(PathBuf::from("/opt/qoder-cn"));
        assert_eq!(
            qoder_cn_credentials_path(&roots),
            PathBuf::from("/opt/qoder-cn/qoder_oauth_creds.json")
        );

        // 沙箱压过 CLI 自己的覆盖：导出了 QODERCN_CONFIG_DIR 的开发者也不该被测试写进去。
        roots.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(
            qoder_cn_credentials_path(&roots),
            PathBuf::from("/sandbox/.qoder-cn/qoder_oauth_creds.json")
        );
    }

    #[test]
    fn qoder_cn_follows_the_cli_config_directory_chain() {
        let home = PathBuf::from("/home/dev");
        assert_eq!(
            qoder_cn_config_dir_from_env(None, None, None, &home),
            Some(PathBuf::from("/home/dev/.qoder-cn"))
        );
        assert_eq!(
            qoder_cn_config_dir_from_env(None, Some(PathBuf::from("/opt/cli-home")), None, &home),
            Some(PathBuf::from("/opt/cli-home/.qoder-cn"))
        );
        assert_eq!(
            qoder_cn_config_dir_from_env(None, None, Some(".mine".to_string()), &home),
            Some(PathBuf::from("/home/dev/.mine"))
        );
        assert_eq!(
            qoder_cn_config_dir_from_env(
                None,
                Some(PathBuf::from("/opt/cli-home")),
                Some(".mine".to_string()),
                &home
            ),
            Some(PathBuf::from("/opt/cli-home/.mine"))
        );
        // 整目录覆盖压过另外两个。
        assert_eq!(
            qoder_cn_config_dir_from_env(
                Some(PathBuf::from("/etc/qoder")),
                Some(PathBuf::from("/opt/cli-home")),
                Some(".mine".to_string()),
                &home
            ),
            Some(PathBuf::from("/etc/qoder"))
        );
    }

    #[test]
    fn opencode_follows_xdg_data_home_then_its_own_override() {
        let mut roots = roots(DesktopOs::Windows);
        // 官方客户端在每个平台上都读 XDG_DATA_HOME，不看 APPDATA。
        roots.app_data = Some(PathBuf::from("/real-app-data"));
        assert_eq!(
            opencode_db_path(&roots),
            PathBuf::from("/home/dev/.local/share/opencode/opencode.db")
        );
        roots.xdg_data_home = Some(PathBuf::from("/real-xdg-data"));
        assert_eq!(
            opencode_db_path(&roots),
            PathBuf::from("/real-xdg-data/opencode/opencode.db")
        );
        // OPENCODE_DB：裸文件名落在数据目录里，完整路径就是它自己。
        roots.opencode_db = Some(PathBuf::from("opencode-next.db"));
        assert_eq!(
            opencode_db_path(&roots),
            PathBuf::from("/real-xdg-data/opencode/opencode-next.db")
        );
        roots.opencode_db = Some(PathBuf::from("/elsewhere/custom.db"));
        assert_eq!(
            opencode_db_path(&roots),
            PathBuf::from("/elsewhere/custom.db")
        );

        // 沙箱压过两者：导出了 OPENCODE_DB 的开发者也不会被测试写进去。
        roots.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(
            opencode_db_path(&roots),
            PathBuf::from("/sandbox/.local/share/opencode/opencode.db")
        );
    }

    #[test]
    fn deepseek_harness_keeps_its_logins_in_the_dsh_dir_under_the_home_on_every_platform() {
        for os in [DesktopOs::Macos, DesktopOs::Windows, DesktopOs::Linux] {
            assert_eq!(
                dsh_credentials_path(&roots(os)),
                PathBuf::from("/home/dev/.dsh/.credentials.yaml"),
                "{os:?}: the official client does not look at APPDATA or XDG"
            );
        }
        // 官方客户端自己认 DSH_HOME：挪过目录的用户要跟过去。
        let mut moved = roots(DesktopOs::Linux);
        moved.dsh_home = Some(PathBuf::from("/opt/dsh"));
        assert_eq!(
            dsh_credentials_path(&moved),
            PathBuf::from("/opt/dsh/.credentials.yaml")
        );
        // 沙箱压过 DSH_HOME：测试不会写进开发机真实的 ~/.dsh。
        moved.sandbox_home = Some(PathBuf::from("/sandbox"));
        assert_eq!(
            dsh_credentials_path(&moved),
            PathBuf::from("/sandbox/.dsh/.credentials.yaml")
        );
    }

    #[test]
    fn the_sandbox_root_wins_on_every_platform() {
        for os in [DesktopOs::Macos, DesktopOs::Windows, DesktopOs::Linux] {
            let mut sandboxed = roots(os);
            sandboxed.sandbox_home = Some(PathBuf::from("/sandbox"));
            sandboxed.app_data = Some(PathBuf::from("/real-app-data"));
            sandboxed.xdg_config_home = Some(PathBuf::from("/real-xdg"));
            sandboxed.xdg_data_home = Some(PathBuf::from("/real-xdg-data"));
            sandboxed.codex_home = Some(PathBuf::from("/real-codex"));
            sandboxed.claude_config_dir = Some(PathBuf::from("/real-claude"));
            sandboxed.grok_home = Some(PathBuf::from("/real-grok"));
            sandboxed.qoder_cn_config_dir = Some(PathBuf::from("/real-qoder-cn"));
            sandboxed.opencode_db = Some(PathBuf::from("/real-opencode/opencode.db"));
            sandboxed.dsh_home = Some(PathBuf::from("/real-dsh"));
            for path in [
                opencode_db_path(&sandboxed),
                dsh_credentials_path(&sandboxed),
                cli_proxy_api_auth_dir(&sandboxed),
                codex_auth_path(&sandboxed),
                claude_credentials_path(&sandboxed),
                cursor_state_db_path(&sandboxed),
                antigravity_state_db_path(&sandboxed),
                antigravity_gemini_dir(&sandboxed),
                grok_auth_path(&sandboxed),
                kiro_auth_token_path(&sandboxed),
                kiro_profile_path(&sandboxed),
                workbuddy_auth_path(&sandboxed),
                qoder_cn_credentials_path(&sandboxed),
                zcode_credentials_path(&sandboxed),
                devin_cli_credentials_path(&sandboxed),
            ] {
                assert!(
                    path.starts_with("/sandbox"),
                    "{os:?} escaped the sandbox: {}",
                    path.display()
                );
            }
        }
    }
}
