mod json_extra;
pub mod json_formats;
pub mod paste;
pub mod toml_yaml_formats;

use crate::error::McpHubResult;
use crate::model::{McpFormat, McpServer, RemovalScope, SyncWarning};
use crate::targets::BuiltInTargetSpec;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub use paste::{ParsedPasteResult, parse_pasted_config};

/// Outcome of attempting to write or delete an MCP server inside one target config file.
#[derive(Debug, Clone)]
pub struct FileSyncOutcome {
    pub warning: Option<SyncWarning>,
    pub applied_tools_off: BTreeSet<String>,
}

/// Outcome of batching removals and writes inside a single config file.
#[derive(Debug, Default)]
pub struct BatchFileSyncOutcome {
    pub warnings: Vec<SyncWarning>,
    pub retained_removals: BTreeSet<String>,
    pub succeeded_writes: BTreeSet<String>,
    pub applied_tools_off: BTreeMap<String, BTreeSet<String>>,
}

pub(crate) fn check_transport_warning(
    spec: &BuiltInTargetSpec,
    path: &Path,
    server: &McpServer,
) -> Option<SyncWarning> {
    if !spec.format.supports_remote() && server.transport.is_remote() {
        return Some(SyncWarning {
            agent_id: spec.id.clone(),
            path: path.display().to_string(),
            code: "unsupported_remote".to_string(),
            message: format!(
                "{} only supports stdio MCP servers; skipped '{}'",
                spec.name, server.name
            ),
        });
    }
    if !spec.format.supports_sse() && server.transport == crate::model::Transport::Sse {
        return Some(SyncWarning {
            agent_id: spec.id.clone(),
            path: path.display().to_string(),
            code: "unsupported_sse".to_string(),
            message: format!(
                "{} does not support SSE MCP servers; skipped '{}'",
                spec.name, server.name
            ),
        });
    }
    None
}

/// Batch removals and writes against a single non-layered config file so it is
/// read, parsed, backed up, and atomically written at most once per sync.
pub fn sync_servers_at_path(
    spec: &BuiltInTargetSpec,
    path: &Path,
    removals: &[String],
    writes: &[(&McpServer, BTreeSet<String>)],
) -> McpHubResult<BatchFileSyncOutcome> {
    match spec.format {
        McpFormat::Codex | McpFormat::Grok => {
            toml_yaml_formats::sync_toml_servers_at_path(spec, path, removals, writes)
        }
        McpFormat::Goose | McpFormat::Hermes => {
            toml_yaml_formats::sync_yaml_servers_at_path(spec, path, removals, writes)
        }
        McpFormat::Dsh | McpFormat::LiveAgent => Err(crate::error::McpHubError::InvalidServer(
            "format does not support batched single-file sync".to_string(),
        )),
        _ => json_formats::sync_json_servers_at_path(spec, path, removals, writes),
    }
}

/// Read all MCP server entries currently defined in an agent's config file (lossless read-only).
pub fn read_entries_from_target(
    spec: &BuiltInTargetSpec,
    path: &Path,
) -> McpHubResult<Vec<McpServer>> {
    match spec.format {
        McpFormat::Codex | McpFormat::Grok => toml_yaml_formats::read_toml_servers(spec, path),
        McpFormat::Goose | McpFormat::Hermes | McpFormat::Dsh => {
            toml_yaml_formats::read_yaml_servers(spec, path)
        }
        _ => json_formats::read_json_servers(spec, path),
    }
}

/// Losslessly write or update a single MCP server entry in an agent's config file.
pub fn write_server_to_path(
    spec: &BuiltInTargetSpec,
    path: &Path,
    server: &McpServer,
    prev_tools_off: &BTreeSet<String>,
) -> McpHubResult<FileSyncOutcome> {
    if let Some(warning) = check_transport_warning(spec, path, server) {
        return Ok(FileSyncOutcome {
            warning: Some(warning),
            applied_tools_off: BTreeSet::new(),
        });
    }

    match spec.format {
        McpFormat::Codex | McpFormat::Grok => {
            toml_yaml_formats::write_toml_server(spec, path, server, prev_tools_off)
        }
        McpFormat::Goose | McpFormat::Hermes | McpFormat::Dsh => {
            toml_yaml_formats::write_yaml_server(spec, path, server, prev_tools_off)
        }
        _ => json_formats::write_json_server(spec, path, server, prev_tools_off),
    }
}

/// Remove one MCP server entry from an agent's config file.
///
/// `LedgerOwned` withdrawals take only what SkillStar wrote under that name;
/// `ByName` takes every row naming the server, whoever wrote it: the entry the
/// user picked from `foundServers`, or the rows a sync takes over.
/// Formats that key entries by name treat both alike; DSH does not (see `edit::dsh_patch`).
pub fn remove_server_from_path(
    spec: &BuiltInTargetSpec,
    path: &Path,
    server_name: &str,
    scope: RemovalScope,
) -> McpHubResult<FileSyncOutcome> {
    match spec.format {
        McpFormat::Codex | McpFormat::Grok => {
            toml_yaml_formats::remove_toml_server(spec, path, server_name)
        }
        McpFormat::Goose | McpFormat::Hermes | McpFormat::Dsh => {
            toml_yaml_formats::remove_yaml_server(spec, path, server_name, scope)
        }
        _ => json_formats::remove_json_server(spec, path, server_name),
    }
}

/// Names among `managed` whose server this file still registers with a row
/// SkillStar does not own. A layered target would then load the server twice;
/// the other formats key entries by name and cannot hold two of them.
pub fn shadowed_managed_names(
    spec: &BuiltInTargetSpec,
    path: &Path,
    managed: &BTreeSet<String>,
) -> McpHubResult<Vec<String>> {
    if !spec.format.is_layered() {
        return Ok(Vec::new());
    }
    toml_yaml_formats::dsh_shadowed_names(path, managed)
}

/// Sync external tool-disable maps (`claude` permissions.deny / `opencode` `tools`)
/// while retaining every user-managed rule not tracked in `prev_ledger`.
pub fn sync_external_tools_off(
    spec: &BuiltInTargetSpec,
    desired_by_server: &BTreeMap<String, Vec<String>>,
    prev_ledger: &BTreeMap<String, BTreeSet<String>>,
) -> McpHubResult<BTreeMap<String, BTreeSet<String>>> {
    match spec.id.as_str() {
        "claude" => {
            let Some(settings_path) = &spec.claude_settings_path else {
                return Ok(BTreeMap::new());
            };
            json_formats::sync_claude_settings_deny(
                settings_path,
                desired_by_server,
                prev_ledger,
            )
        }
        "opencode" => json_formats::sync_opencode_tools_map(
            &spec.primary_path,
            desired_by_server,
            prev_ledger,
        ),
        _ => Ok(BTreeMap::new()),
    }
}

/// Render a standalone project-level configuration snippet for the requested format.
pub fn encode_project_snippet(
    format: McpFormat,
    no_cmd_refs: bool,
    servers: &[&McpServer],
) -> String {
    match format {
        McpFormat::Codex | McpFormat::Grok => toml_yaml_formats::encode_toml_project_snippet(format, servers),
        _ => json_extra::encode_json_project_snippet(format, no_cmd_refs, servers),
    }
}
