use crate::error::McpHubResult;
use crate::formats::{
    check_transport_warning, read_entries_from_target, remove_server_from_path,
    sync_external_tools_off, sync_servers_at_path, write_server_to_path,
};
use crate::model::{
    AppliedAgentLedger, LibraryFile, McpFormat, McpServer, RemovalScope, SyncWarning, Transport,
};
use crate::targets::paths::is_app_owned_internal;
use crate::targets::{BuiltInTargetSpec, McpPathRoots, builtin_targets};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Synchronize all desired servers & disabled tool rules across every affected agent file
/// while strictly leaving untouched any agent that has neither desired servers nor prior ledger entries.
pub fn sync_library_with_roots(
    roots: &McpPathRoots,
    lib: &mut LibraryFile,
) -> McpHubResult<Vec<SyncWarning>> {
    let specs: BTreeMap<String, BuiltInTargetSpec> = builtin_targets(roots)
        .into_iter()
        .map(|s| (s.id.clone(), s))
        .collect();

    let mut warnings = Vec::new();
    // A server an agent bundles itself is not SkillStar's to write or take away, so
    // it is let go of before anything is written or withdrawn. An entry SkillStar had
    // rewritten as the router's endpoint goes back to the server itself first; one
    // that cannot be rewritten stays in the library until the next sync tries again.
    let released = {
        let LibraryFile { servers, applied, .. } = lib;
        release_agent_owned(roots, servers, |agent_id, srv| {
            unroute_released_entry(&specs, applied, agent_id, srv)
        })
    };

    // Map agent_id -> list of active desired servers (skip paused).
    let mut desired_by_agent: BTreeMap<String, Vec<&McpServer>> = BTreeMap::new();
    for srv in &lib.servers {
        if srv.paused {
            continue;
        }
        for agent_id in &srv.agents {
            desired_by_agent
                .entry(agent_id.clone())
                .or_default()
                .push(srv);
        }
    }

    // Visit ONLY agents present in desired OR present in applied ledger!
    let mut impacted_agents: BTreeSet<String> = desired_by_agent.keys().cloned().collect();
    impacted_agents.extend(lib.applied.keys().cloned());

    // The router's switch and port decide whether a routed server is written
    // as the router's endpoint (an enabled router) or as itself (a disabled
    // one must not leave agents pointing at a port nobody serves).
    let router = ss_core::config::mcp_router::load();
    let mut next_applied: BTreeMap<String, AppliedAgentLedger> = BTreeMap::new();

    for agent_id in impacted_agents {
        let Some(spec) = specs.get(&agent_id) else {
            // Preserve unknown ledger entries instead of dropping blindly.
            if let Some(prev) = lib.applied.get(&agent_id) {
                next_applied.insert(agent_id, prev.clone());
            }
            continue;
        };

        let prev_ledger = lib.applied.get(&agent_id).cloned().unwrap_or_default();
        let desired_list = desired_by_agent.get(&agent_id).cloned().unwrap_or_default();
        let desired_names: BTreeSet<String> = desired_list.iter().map(|s| s.name.clone()).collect();

        let mut agent_paths: Vec<PathBuf> = vec![spec.primary_path.clone()];
        agent_paths.extend(spec.also_paths.iter().cloned());

        let mut retained_mcp: BTreeSet<String> = BTreeSet::new();
        let mut next_tools_off: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        let write_paths = spec.write_paths();
        let can_batch_primary = write_paths.len() == 1
            && !matches!(spec.format, McpFormat::LiveAgent | McpFormat::Dsh);

        if can_batch_primary {
            let primary_path = write_paths[0];
            let mut removals: Vec<String> = Vec::new();
            for old_name in &prev_ledger.mcp {
                if desired_names.contains(old_name) {
                    continue;
                }
                if released
                    .get(&agent_id)
                    .is_some_and(|names| names.contains(old_name))
                {
                    continue;
                }
                removals.push(old_name.clone());
            }

            let routed_entries: Vec<Option<McpServer>> = desired_list
                .iter()
                .map(|srv| routed_entry(roots, srv, spec, &router))
                .collect();
            let mut writes: Vec<(&McpServer, BTreeSet<String>)> =
                Vec::with_capacity(desired_list.len());
            for (srv, routed) in desired_list.iter().zip(routed_entries.iter()) {
                let entry = routed.as_ref().unwrap_or(srv);
                if let Some(w) = check_transport_warning(spec, primary_path, entry) {
                    let incompatible =
                        w.code == "unsupported_remote" || w.code == "unsupported_sse";
                    warnings.push(w);
                    if incompatible && prev_ledger.mcp.contains(&srv.name) {
                        removals.push(srv.name.clone());
                    }
                    continue;
                }
                let prev_srv_tools = prev_ledger
                    .tools_off
                    .get(&srv.name)
                    .cloned()
                    .unwrap_or_default();
                writes.push((entry, prev_srv_tools));
            }

            match sync_servers_at_path(spec, primary_path, &removals, &writes) {
                Ok(batch) => {
                    warnings.extend(batch.warnings);
                    retained_mcp.extend(batch.retained_removals);
                    retained_mcp.extend(batch.succeeded_writes);
                    next_tools_off.extend(batch.applied_tools_off);
                }
                Err(err) => {
                    warnings.push(SyncWarning {
                        agent_id: agent_id.clone(),
                        path: primary_path.display().to_string(),
                        code: "write_failed".to_string(),
                        message: err.to_string(),
                    });
                    retained_mcp.extend(removals.iter().cloned());
                }
            }

            // Withdraw stale servers from any secondary `also_paths`.
            if !spec.also_paths.is_empty() {
                for old_name in &removals {
                    if withdraw_server_from_agent(spec, &spec.also_paths, old_name, &mut warnings) {
                        retained_mcp.insert(old_name.clone());
                    }
                }
            }
        } else {
            // 1. Withdraw entries previously written by SkillStar that are no longer desired (deleted, unticked, or paused).
            for old_name in &prev_ledger.mcp {
                if desired_names.contains(old_name) {
                    continue;
                }
                if released
                    .get(&agent_id)
                    .is_some_and(|names| names.contains(old_name))
                {
                    // Let go of above: the agent's own entry stays on disk, no longer claimed.
                    continue;
                }
                if withdraw_server_from_agent(spec, &agent_paths, old_name, &mut warnings) {
                    retained_mcp.insert(old_name.clone());
                }
            }

            // 2. Write or update desired servers. A routed server reaches this
            // agent as the router's endpoint, not as its own command or URL.
            for srv in &desired_list {
                let prev_srv_tools = prev_ledger
                    .tools_off
                    .get(&srv.name)
                    .cloned()
                    .unwrap_or_default();
                let routed = routed_entry(roots, srv, spec, &router);
                let entry = routed.as_ref().unwrap_or(srv);
                let mut primary_succeeded = false;
                let mut incompatible = false;
                for (p_idx, path) in write_paths.iter().enumerate() {
                    match write_server_to_path(spec, path, entry, &prev_srv_tools) {
                        Ok(outcome) => {
                            if let Some(w) = outcome.warning {
                                let code = w.code.clone();
                                warnings.push(w);
                                if p_idx == 0
                                    && (code == "unsupported_remote" || code == "unsupported_sse")
                                {
                                    incompatible = true;
                                    break;
                                }
                            } else if p_idx == 0 {
                                primary_succeeded = true;
                                if !outcome.applied_tools_off.is_empty() {
                                    next_tools_off
                                        .insert(srv.name.clone(), outcome.applied_tools_off);
                                }
                            }
                        }
                        Err(err) => {
                            warnings.push(SyncWarning {
                                agent_id: agent_id.clone(),
                                path: path.display().to_string(),
                                code: "write_failed".to_string(),
                                message: err.to_string(),
                            });
                        }
                    }
                }
                if incompatible {
                    // If this server was previously written to this agent (e.g. stdio -> http/sse),
                    // withdraw the stale entry from disk so it never becomes an unmanaged ghost.
                    if prev_ledger.mcp.contains(&srv.name)
                        && withdraw_server_from_agent(spec, &agent_paths, &srv.name, &mut warnings)
                    {
                        retained_mcp.insert(srv.name.clone());
                    }
                } else if primary_succeeded {
                    take_over_layers_below(spec, &srv.name, &mut warnings);
                    retained_mcp.insert(srv.name.clone());
                }
            }
        }

        // 3. External tool-disable sync (`claude` permissions.deny / OpenCode-family `tools.*`).
        if matches!(spec.id.as_str(), "claude" | "opencode") {
            let mut desired_external: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for srv in &desired_list {
                if !srv.disabled_tools.is_empty() && retained_mcp.contains(&srv.name) {
                    desired_external.insert(srv.name.clone(), srv.disabled_tools.clone());
                }
            }
            match sync_external_tools_off(spec, &desired_external, &prev_ledger.tools_off) {
                Ok(updated_ext_tools) => {
                    for (srv, set) in updated_ext_tools {
                        next_tools_off.insert(srv, set);
                    }
                }
                Err(err) => warnings.push(SyncWarning {
                    agent_id: agent_id.clone(),
                    path: spec
                        .claude_settings_path
                        .as_ref()
                        .unwrap_or(&spec.primary_path)
                        .display()
                        .to_string(),
                    code: "tools_off_sync_failed".to_string(),
                    message: err.to_string(),
                }),
            }
        }

        if !retained_mcp.is_empty() || !next_tools_off.is_empty() {
            next_applied.insert(
                agent_id,
                AppliedAgentLedger {
                    mcp: retained_mcp,
                    tools_off: next_tools_off,
                },
            );
        }
    }

    lib.applied = next_applied;
    Ok(warnings)
}

/// Take every server off the list of an agent that bundles it itself, and
/// return what was let go of, by agent. A server left with no agent leaves the
/// library. Nothing is written here and the ledger is not touched: the entry in
/// the agent's file is the agent's own, and the sync drops SkillStar's claim on
/// it once it knows not to withdraw the entry.
///
/// `may_go` sees each pair before it is let go of and keeps it by answering
/// `false`; a snapshot, which must not touch a file, answers `true` throughout.
pub(crate) fn release_agent_owned(
    roots: &McpPathRoots,
    servers: &mut Vec<McpServer>,
    mut may_go: impl FnMut(&str, &McpServer) -> bool,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut released: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut orphaned = BTreeSet::new();
    for srv in servers.iter_mut() {
        let bundled: Vec<String> = srv
            .agents
            .iter()
            .filter(|agent_id| is_app_owned_internal(roots, agent_id, srv))
            .cloned()
            .collect();
        for agent_id in bundled {
            if !may_go(&agent_id, srv) {
                continue;
            }
            srv.agents.retain(|id| id != &agent_id);
            released
                .entry(agent_id)
                .or_default()
                .insert(srv.name.clone());
            if srv.agents.is_empty() {
                orphaned.insert(srv.name.clone());
            }
        }
    }
    servers.retain(|srv| !orphaned.contains(&srv.name));
    released
}

/// Whether a pair SkillStar is letting go of may go now.
///
/// The one thing SkillStar may have changed in such an entry is routing. An
/// entry written as the router's endpoint would stop working the moment the
/// router stops carrying it, so the server itself is written back first. Nothing
/// else is written: an entry the agent has since rewritten itself is left alone.
///
/// `false` keeps the pair in the library for the next sync to try again: the
/// entry is the router's and would not rewrite, or the file does not parse and
/// what sits there is unknown. A kept pair is written by the sync that follows,
/// which reports the failure.
fn unroute_released_entry(
    specs: &BTreeMap<String, BuiltInTargetSpec>,
    applied: &BTreeMap<String, AppliedAgentLedger>,
    agent_id: &str,
    srv: &McpServer,
) -> bool {
    let Some(spec) = specs.get(agent_id) else {
        return true;
    };
    let prev_tools_off = applied
        .get(agent_id)
        .and_then(|ledger| ledger.tools_off.get(&srv.name))
        .cloned()
        .unwrap_or_default();
    for path in spec.write_paths() {
        let Ok(entries) = read_entries_from_target(spec, path) else {
            return false;
        };
        let Some(entry) = entries.into_iter().find(|entry| entry.name == srv.name) else {
            continue;
        };
        // Routing is the only way a stdio server reaches an agent as a remote entry.
        if entry.transport.is_remote()
            && !srv.transport.is_remote()
            && write_server_to_path(spec, path, srv, &prev_tools_off).is_err()
        {
            return false;
        }
    }
    true
}

fn withdraw_server_from_agent(
    spec: &crate::targets::BuiltInTargetSpec,
    agent_paths: &[PathBuf],
    server_name: &str,
    warnings: &mut Vec<SyncWarning>,
) -> bool {
    let mut still_present = false;
    for path in agent_paths {
        match remove_server_from_path(spec, path, server_name, RemovalScope::LedgerOwned) {
            Ok(outcome) => {
                if let Some(w) = outcome.warning {
                    if w.code == "foreign_zed_extension" {
                        still_present = true;
                    }
                    warnings.push(w);
                }
            }
            Err(err) => {
                still_present = true;
                warnings.push(SyncWarning {
                    agent_id: spec.id.clone(),
                    path: path.display().to_string(),
                    code: "remove_failed".to_string(),
                    message: err.to_string(),
                });
            }
        }
    }
    still_present
}

/// A layered target must show one row for `server_name`: the one just written to
/// its primary file. Rows of that name in the layers below would register the
/// server a second time, so they go, whoever wrote them. Nothing below is touched
/// before the write above has landed.
fn take_over_layers_below(
    spec: &crate::targets::BuiltInTargetSpec,
    server_name: &str,
    warnings: &mut Vec<SyncWarning>,
) {
    if !spec.format.is_layered() {
        return;
    }
    for path in &spec.also_paths {
        if !path.exists() {
            continue;
        }
        if let Err(err) = remove_server_from_path(spec, path, server_name, RemovalScope::ByName) {
            warnings.push(SyncWarning {
                agent_id: spec.id.clone(),
                path: path.display().to_string(),
                code: "takeover_failed".to_string(),
                message: format!(
                    "'{server_name}' is written to {} but this file still registers it and could not be edited: {err}",
                    spec.primary_path.display()
                ),
            });
        }
    }
}

/// The entry an agent gets for a routed server: the router's endpoint for that
/// agent, with the fields that name the server itself left out of the agent's
/// file (its command, URL and secret headers stay in `library.json`).
///
/// `None` leaves the server direct: routing is off, no router serves the port,
/// the server is not opted in, its transport is legacy SSE (the router proxies
/// only stdio and Streamable HTTP), the target format cannot take a remote server,
/// or the agent bundles the server itself.
fn routed_entry(
    roots: &McpPathRoots,
    server: &McpServer,
    spec: &BuiltInTargetSpec,
    router: &ss_core::config::mcp_router::McpRouterConfig,
) -> Option<McpServer> {
    if is_app_owned_internal(roots, &spec.id, server) {
        return None;
    }
    if !router.enabled
        || !server.route
        || server.transport == Transport::Sse
        || !spec.format.supports_remote()
    {
        return None;
    }
    let mut routed = server.clone();
    routed.transport = Transport::Http;
    routed.url = crate::router::agent_url(router.port, &spec.id);
    routed.command.clear();
    routed.args.clear();
    routed.env.clear();
    routed.headers.clear();
    Some(routed)
}
