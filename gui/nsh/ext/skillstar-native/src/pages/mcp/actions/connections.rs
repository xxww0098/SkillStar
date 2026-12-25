//! 连通性探测与路由 / 工具开关：保存都经 [`McpPage::dispatch`] 走域接口，探测一次
//! 最多并发 [`MAX_ACTIVE`] 条（Kit 的 `drain_queue`，上限是
//! [`state_filters::PROBE_ALL_CONCURRENCY`]）。

use super::*;
use crate::pages::mcp::{state_filters::PROBE_ALL_CONCURRENCY, types::CheckResult};

pub(crate) fn probe_all(page: &mut McpPage, cx: &PageCx) {
    for server in &page.state.servers {
        if !server.paused && page.state.probing.insert(server.name.clone()) {
            page.state.probe_queue.push_back(server.name.clone());
        }
    }
    drain_queue(page, cx);
}

pub(crate) fn probe_one(page: &mut McpPage, name: &str, cx: &PageCx) {
    if page.state.probing.insert(name.to_owned()) {
        page.state.probe_queue.push_front(name.to_owned());
        drain_queue(page, cx);
    }
}

fn drain_queue(page: &mut McpPage, cx: &PageCx) {
    const MAX_ACTIVE: usize = PROBE_ALL_CONCURRENCY;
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
        if page.bridge.is_none() {
            page.state.probing.remove(&name);
            continue;
        }
        let Some(server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
            page.state.probing.remove(&name);
            continue;
        };
        let probe_name = name.clone();
        page.dispatch(
            cx,
            move |worker| worker.check_server(&probe_name),
            move |page, result, cx| {
                finish_probe(page, server, result);
                drain_queue(page, cx);
            },
        );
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

fn save(
    page: &mut McpPage,
    updated: McpServerRecord,
    cx: &PageCx,
    saved: impl FnOnce(&mut McpPage, &PageCx) + 'static,
) {
    let original = Some(updated.name.clone());
    if page.bridge.is_none() {
        if let Some(server) = page
            .state
            .servers
            .iter_mut()
            .find(|s| s.name == updated.name)
        {
            *server = updated;
        }
        saved(page, cx);
        return;
    }
    page.dispatch(
        cx,
        move |worker| worker.save_server(&updated, original.as_deref(), ConflictStrategy::Replace),
        move |page, result, cx| match result {
            Ok(delta) => {
                apply_delta(page, delta);
                saved(page, cx);
            }
            Err(error) => toast_error(error),
        },
    );
}

pub(crate) fn set_route(page: &mut McpPage, name: &str, enabled: bool, cx: &PageCx) {
    let Some(mut server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
        return;
    };
    if server.transport == McpTransport::Sse || enabled == server.route {
        return;
    }
    server.route = enabled;
    save(page, server, cx, move |page, cx| {
        toast_done(page, "callsRouteSavedToast");
        if enabled && page.state.calls.ensure_jobs().refresh_router {
            page.refresh_router_status(cx);
        }
    });
}

pub(crate) fn toggle_tool(page: &mut McpPage, name: &str, tool: &str, cx: &PageCx) {
    let Some(mut server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
        return;
    };
    if server.disabled_tools.iter().any(|t| t == tool) {
        server.disabled_tools.retain(|t| t != tool);
    } else {
        server.disabled_tools.push(tool.to_owned());
    }
    save(page, server, cx, |_, _| {});
}
