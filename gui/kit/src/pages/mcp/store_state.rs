//! MCP 商店过滤与项目片段排序的纯逻辑。

use std::collections::BTreeSet;

use crate::pages::mcp::types::{McpTransport, ProjectSnippet, StoreItem};

/// `STORE_DEBOUNCE_MS`
pub const STORE_DEBOUNCE_MS: u64 = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StoreFilter {
    #[default]
    All,
    Featured,
    Stdio,
    Remote,
}

impl StoreFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Featured => "featured",
            Self::Stdio => "stdio",
            Self::Remote => "remote",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "featured" => Self::Featured,
            "stdio" => Self::Stdio,
            "remote" => Self::Remote,
            _ => Self::All,
        }
    }
}

/// `filteredStoreItems`：all / featured / stdio / remote（http 或 sse）。
pub fn filter_store_items(items: &[StoreItem], filter: StoreFilter) -> Vec<&StoreItem> {
    items.iter().filter(|item| filter.matches(item)).collect()
}

impl StoreFilter {
    pub(super) fn matches(self, item: &StoreItem) -> bool {
        match self {
            Self::All => true,
            Self::Featured => item.featured,
            Self::Stdio => item.transport == McpTransport::Stdio,
            Self::Remote => matches!(item.transport, McpTransport::Http | McpTransport::Sse),
        }
    }
}

/// `sortedProjectSnippets`：已安装智能体的片段在前，其余保持相对顺序。
pub fn sort_project_snippets<'a>(
    list: &'a [ProjectSnippet],
    installed: &BTreeSet<String>,
) -> Vec<&'a ProjectSnippet> {
    let mut installed_first = Vec::new();
    let mut rest = Vec::new();
    for snippet in list {
        if installed.contains(&snippet.agent_id) {
            installed_first.push(snippet);
        } else {
            rest.push(snippet);
        }
    }
    installed_first.extend(rest);
    installed_first
}

/// `loadProjectSnippets` 的选中智能体回退：未选过或已不在列表里时选排序首个。
pub fn preferred_project_agent(
    list: &[ProjectSnippet],
    sorted: &[&ProjectSnippet],
    project_agent_chosen: bool,
    selected: &str,
) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    if !project_agent_chosen || !list.iter().any(|s| s.agent_id == selected) {
        let preferred = sorted
            .first()
            .map(|s| s.agent_id.clone())
            .unwrap_or_else(|| list[0].agent_id.clone());
        return Some(preferred);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, transport: McpTransport, featured: bool) -> StoreItem {
        StoreItem {
            name: name.into(),
            transport,
            featured,
            ..Default::default()
        }
    }

    #[test]
    fn store_filters_match_the_ts_predicates() {
        let items = vec![
            item("a", McpTransport::Stdio, true),
            item("b", McpTransport::Http, false),
            item("c", McpTransport::Sse, false),
        ];
        assert_eq!(filter_store_items(&items, StoreFilter::All).len(), 3);
        assert_eq!(filter_store_items(&items, StoreFilter::Featured).len(), 1);
        assert_eq!(filter_store_items(&items, StoreFilter::Stdio).len(), 1);
        assert_eq!(filter_store_items(&items, StoreFilter::Remote).len(), 2);
        assert_eq!(StoreFilter::parse("remote").as_str(), "remote");
        assert_eq!(StoreFilter::parse("x"), StoreFilter::All);
    }

    #[test]
    fn project_snippets_order_installed_first_and_pick_preferred_agent() {
        let list = vec![
            ProjectSnippet {
                agent_id: "a".into(),
                ..Default::default()
            },
            ProjectSnippet {
                agent_id: "b".into(),
                ..Default::default()
            },
        ];
        let installed = BTreeSet::from(["b".to_string()]);
        let sorted = sort_project_snippets(&list, &installed);
        assert_eq!(sorted[0].agent_id, "b");
        assert_eq!(sorted[1].agent_id, "a");
        assert_eq!(
            preferred_project_agent(&list, &sorted, false, "a").as_deref(),
            Some("b")
        );
        assert_eq!(preferred_project_agent(&list, &sorted, true, "a"), None);
        assert_eq!(
            preferred_project_agent(&list, &sorted, true, "zzz").as_deref(),
            Some("b")
        );
        assert_eq!(preferred_project_agent(&[], &[], false, "a"), None);
    }
}
