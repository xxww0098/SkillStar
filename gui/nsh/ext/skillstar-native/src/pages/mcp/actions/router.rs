//! 监控和服务详情共用的路由设置与端点操作。

use super::*;
use crate::pages::mcp::{
    calls_format::{MAX_PORT, MIN_PORT},
    calls_state::RouterConfigOutcome,
    state_filters::compatible_route_servers,
};

fn router_enabled(page: &McpPage) -> bool {
    page.state
        .calls
        .router_status
        .as_ref()
        .is_some_and(|status| status.enabled)
}

/// 收回「端点已复制」：URL 一变，角标就该消失（Kit 直接置 false 并丢定时任务，
/// nsh 用代数门让旧定时器醒来自己退出）。
fn drop_calls_copy(page: &mut McpPage) {
    page.state.calls_copied = false;
    page.state.calls_copy_epoch = page.state.calls_copy_epoch.wrapping_add(1);
}

impl McpPage {
    pub(crate) fn refresh_router_status(&mut self, cx: &PageCx) {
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
                let current = page.state.calls.router_status.clone();
                if let Some(current) = current {
                    if before.as_ref().is_none_or(|s| s.url != current.url) {
                        drop_calls_copy(page);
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

    /// 保存路由配置成功后，等 4 秒复查一次状态（supervisor 绑定端口要一点时间）。
    /// 再保存一次就把旧的定时器过期掉（Kit 的 `schedule_router_settle`）。
    pub(crate) fn schedule_router_settle(&mut self, cx: &PageCx) {
        let Some(delay) = self.state.calls.take_router_settle() else {
            return;
        };
        self.router_settle_epoch = self.router_settle_epoch.wrapping_add(1);
        let epoch = self.router_settle_epoch;
        cx.spawn_with(move |cx| async move {
            timer(std::time::Duration::from_millis(delay)).await;
            let stale = cx.update(|page| page.router_settle_epoch != epoch);
            if stale {
                return;
            }
            cx.with(McpPage::refresh_router_status);
            cx.notify();
        });
    }
}

fn save_router_config(page: &mut McpPage, enabled: bool, port: Option<u16>, cx: &PageCx) {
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
            drop_calls_copy(page);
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
                drop_calls_copy(page);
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

pub(crate) fn toggle_router_enabled(page: &mut McpPage, cx: &PageCx) {
    if page.state.calls.router_status.is_some() {
        save_router_config(page, !router_enabled(page), None, cx);
    }
}

pub(crate) fn enable_router(page: &mut McpPage, cx: &PageCx) {
    if !page.state.calls.router_loading && !router_enabled(page) {
        save_router_config(page, true, None, cx);
    }
}

pub(crate) fn apply_router_port(page: &mut McpPage, cx: &PageCx) {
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

/// `mcp-calls-route-all` → 为所有可路由的 server 打开 route。
pub(crate) fn route_all_compatible(page: &mut McpPage, cx: &PageCx) {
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
    if page.bridge.is_none() {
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
        return;
    }
    page.dispatch(
        cx,
        move |worker| worker.save_servers(&targets, ConflictStrategy::Replace),
        move |page, result, _cx| match result {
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
    );
}

/// `mcp-calls-quick-route-{name}` → 单个 server 打开 route。
pub(crate) fn quick_route_server(page: &mut McpPage, name: &str, cx: &PageCx) {
    let Some(server) = page.state.servers.iter().find(|server| server.name == name) else {
        return;
    };
    if !server.route && !server.paused {
        set_route(page, name, true, cx);
    }
}

/// mcp-calls-copy（含 mcp-calls-url）→ 把路由端点写进剪贴板。
pub(crate) fn copy_calls_url(page: &mut McpPage, cx: &PageCx) {
    let Some(status) = page.state.calls.router_status.as_ref() else {
        return;
    };
    let url = status.url.clone();
    if url.is_empty() {
        return;
    }
    // 回话只有被平台拒了才说明没写进去；等它是为了让 must_use 的回话落地。
    let answer = set_clipboard_text(url);
    cx.spawn_with(|_cx| async move {
        answer.await;
    });
    page.state.calls_copied = true;
    page.state.calls_copy_epoch = page.state.calls_copy_epoch.wrapping_add(1);
    let epoch = page.state.calls_copy_epoch;
    cx.spawn_with(move |cx| async move {
        timer(std::time::Duration::from_millis(1600)).await;
        cx.update(|page| {
            if page.state.calls_copy_epoch == epoch {
                page.state.calls_copied = false;
                cx.notify();
            }
        });
    });
    toast_done(page, "callsUrlCopied");
    cx.notify();
}
