use super::paths_ext::TARGETS;
use crate::error::{McpHubError, McpHubResult};
use crate::model::{McpAgentTarget, McpFormat, McpServer};
use ss_core::infra::paths::tool_sync_home_override;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Platform directory roots resolved once per operation.
/// When `SKILLSTAR_TOOL_SYNC_HOME` is active (`sandboxed = true`), every resolved path
/// stays strictly inside that directory and host PATH/App probes are suppressed.
#[derive(Debug, Clone)]
pub struct McpPathRoots {
    pub sandboxed: bool,
    pub home_dir: PathBuf,
    pub xdg_config_home: PathBuf,
    pub mac_app_support: PathBuf,
    pub win_app_data: PathBuf,
    pub win_local_app_data: PathBuf,
}

impl McpPathRoots {
    pub fn from_env() -> Self {
        if let Some(sandbox) = tool_sync_home_override() {
            return Self::from_sandbox(sandbox);
        }
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let xdg = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let mac_app_support = home.join("Library").join("Application Support");
        let win_app_data = std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        let win_local_app_data = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"));
        Self {
            sandboxed: false,
            home_dir: home,
            xdg_config_home: xdg,
            mac_app_support,
            win_app_data,
            win_local_app_data,
        }
    }

    pub fn from_sandbox(sandbox: PathBuf) -> Self {
        Self {
            sandboxed: true,
            xdg_config_home: sandbox.join(".config"),
            mac_app_support: sandbox.join("Library").join("Application Support"),
            win_app_data: sandbox.join("AppData").join("Roaming"),
            win_local_app_data: sandbox.join("AppData").join("Local"),
            home_dir: sandbox,
        }
    }

    pub(super) fn env_override(&self, key: &str) -> Option<PathBuf> {
        let val = std::env::var_os(key).filter(|v| !v.is_empty())?;
        let candidate = PathBuf::from(val);
        if !self.sandboxed || candidate.starts_with(&self.home_dir) {
            Some(candidate)
        } else {
            None
        }
    }

    pub(super) fn detect_dir_or_file(
        &self,
        path: &Path,
        binary: Option<&str>,
        mac_app: Option<&str>,
    ) -> bool {
        path.exists()
            || path.parent().is_some_and(|p| p.exists())
            || self.detect_client(binary, mac_app)
    }

    /// The directory Codex keeps its config and the runtimes it bundles in.
    pub(super) fn codex_dir(&self) -> PathBuf {
        self.env_override("CODEX_HOME")
            .unwrap_or_else(|| self.home_dir.join(".codex"))
    }

    pub(super) fn detect_client(&self, binary: Option<&str>, mac_app: Option<&str>) -> bool {
        #[cfg(target_os = "macos")]
        if mac_app.is_some_and(|app| self.home_dir.join("Applications").join(app).exists()) {
            return true;
        }
        if self.sandboxed {
            return false;
        }
        if let Some(bin) = binary
            && which::which(bin).is_ok()
        {
            return true;
        }
        #[cfg(target_os = "macos")]
        if let Some(app_name) = mac_app
            && Path::new("/Applications").join(app_name).exists()
        {
            return true;
        }
        #[cfg(not(target_os = "macos"))]
        let _ = mac_app;
        false
    }
}

/// Resolved configuration files and capabilities for one supported MCP client.
#[derive(Debug, Clone)]
pub struct BuiltInTargetSpec {
    pub id: String,
    pub name: String,
    pub primary_path: PathBuf,
    pub also_paths: Vec<PathBuf>,
    pub claude_settings_path: Option<PathBuf>,
    pub seed_from_path: Option<PathBuf>,
    pub format: McpFormat,
    pub no_cmd_refs: bool,
    pub installed: bool,
    pub shared_here: bool,
    pub supports_tools_off: bool,
    pub supports_startup_timeout: bool,
    pub notes: Option<String>,
}

impl BuiltInTargetSpec {
    /// The files a sync writes a server to. A layered target writes its primary
    /// file alone: the agent applies it over every file in `also_paths`.
    pub fn write_paths(&self) -> Vec<&Path> {
        if self.format.is_layered() {
            vec![self.primary_path.as_path()]
        } else {
            std::iter::once(self.primary_path.as_path())
                .chain(self.also_paths.iter().map(PathBuf::as_path))
                .collect()
        }
    }
}

/// Resolve CLI names and legacy library IDs onto a canonical MCP client ID.
pub fn canonical_agent_id(raw: &str) -> &str {
    let id = raw.trim();
    for (alias, canonical) in [
        ("agy", "antigravity"),
        ("claude-code", "claude"),
        ("deepseek-harness", "dsh"),
        ("grok-build-tui", "grok"),
        ("kiro-cli", "kiro"),
        ("muse", "muse-code"),
    ] {
        if id.eq_ignore_ascii_case(alias) {
            return canonical;
        }
    }
    id
}

pub(crate) fn is_supported_agent(id: &str) -> bool {
    TARGETS.iter().any(|(target, _)| *target == id)
}

/// Whether `server` is one `agent_id` bundles and runs for itself: Codex's CUA
/// node, its runtimes, or its Computer Use bundle. The agent writes that entry
/// and expects to find it as it left it, so SkillStar does not discover, write,
/// withdraw or route it.
pub(crate) fn is_app_owned_internal(roots: &McpPathRoots, agent_id: &str, srv: &McpServer) -> bool {
    if agent_id != "codex" {
        return false;
    }
    let computer_use = roots.codex_dir().join("computer-use");
    let runs_bundled = |value: &str| {
        let norm = value.replace('\\', "/");
        norm.contains("/cua_node/")
            || norm.contains("/openai/codex/runtimes/")
            || Path::new(value).starts_with(&computer_use)
    };
    runs_bundled(&srv.command) || srv.args.iter().any(|arg| runs_bundled(arg))
}

/// Resolve the supported clients in their display order.
pub fn builtin_targets(roots: &McpPathRoots) -> Vec<BuiltInTargetSpec> {
    let mut specs: Vec<_> = TARGETS
        .iter()
        .map(|(id, resolve)| resolve(roots, id))
        .collect();
    mark_shared_paths(&mut specs);
    specs
}

fn mark_shared_paths(specs: &mut [BuiltInTargetSpec]) {
    let mut counts: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for spec in specs.iter() {
        counts
            .entry(spec.primary_path.clone())
            .or_default()
            .insert(spec.id.clone());
    }
    for spec in specs.iter_mut() {
        if counts
            .get(&spec.primary_path)
            .is_some_and(|owners| owners.len() > 1)
        {
            spec.shared_here = true;
        }
    }
}

/// Convert internal specs into serializable GUI/CLI target status summaries.
pub fn detect_agent_targets(roots: &McpPathRoots) -> Vec<McpAgentTarget> {
    builtin_targets(roots)
        .into_iter()
        .map(|s| McpAgentTarget {
            id: s.id,
            name: s.name,
            installed: s.installed,
            shared_here: s.shared_here,
            config_path: s.primary_path.to_string_lossy().to_string(),
            no_remote: !s.format.supports_remote(),
            no_sse: !s.format.supports_sse(),
            format: s.format,
            supports_tools_off: s.supports_tools_off,
            supports_startup_timeout: s.supports_startup_timeout,
            notes: s.notes,
        })
        .collect()
}

/// Look up one canonical MCP target spec by id (handling legacy aliases such as `agy`).
pub fn resolve_target_spec(roots: &McpPathRoots, id: &str) -> McpHubResult<BuiltInTargetSpec> {
    let canon = canonical_agent_id(id);
    builtin_targets(roots)
        .into_iter()
        .find(|s| s.id == canon)
        .ok_or_else(|| McpHubError::UnknownAgent(id.to_string()))
}
