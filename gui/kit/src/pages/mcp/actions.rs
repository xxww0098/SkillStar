//! MCP 页的「真动作」——把 on_click 的本地状态变更接到 [`McpBridge`] 的域 API。
//!
//! 先计算目标状态、调用域接口，再用返回的 LibraryDelta / LibrarySnapshot
//! 覆盖页面状态（服务器 / 告警 / 发现项）。失败只 toast、不回滚。未注入桥（纯单测）
//! 时保留原来的本地状态变更，旧行为不退化。

use crate::events::{ToastTone, toast};
use crate::pages::mcp::editor_validation::same_server_config;
use crate::pages::mcp::mcp_strings::{ms, msf};
use crate::pages::mcp::state_filters::default_install_agents;
use crate::pages::mcp::types::{
    ConflictStrategy, LibraryDelta, LibrarySnapshot, McpServerRecord, McpTransport,
    StoreInstallRequest,
};
use crate::pages::mcp::view::{EditAddMode, McpModalKind, McpPage};

fn toast_error(error: String) {
    toast(error, ToastTone::Error);
}

fn toast_done(page: &McpPage, key: &str) {
    toast(ms(page.locale, key), ToastTone::Success);
}

fn replace_servers(page: &mut McpPage, servers: Vec<McpServerRecord>) {
    page.state.probe_results.retain(|name, _| {
        let old = page.state.servers.iter().find(|s| &s.name == name);
        let new = servers.iter().find(|s| &s.name == name);
        old.zip(new).is_some_and(|(a, b)| same_server_config(a, b))
    });
    // 保留安装副本后选中的实例。删除或重命名时按商店匹配规则重定位。
    for item in &mut page.state.store_items {
        let mut matching = servers.iter().filter(|s| {
            s.market_id.as_deref() == Some(&item.id)
                || s.name == item.name
                || (!item.template.url.is_empty() && s.url == item.template.url)
        });
        if let Some(first) = matching.next() {
            if !matching.any(|s| item.have.as_ref() == Some(&s.name)) {
                item.have = Some(first.name.clone());
            }
        } else {
            item.have = None;
        }
    }
    page.state.servers = servers;
}

pub(super) fn apply_delta(page: &mut McpPage, delta: LibraryDelta) {
    replace_servers(page, delta.servers);
    page.state.warnings = delta.warnings;
    page.state.reconcile_servers();
}

fn apply_snapshot(page: &mut McpPage, snapshot: LibrarySnapshot) {
    replace_servers(page, snapshot.servers);
    page.state.agents = snapshot.agents;
    page.state.found = snapshot.found;
    page.state.warnings = snapshot.warnings;
    if !page.state.found_open_chosen {
        page.state.found_open = page.state.found.len() <= 3;
    }
    page.state.reconcile_servers();
}

/// \`mcp-pause-{name}\` / \`mcp-detail-pause-toggle\` → \`ss_mcp_hub::set_server_paused\`。
pub fn toggle_server_paused(page: &mut McpPage, name: &str) {
    let Some(server) = page.state.servers.iter().find(|server| server.name == name) else {
        return;
    };
    let paused = !server.paused;
    let Some(bridge) = page.bridge.clone() else {
        if let Some(server) = page
            .state
            .servers
            .iter_mut()
            .find(|server| server.name == name)
        {
            server.paused = paused;
        }
        return;
    };
    match bridge.set_server_paused(name, paused) {
        Ok(delta) => apply_delta(page, delta),
        Err(error) => toast_error(error),
    }
}

/// \`mcp-batch-enable\` / \`mcp-batch-pause\` → \`ss_mcp_hub::batch_set_paused\`。
pub fn batch_set_paused(page: &mut McpPage, paused: bool) {
    let names: Vec<String> = page.state.selected_names.iter().cloned().collect();
    if names.is_empty() {
        return;
    }
    match page.bridge.clone() {
        Some(bridge) => match bridge.batch_set_paused(&names, paused) {
            Ok(delta) => apply_delta(page, delta),
            Err(error) => toast_error(error),
        },
        None => {
            for name in &names {
                if let Some(server) = page
                    .state
                    .servers
                    .iter_mut()
                    .find(|server| &server.name == name)
                {
                    server.paused = paused;
                }
            }
        }
    }
}

/// \`mcp-detail-delete\` → \`ss_mcp_hub::remove_server\`。
pub fn remove_server(page: &mut McpPage, name: &str) {
    match page.bridge.clone() {
        Some(bridge) => match bridge.remove_server(name) {
            Ok(delta) => {
                apply_delta(page, delta);
                toast_done(page, "removedToast");
            }
            Err(error) => toast_error(error),
        },
        None => {
            page.state.servers.retain(|server| server.name != name);
            page.state.reconcile_servers();
        }
    }
}

/// \`mcp-batch-delete\` → \`ss_mcp_hub::batch_remove_servers\`。
pub fn batch_remove_selected(page: &mut McpPage) {
    let names: Vec<String> = page.state.selected_names.iter().cloned().collect();
    if names.is_empty() {
        return;
    }
    match page.bridge.clone() {
        Some(bridge) => match bridge.batch_remove_servers(&names) {
            Ok(delta) => {
                apply_delta(page, delta);
                toast_done(page, "removedToast");
            }
            Err(error) => {
                toast_error(error);
                return;
            }
        },
        None => page
            .state
            .servers
            .retain(|server| !names.contains(&server.name)),
    }
    page.state.selected_names.clear();
    page.state.selection_mode = false;
    page.state.reconcile_servers();
}

/// \`mcp-agent-tile-{id}\` → \`ss_mcp_hub::toggle_server_agent\`。
pub fn toggle_server_agent(page: &mut McpPage, server_name: &str, agent_id: &str) {
    let Some(server) = page.state.servers.iter().find(|s| s.name == server_name) else {
        return;
    };
    let enabled = !server.agents.iter().any(|agent| agent == agent_id);
    match page.bridge.clone() {
        Some(bridge) => match bridge.toggle_server_agent(server_name, agent_id, enabled) {
            Ok(delta) => apply_delta(page, delta),
            Err(error) => toast_error(error),
        },
        None => {
            if let Some(server) = page
                .state
                .servers
                .iter_mut()
                .find(|server| server.name == server_name)
            {
                if enabled {
                    server.agents.push(agent_id.to_string());
                } else {
                    server.agents.retain(|agent| agent != agent_id);
                }
            }
        }
    }
}

/// \`mcp-agent-all-on\` / \`mcp-agent-all-off\` → \`ss_mcp_hub::set_server_agents\`。
pub fn set_all_agents(page: &mut McpPage, server_name: &str, enabled: bool) {
    let Some(server) = page.state.servers.iter().find(|s| s.name == server_name) else {
        return;
    };
    let targets = page.state.matching_agents();
    if targets.is_empty() {
        return;
    }
    let mut ids = server.agents.clone();
    if enabled {
        for agent in targets {
            if !ids.contains(&agent.id) {
                ids.push(agent.id);
            }
        }
    } else {
        ids.retain(|id| !targets.iter().any(|agent| agent.id == *id));
    }
    match page.bridge.clone() {
        Some(bridge) => match bridge.set_server_agents(server_name, &ids) {
            Ok(delta) => apply_delta(page, delta),
            Err(error) => toast_error(error),
        },
        None => {
            if let Some(server) = page
                .state
                .servers
                .iter_mut()
                .find(|server| server.name == server_name)
            {
                server.agents = ids;
            }
        }
    }
}

mod router;
pub use router::{
    apply_router_port, copy_calls_url, enable_router, quick_route_server, route_all_compatible,
    toggle_router_enabled,
};

mod connections;
pub use connections::{probe_all, probe_one, set_route, toggle_tool};

/// \`mcp-btn-new\` / \`mcp-empty-new\` → 打开新增 server 的编辑器。
pub fn open_new_server_editor(page: &mut McpPage) {
    let agents = default_install_agents(&page.state.agents);
    page.state.editor_draft = McpServerRecord {
        agents,
        ..Default::default()
    };
    page.state.editor = Default::default();
    page.state.editor_original = None;
    page.state.editor_error = None;
    page.state.modal_info = None;
    page.state.add_mode = EditAddMode::Paste;
    page.state.modal = Some(McpModalKind::Editor);
}

/// \`mcp-detail-edit\` → 打开当前选中 server 的编辑器。
pub fn open_edit_server_editor(page: &mut McpPage) {
    let Some(server) = page
        .state
        .selected
        .as_deref()
        .and_then(|name| page.state.servers.iter().find(|server| server.name == name))
        .cloned()
    else {
        return;
    };
    edit_server(page, server);
}

pub(super) fn edit_server(page: &mut McpPage, server: McpServerRecord) {
    page.state.editor_original = Some(server.name.clone());
    page.state.editor = super::forms::EditorText::from(&server);
    page.state.editor_draft = server;
    page.state.editor_error = None;
    page.state.modal_info = None;
    page.state.add_mode = EditAddMode::Manual;
    page.state.modal = Some(McpModalKind::Editor);
}

/// \`mcp-editor-close\` → 关闭编辑器。
pub fn close_server_editor(page: &mut McpPage) {
    page.dismiss_modal();
}

/// \`mcp-editor-transport-{transport}\` → 改草稿 transport。
pub fn set_editor_transport(page: &mut McpPage, transport: McpTransport) {
    let draft = &mut page.state.editor_draft;
    page.state.editor_error = None;
    if draft.transport == transport {
        return;
    }
    if transport == McpTransport::Sse {
        page.state.editor.route_before_sse = std::mem::take(&mut draft.route);
    } else if draft.transport == McpTransport::Sse {
        draft.route = std::mem::take(&mut page.state.editor.route_before_sse);
    }
    draft.transport = transport;
}

/// \`mcp-editor-save\` → 校验草稿并 \`ss_mcp_hub::save_server\`。
pub fn save_editor_draft(page: &mut McpPage) {
    let draft = match page
        .state
        .editor
        .read(page.locale, &page.state.editor_draft)
    {
        Ok(draft) => draft,
        Err(error) => {
            page.state.editor_error = Some(error);
            return;
        }
    };
    let original = page.state.editor_original.clone();
    let conflict = if original.is_some() {
        ConflictStrategy::Replace
    } else {
        ConflictStrategy::Rename
    };
    let Some(bridge) = page.bridge.clone() else {
        page.state.editor_error = Some("MCP bridge is not attached".to_string());
        return;
    };
    match bridge.save_server(&draft, original.as_deref(), conflict) {
        Ok(delta) => {
            let by_name = |name: &str| delta.servers.iter().find(|s| s.name == name);
            let saved = match original.as_deref() {
                Some(name) => by_name(&draft.name).or_else(|| by_name(name)),
                None => delta
                    .servers
                    .iter()
                    .find(|s| !page.state.servers.iter().any(|old| old.name == s.name))
                    .or_else(|| by_name(&draft.name)),
            }
            .map(|s| s.name.clone())
            .unwrap_or(draft.name);
            apply_delta(page, delta);
            page.state.select_server(Some(saved));
            page.dismiss_modal();
            toast_done(page, "savedToast");
        }
        Err(error) => page.state.editor_error = Some(error),
    }
}

/// \`mcp-btn-sync\` / \`mcp-warnings-retry\` → \`ss_mcp_hub::sync_all\`。
pub fn sync_all(page: &mut McpPage) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.sync_all() {
        Ok(snapshot) => {
            apply_snapshot(page, snapshot);
            toast_done(page, "syncDoneToast");
        }
        Err(error) => toast_error(error),
    }
}

mod backups;
pub use backups::{open_backups, restore_backup};

/// \`mcp-store-install-{id}\` → \`ss_mcp_hub::install_store_server\`。
pub(super) fn install_store_item(page: &mut McpPage, mut request: StoreInstallRequest) {
    let name = request
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&request.item.name)
        .to_owned();
    request.name = Some(name.clone());
    let item = &request.item;
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.install_store_server(&request) {
        Ok(delta) => {
            let mut added = delta
                .servers
                .iter()
                .filter(|s| !page.state.servers.iter().any(|old| old.name == s.name));
            let installed = added
                .clone()
                .find(|s| s.market_id.as_deref() == Some(&item.id))
                .or_else(|| added.next())
                .map(|s| s.name.clone())
                .unwrap_or(name);
            apply_delta(page, delta);
            for entry in page
                .state
                .store_items
                .iter_mut()
                .filter(|entry| entry.id == item.id)
            {
                entry.have = Some(installed.clone());
            }
            page.dismiss_modal();
            toast_done(page, "storeInstalledToast");
        }
        Err(error) => {
            if page.state.modal == Some(McpModalKind::StoreInstall) {
                page.state.store_error = Some(error);
            } else {
                toast_error(error);
            }
        }
    }
}

/// mcp-store-online-toggle / mcp-store-try-online → 切换 store_online 并按
/// 当前查询串走 McpBridge::query_store 重查商店。
pub fn set_store_online(page: &mut McpPage, online: bool, cx: &mut gpui_kit::Context<McpPage>) {
    page.state.store_online = online;
    search_store(page, cx);
}

/// 商店查询：McpBridge::query_store(query, online, 60)，回包替换
/// store_items。
pub fn search_store(page: &mut McpPage, cx: &mut gpui_kit::Context<McpPage>) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    let query = page.state.store_query.clone();
    let online = page.state.store_online;
    page.store_delay = None;
    page.state.store_loading = true;
    page.state.store_online_error = None;
    page.state.store_query_epoch += 1;
    let epoch = page.state.store_query_epoch;
    if let Some(worker) = bridge.worker() {
        if page.state.store_items.is_empty() {
            page.store_delay = Some(cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(
                        crate::delayed_flag::APPEAR_MS,
                    ))
                    .await;
                // 页面关闭时无需再显示骨架。
                page.update(cx, |page, cx| {
                    page.store_delay = None;
                    cx.notify();
                })
                .ok();
            }));
        }
        crate::domain_task::run(
            cx,
            move || worker.query_store(&query, online, 60),
            move |page, result, _| apply_store_results(page, epoch, result),
        );
    } else {
        apply_store_results(page, epoch, bridge.query_store(&query, online, 60));
    }
}

fn apply_store_results(
    page: &mut McpPage,
    epoch: u64,
    result: Result<super::types::StoreSearchResponse, String>,
) {
    if page.state.store_query_epoch != epoch {
        return;
    }
    match result {
        Ok(response) => {
            page.state.store_items = response.items;
            page.state.store_online_error = response.online_error;
        }
        Err(error) => {
            page.state.store_online_error = Some(error.clone());
            toast_error(error);
        }
    }
    page.store_delay = None;
    page.state.store_loading = false;
}

/// mcp-project-copy → 把当前项目配置片段写进剪贴板。
pub fn copy_project_snippet(page: &mut McpPage, cx: &mut gpui_kit::Context<McpPage>) {
    let Some(content) = page.active_snippet().map(|snippet| snippet.content.clone()) else {
        return;
    };
    if content.is_empty() {
        return;
    }
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(content));
    toast_done(page, "projectCopied");
    page.state.copied_snippet = page.active_snippet().map(|s| s.agent_id.clone());
    cx.notify();
    page.state.copy_epoch += 1;
    let epoch = page.state.copy_epoch;
    cx.spawn(async move |page, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(1600))
            .await;
        // The tab may have been closed.
        page.update(cx, |page, cx| {
            if epoch == page.state.copy_epoch {
                page.state.copied_snippet = None;
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
    cx.notify();
}

/// `mcp-adopt-{slug}` → `ss_mcp_hub::import_found_server`。
pub fn adopt_found_server(page: &mut McpPage, agent_id: &str, name: &str) {
    let existing = page
        .state
        .servers
        .iter()
        .find(|server| server.name == name)
        .cloned();
    let discovered = page
        .state
        .found
        .iter()
        .find(|found| found.agent_id == agent_id && found.server.name == name)
        .map(|found| found.server.clone());
    if let (Some(existing), Some(discovered)) = (existing, discovered)
        && !same_server_config(&existing, &discovered)
    {
        page.state.conflict_agent = agent_id.to_string();
        page.state.conflict_name = name.to_string();
        page.state.modal = Some(McpModalKind::ImportConflict);
        return;
    }
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.import_found_server(agent_id, name, ConflictStrategy::Rename) {
        Ok(snapshot) => {
            apply_snapshot(page, snapshot);
            toast_done(page, "adoptedToast");
        }
        Err(error) => toast_error(error),
    }
}

/// `mcp-conflict-keep` / `mcp-conflict-replace` / `mcp-conflict-rename` →
/// 按所选策略 `ss_mcp_hub::import_found_server`。
pub fn resolve_import_conflict(page: &mut McpPage, strategy: ConflictStrategy) {
    if page.state.conflict_agent.is_empty() || page.state.conflict_name.is_empty() {
        return;
    }
    let agent_id = page.state.conflict_agent.clone();
    let name = page.state.conflict_name.clone();
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.import_found_server(&agent_id, &name, strategy) {
        Ok(snapshot) => {
            apply_snapshot(page, snapshot);
            page.dismiss_modal();
            toast_done(page, "adoptedToast");
        }
        Err(error) => page.state.modal_error = Some(error),
    }
}

/// \`mcp-adopt-all\` → 逐个导入当前发现的 server。
pub fn adopt_all_found(page: &mut McpPage) {
    let targets: Vec<(String, String)> = page
        .state
        .found
        .iter()
        .map(|found| (found.agent_id.clone(), found.server.name.clone()))
        .collect();
    if targets.is_empty() {
        return;
    }
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    let mut count = 0usize;
    for (agent_id, name) in targets {
        let existing = page
            .state
            .servers
            .iter()
            .find(|server| server.name == name)
            .cloned();
        let discovered = page
            .state
            .found
            .iter()
            .find(|found| found.agent_id == agent_id && found.server.name == name)
            .map(|found| found.server.clone());
        if let (Some(existing), Some(discovered)) = (&existing, &discovered)
            && !same_server_config(existing, discovered)
        {
            page.state.conflict_agent = agent_id;
            page.state.conflict_name = name;
            page.state.modal = Some(McpModalKind::ImportConflict);
            break;
        }
        let strategy = if existing.is_some() {
            ConflictStrategy::Keep
        } else {
            ConflictStrategy::Rename
        };
        match bridge.import_found_server(&agent_id, &name, strategy) {
            Ok(snapshot) => {
                apply_snapshot(page, snapshot);
                count += 1;
            }
            Err(error) => toast_error(error),
        }
    }
    if count > 0 {
        toast(
            msf(page.locale, "adoptedAllToast", &[("n", &count.to_string())]),
            ToastTone::Success,
        );
    }
}

/// \`mcp-drop-found-{slug}\` → \`ss_mcp_hub::remove_found_server\`。
pub fn drop_found_server(page: &mut McpPage, agent_id: &str, name: &str) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    match bridge.remove_found_server(agent_id, name) {
        Ok(snapshot) => {
            apply_snapshot(page, snapshot);
            if page
                .state
                .found
                .iter()
                .any(|item| item.agent_id == agent_id && item.server.name == name)
            {
                toast_error(ms(page.locale, "removeFoundFailedToast"));
            } else {
                toast_done(page, "removeFoundToast");
            }
        }
        Err(error) => toast_error(error),
    }
}

impl McpPage {
    // 生产桥把配置同步和监控读写交给后台，测试桥可以同步返回。
    fn monitor_job<T: Send + 'static>(
        &mut self,
        cx: &mut gpui_kit::Context<Self>,
        work: impl FnOnce(&dyn super::bridge::McpBridge) -> Result<T, String> + Send + 'static,
        finish: impl FnOnce(&mut Self, Result<T, String>, &mut gpui_kit::Context<Self>) + 'static,
    ) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), finish);
        } else {
            finish(self, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }
}

pub fn refresh_calls(page: &mut McpPage, cx: &mut gpui_kit::Context<McpPage>) {
    if page.bridge.is_none() {
        return;
    }
    let period = page.state.calls.period.as_str();
    let epoch = page.state.calls.begin_refresh_calls();
    page.monitor_job(
        cx,
        move |bridge| bridge.calls_activity(period),
        move |page, result, _| {
            if let super::calls_state::RefreshCallsOutcome::Failed(error) =
                page.state.calls.finish_refresh_calls(epoch, result)
            {
                toast_error(error);
            }
        },
    );
}

pub fn clear_calls(page: &mut McpPage, cx: &mut gpui_kit::Context<McpPage>) {
    if page.bridge.is_none() || page.state.calls.clearing {
        return;
    }
    page.state.calls.clearing = true;
    page.monitor_job(
        cx,
        |bridge| bridge.calls_clear(),
        |page, result, cx| {
            page.state.calls.clearing = false;
            match result {
                Ok(()) => {
                    toast_done(page, "callsClearedToast");
                    refresh_calls(page, cx);
                }
                Err(error) => toast_error(error),
            }
        },
    );
}
