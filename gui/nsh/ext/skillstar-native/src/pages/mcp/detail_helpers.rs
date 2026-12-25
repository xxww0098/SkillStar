//! MCP 详情抽屉的纯派生辅助。

use std::collections::BTreeSet;

use crate::i18n::Locale;
use crate::pages::mcp::mcp_strings::{ms, msf};
use crate::pages::mcp::types::{McpAgentTarget, McpServerRecord, McpTransport};

/// `endpoint`：stdio 是命令 + 参数，其它是 url。
pub(crate) fn endpoint_for_server(server: &McpServerRecord) -> String {
    if server.transport == McpTransport::Stdio {
        let joined = format!("{} {}", server.command, server.args.join(" "));
        joined.trim().to_string()
    } else {
        server.url.clone()
    }
}

/// `keyChips`：stdio 看 env 的键，其余看 headers 的键。
pub(crate) fn key_chips(server: &McpServerRecord) -> Vec<String> {
    if server.transport == McpTransport::Stdio {
        server.env.keys().cloned().collect()
    } else {
        server.headers.keys().cloned().collect()
    }
}

/// `enabledAgentSet`
#[allow(dead_code, reason = "Kit 同款，只有 detail_helpers.rs 自己的单元测试在用；随纯逻辑文件原样搬来、测试钉行为")]
pub(crate) fn enabled_agent_set(server: &McpServerRecord) -> BTreeSet<String> {
    server.agents.iter().cloned().collect()
}

/// `disabledToolSet`
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/mcp/detail_helpers.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub(crate) fn disabled_tool_set(server: &McpServerRecord) -> BTreeSet<String> {
    server.disabled_tools.iter().cloned().collect()
}

/// `routeOn`：route 且非 sse。
pub(crate) fn route_on(server: &McpServerRecord) -> bool {
    server.route && server.transport != McpTransport::Sse
}

/// `routeLocked`：sse 恒直接连接。
pub(crate) fn route_locked(server: &McpServerRecord) -> bool {
    server.transport == McpTransport::Sse
}

/// `unsupportedToolsAgents`：已启用智能体里不支持关闭工具的（返回名字）。
pub(crate) fn unsupported_tools_agents(
    server: &McpServerRecord,
    agents: &[McpAgentTarget],
) -> Vec<String> {
    server
        .agents
        .iter()
        .filter_map(|id| agents.iter().find(|a| &a.id == id))
        .filter(|a| !a.supports_tools_off)
        .map(|a| a.name.clone())
        .collect()
}

/// `headerSubtitle`：`TRANSPORT · 已同步 N 个智能体`（或 rowAgentsNone）。
pub(crate) fn header_subtitle(locale: Locale, server: &McpServerRecord) -> String {
    let transport = server.transport.as_str().to_uppercase();
    let count = server.agents.len();
    let sync_text = if count > 0 {
        msf(locale, "detailSyncSummary", &[("n", &count.to_string())])
    } else {
        ms(locale, "rowAgentsNone")
    };
    format!("{transport} · {sync_text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_and_key_chips_follow_transport() {
        let mut stdio = McpServerRecord { command: "npx".into(), args: vec!["-y".into(), "pkg".into()], ..Default::default() };
        stdio.env.insert("A".into(), "1".into());
        assert_eq!(endpoint_for_server(&stdio), "npx -y pkg");
        assert_eq!(key_chips(&stdio), vec!["A".to_string()]);
        let http = McpServerRecord { transport: McpTransport::Http, url: "https://x".into(), ..Default::default() };
        assert_eq!(endpoint_for_server(&http), "https://x");
        assert!(key_chips(&http).is_empty());
    }

    #[test]
    fn route_and_tool_support_helpers() {
        let sse = McpServerRecord { transport: McpTransport::Sse, route: true, ..Default::default() };
        assert!(!route_on(&sse));
        assert!(route_locked(&sse));
        let stdio = McpServerRecord { route: true, ..Default::default() };
        assert!(route_on(&stdio));
        assert!(!route_locked(&stdio));

        let server = McpServerRecord { agents: vec!["a".into(), "b".into()], ..Default::default() };
        let agents = vec![
            McpAgentTarget { id: "a".into(), name: "Alpha".into(), supports_tools_off: true, ..Default::default() },
            McpAgentTarget { id: "b".into(), name: "Beta".into(), supports_tools_off: false, ..Default::default() },
        ];
        assert_eq!(unsupported_tools_agents(&server, &agents), vec!["Beta".to_string()]);
        assert!(enabled_agent_set(&server).contains("a"));
    }

    #[test]
    fn header_subtitle_uses_transport_and_agent_count() {
        let mut server = McpServerRecord::default();
        assert!(header_subtitle(Locale::En, &server).starts_with("STDIO · "));
        server.agents = vec!["a".into(), "b".into()];
        assert!(header_subtitle(Locale::En, &server).contains("2"));
    }
}
