//! The external MCP client registry, in picker order.

use super::paths::{BuiltInTargetSpec, McpPathRoots};
use crate::model::McpFormat;
use std::path::{Path, PathBuf};

type ResolveTarget = fn(&McpPathRoots, &str) -> BuiltInTargetSpec;

pub(super) const TARGETS: &[(&str, ResolveTarget)] = &[
    ("grok-build-desktop", |roots, id| {
        // The desktop app shares Cursor's config. The file alone cannot identify the installed app.
        let path = roots.home_dir.join(".cursor/mcp.json");
        let mut target = roots.target(
            id,
            "Grok Build",
            McpFormat::Cursor,
            path,
            None,
            None,
        );
        target.installed = roots.detect_client(Some("grok-build"), Some("Grok Build.app"))
            || (cfg!(windows)
                && roots
                    .win_local_app_data
                    .join("Programs/Grok Build/Grok Build.exe")
                    .is_file());
        target
    }),
    ("grok", |roots, id| {
        let dir = roots
            .env_override("GROK_HOME")
            .unwrap_or_else(|| roots.home_dir.join(".grok"));
        roots.target(
            id,
            "Grok",
            McpFormat::Grok,
            dir.join("config.toml"),
            Some("grok"),
            None,
        )
    }),
    ("codex", |roots, id| {
        roots.target(
            id,
            "Codex",
            McpFormat::Codex,
            roots.codex_dir().join("config.toml"),
            Some("codex"),
            Some("Codex.app"),
        )
    }),
    ("claude", |roots, id| {
        let (path, settings) = match roots.env_override("CLAUDE_CONFIG_DIR") {
            Some(dir) => (dir.join(".claude.json"), dir.join("settings.json")),
            None => (
                roots.home_dir.join(".claude.json"),
                roots.home_dir.join(".claude/settings.json"),
            ),
        };
        let mut target = roots.target(
            id,
            "Claude Code",
            McpFormat::Claude,
            path,
            Some("claude"),
            None,
        );
        target.installed = target.primary_path.exists()
            || settings.parent().is_some_and(Path::is_dir)
            || roots.detect_client(Some("claude"), None);
        target.claude_settings_path = Some(settings);
        target.supports_tools_off = true;
        target
    }),
    ("antigravity", |roots, id| {
        let path = roots.home_dir.join(".gemini/config/mcp_config.json");
        let mut target = roots.target(
            id,
            "Antigravity",
            McpFormat::Antigravity,
            path,
            Some("antigravity"),
            Some("Antigravity.app"),
        );
        target.installed |= roots.home_dir.join(".gemini/antigravity").exists();
        target
    }),
    ("opencode", |roots, id| {
        let dir = roots
            .env_override("OPENCODE_CONFIG_DIR")
            .unwrap_or_else(|| roots.xdg_config_home.join("opencode"));
        let path = existing_or_default(
            &dir,
            &["opencode.jsonc", "opencode.json", "config.json"],
            "opencode.json",
        );
        roots.target(
            id,
            "OpenCode",
            McpFormat::OpenCode,
            path,
            Some("opencode"),
            None,
        )
    }),
    ("pi", |roots, id| {
        let dir = roots
            .env_override("PI_CODING_AGENT_DIR")
            .unwrap_or_else(|| roots.home_dir.join(".pi/agent"));
        let native = dir.join("mcp.json");
        let adapter = dir.join("mcp-adapter.json");
        let (path, format) = if !native.exists() && adapter.exists() {
            (adapter, McpFormat::Pi)
        } else {
            (native, McpFormat::PiNative)
        };
        roots.target(id, "Pi", format, path, Some("pi"), None)
    }),
    ("omp", |roots, id| {
        let dir = roots
            .env_override("OMP_CODING_AGENT_DIR")
            .or_else(|| roots.env_override("PI_CONFIG_DIR").map(|d| d.join("agent")))
            .unwrap_or_else(|| roots.home_dir.join(".omp/agent"));
        roots.target(
            id,
            "omp",
            McpFormat::Omp,
            dir.join("mcp.json"),
            Some("omp"),
            None,
        )
    }),
    ("zcode", |roots, id| {
        let path = roots.home_dir.join(".zcode/cli/config.json");
        roots.target(
            id,
            "ZCode",
            McpFormat::ZCode,
            path,
            Some("zcode"),
            Some("ZCode.app"),
        )
    }),
    ("workbuddy", |roots, id| {
        let dir = roots
            .env_override("WORKBUDDY_CONFIG_DIR")
            .unwrap_or_else(|| roots.home_dir.join(".workbuddy"));
        roots.target(
            id,
            "Workbuddy CN",
            McpFormat::Claude,
            dir.join("mcp.json"),
            Some("workbuddy"),
            Some("WorkBuddy.app"),
        )
    }),
    ("devin", |roots, id| {
        let dir = if cfg!(windows) {
            &roots.win_app_data
        } else {
            &roots.xdg_config_home
        };
        roots.target(
            id,
            "Devin",
            McpFormat::Devin,
            dir.join("devin/mcp_config.json"),
            Some("devin"),
            Some("Devin.app"),
        )
    }),
    ("dsh", dsh_target),
    ("muse-code", |roots, id| {
        let path = roots.xdg_config_home.join("muse/settings.json");
        roots.target(id, "Muse Code", McpFormat::Muse, path, Some("muse"), None)
    }),
    ("amp", |roots, id| {
        let dir = roots.xdg_config_home.join("amp");
        let path = existing_or_default(&dir, &["settings.json", "settings.jsonc"], "settings.json");
        roots.target(id, "Amp", McpFormat::Amp, path, Some("amp"), None)
    }),
    ("kiro", |roots, id| {
        let path = roots.home_dir.join(".kiro/settings/mcp.json");
        let mut target = roots.target(
            id,
            "Kiro",
            McpFormat::Kiro,
            path,
            Some("kiro-cli"),
            Some("Kiro.app"),
        );
        target.installed |= roots.home_dir.join(".kiro").is_dir();
        target
    }),
];

impl McpPathRoots {
    fn target(
        &self,
        id: &str,
        name: &str,
        format: McpFormat,
        primary_path: PathBuf,
        binary: Option<&str>,
        mac_app: Option<&str>,
    ) -> BuiltInTargetSpec {
        BuiltInTargetSpec {
            id: id.into(),
            name: name.into(),
            installed: self.detect_dir_or_file(&primary_path, binary, mac_app),
            primary_path,
            also_paths: Vec::new(),
            claude_settings_path: None,
            seed_from_path: None,
            format,
            no_cmd_refs: false,
            shared_here: false,
            supports_tools_off: matches!(format, McpFormat::Codex | McpFormat::OpenCode),
            supports_startup_timeout: matches!(format, McpFormat::Codex | McpFormat::Muse),
            notes: None,
        }
    }
}

fn existing_or_default(dir: &Path, candidates: &[&str], default: &str) -> PathBuf {
    candidates
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join(default))
}

fn dsh_target(roots: &McpPathRoots, id: &str) -> BuiltInTargetSpec {
    let dir = roots
        .env_override("DSH_HOME")
        .unwrap_or_else(|| roots.home_dir.join(".dsh"));
    let mut target = roots.target(
        id,
        "DeepSeek Harness",
        McpFormat::Dsh,
        dir.join("cordis.patch.yml"),
        Some("dsh"),
        None,
    );
    // DSH composes each profile's patch with the home layer. Old installs also wrote config.yaml.
    if let Ok(entries) = std::fs::read_dir(dir.join("profiles")) {
        target.also_paths = entries
            .flatten()
            .map(|e| e.path().join("cordis.patch.yml"))
            .filter(|p| p.exists())
            .collect();
        target.also_paths.sort();
    }
    let legacy = dir.join("config.yaml");
    if legacy.exists() {
        target.also_paths.push(legacy);
    }
    target
}
