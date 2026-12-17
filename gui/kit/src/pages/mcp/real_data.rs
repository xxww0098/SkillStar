//! MCP 页真实快照装载：ss-mcp-hub::get_snapshot → LibrarySnapshot 工作态。
//!
//! 快照包含：servers / agents / found / warnings。

use crate::pages::mcp::types::LibrarySnapshot;
use crate::pages::mcp::view::McpPageState;

/// 首次装载：managed servers、agent targets、发现已有服务（found）、同步告警。
pub fn load_mcp_state() -> McpPageState {
    let mut state = McpPageState {
        agent_scope_installed: true,
        ..Default::default()
    };
    match ss_mcp_hub::get_snapshot() {
        Ok(snapshot) => {
            let value = serde_json::to_value(&snapshot).unwrap_or(serde_json::Value::Null);
            let snapshot = LibrarySnapshot::from_value(&value);
            state.servers = snapshot.servers;
            state.reconcile_servers();
            state.agents = snapshot.agents;
            state.found = snapshot.found;
            state.warnings = snapshot.warnings;
            state.found_open = state.found.len() <= 3;
        }
        Err(error) => {
            state.warnings = vec![crate::pages::mcp::types::SyncWarning {
                agent_id: String::new(),
                path: String::new(),
                code: "snapshot".to_string(),
                message: format!("{error:#}"),
            }];
        }
    }
    state.loading = false;
    state
}
