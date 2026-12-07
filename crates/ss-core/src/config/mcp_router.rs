//! MCP router preference: whether the loopback router serves, and on which port.
//!
//! The router itself is `ss-mcp-hub::router`; the GUI process supervises it
//! (`ss-app::mcp_router`) and `skillstar mcp route` runs it in the foreground.
//! A routed server reaches an agent as `http://127.0.0.1:<port>/mcp/<agent>`,
//! so the port is part of every synced agent config: changing it re-syncs.
//!
//! Off by default: an always-on local server is opt-in
//! (docs/features/mcp-router/README.md).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Port used when the file is missing, unreadable, or names an unusable port.
pub const DEFAULT_PORT: u16 = 27316;

/// Lowest port the router accepts: below this a bind needs root on Unix.
pub const MIN_PORT: u16 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct McpRouterConfig {
    /// Serve the loopback MCP router while the application runs.
    pub enabled: bool,
    /// Loopback port the router binds (and the one routed agent entries name).
    pub port: u16,
}

impl Default for McpRouterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
        }
    }
}

/// A port the router can bind and write into agent configs.
pub fn resolve_port(port: u16) -> u16 {
    if port >= MIN_PORT { port } else { DEFAULT_PORT }
}

fn config_path() -> PathBuf {
    crate::infra::paths::mcp_router_config_path()
}

/// Load the preference; a missing or broken file is the default, as a stored
/// unusable port falls back to [`DEFAULT_PORT`].
pub fn load() -> McpRouterConfig {
    load_at(&config_path())
}

pub fn load_at(path: &Path) -> McpRouterConfig {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return McpRouterConfig::default();
    };
    let mut config: McpRouterConfig = serde_json::from_str(&raw).unwrap_or_default();
    config.port = resolve_port(config.port);
    config
}

pub fn save(config: &McpRouterConfig) -> Result<()> {
    save_at(&config_path(), config)
}

pub fn save_at(path: &Path, config: &McpRouterConfig) -> Result<()> {
    let config = McpRouterConfig {
        enabled: config.enabled,
        port: resolve_port(config.port),
    };
    let content = serde_json::to_string_pretty(&config)?;
    crate::infra::fs_ops::atomic_write(path, content.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_disabled_on_the_default_port() {
        let dir = tempfile::tempdir().unwrap();
        let config = load_at(&dir.path().join("absent.json"));
        assert!(!config.enabled);
        assert_eq!(config.port, DEFAULT_PORT);
    }

    #[test]
    fn stored_unusable_port_falls_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp_router.json");
        std::fs::write(&path, r#"{"enabled":true,"port":80}"#).unwrap();
        let config = load_at(&path);
        assert!(config.enabled);
        assert_eq!(config.port, DEFAULT_PORT);
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp_router.json");
        save_at(
            &path,
            &McpRouterConfig {
                enabled: true,
                port: 28100,
            },
        )
        .unwrap();
        let config = load_at(&path);
        assert!(config.enabled);
        assert_eq!(config.port, 28100);
    }

    #[test]
    fn broken_json_is_off() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp_router.json");
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(load_at(&path), McpRouterConfig::default());
    }
}
