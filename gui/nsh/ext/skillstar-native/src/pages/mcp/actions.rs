//! MCP 页的「真动作」——把按压的本地状态变更接到 [`McpBridge`](super::bridge::McpBridge)
//! 的域 API。
//!
//! 先计算目标状态、经 [`McpPage::dispatch`] 调域接口（真桥在阻塞线程上跑），再用返回的
//! LibraryDelta / LibrarySnapshot 覆盖页面状态（服务器 / 告警 / 发现项）。失败只 toast、
//! 不回滚。未注入桥（纯单测）时保留原来的本地状态变更，旧行为不退化。
//!
//! 监控与服务详情共用的路由设置在 [`router`]，连通性探测与路由 / 工具开关在
//! [`connections`]，配置备份在 [`backups`]。

use nsh_core::prelude::*;

use crate::{
    events::{ToastTone, toast},
    pages::mcp::{
        PageCx,
        bridge::McpBridge,
        editor_validation::same_server_config,
        mcp_strings::{ms, msf},
        state_filters::{McpTab, default_install_agents},
        types::{
            ConflictStrategy, FoundServer, LibraryDelta, LibrarySnapshot, McpServerRecord,
            McpTransport, StoreInstallRequest,
        },
        view::{EditAddMode, McpModalKind, McpPage},
    },
};

mod backups;
mod connections;
mod router;

pub(crate) use backups::{open_backups, restore_backup};
pub(crate) use connections::{probe_all, probe_one, set_route, toggle_tool};
pub(crate) use router::{
    apply_router_port, copy_calls_url, enable_router, quick_route_server, route_all_compatible,
    toggle_router_enabled,
};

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

pub(in crate::pages::mcp) fn apply_snapshot(page: &mut McpPage, snapshot: LibrarySnapshot) {
    replace_servers(page, snapshot.servers);
    page.state.agents = snapshot.agents;
    page.state.found = snapshot.found;
    page.state.warnings = snapshot.warnings;
    if !page.state.found_open_chosen {
        page.state.found_open = page.state.found.len() <= 3;
    }
    page.state.reconcile_servers();
}

impl McpPage {
    /// `mcp-pause-{name}` / `mcp-detail-pause-toggle` → `ss_mcp_hub::set_server_paused`。
    pub(super) fn toggle_server_paused(&mut self, name: &str, cx: &PageCx) {
        let Some(server) = self.state.servers.iter().find(|server| server.name == name) else {
            return;
        };
        let paused = !server.paused;
        if self.bridge.is_none() {
            if let Some(server) = self
                .state
                .servers
                .iter_mut()
                .find(|server| server.name == name)
            {
                server.paused = paused;
            }
            return;
        }
        let name = name.to_owned();
        self.dispatch(
            cx,
            move |worker| worker.set_server_paused(&name, paused),
            move |page, result, _cx| match result {
                Ok(delta) => apply_delta(page, delta),
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-batch-enable` / `mcp-batch-pause` → `ss_mcp_hub::batch_set_paused`。
    pub(super) fn batch_set_paused(&mut self, paused: bool, cx: &PageCx) {
        let names: Vec<String> = self.state.selected_names.iter().cloned().collect();
        if names.is_empty() {
            return;
        }
        if self.bridge.is_none() {
            for name in &names {
                if let Some(server) = self
                    .state
                    .servers
                    .iter_mut()
                    .find(|server| &server.name == name)
                {
                    server.paused = paused;
                }
            }
            return;
        }
        self.dispatch(
            cx,
            move |worker| worker.batch_set_paused(&names, paused),
            move |page, result, _cx| match result {
                Ok(delta) => apply_delta(page, delta),
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-detail-delete` → `ss_mcp_hub::remove_server`。
    pub(super) fn remove_server(&mut self, name: &str, cx: &PageCx) {
        if self.bridge.is_none() {
            self.state.servers.retain(|server| server.name != name);
            self.state.reconcile_servers();
            return;
        }
        let name = name.to_owned();
        self.dispatch(
            cx,
            move |worker| worker.remove_server(&name),
            move |page, result, _cx| match result {
                Ok(delta) => {
                    apply_delta(page, delta);
                    toast_done(page, "removedToast");
                }
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-batch-delete` → `ss_mcp_hub::batch_remove_servers`。失败保留勾选
    /// （docs/features/mcp：批量删除失败不退出批量管理）。
    pub(super) fn batch_remove_selected(&mut self, cx: &PageCx) {
        let names: Vec<String> = self.state.selected_names.iter().cloned().collect();
        if names.is_empty() {
            return;
        }
        if self.bridge.is_none() {
            self.state
                .servers
                .retain(|server| !names.contains(&server.name));
            self.state.selected_names.clear();
            self.state.selection_mode = false;
            self.state.reconcile_servers();
            return;
        }
        self.dispatch(
            cx,
            move |worker| worker.batch_remove_servers(&names),
            move |page, result, _cx| match result {
                Ok(delta) => {
                    apply_delta(page, delta);
                    toast_done(page, "removedToast");
                    page.state.selected_names.clear();
                    page.state.selection_mode = false;
                    page.state.reconcile_servers();
                }
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-agent-tile-{id}` → `ss_mcp_hub::toggle_server_agent`。
    pub(super) fn toggle_server_agent(&mut self, server_name: &str, agent_id: &str, cx: &PageCx) {
        let Some(server) = self.state.servers.iter().find(|s| s.name == server_name) else {
            return;
        };
        let enabled = !server.agents.iter().any(|agent| agent == agent_id);
        if self.bridge.is_none() {
            if let Some(server) = self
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
            return;
        }
        let server_name = server_name.to_owned();
        let agent_id = agent_id.to_owned();
        self.dispatch(
            cx,
            move |worker| worker.toggle_server_agent(&server_name, &agent_id, enabled),
            move |page, result, _cx| match result {
                Ok(delta) => apply_delta(page, delta),
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-agent-all-on` / `mcp-agent-all-off` → `ss_mcp_hub::set_server_agents`。
    pub(super) fn set_all_agents(&mut self, server_name: &str, enabled: bool, cx: &PageCx) {
        let Some(server) = self.state.servers.iter().find(|s| s.name == server_name) else {
            return;
        };
        let targets = self.state.matching_agents();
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
        if self.bridge.is_none() {
            if let Some(server) = self
                .state
                .servers
                .iter_mut()
                .find(|server| server.name == server_name)
            {
                server.agents = ids;
            }
            return;
        }
        let server_name = server_name.to_owned();
        self.dispatch(
            cx,
            move |worker| worker.set_server_agents(&server_name, &ids),
            move |page, result, _cx| match result {
                Ok(delta) => apply_delta(page, delta),
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-btn-new` / `mcp-empty-new` → 打开新增 server 的编辑器。
    pub(super) fn open_new_server_editor(&mut self) {
        let agents = default_install_agents(&self.state.agents);
        self.state.editor_draft = McpServerRecord {
            agents,
            ..Default::default()
        };
        self.state.editor = Default::default();
        self.state.editor_original = None;
        self.state.editor_error = None;
        self.state.modal_info = None;
        self.state.add_mode = EditAddMode::Paste;
        self.state.modal = Some(McpModalKind::Editor);
    }

    /// `mcp-detail-edit` → 打开当前选中 server 的编辑器。
    pub(super) fn open_edit_server_editor(&mut self) {
        let Some(server) = self
            .state
            .selected
            .as_deref()
            .and_then(|name| self.state.servers.iter().find(|server| server.name == name))
            .cloned()
        else {
            return;
        };
        self.edit_server(server);
    }

    pub(super) fn edit_server(&mut self, server: McpServerRecord) {
        self.state.editor_original = Some(server.name.clone());
        self.state.editor = super::forms::EditorText::from(&server);
        self.state.editor_draft = server;
        self.state.editor_error = None;
        self.state.modal_info = None;
        self.state.add_mode = EditAddMode::Manual;
        self.state.modal = Some(McpModalKind::Editor);
    }

    /// `mcp-editor-transport-{transport}` → 改草稿 transport。
    pub(super) fn set_editor_transport(&mut self, transport: McpTransport) {
        self.state.editor_error = None;
        if self.state.editor_draft.transport == transport {
            return;
        }
        if transport == McpTransport::Sse {
            self.state.editor.route_before_sse =
                std::mem::take(&mut self.state.editor_draft.route);
        } else if self.state.editor_draft.transport == McpTransport::Sse {
            self.state.editor_draft.route =
                std::mem::take(&mut self.state.editor.route_before_sse);
        }
        self.state.editor_draft.transport = transport;
    }

    /// `mcp-editor-save` → 校验草稿并 `ss_mcp_hub::save_server`。失败保留草稿
    /// （错误条画在表单底部，输入不清）。
    pub(super) fn save_editor_draft(&mut self, cx: &PageCx) {
        let draft = match self.state.editor.read(self.locale, &self.state.editor_draft) {
            Ok(draft) => draft,
            Err(error) => {
                self.state.editor_error = Some(error);
                return;
            }
        };
        let original = self.state.editor_original.clone();
        let conflict = if original.is_some() {
            ConflictStrategy::Replace
        } else {
            ConflictStrategy::Rename
        };
        if self.bridge.is_none() {
            self.state.editor_error = Some("MCP bridge is not attached".to_string());
            return;
        }
        let original_done = original.clone();
        self.dispatch(
            cx,
            move |worker| worker.save_server(&draft, original.as_deref(), conflict),
            move |page, result, _cx| {
                let draft_name = page.state.editor_draft.name.clone();
                match result {
                    Ok(delta) => {
                        let by_name = |name: &str| delta.servers.iter().find(|s| s.name == name);
                        let saved = match original_done.as_deref() {
                            Some(name) => by_name(&draft_name).or_else(|| by_name(name)),
                            None => delta
                                .servers
                                .iter()
                                .find(|s| !page.state.servers.iter().any(|old| old.name == s.name))
                                .or_else(|| by_name(&draft_name)),
                        }
                        .map(|s| s.name.clone())
                        .unwrap_or(draft_name);
                        apply_delta(page, delta);
                        page.state.select_server(Some(saved));
                        page.dismiss_modal();
                        toast_done(page, "savedToast");
                    }
                    Err(error) => page.state.editor_error = Some(error),
                }
            },
        );
    }

    /// `mcp-btn-sync` / `mcp-warnings-retry` → `ss_mcp_hub::sync_all`。
    pub(super) fn sync_all(&mut self, cx: &PageCx) {
        if self.bridge.is_none() {
            return;
        }
        self.dispatch(
            cx,
            |worker| worker.sync_all(),
            move |page, result, _cx| match result {
                Ok(snapshot) => {
                    apply_snapshot(page, snapshot);
                    toast_done(page, "syncDoneToast");
                }
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-store-install-{id}` → `ss_mcp_hub::install_store_server`。
    pub(super) fn install_store_item(&mut self, mut request: StoreInstallRequest, cx: &PageCx) {
        let name = request
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&request.item.name)
            .to_owned();
        request.name = Some(name.clone());
        let item = request.item.clone();
        if self.bridge.is_none() {
            return;
        }
        self.dispatch(
            cx,
            move |worker| worker.install_store_server(&request),
            move |page, result, _cx| match result {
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
            },
        );
    }

    /// mcp-store-online-toggle / mcp-store-try-online → 切换 store_online 并按当前查询串
    /// 重查商店。
    pub(super) fn set_store_online(&mut self, online: bool, cx: &PageCx) {
        self.state.store_online = online;
        self.search_store(cx);
    }

    /// 商店查询：`McpBridge::query_store(query, online, 60)`，回包替换 store_items。
    /// 结果按 `store_query_epoch` 只认最新一代：打字途中的旧回包落不了地。
    pub(super) fn search_store(&mut self, cx: &PageCx) {
        if self.bridge.is_none() {
            return;
        }
        let query = self.state.store_query.clone();
        let online = self.state.store_online;
        self.state.store_loading = true;
        self.state.store_online_error = None;
        self.state.store_query_epoch = self.state.store_query_epoch.wrapping_add(1);
        let epoch = self.state.store_query_epoch;
        if self.state.store_items.is_empty() {
            // 首次加载超过一小会儿才亮骨架屏（Kit 的 `store_delay`）。
            self.store_delay = true;
            self.store_delay_epoch = self.store_delay_epoch.wrapping_add(1);
            let delay_epoch = self.store_delay_epoch;
            cx.spawn_with(move |cx| async move {
                timer(std::time::Duration::from_millis(
                    crate::delayed_flag::APPEAR_MS,
                ))
                .await;
                cx.update(|page| {
                    if page.store_delay_epoch == delay_epoch && page.store_delay {
                        page.store_delay = false;
                        cx.notify();
                    }
                });
            });
        }
        self.dispatch(
            cx,
            move |worker| worker.query_store(&query, online, 60),
            move |page, result, _cx| apply_store_results(page, epoch, result),
        );
    }

    /// mcp-project-copy → 把当前项目配置片段写进剪贴板。
    pub(super) fn copy_project_snippet(&mut self, cx: &PageCx) {
        let Some(content) = self.active_snippet().map(|snippet| snippet.content.clone()) else {
            return;
        };
        if content.is_empty() {
            return;
        }
        // 回话只有被平台拒了才说明没写进去；等它是为了让 must_use 的回话落地。
        let answer = set_clipboard_text(content);
        cx.spawn_with(|_cx| async move {
            answer.await;
        });
        toast_done(self, "projectCopied");
        self.state.copied_snippet = self.active_snippet().map(|s| s.agent_id.clone());
        self.state.copy_epoch = self.state.copy_epoch.wrapping_add(1);
        let epoch = self.state.copy_epoch;
        cx.spawn_with(move |cx| async move {
            timer(std::time::Duration::from_millis(1600)).await;
            // 页签可能已经切走：代数对得上才收回「已复制」。
            cx.update(|page| {
                if epoch == page.state.copy_epoch {
                    page.state.copied_snippet = None;
                    cx.notify();
                }
            });
        });
        cx.notify();
    }

    /// `mcp-adopt-{slug}` → `ss_mcp_hub::import_found_server`。同名不同配置时停下弹策略框。
    pub(super) fn adopt_found_server(&mut self, agent_id: &str, name: &str, cx: &PageCx) {
        let existing = self
            .state
            .servers
            .iter()
            .find(|server| server.name == name)
            .cloned();
        let discovered = self
            .state
            .found
            .iter()
            .find(|found| found.agent_id == agent_id && found.server.name == name)
            .map(|found| found.server.clone());
        if let (Some(existing), Some(discovered)) = (existing, discovered)
            && !same_server_config(&existing, &discovered)
        {
            self.state.conflict_agent = agent_id.to_string();
            self.state.conflict_name = name.to_string();
            self.state.modal = Some(McpModalKind::ImportConflict);
            return;
        }
        if self.bridge.is_none() {
            return;
        }
        self.import_found(agent_id.to_owned(), name.to_owned(), ConflictStrategy::Rename, cx);
    }

    fn import_found(
        &mut self,
        agent_id: String,
        name: String,
        strategy: ConflictStrategy,
        cx: &PageCx,
    ) {
        self.dispatch(
            cx,
            move |worker| worker.import_found_server(&agent_id, &name, strategy),
            move |page, result, _cx| match result {
                Ok(snapshot) => {
                    apply_snapshot(page, snapshot);
                    toast_done(page, "adoptedToast");
                }
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-conflict-keep` / `mcp-conflict-replace` / `mcp-conflict-rename` →
    /// 按所选策略 `ss_mcp_hub::import_found_server`。失败留在弹窗里（`modal_error`）。
    pub(super) fn resolve_import_conflict(&mut self, strategy: ConflictStrategy, cx: &PageCx) {
        if self.state.conflict_agent.is_empty() || self.state.conflict_name.is_empty() {
            return;
        }
        if self.bridge.is_none() {
            return;
        }
        let agent_id = self.state.conflict_agent.clone();
        let name = self.state.conflict_name.clone();
        self.dispatch(
            cx,
            move |worker| worker.import_found_server(&agent_id, &name, strategy),
            move |page, result, _cx| match result {
                Ok(snapshot) => {
                    apply_snapshot(page, snapshot);
                    page.dismiss_modal();
                    toast_done(page, "adoptedToast");
                }
                Err(error) => page.state.modal_error = Some(error),
            },
        );
    }

    /// `mcp-adopt-all` → 按当前发现逐个导入；遇到同名不同配置停在策略框。逐个之间要按
    /// 最新状态判断冲突，整段循环在后台一次跑完（[`adopt_all_work`]），回来一次落状态。
    pub(super) fn adopt_all_found(&mut self, cx: &PageCx) {
        let targets: Vec<(String, String)> = self
            .state
            .found
            .iter()
            .map(|found| (found.agent_id.clone(), found.server.name.clone()))
            .collect();
        if targets.is_empty() || self.bridge.is_none() {
            return;
        }
        let servers = self.state.servers.clone();
        let found = self.state.found.clone();
        self.dispatch(
            cx,
            move |worker| Ok(adopt_all_work(worker, targets, servers, found)),
            |page, outcome: Result<AdoptAllOutcome, String>, _cx| match outcome {
                Ok(outcome) => {
                    apply_snapshot(
                        page,
                        LibrarySnapshot {
                            servers: outcome.servers,
                            agents: page.state.agents.clone(),
                            found: outcome.found,
                            warnings: outcome.warnings,
                        },
                    );
                    for error in outcome.errors {
                        toast_error(error);
                    }
                    if outcome.count > 0 {
                        toast(
                            msf(
                                page.locale,
                                "adoptedAllToast",
                                &[("n", &outcome.count.to_string())],
                            ),
                            ToastTone::Success,
                        );
                    }
                    if let Some((agent_id, name)) = outcome.conflict {
                        page.state.conflict_agent = agent_id;
                        page.state.conflict_name = name;
                        page.state.modal = Some(McpModalKind::ImportConflict);
                    }
                }
                Err(error) => toast_error(error),
            },
        );
    }

    /// `mcp-drop-found-{slug}` → `ss_mcp_hub::remove_found_server`。移除后条目已消失才
    /// 提示成功；条目仍在则报错误提示。
    pub(super) fn drop_found_server(&mut self, agent_id: &str, name: &str, cx: &PageCx) {
        if self.bridge.is_none() {
            return;
        }
        let agent_id = agent_id.to_owned();
        let name = name.to_owned();
        let (agent_id_done, name_done) = (agent_id.clone(), name.clone());
        self.dispatch(
            cx,
            move |worker| worker.remove_found_server(&agent_id, &name),
            move |page, result, _cx| match result {
                Ok(snapshot) => {
                    apply_snapshot(page, snapshot);
                    if page
                        .state
                        .found
                        .iter()
                        .any(|item| {
                            item.agent_id == agent_id_done && item.server.name == name_done
                        })
                    {
                        toast_error(ms(page.locale, "removeFoundFailedToast"));
                    } else {
                        toast_done(page, "removeFoundToast");
                    }
                }
                Err(error) => toast_error(error),
            },
        );
    }
}

/// 「全部导入」一轮的后台结果。
struct AdoptAllOutcome {
    servers: Vec<McpServerRecord>,
    found: Vec<FoundServer>,
    warnings: Vec<super::types::SyncWarning>,
    count: usize,
    /// 停下的同名不同配置冲突（策略框等用户选）。
    conflict: Option<(String, String)>,
    /// 单条导入失败的文案（Kit 逐条 toast 后继续）。
    errors: Vec<String>,
}

fn adopt_all_work(
    worker: &dyn McpBridge,
    targets: Vec<(String, String)>,
    mut servers: Vec<McpServerRecord>,
    mut found: Vec<FoundServer>,
) -> AdoptAllOutcome {
    let mut outcome = AdoptAllOutcome {
        servers: Vec::new(),
        found: Vec::new(),
        warnings: Vec::new(),
        count: 0,
        conflict: None,
        errors: Vec::new(),
    };
    for (agent_id, name) in targets {
        let existing = servers.iter().find(|server| server.name == name).cloned();
        let discovered = found
            .iter()
            .find(|item| item.agent_id == agent_id && item.server.name == name)
            .map(|item| item.server.clone());
        let has_existing = existing.is_some();
        if let (Some(existing), Some(discovered)) = (existing, discovered)
            && !same_server_config(&existing, &discovered)
        {
            outcome.conflict = Some((agent_id, name));
            break;
        }
        let strategy = if has_existing {
            ConflictStrategy::Keep
        } else {
            ConflictStrategy::Rename
        };
        match worker.import_found_server(&agent_id, &name, strategy) {
            Ok(snapshot) => {
                servers = snapshot.servers;
                found = snapshot.found;
                outcome.warnings = snapshot.warnings;
                outcome.count += 1;
            }
            Err(error) => outcome.errors.push(error),
        }
    }
    outcome.servers = servers;
    outcome.found = found;
    outcome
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
    page.store_delay = false;
    page.store_delay_epoch = page.store_delay_epoch.wrapping_add(1);
    page.state.store_loading = false;
}

impl McpPage {
    /// 生产桥把配置同步和监控读写交给后台，测试桥可以同步返回（Kit 的 `monitor_job`）。
    pub(super) fn monitor_job<T: Send + 'static>(
        &mut self,
        cx: &PageCx,
        work: impl FnOnce(&dyn McpBridge) -> Result<T, String> + Send + 'static,
        finish: impl FnOnce(&mut Self, Result<T, String>, &PageCx) + 'static,
    ) {
        self.dispatch(cx, work, finish);
    }
}

/// 监控页签的「刷新」：只读当前周期的聚合（epoch 门丢旧回包）。
pub(crate) fn refresh_calls(page: &mut McpPage, cx: &PageCx) {
    if page.bridge.is_none() {
        return;
    }
    let period = page.state.calls.period.as_str().to_owned();
    let epoch = page.state.calls.begin_refresh_calls();
    page.monitor_job(
        cx,
        move |bridge| bridge.calls_activity(&period),
        move |page, result, _cx| {
            if let super::calls_state::RefreshCallsOutcome::Failed(error) =
                page.state.calls.finish_refresh_calls(epoch, result)
            {
                toast_error(error);
            }
        },
    );
}

/// 「清空记录」（确认卡放行之后）：清完重读当前周期。
pub(crate) fn clear_calls(page: &mut McpPage, cx: &PageCx) {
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

impl McpPage {
    /// `select_tab`：切页签；商店页签第一次进就查一次，项目页签重读片段，监控页签把缺的
    /// 读数补上。
    pub(super) fn select_tab(&mut self, tab: McpTab, cx: &PageCx) {
        self.state.tab = tab;
        self.sync_calls_timer(cx);
        self.state.more_open = false;
        match tab {
            McpTab::Store => {
                if self.state.store_items.is_empty()
                    && !self.state.store_loading
                    && !self.store_delay
                {
                    self.search_store(cx);
                }
            }
            McpTab::Project => {
                // 片段要读客户端的配置文件：不进界面线程，后台读、回来落状态。
                self.dispatch(
                    cx,
                    |worker| worker.project_snippets(&[], None),
                    move |page, result, _cx| match result {
                        Ok(rows) => page.state.project_snippets = rows,
                        Err(error) => toast(error, ToastTone::Error),
                    },
                );
            }
            McpTab::Calls => self.ensure_monitor(cx),
            McpTab::Managed => {}
        }
    }

    /// 收掉当前弹窗和它的反馈。
    pub(super) fn dismiss_modal(&mut self) {
        self.state.modal = None;
        self.state.modal_info = None;
        self.state.modal_error = None;
        self.state.conflict_name.clear();
        self.state.conflict_agent.clear();
        self.state.editor = Default::default();
        self.state.editor_error = None;
        self.state.store_request = Default::default();
        self.state.store_error = None;
    }

    /// 商店卡上的「安装」：已装且无配置项的打开现有配置的编辑器；一键安装无配置项的
    /// 服务；其余开安装表单。
    pub(super) fn begin_install(&mut self, id: &str, copy: bool, cx: &PageCx) {
        let Some(item) = self
            .state
            .store_items
            .iter()
            .find(|item| item.id == id)
            .cloned()
        else {
            return;
        };
        if !copy
            && item.inputs.is_empty()
            && let Some(name) = item.have.clone()
        {
            let servers = &self.state.servers;
            if let Some(existing) = servers
                .iter()
                .find(|s| s.name == name)
                .or_else(|| {
                    servers
                        .iter()
                        .find(|s| s.market_id.as_deref() == Some(&item.id))
                })
                .cloned()
            {
                self.edit_server(existing);
            } else {
                self.state.select_server(Some(name));
                self.state.tab = McpTab::Managed;
            }
            toast(
                ms(self.locale, "storeAlreadyInstalledHint"),
                ToastTone::Info,
            );
            return;
        }
        let agents = default_install_agents(&self.state.agents);
        let request = StoreInstallRequest {
            name: Some(if copy {
                format!("{}-copy", item.name)
            } else {
                item.name.clone()
            }),
            item,
            agents,
            values: Default::default(),
        };
        if !copy && request.item.inputs.is_empty() && !request.agents.is_empty() {
            self.install_store_item(request, cx);
            return;
        }
        self.state.store_installed_only = true;
        self.state.store_error = request
            .agents
            .is_empty()
            .then(|| ms(self.locale, "storeNoAgentsNotice"));
        self.state.store_request = request;
        self.state.modal = Some(McpModalKind::StoreInstall);
    }

    /// 安装表单的「安装」：先校验必填项和目标智能体，再交给域。
    pub(super) fn confirm_install(&mut self, cx: &PageCx) {
        let request = self.state.store_request.clone();
        for spec in &request.item.inputs {
            if spec.required
                && request
                    .values
                    .get(&spec.key)
                    .is_none_or(|v| v.trim().is_empty())
            {
                let label = if spec.label.is_empty() {
                    &spec.key
                } else {
                    &spec.label
                };
                self.state.store_error = Some(format!(
                    "{}{label}",
                    ms(self.locale, "storeRequiredFieldError")
                ));
                return;
            }
        }
        if request.agents.is_empty() {
            self.state.store_error = Some(ms(self.locale, "storeNoAgentsBlocked"));
            return;
        }
        self.install_store_item(request, cx);
    }

    /// 粘贴配置的「解析并继续」：单条进手动表单，多条直接批量导入（重名自动改名）。
    /// 解析在后台跑（真桥的解析读域数据），回包按条数分派。
    pub(super) fn parse_paste(&mut self, cx: &PageCx) {
        if self.bridge.is_none() {
            return;
        }
        self.state.modal_info = None;
        let raw = self.state.editor.paste.clone();
        let defaults = default_install_agents(&self.state.agents);
        self.dispatch(
            cx,
            move |worker| worker.parse_paste(&raw),
            move |page, result, cx| {
                let mut parsed = match result {
                    Ok(result) => result,
                    Err(error) => {
                        page.state.editor_error = Some(error);
                        return;
                    }
                };
                for server in &mut parsed.servers {
                    server.agents.clone_from(&defaults);
                }
                match parsed.servers.as_slice() {
                    [] => page.state.editor_error = Some(ms(page.locale, "modalPasteHintText")),
                    [server] => {
                        let paste = std::mem::take(&mut page.state.editor.paste);
                        page.state.editor = super::forms::EditorText {
                            paste,
                            advanced: page.state.editor.advanced,
                            ..super::forms::EditorText::from(server)
                        };
                        page.state.editor_draft = server.clone();
                        page.state.editor_original = None;
                        page.state.add_mode = EditAddMode::Manual;
                        page.state.editor_error = None;
                        let hint = format!(
                            "{} {}",
                            ms(page.locale, "modalPasteDetected"),
                            parsed.detected_kind
                        );
                        toast(hint.clone(), ToastTone::Info);
                        page.state.modal_info = Some(hint);
                    }
                    servers => {
                        let servers = servers.to_vec();
                        page.dispatch(
                            cx,
                            move |worker| {
                                worker.save_servers(&servers, ConflictStrategy::Rename)
                            },
                            move |page, result, _cx| match result {
                                Ok(delta) => {
                                    apply_delta(page, delta);
                                    page.dismiss_modal();
                                    if page.state.tab != McpTab::Project {
                                        page.state.tab = McpTab::Managed;
                                    }
                                    toast(ms(page.locale, "savedToast"), ToastTone::Success);
                                }
                                Err(error) => page.state.editor_error = Some(error),
                            },
                        );
                    }
                }
            },
        );
    }
}
