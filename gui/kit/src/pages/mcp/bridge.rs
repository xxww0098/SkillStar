//! MCP 页面通过 [`McpBridge`] 访问服务配置，测试可注入替身。
//! [`RealMcpBridge`] 调用 ss-mcp-hub 和 ss-core，并将错误转换为页面提示。

use std::path::PathBuf;
use std::rc::Rc;

use crate::pages::mcp::types::{
    BackupEntry, BackupRestoreResult, CheckResult, ConflictStrategy, DiscoveredTool, LibraryDelta,
    LibrarySnapshot, McpActivity, McpAgentActivity, McpCallPoint, McpFailure,
    McpRouterConfigResult, McpRouterStatus, McpServerActivity, McpServerRecord, McpToolActivity,
    McpTransport, ParsedPasteResult, ProjectSnippet, StoreInputSpec, StoreInstallRequest,
    StoreItem, StoreSearchResponse,
};
use crate::pages::mcp::view::McpPage;

/// MCP 页面使用的操作接口。
pub trait McpBridge {
    fn worker(&self) -> Option<Box<dyn McpBridge + Send>> {
        None
    }

    fn snapshot(&self) -> Result<LibrarySnapshot, String>;
    fn save_server(
        &self,
        server: &McpServerRecord,
        original_name: Option<&str>,
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String>;
    fn save_servers(
        &self,
        servers: &[McpServerRecord],
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String>;
    fn toggle_server_agent(
        &self,
        name: &str,
        agent_id: &str,
        enabled: bool,
    ) -> Result<LibraryDelta, String>;
    fn set_server_agents(&self, name: &str, agent_ids: &[String]) -> Result<LibraryDelta, String>;
    fn set_server_paused(&self, name: &str, paused: bool) -> Result<LibraryDelta, String>;
    fn batch_set_paused(&self, names: &[String], paused: bool) -> Result<LibraryDelta, String>;
    fn remove_server(&self, name: &str) -> Result<LibraryDelta, String>;
    fn batch_remove_servers(&self, names: &[String]) -> Result<LibraryDelta, String>;
    fn import_found_server(
        &self,
        agent_id: &str,
        name: &str,
        conflict: ConflictStrategy,
    ) -> Result<LibrarySnapshot, String>;
    fn remove_found_server(&self, agent_id: &str, name: &str) -> Result<LibrarySnapshot, String>;
    fn sync_all(&self) -> Result<LibrarySnapshot, String>;
    fn parse_paste(&self, raw: &str) -> Result<ParsedPasteResult, String>;
    fn check_server(&self, name: &str) -> Result<CheckResult, String>;
    fn list_backups(&self, limit: Option<u32>) -> Result<Vec<BackupEntry>, String>;
    fn restore_backup(&self, backup_id: &str) -> Result<BackupRestoreResult, String>;
    fn install_store_server(&self, request: &StoreInstallRequest) -> Result<LibraryDelta, String>;
    fn query_store(
        &self,
        query: &str,
        online: bool,
        limit: u32,
    ) -> Result<StoreSearchResponse, String>;
    fn project_snippets(
        &self,
        agents: &[String],
        project_root: Option<&str>,
    ) -> Result<Vec<ProjectSnippet>, String>;
    fn calls_activity(&self, period: &str) -> Result<McpActivity, String>;
    fn calls_clear(&self) -> Result<(), String>;
    fn router_status(&self) -> Result<McpRouterStatus, String>;
    fn set_router_config(
        &self,
        enabled: bool,
        port: Option<u16>,
    ) -> Result<McpRouterConfigResult, String>;
}

/// 真实桥：直接调 ss-mcp-hub / ss-core 的 MCP API。
pub struct RealMcpBridge;

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn hub_transport(transport: McpTransport) -> ss_mcp_hub::Transport {
    match transport {
        McpTransport::Stdio => ss_mcp_hub::Transport::Stdio,
        McpTransport::Http => ss_mcp_hub::Transport::Http,
        McpTransport::Sse => ss_mcp_hub::Transport::Sse,
    }
}

fn hub_conflict(strategy: ConflictStrategy) -> ss_mcp_hub::ConflictStrategy {
    match strategy {
        ConflictStrategy::Rename => ss_mcp_hub::ConflictStrategy::Rename,
        ConflictStrategy::Replace => ss_mcp_hub::ConflictStrategy::Replace,
        ConflictStrategy::Keep => ss_mcp_hub::ConflictStrategy::Keep,
    }
}

fn hub_server(record: &McpServerRecord) -> ss_mcp_hub::McpServer {
    ss_mcp_hub::McpServer {
        name: record.name.clone(),
        transport: hub_transport(record.transport),
        command: record.command.clone(),
        args: record.args.clone(),
        env: record.env.clone(),
        url: record.url.clone(),
        headers: record.headers.clone(),
        paused: record.paused,
        route: record.route,
        agents: record.agents.clone(),
        disabled_tools: record.disabled_tools.clone(),
        startup_timeout_sec: record.startup_timeout_sec,
        market_id: record.market_id.clone(),
        updated_at: record.updated_at.clone(),
    }
}

fn gui_snapshot(snapshot: ss_mcp_hub::LibrarySnapshot) -> Result<LibrarySnapshot, String> {
    let value = serde_json::to_value(snapshot).map_err(error_text)?;
    Ok(LibrarySnapshot::from_value(&value))
}

fn gui_delta(delta: ss_mcp_hub::LibraryDelta) -> Result<LibraryDelta, String> {
    let value = serde_json::to_value(delta).map_err(error_text)?;
    Ok(LibraryDelta::from_value(&value))
}

/// A full snapshot reduced to the servers/warnings pair a delta carries.
fn snapshot_delta(snapshot: LibrarySnapshot) -> LibraryDelta {
    LibraryDelta {
        servers: snapshot.servers,
        warnings: snapshot.warnings,
    }
}

fn gui_check_result(result: ss_mcp_hub::CheckResult) -> CheckResult {
    CheckResult {
        ok: result.ok,
        server_name: result.server_name,
        server_version: result.server_version,
        tools: result
            .tools
            .into_iter()
            .map(|tool| DiscoveredTool {
                name: tool.name,
                description: tool.description,
            })
            .collect(),
        error: result.error,
        duration_ms: result.duration_ms as f64,
    }
}

fn gui_backup_entry(entry: ss_mcp_hub::BackupEntry) -> BackupEntry {
    BackupEntry {
        id: entry.id,
        file_name: entry.file_name,
        target_path: entry.target_path,
        created_at: entry.created_at,
        size_bytes: entry.size_bytes,
        existed: entry.existed,
    }
}

fn gui_backup_restore(result: ss_mcp_hub::BackupRestoreResult) -> BackupRestoreResult {
    BackupRestoreResult {
        id: result.id,
        target_path: result.target_path,
        removed_new_file: result.removed_new_file,
        restored_bytes: result.restored_bytes,
    }
}

fn gui_router_status(status: ss_mcp_hub::router::RouterStatus) -> McpRouterStatus {
    McpRouterStatus {
        enabled: status.enabled,
        port: status.port as u32,
        running: status.running,
        url: status.url,
    }
}

fn gui_store_item(item: ss_mcp_hub::StoreItem) -> Result<StoreItem, String> {
    let value = serde_json::to_value(item).map_err(error_text)?;
    Ok(StoreItem::from_value(&value))
}

fn hub_input_spec(spec: &StoreInputSpec) -> ss_mcp_hub::StoreInputSpec {
    ss_mcp_hub::StoreInputSpec {
        key: spec.key.clone(),
        where_field: spec.where_field.clone(),
        label: spec.label.clone(),
        description: spec.description.clone(),
        placeholder: spec.placeholder.clone(),
        secret: spec.secret,
        required: spec.required,
        format: spec.format.clone(),
    }
}

fn hub_store_item(item: &StoreItem) -> ss_mcp_hub::StoreItem {
    ss_mcp_hub::StoreItem {
        id: item.id.clone(),
        name: item.name.clone(),
        title: item.title.clone(),
        description: item.description.clone(),
        publisher: item.publisher.clone(),
        icon: item.icon.clone(),
        homepage: item.homepage.clone(),
        transport: hub_transport(item.transport),
        runs: item.runs.clone(),
        sign_in: item.sign_in,
        featured: item.featured,
        match_by_addr: item.match_by_addr,
        source: item.source.clone(),
        stars: item.stars.map(|value| value as u64),
        have: item.have.clone(),
        inputs: item.inputs.iter().map(hub_input_spec).collect(),
        template: hub_server(&item.template),
    }
}

fn gui_activity(activity: ss_mcp_hub::McpActivity) -> McpActivity {
    McpActivity {
        period: activity.period,
        bucket: activity.bucket,
        starts_ms: activity
            .starts_ms
            .into_iter()
            .map(|value| value as f64)
            .collect(),
        until_ms: activity.until_ms as f64,
        calls: activity.calls as f64,
        failed: activity.failed as f64,
        p50_ms: activity.p50_ms as f64,
        p95_ms: activity.p95_ms as f64,
        prev_calls: activity.prev_calls as f64,
        prev_failed: activity.prev_failed as f64,
        series: activity
            .series
            .into_iter()
            .map(|value| value as f64)
            .collect(),
        failed_series: activity
            .failed_series
            .into_iter()
            .map(|value| value as f64)
            .collect(),
        servers: activity
            .servers
            .into_iter()
            .map(|server| McpServerActivity {
                name: server.name,
                calls: server.calls as f64,
                failed: server.failed as f64,
                p50_ms: server.p50_ms as f64,
                p95_ms: server.p95_ms as f64,
                last_ms: server.last_ms as f64,
                series: server
                    .series
                    .into_iter()
                    .map(|value| value as f64)
                    .collect(),
                failed_series: server
                    .failed_series
                    .into_iter()
                    .map(|value| value as f64)
                    .collect(),
                tools: server
                    .tools
                    .into_iter()
                    .map(|tool| McpToolActivity {
                        name: tool.name,
                        calls: tool.calls as f64,
                        failed: tool.failed as f64,
                        p50_ms: tool.p50_ms as f64,
                        p95_ms: tool.p95_ms as f64,
                        last_ms: tool.last_ms as f64,
                        last_error: tool.last_error,
                        last_error_ms: tool.last_error_ms as f64,
                    })
                    .collect(),
            })
            .collect(),
        agents: activity
            .agents
            .into_iter()
            .map(|agent| McpAgentActivity {
                agent: agent.agent,
                calls: agent.calls as f64,
                failed: agent.failed as f64,
            })
            .collect(),
        failures: activity
            .failures
            .into_iter()
            .map(|failure| McpFailure {
                server: failure.server,
                tool: failure.tool,
                error: failure.error,
                count: failure.count as f64,
                last_ms: failure.last_ms as f64,
                calls: failure
                    .calls
                    .into_iter()
                    .map(|point| McpCallPoint {
                        at_ms: point.at_ms as f64,
                        agent: point.agent,
                        duration_ms: point.duration_ms as f64,
                    })
                    .collect(),
            })
            .collect(),
    }
}

impl McpBridge for RealMcpBridge {
    fn worker(&self) -> Option<Box<dyn McpBridge + Send>> {
        Some(Box::new(Self))
    }

    fn snapshot(&self) -> Result<LibrarySnapshot, String> {
        gui_snapshot(ss_mcp_hub::get_snapshot().map_err(error_text)?)
    }

    fn save_server(
        &self,
        server: &McpServerRecord,
        original_name: Option<&str>,
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        let snapshot =
            ss_mcp_hub::save_server(hub_server(server), original_name, hub_conflict(conflict))
                .map_err(error_text)?;
        Ok(snapshot_delta(gui_snapshot(snapshot)?))
    }

    fn save_servers(
        &self,
        servers: &[McpServerRecord],
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        let batch: Vec<ss_mcp_hub::McpServer> = servers.iter().map(hub_server).collect();
        gui_delta(
            ss_mcp_hub::save_servers_batch(batch, hub_conflict(conflict)).map_err(error_text)?,
        )
    }

    fn toggle_server_agent(
        &self,
        name: &str,
        agent_id: &str,
        enabled: bool,
    ) -> Result<LibraryDelta, String> {
        let snapshot =
            ss_mcp_hub::toggle_server_agent(name, agent_id, enabled).map_err(error_text)?;
        Ok(snapshot_delta(gui_snapshot(snapshot)?))
    }

    fn set_server_agents(&self, name: &str, agent_ids: &[String]) -> Result<LibraryDelta, String> {
        gui_delta(
            ss_mcp_hub::set_server_agents_delta(name, agent_ids.to_vec()).map_err(error_text)?,
        )
    }

    fn set_server_paused(&self, name: &str, paused: bool) -> Result<LibraryDelta, String> {
        let snapshot = ss_mcp_hub::set_server_paused(name, paused).map_err(error_text)?;
        Ok(snapshot_delta(gui_snapshot(snapshot)?))
    }

    fn batch_set_paused(&self, names: &[String], paused: bool) -> Result<LibraryDelta, String> {
        gui_delta(ss_mcp_hub::batch_set_paused(names, paused).map_err(error_text)?)
    }

    fn remove_server(&self, name: &str) -> Result<LibraryDelta, String> {
        let snapshot = ss_mcp_hub::remove_server(name).map_err(error_text)?;
        Ok(snapshot_delta(gui_snapshot(snapshot)?))
    }

    fn batch_remove_servers(&self, names: &[String]) -> Result<LibraryDelta, String> {
        gui_delta(ss_mcp_hub::batch_remove_servers(names).map_err(error_text)?)
    }

    fn import_found_server(
        &self,
        agent_id: &str,
        name: &str,
        conflict: ConflictStrategy,
    ) -> Result<LibrarySnapshot, String> {
        gui_snapshot(
            ss_mcp_hub::import_found_server(agent_id, name, hub_conflict(conflict))
                .map_err(error_text)?,
        )
    }

    fn remove_found_server(&self, agent_id: &str, name: &str) -> Result<LibrarySnapshot, String> {
        gui_snapshot(ss_mcp_hub::remove_found_server(agent_id, name).map_err(error_text)?)
    }

    fn sync_all(&self) -> Result<LibrarySnapshot, String> {
        gui_snapshot(ss_mcp_hub::sync_all().map_err(error_text)?)
    }

    fn parse_paste(&self, raw: &str) -> Result<ParsedPasteResult, String> {
        let parsed = ss_mcp_hub::parse_pasted_config(raw).map_err(error_text)?;
        let value = serde_json::to_value(parsed).map_err(error_text)?;
        let servers = value
            .get("servers")
            .and_then(serde_json::Value::as_array)
            .map(|items| items.iter().map(McpServerRecord::from_value).collect())
            .unwrap_or_default();
        let detected_kind = value
            .get("detectedKind")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        Ok(ParsedPasteResult {
            servers,
            detected_kind,
        })
    }

    fn check_server(&self, name: &str) -> Result<CheckResult, String> {
        let server = ss_mcp_hub::get_server(name).map_err(error_text)?;
        let result = futures::executor::block_on(ss_mcp_hub::check_server(&server));
        Ok(gui_check_result(result))
    }

    fn list_backups(&self, limit: Option<u32>) -> Result<Vec<BackupEntry>, String> {
        let entries =
            ss_mcp_hub::list_backups(limit.map(|value| value as usize)).map_err(error_text)?;
        Ok(entries.into_iter().map(gui_backup_entry).collect())
    }

    fn restore_backup(&self, backup_id: &str) -> Result<BackupRestoreResult, String> {
        let result = ss_mcp_hub::restore_backup(backup_id, None).map_err(error_text)?;
        Ok(gui_backup_restore(result))
    }

    fn install_store_server(&self, request: &StoreInstallRequest) -> Result<LibraryDelta, String> {
        let hub_request = ss_mcp_hub::StoreInstallRequest {
            item: hub_store_item(&request.item),
            name: request.name.clone(),
            values: request.values.clone(),
            agents: request.agents.clone(),
        };
        let snapshot = ss_mcp_hub::install_store_server(hub_request).map_err(error_text)?;
        Ok(snapshot_delta(gui_snapshot(snapshot)?))
    }

    fn query_store(
        &self,
        query: &str,
        online: bool,
        limit: u32,
    ) -> Result<StoreSearchResponse, String> {
        let response =
            futures::executor::block_on(ss_mcp_hub::query_store(query, online, limit as usize))
                .map_err(error_text)?;
        let items = response
            .items
            .into_iter()
            .map(gui_store_item)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(StoreSearchResponse {
            items,
            online_used: response.online_used,
            online_error: response.online_error,
        })
    }

    fn project_snippets(
        &self,
        agents: &[String],
        project_root: Option<&str>,
    ) -> Result<Vec<ProjectSnippet>, String> {
        let library = ss_mcp_hub::read_library_unlocked_wrapper().map_err(error_text)?;
        let root = project_root
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let snippets =
            ss_mcp_hub::build_project_snippets(root.as_deref(), &library.servers, agents);
        Ok(snippets
            .into_iter()
            .map(|snippet| ProjectSnippet {
                agent_id: snippet.agent_id,
                agent_name: snippet.agent_name,
                rel_path: snippet.rel_path,
                format: snippet.format.as_str().to_string(),
                content: snippet.content,
            })
            .collect())
    }

    fn calls_activity(&self, period: &str) -> Result<McpActivity, String> {
        Ok(gui_activity(ss_mcp_hub::activity_now(period)))
    }

    fn calls_clear(&self) -> Result<(), String> {
        ss_mcp_hub::clear_calls().map_err(error_text)
    }

    fn router_status(&self) -> Result<McpRouterStatus, String> {
        Ok(gui_router_status(ss_mcp_hub::router::status()))
    }

    fn set_router_config(
        &self,
        enabled: bool,
        port: Option<u16>,
    ) -> Result<McpRouterConfigResult, String> {
        let mut config = ss_core::config::mcp_router::load();
        config.enabled = enabled;
        if let Some(port) = port {
            config.port = ss_core::config::mcp_router::resolve_port(port);
        }
        ss_core::config::mcp_router::save(&config)
            .map_err(|error| format!("save router config: {error}"))?;
        let warning = ss_mcp_hub::sync_all().err().map(error_text);
        Ok(McpRouterConfigResult {
            status: gui_router_status(ss_mcp_hub::router::status()),
            warning,
        })
    }
}

/// 真实桥实例（测试也可用 `attach_mcp_bridge`）。
pub fn real_bridge() -> Rc<dyn McpBridge> {
    Rc::new(RealMcpBridge)
}

/// 给 `ShellView::new_bootstrapped` 的 mcp 页装上真实 MCP 域桥。
///
/// `ShellView::new_bootstrapped` 在 `page.update(cx, |page, cx| { ... })` 里调：
/// `crate::pages::mcp::bridge::attach_mcp_bridge(page);`
pub fn attach_mcp_bridge(page: &mut McpPage) {
    page.set_bridge(real_bridge());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_server_round_trips_the_record_fields() {
        let mut record = McpServerRecord {
            name: "demo".into(),
            transport: McpTransport::Http,
            url: "https://example.test/mcp".into(),
            paused: true,
            route: true,
            agents: vec!["claude".into()],
            disabled_tools: vec!["t1".into()],
            startup_timeout_sec: Some(20.),
            ..Default::default()
        };
        record.env.insert("KEY".into(), "value".into());
        let server = hub_server(&record);
        assert_eq!(server.name, "demo");
        assert_eq!(server.transport, ss_mcp_hub::Transport::Http);
        assert_eq!(server.startup_timeout_sec, Some(20.0));
        assert_eq!(server.disabled_tools, vec!["t1".to_string()]);
        assert!(server.paused && server.route);
    }

    #[test]
    fn gui_delta_parses_hub_delta_json() {
        let delta = ss_mcp_hub::LibraryDelta {
            servers: vec![ss_mcp_hub::McpServer {
                name: "alpha".into(),
                ..Default::default()
            }],
            warnings: vec![ss_mcp_hub::SyncWarning {
                agent_id: "claude".into(),
                path: "p".into(),
                code: "c".into(),
                message: "m".into(),
            }],
        };
        let gui = gui_delta(delta).expect("delta converts");
        assert_eq!(gui.servers[0].name, "alpha");
        assert_eq!(gui.warnings[0].code, "c");
    }
}
