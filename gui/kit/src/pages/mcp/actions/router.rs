//! 监控和服务详情共用的路由设置与端点操作。
use super::*;
use crate::pages::mcp::calls_format::{MAX_PORT, MIN_PORT};
use crate::pages::mcp::calls_state::RouterConfigOutcome;
use crate::pages::mcp::state_filters::compatible_route_servers;
use gpui_kit::Context;

fn router_enabled(page: &McpPage) -> bool {
    page.state
        .calls
        .router_status
        .as_ref()
        .is_some_and(|status| status.enabled)
}

impl McpPage {
    pub(in crate::pages::mcp) fn refresh_router_status(&mut self, cx: &mut Context<Self>) {
        if self.bridge.is_none() || self.state.calls.router_busy {
            return;
        }
        let epoch = self.state.calls.begin_router_status();
        self.monitor_job(
            cx,
            |bridge| bridge.router_status(),
            move |page, result, _| {
                let before = page.state.calls.router_status.clone();
                if let Some(message) = page.state.calls.finish_router_status(epoch, result) {
                    toast_error(message);
                    return;
                }
                if let Some(current) = &page.state.calls.router_status {
                    if before.as_ref().is_none_or(|s| s.url != current.url) {
                        page.state.calls_copied = false;
                        page.calls_copy_timer = None;
                    }
                    if before
                        .as_ref()
                        .is_none_or(|s| page.state.calls_port_text == s.port.to_string())
                    {
                        page.state.calls_port_text = current.port.to_string();
                    }
                }
            },
        );
    }
}

fn save_router_config(
    page: &mut McpPage,
    enabled: bool,
    port: Option<u16>,
    cx: &mut Context<McpPage>,
) {
    if page.state.calls.router_busy {
        return;
    }
    if page.bridge.is_none() {
        let status = page
            .state
            .calls
            .router_status
            .get_or_insert_with(Default::default);
        status.enabled = enabled;
        if let Some(port) = port {
            status.port = u32::from(port);
            status.url = format!("http://127.0.0.1:{port}");
            page.state.calls_port_open = false;
            page.state.calls_copied = false;
        }
        return;
    }
    page.state.calls.begin_router_config();
    page.monitor_job(
        cx,
        move |bridge| bridge.set_router_config(enabled, port),
        move |page, result, cx| {
            let previous_url = page
                .state
                .calls
                .router_status
                .as_ref()
                .map(|s| s.url.clone());
            let outcome = page
                .state
                .calls
                .finish_router_config(page.locale, enabled, result);
            if port.is_some() {
                page.state.calls_port_open = false;
                if let Some(status) = &page.state.calls.router_status {
                    page.state.calls_port_text = status.port.to_string();
                }
            }
            if page.state.calls.router_status.as_ref().map(|s| &s.url) != previous_url.as_ref() {
                page.state.calls_copied = false;
                page.calls_copy_timer = None;
            }
            match outcome {
                RouterConfigOutcome::Saved { warning } => {
                    page.schedule_router_settle(cx);
                    if let Some(warning) = warning {
                        toast(warning, ToastTone::Warning);
                    } else {
                        toast_done(page, "callsRouterSavedToast");
                    }
                    refresh_calls(page, cx);
                }
                RouterConfigOutcome::Failed(error) => {
                    toast_error(error);
                    page.refresh_router_status(cx);
                }
            }
        },
    );
}

pub fn toggle_router_enabled(page: &mut McpPage, cx: &mut Context<McpPage>) {
    if page.state.calls.router_status.is_some() {
        save_router_config(page, !router_enabled(page), None, cx);
    }
}

pub fn enable_router(page: &mut McpPage, cx: &mut Context<McpPage>) {
    if !page.state.calls.router_loading && !router_enabled(page) {
        save_router_config(page, true, None, cx);
    }
}

pub fn apply_router_port(page: &mut McpPage, cx: &mut Context<McpPage>) {
    if page.state.calls.router_busy {
        return;
    }
    let Some(status) = page.state.calls.router_status.as_ref() else {
        return;
    };
    let raw = page.state.calls_port_text.trim();
    let Some(port) = raw
        .parse::<u16>()
        .ok()
        .filter(|n| (MIN_PORT..=MAX_PORT).contains(n))
    else {
        if !raw.is_empty() {
            toast_error(ms(page.locale, "callsRouterPortInvalid"));
        }
        page.state.calls_port_text = status.port.to_string();
        cx.notify();
        return;
    };
    page.state.calls_port_text = port.to_string();
    if u32::from(port) == status.port {
        page.state.calls_port_open = false;
    } else {
        save_router_config(page, status.enabled, Some(port), cx);
    }
    cx.notify();
}

/// \`mcp-calls-route-all\` → 为所有可路由的 server 打开 route。
pub fn route_all_compatible(page: &mut McpPage) {
    let targets: Vec<McpServerRecord> = compatible_route_servers(&page.state.servers)
        .into_iter()
        .filter(|server| !server.route)
        .map(|mut server| {
            server.route = true;
            server
        })
        .collect();
    if targets.is_empty() {
        return;
    }
    let count = targets.len();
    match page.bridge.clone() {
        Some(bridge) => match bridge.save_servers(&targets, ConflictStrategy::Replace) {
            Ok(delta) => {
                apply_delta(page, delta);
                toast(
                    msf(
                        page.locale,
                        "callsRouteAllSavedToast",
                        &[("n", &count.to_string())],
                    ),
                    ToastTone::Success,
                );
            }
            Err(error) => toast_error(error),
        },
        None => {
            for target in &targets {
                if let Some(server) = page
                    .state
                    .servers
                    .iter_mut()
                    .find(|server| server.name == target.name)
                {
                    server.route = true;
                }
            }
        }
    }
}

/// \`mcp-calls-quick-route-{name}\` → 单个 server 打开 route。
pub fn quick_route_server(page: &mut McpPage, name: &str, cx: &mut Context<McpPage>) {
    let Some(server) = page.state.servers.iter().find(|server| server.name == name) else {
        return;
    };
    if !server.route && !server.paused {
        set_route(page, name, true, cx);
    }
}

/// mcp-calls-copy（含 mcp-calls-url）→ 把路由端点写进剪贴板。
pub fn copy_calls_url(page: &mut McpPage, cx: &mut gpui_kit::Context<McpPage>) {
    let Some(status) = page.state.calls.router_status.as_ref() else {
        return;
    };
    let url = status.url.clone();
    if url.is_empty() {
        return;
    }
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url));
    page.state.calls_copied = true;
    page.calls_copy_timer = Some(cx.spawn(async move |page, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(1600))
            .await;
        // 页面销毁后无需回收复制提示。
        page.update(cx, |page, cx| {
            page.state.calls_copied = false;
            cx.notify();
        })
        .ok();
    }));
    toast_done(page, "callsUrlCopied");
}
