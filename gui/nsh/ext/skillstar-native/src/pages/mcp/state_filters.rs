//! MCP 状态页的派生筛选/排序/选择纯逻辑。

use std::collections::BTreeSet;

use crate::pages::mcp::types::{FoundServer, McpAgentTarget, McpServerRecord, McpTransport};

/// PROBE_ALL_CONCURRENCY。
pub(crate) const PROBE_ALL_CONCURRENCY: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum McpTab {
    #[default]
    Managed,
    Store,
    Project,
    Calls,
}

impl McpTab {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Managed => "managed",
            Self::Store => "store",
            Self::Project => "project",
            Self::Calls => "calls",
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "store" => Self::Store,
            "project" => Self::Project,
            "calls" => Self::Calls,
            _ => Self::Managed,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StatusFilter {
    #[default]
    All,
    Active,
    Paused,
}

impl StatusFilter {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Active => "active",
            Self::Paused => "paused",
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "active" => Self::Active,
            "paused" => Self::Paused,
            _ => Self::All,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SortOrder {
    #[default]
    Asc,
    Desc,
}

impl SortOrder {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "desc" => Self::Desc,
            _ => Self::Asc,
        }
    }
}

/// `pausedCount`
pub(crate) fn paused_count(servers: &[McpServerRecord]) -> usize {
    servers.iter().filter(|server| server.paused).count()
}

/// `filteredServers`：状态筛选只在有暂停项时生效；q 匹配 name/command/url/args；
#[allow(dead_code, reason = "Kit 同款，只有 state_filters.rs 自己的单元测试在用；随纯逻辑文件原样搬来、测试钉行为")]
/// 结果按 name 排序（asc/desc）。
pub(crate) fn filtered_servers(
    servers: &[McpServerRecord],
    query: &str,
    sort_order: SortOrder,
    status_filter: StatusFilter,
    paused_count: usize,
) -> Vec<McpServerRecord> {
    filtered_server_indices(servers, query, sort_order, status_filter, paused_count)
        .into_iter()
        .filter_map(|index| servers.get(index).cloned())
        .collect()
}

/// 虚拟列表只保存顺序，避免为屏外行复制命令、环境变量和请求头。
pub(super) fn filtered_server_indices(
    servers: &[McpServerRecord],
    query: &str,
    sort_order: SortOrder,
    status_filter: StatusFilter,
    paused_count: usize,
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let sf = if paused_count > 0 { status_filter } else { StatusFilter::All };
    let mut list: Vec<usize> = servers
        .iter()
        .enumerate()
        .filter(|(_, server)| {
            if sf == StatusFilter::Active && server.paused {
                return false;
            }
            if sf == StatusFilter::Paused && !server.paused {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            server.name.to_lowercase().contains(&q)
                || server.command.to_lowercase().contains(&q)
                || server.url.to_lowercase().contains(&q)
                || server.args.iter().any(|arg| arg.to_lowercase().contains(&q))
        })
        .map(|(index, _)| index)
        .collect();
    list.sort_by(|&a, &b| servers[a].name.cmp(&servers[b].name));
    if sort_order == SortOrder::Desc {
        list.reverse();
    }
    list
}

/// `filteredFound`：q 匹配 server.name / agentName / command / url。
pub(crate) fn filtered_found(found: &[FoundServer], query: &str) -> Vec<FoundServer> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return found.to_vec();
    }
    found
        .iter()
        .filter(|item| {
            item.server.name.to_lowercase().contains(&q)
                || item.agent_name.to_lowercase().contains(&q)
                || item.server.command.to_lowercase().contains(&q)
                || item.server.url.to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

/// `visibleAgents`：installedOnly 时安装的或某服务在用的；筛空就回全量。
pub(crate) fn visible_agents(
    agents: &[McpAgentTarget],
    servers: &[McpServerRecord],
    installed_only: bool,
) -> Vec<McpAgentTarget> {
    if !installed_only {
        return agents.to_vec();
    }
    let active: BTreeSet<&str> = servers.iter().flat_map(|s| s.agents.iter().map(String::as_str)).collect();
    let filtered: Vec<McpAgentTarget> = agents
        .iter()
        .filter(|agent| agent.installed || active.contains(agent.id.as_str()))
        .cloned()
        .collect();
    if filtered.is_empty() { agents.to_vec() } else { filtered }
}

/// `quickAgents`：已安装的；没有就用某服务在用的。
pub(crate) fn quick_agents(agents: &[McpAgentTarget], servers: &[McpServerRecord]) -> Vec<McpAgentTarget> {
    let installed: Vec<McpAgentTarget> = agents.iter().filter(|a| a.installed).cloned().collect();
    if !installed.is_empty() {
        return installed;
    }
    let active: BTreeSet<&str> = servers.iter().flat_map(|s| s.agents.iter().map(String::as_str)).collect();
    agents.iter().filter(|a| active.contains(a.id.as_str())).cloned().collect()
}

/// `filteredAgents`：在 visibleAgents 基上按 name/id 包含过滤。
pub(crate) fn filtered_agents(
    agents: &[McpAgentTarget],
    servers: &[McpServerRecord],
    installed_only: bool,
    query: &str,
) -> Vec<McpAgentTarget> {
    let q = query.trim().to_lowercase();
    let base = visible_agents(agents, servers, installed_only);
    if q.is_empty() {
        return base;
    }
    base.into_iter()
        .filter(|a| a.name.to_lowercase().contains(&q) || a.id.to_lowercase().contains(&q))
        .collect()
}

/// `compatibleRouteServers`：未暂停且非 sse。
pub(crate) fn compatible_route_servers(servers: &[McpServerRecord]) -> Vec<McpServerRecord> {
    servers
        .iter()
        .filter(|s| !s.paused && s.transport != McpTransport::Sse)
        .cloned()
        .collect()
}

/// `routedServersCount`
pub(crate) fn routed_servers_count(servers: &[McpServerRecord]) -> usize {
    compatible_route_servers(servers).iter().filter(|s| s.route).count()
}

/// `probingCount`：单探测名不在 set 里时加 1（避免重复计）。
#[allow(dead_code, reason = "Kit 同款，只有 state_filters.rs 自己的单元测试在用；随纯逻辑文件原样搬来、测试钉行为")]
pub(crate) fn probing_count(set_size: usize, single: Option<&str>, set: &BTreeSet<String>) -> usize {
    match single {
        Some(name) if !set.contains(name) => set_size + 1,
        _ => set_size,
    }
}

/// `isProbing`
#[allow(dead_code, reason = "Kit 同款，只有 state_filters.rs 自己的单元测试在用；随纯逻辑文件原样搬来、测试钉行为")]
pub(crate) fn is_probing(name: &str, single: Option<&str>, set: &BTreeSet<String>) -> bool {
    single == Some(name) || set.contains(name)
}

/// `defaultInstallAgents`：已安装智能体的 id 列表。
pub(crate) fn default_install_agents(agents: &[McpAgentTarget]) -> Vec<String> {
    agents.iter().filter(|a| a.installed).map(|a| a.id.clone()).collect()
}

/// `reconcileSelection`：当前选中不在新列表时选第一个；无选中且没手动关详情也选第一个。
pub(crate) fn reconciled_selection(
    current: Option<&str>,
    names: &[String],
    detail_dismissed: bool,
) -> Option<String> {
    match current {
        Some(sel) => {
            if !names.iter().any(|name| name == sel) {
                names.first().cloned()
            } else {
                Some(sel.to_string())
            }
        }
        None => {
            if detail_dismissed {
                None
            } else {
                names.first().cloned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str) -> McpServerRecord {
        McpServerRecord { name: name.into(), ..Default::default() }
    }

    #[test]
    fn filtered_servers_search_status_and_sort() {
        let mut a = server("beta");
        a.command = "npx foo".into();
        let mut b = server("alpha");
        b.args = vec!["--needle".into()];
        let mut c = server("gamma");
        c.paused = true;
        let servers = vec![a, b, c];
        let asc = filtered_servers(&servers, "", SortOrder::Asc, StatusFilter::All, 1);
        assert_eq!(asc[0].name, "alpha");
        assert_eq!(asc[2].name, "gamma");
        let desc = filtered_servers(&servers, "", SortOrder::Desc, StatusFilter::All, 1);
        assert_eq!(desc[0].name, "gamma");
        assert_eq!(filtered_servers(&servers, "needle", SortOrder::Asc, StatusFilter::All, 1).len(), 1);
        assert_eq!(filtered_servers(&servers, "npx", SortOrder::Asc, StatusFilter::All, 1).len(), 1);
        assert_eq!(filtered_servers(&servers, "", SortOrder::Asc, StatusFilter::Active, 1).len(), 2);
        assert_eq!(filtered_servers(&servers, "", SortOrder::Asc, StatusFilter::Paused, 1).len(), 1);
        assert_eq!(filtered_servers(&servers, "", SortOrder::Asc, StatusFilter::Paused, 0).len(), 3);
    }

    #[test]
    fn found_agents_and_routing_helpers() {
        let found = vec![FoundServer { agent_name: "Claude".into(), server: server("srv"), ..Default::default() }];
        assert_eq!(filtered_found(&found, "claude").len(), 1);
        assert_eq!(filtered_found(&found, "zzz").len(), 0);

        let agents = vec![
            McpAgentTarget { id: "a".into(), name: "Alpha".into(), installed: true, ..Default::default() },
            McpAgentTarget { id: "b".into(), name: "Beta".into(), ..Default::default() },
        ];
        let mut s = server("s");
        s.agents = vec!["b".into()];
        let servers = vec![s];
        assert_eq!(visible_agents(&agents, &servers, true).len(), 2);
        assert_eq!(visible_agents(&agents, &servers, false).len(), 2);
        assert_eq!(quick_agents(&agents, &servers).len(), 1);
        assert_eq!(filtered_agents(&agents, &servers, true, "alp").len(), 1);

        let mut sse = server("sse");
        sse.transport = McpTransport::Sse;
        let mut routed = server("r");
        routed.route = true;
        let all = vec![sse, routed];
        assert_eq!(compatible_route_servers(&all).len(), 1);
        assert_eq!(routed_servers_count(&all), 1);
    }

    #[test]
    fn probing_counts_default_agents_and_selection() {
        let set = BTreeSet::from(["a".to_string()]);
        assert_eq!(probing_count(1, Some("a"), &set), 1);
        assert_eq!(probing_count(1, Some("b"), &set), 2);
        assert_eq!(probing_count(1, None, &set), 1);
        assert!(is_probing("a", None, &set));
        assert!(is_probing("b", Some("b"), &set));

        let agents = vec![
            McpAgentTarget { id: "a".into(), installed: true, ..Default::default() },
            McpAgentTarget { id: "b".into(), ..Default::default() },
        ];
        assert_eq!(default_install_agents(&agents), vec!["a".to_string()]);

        let names = vec!["x".to_string(), "y".to_string()];
        assert_eq!(reconciled_selection(Some("x"), &names, true).as_deref(), Some("x"));
        assert_eq!(reconciled_selection(Some("z"), &names, true).as_deref(), Some("x"));
        assert_eq!(reconciled_selection(None, &names, false).as_deref(), Some("x"));
        assert_eq!(reconciled_selection(None, &names, true), None);
    }
}
