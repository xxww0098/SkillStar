use super::*;
use crate::pages::mcp::types::CheckResult;
use gpui_kit::Context;

pub fn probe_all(page: &mut McpPage, cx: &mut Context<McpPage>) {
    for server in &page.state.servers {
        if !server.paused && page.state.probing.insert(server.name.clone()) {
            page.state.probe_queue.push_back(server.name.clone());
        }
    }
    drain_queue(page, cx);
}

pub fn probe_one(page: &mut McpPage, name: &str, cx: &mut Context<McpPage>) {
    if page.state.probing.insert(name.to_owned()) {
        page.state.probe_queue.push_front(name.to_owned());
        drain_queue(page, cx);
    }
}

fn drain_queue(page: &mut McpPage, cx: &mut Context<McpPage>) {
    const MAX_ACTIVE: usize = 4;
    while page
        .state
        .probing
        .len()
        .saturating_sub(page.state.probe_queue.len())
        < MAX_ACTIVE
    {
        let Some(name) = page.state.probe_queue.pop_front() else {
            break;
        };
        let server = page.state.servers.iter().find(|s| s.name == name).cloned();
        let (Some(bridge), Some(server)) = (page.bridge.clone(), server) else {
            page.state.probing.remove(&name);
            continue;
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(
                cx,
                move || worker.check_server(&name),
                move |page, result, cx| {
                    finish_probe(page, server, result);
                    drain_queue(page, cx);
                },
            );
        } else {
            finish_probe(page, server, bridge.check_server(&name));
        }
    }
}

fn finish_probe(page: &mut McpPage, server: McpServerRecord, result: Result<CheckResult, String>) {
    page.state.probing.remove(&server.name);
    if page
        .state
        .servers
        .iter()
        .any(|s| s.name == server.name && same_server_config(s, &server))
    {
        page.state.probe_results.insert(
            server.name,
            result.unwrap_or_else(|error| CheckResult {
                error: Some(error),
                ..Default::default()
            }),
        );
    }
}

fn save(page: &mut McpPage, updated: McpServerRecord) -> bool {
    if let Some(bridge) = &page.bridge {
        match bridge.save_server(&updated, Some(&updated.name), ConflictStrategy::Replace) {
            Ok(delta) => apply_delta(page, delta),
            Err(error) => {
                toast_error(error);
                return false;
            }
        }
    } else if let Some(server) = page
        .state
        .servers
        .iter_mut()
        .find(|s| s.name == updated.name)
    {
        *server = updated;
    }
    true
}

pub fn set_route(page: &mut McpPage, name: &str, enabled: bool, cx: &mut Context<McpPage>) {
    let Some(mut server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
        return;
    };
    if server.transport == McpTransport::Sse || enabled == server.route {
        return;
    }
    server.route = enabled;
    if save(page, server) {
        toast_done(page, "callsRouteSavedToast");
        if enabled && page.state.calls.ensure_jobs().refresh_router {
            page.refresh_router_status(cx);
        }
    }
}

pub fn toggle_tool(page: &mut McpPage, name: &str, tool: &str) {
    let Some(mut server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
        return;
    };
    if server.disabled_tools.iter().any(|t| t == tool) {
        server.disabled_tools.retain(|t| t != tool);
    } else {
        server.disabled_tools.push(tool.to_owned());
    }
    save(page, server);
}
