use crate::error::{McpHubError, McpHubResult};
use crate::formats::{read_entries_from_target, remove_server_from_path, shadowed_managed_names};
use crate::model::{FoundServer, LibraryFile, RemovalScope, SyncWarning};
use crate::targets::paths::is_app_owned_internal;
use crate::targets::{McpPathRoots, builtin_targets, resolve_target_spec};
use std::collections::BTreeSet;

/// Scan every file an agent composes for MCP servers SkillStar does not manage,
/// filtering out entries owned by SkillStar's ledger and client-bundled internals (e.g. Codex runtimes).
/// A server is reported once per agent, from the first file that registers it.
pub fn discover_found_servers(
    roots: &McpPathRoots,
    lib: &LibraryFile,
) -> (Vec<FoundServer>, Vec<SyncWarning>) {
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    let mut seen_paths: BTreeSet<std::path::PathBuf> = BTreeSet::new();

    for spec in builtin_targets(roots) {
        // A standalone Cursor installation can have the same file as Grok Build.
        if spec.id == "grok-build-desktop" && !spec.installed {
            continue;
        }
        if !spec.primary_path.exists() && !spec.also_paths.iter().any(|p| p.exists()) {
            continue;
        }
        if !seen_paths.insert(spec.primary_path.clone()) && spec.also_paths.is_empty() {
            // Multiple agents sharing the exact same file path report unmanaged servers once on the first canonical owner.
            continue;
        }
        let mut managed: BTreeSet<String> = lib
            .applied
            .get(&spec.id)
            .map(|ledger| ledger.mcp.iter().cloned().collect())
            .unwrap_or_default();
        managed.extend(
            lib.servers
                .iter()
                .filter(|s| !s.paused && s.agents.iter().any(|a| a == &spec.id))
                .map(|s| s.name.clone()),
        );

        let paths = std::iter::once(&spec.primary_path).chain(spec.also_paths.iter());
        let mut seen_names_for_agent: BTreeSet<String> = BTreeSet::new();

        for path in paths {
            if !path.exists() {
                continue;
            }
            match read_entries_from_target(&spec, path) {
                Ok(entries) => {
                    for srv in entries {
                        if is_app_owned_internal(roots, &spec.id, &srv)
                            || managed.contains(&srv.name)
                        {
                            continue;
                        }
                        if seen_names_for_agent.insert(srv.name.clone()) {
                            found.push(FoundServer {
                                agent_id: spec.id.clone(),
                                agent_name: spec.name.clone(),
                                config_path: path.to_string_lossy().to_string(),
                                format: spec.format,
                                server: srv,
                            });
                        }
                    }
                }
                Err(err) => warnings.push(SyncWarning {
                    agent_id: spec.id.clone(),
                    path: path.display().to_string(),
                    code: "discover_parse_failed".to_string(),
                    message: err.to_string(),
                }),
            }
            // A managed server that a row SkillStar did not write still registers would load twice.
            if let Ok(shadowed) = shadowed_managed_names(&spec, path, &managed) {
                for name in shadowed {
                    warnings.push(SyncWarning {
                        agent_id: spec.id.clone(),
                        path: path.display().to_string(),
                        code: "managed_row_shadowed".to_string(),
                        message: format!(
                            "{} also loads '{name}' from this file, a row SkillStar did not write; it collides with the managed server. Sync to take the row over.",
                            spec.name
                        ),
                    });
                }
            }
        }
    }

    (found, warnings)
}

/// Remove an unmanaged MCP entry from an agent's config files with rolling backup protection.
///
/// The user picked this entry by name, so it goes whoever wrote it, from every file
/// the agent composes, except an entry the agent bundles itself: that one is refused.
/// Each file is read back afterwards: an entry that survived is
/// reported, never passed off as removed.
pub fn remove_unmanaged_server(
    roots: &McpPathRoots,
    agent_id: &str,
    server_name: &str,
) -> McpHubResult<Vec<SyncWarning>> {
    let spec = resolve_target_spec(roots, agent_id)?;
    let mut paths = vec![spec.primary_path.clone()];
    paths.extend(spec.also_paths.iter().cloned());
    // An entry the agent bundles itself is the agent's own, whoever asks for it to go.
    let bundled = paths.iter().filter(|path| path.exists()).any(|path| {
        read_entries_from_target(&spec, path)
            .map(|entries| {
                entries.iter().any(|srv| {
                    srv.name == server_name && is_app_owned_internal(roots, &spec.id, srv)
                })
            })
            .unwrap_or(false)
    });
    if bundled {
        return Err(McpHubError::AgentOwnedInternal {
            agent: spec.id.clone(),
            server: server_name.to_string(),
        });
    }
    let mut warnings = Vec::new();
    for path in paths {
        if !path.exists() {
            continue;
        }
        let outcome = remove_server_from_path(&spec, &path, server_name, RemovalScope::ByName);
        // A refusal already says why the entry is still there.
        let refused = match outcome {
            Ok(outcome) => match outcome.warning {
                Some(warning) => {
                    warnings.push(warning);
                    true
                }
                None => false,
            },
            Err(err) => {
                warnings.push(SyncWarning {
                    agent_id: spec.id.clone(),
                    path: path.display().to_string(),
                    code: "remove_failed".to_string(),
                    message: err.to_string(),
                });
                true
            }
        };
        let remains = read_entries_from_target(&spec, &path)
            .map(|entries| entries.iter().any(|srv| srv.name == server_name))
            .unwrap_or(true);
        if remains && !refused {
            warnings.push(SyncWarning {
                agent_id: spec.id.clone(),
                path: path.display().to_string(),
                code: "remove_found_incomplete".to_string(),
                message: format!(
                    "'{server_name}' is still configured in {}; remove that entry by hand",
                    path.display()
                ),
            });
        }
    }
    Ok(warnings)
}
