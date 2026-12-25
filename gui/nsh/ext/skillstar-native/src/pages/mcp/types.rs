//! MCP 页共享类型。
//!
//! 记录 / 活动 / 备份 / 路由状态的镜像结构，加宽容的 JSON 解析辅助。

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum McpTransport {
    #[default]
    Stdio,
    Http,
    Sse,
}

impl McpTransport {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Http => "http",
            Self::Sse => "sse",
        }
    }

    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "http" => Self::Http,
            "sse" => Self::Sse,
            _ => Self::Stdio,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ConflictStrategy {
    #[default]
    Rename,
    Replace,
    Keep,
}

impl ConflictStrategy {
    #[allow(dead_code, reason = "Kit 同款：域桥走 hub_conflict 换算，字符串口径只有 types.rs 自己的单元测试在钉；随纯逻辑文件原样搬来")]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Rename => "rename",
            Self::Replace => "replace",
            Self::Keep => "keep",
        }
    }

    #[allow(dead_code, reason = "Kit 同款：字符串口径只有 types.rs 自己的单元测试在钉；随纯逻辑文件原样搬来")]
    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "replace" => Self::Replace,
            "keep" => Self::Keep,
            _ => Self::Rename,
        }
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn string_map(value: &Value, key: &str) -> BTreeMap<String, String> {
    value
        .get(key)
        .and_then(Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpServerRecord {
    pub(crate) name: String,
    pub(crate) transport: McpTransport,
    pub(crate) command: String,
    pub(crate) args: Vec<String>,
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) url: String,
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) paused: bool,
    pub(crate) route: bool,
    pub(crate) agents: Vec<String>,
    pub(crate) disabled_tools: Vec<String>,
    pub(crate) startup_timeout_sec: Option<f64>,
    pub(crate) market_id: Option<String>,
    pub(crate) updated_at: Option<String>,
}

impl McpServerRecord {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            name: text(value, "name"),
            transport: McpTransport::parse(&text(value, "transport")),
            command: text(value, "command"),
            args: strings(value, "args"),
            env: string_map(value, "env"),
            url: text(value, "url"),
            headers: string_map(value, "headers"),
            paused: flag(value, "paused"),
            route: flag(value, "route"),
            agents: strings(value, "agents"),
            disabled_tools: strings(value, "disabledTools"),
            startup_timeout_sec: value.get("startupTimeoutSec").and_then(Value::as_f64),
            market_id: value
                .get("marketId")
                .and_then(Value::as_str)
                .map(str::to_string),
            updated_at: value
                .get("updatedAt")
                .and_then(Value::as_str)
                .map(str::to_string),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct McpAgentTarget {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) installed: bool,
    pub(crate) shared_here: bool,
    pub(crate) config_path: String,
    pub(crate) format: String,
    pub(crate) no_remote: bool,
    pub(crate) no_sse: bool,
    pub(crate) supports_tools_off: bool,
    pub(crate) supports_startup_timeout: bool,
    pub(crate) notes: Option<String>,
}

impl McpAgentTarget {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            id: text(value, "id"),
            name: text(value, "name"),
            installed: flag(value, "installed"),
            shared_here: flag(value, "sharedHere"),
            config_path: text(value, "configPath"),
            format: text(value, "format"),
            no_remote: flag(value, "noRemote"),
            no_sse: flag(value, "noSse"),
            supports_tools_off: flag(value, "supportsToolsOff"),
            supports_startup_timeout: flag(value, "supportsStartupTimeout"),
            notes: value
                .get("notes")
                .and_then(Value::as_str)
                .map(str::to_string),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FoundServer {
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) config_path: String,
    pub(crate) format: String,
    pub(crate) server: McpServerRecord,
}

impl FoundServer {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            agent_id: text(value, "agentId"),
            agent_name: text(value, "agentName"),
            config_path: text(value, "configPath"),
            format: text(value, "format"),
            server: value
                .get("server")
                .map(McpServerRecord::from_value)
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SyncWarning {
    pub(crate) agent_id: String,
    pub(crate) path: String,
    pub(crate) code: String,
    pub(crate) message: String,
}

impl SyncWarning {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            agent_id: text(value, "agentId"),
            path: text(value, "path"),
            code: text(value, "code"),
            message: text(value, "message"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LibrarySnapshot {
    pub(crate) servers: Vec<McpServerRecord>,
    pub(crate) agents: Vec<McpAgentTarget>,
    pub(crate) found: Vec<FoundServer>,
    pub(crate) warnings: Vec<SyncWarning>,
}

impl LibrarySnapshot {
    pub(crate) fn from_value(value: &Value) -> Self {
        let list = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        Self {
            servers: list("servers")
                .iter()
                .map(McpServerRecord::from_value)
                .collect(),
            agents: list("agents")
                .iter()
                .map(McpAgentTarget::from_value)
                .collect(),
            found: list("found").iter().map(FoundServer::from_value).collect(),
            warnings: list("warnings")
                .iter()
                .map(SyncWarning::from_value)
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LibraryDelta {
    pub(crate) servers: Vec<McpServerRecord>,
    pub(crate) warnings: Vec<SyncWarning>,
}

impl LibraryDelta {
    pub(crate) fn from_value(value: &Value) -> Self {
        let list = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        Self {
            servers: list("servers")
                .iter()
                .map(McpServerRecord::from_value)
                .collect(),
            warnings: list("warnings")
                .iter()
                .map(SyncWarning::from_value)
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DiscoveredTool {
    pub(crate) name: String,
    pub(crate) description: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CheckResult {
    pub(crate) ok: bool,
    pub(crate) server_name: String,
    pub(crate) server_version: String,
    pub(crate) tools: Vec<DiscoveredTool>,
    pub(crate) error: Option<String>,
    pub(crate) duration_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProjectSnippet {
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) rel_path: String,
    pub(crate) format: String,
    pub(crate) content: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StoreInputSpec {
    pub(crate) key: String,
    pub(crate) where_field: String,
    pub(crate) label: String,
    pub(crate) description: String,
    pub(crate) placeholder: String,
    pub(crate) secret: bool,
    pub(crate) required: bool,
    pub(crate) format: String,
}

impl StoreInputSpec {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            key: text(value, "key"),
            where_field: text(value, "whereField"),
            label: text(value, "label"),
            description: text(value, "description"),
            placeholder: text(value, "placeholder"),
            secret: flag(value, "secret"),
            required: flag(value, "required"),
            format: text(value, "format"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StoreItem {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) publisher: String,
    pub(crate) icon: String,
    pub(crate) homepage: String,
    pub(crate) transport: McpTransport,
    pub(crate) runs: String,
    pub(crate) sign_in: bool,
    pub(crate) featured: bool,
    pub(crate) match_by_addr: bool,
    pub(crate) source: String,
    pub(crate) stars: Option<f64>,
    pub(crate) have: Option<String>,
    pub(crate) inputs: Vec<StoreInputSpec>,
    pub(crate) template: McpServerRecord,
}

impl StoreItem {
    pub(crate) fn from_value(value: &Value) -> Self {
        Self {
            id: text(value, "id"),
            name: text(value, "name"),
            title: text(value, "title"),
            description: text(value, "description"),
            publisher: text(value, "publisher"),
            icon: text(value, "icon"),
            homepage: text(value, "homepage"),
            transport: McpTransport::parse(&text(value, "transport")),
            runs: text(value, "runs"),
            sign_in: flag(value, "signIn"),
            featured: flag(value, "featured"),
            match_by_addr: flag(value, "matchByAddr"),
            source: text(value, "source"),
            stars: value.get("stars").and_then(Value::as_f64),
            have: value
                .get("have")
                .and_then(Value::as_str)
                .map(str::to_string),
            inputs: value
                .get("inputs")
                .and_then(Value::as_array)
                .map(|items| items.iter().map(StoreInputSpec::from_value).collect())
                .unwrap_or_default(),
            template: value
                .get("template")
                .map(McpServerRecord::from_value)
                .unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StoreSearchResponse {
    pub(crate) items: Vec<StoreItem>,
    pub(crate) online_used: bool,
    pub(crate) online_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StoreInstallRequest {
    pub(crate) item: StoreItem,
    pub(crate) name: Option<String>,
    pub(crate) values: BTreeMap<String, String>,
    pub(crate) agents: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ParsedPasteResult {
    pub(crate) servers: Vec<McpServerRecord>,
    pub(crate) detected_kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BackupEntry {
    pub(crate) id: String,
    pub(crate) file_name: String,
    pub(crate) target_path: Option<String>,
    pub(crate) created_at: String,
    pub(crate) size_bytes: u64,
    pub(crate) existed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BackupRestoreResult {
    pub(crate) id: String,
    pub(crate) target_path: String,
    pub(crate) removed_new_file: bool,
    pub(crate) restored_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct McpRouterStatus {
    pub(crate) enabled: bool,
    pub(crate) port: u32,
    pub(crate) running: bool,
    pub(crate) url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct McpRouterConfigResult {
    pub(crate) status: McpRouterStatus,
    pub(crate) warning: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum McpPeriod {
    #[default]
    Day24h,
    Week7d,
    Month30d,
}

impl McpPeriod {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Day24h => "24h",
            Self::Week7d => "7d",
            Self::Month30d => "30d",
        }
    }

    #[allow(dead_code, reason = "Kit 同款：周期字符串只有 calls_format 的文案表在认；这里只有 types.rs 自己的单元测试在钉，随纯逻辑文件原样搬来")]
    pub(crate) fn parse(value: &str) -> Self {
        match value {
            "7d" => Self::Week7d,
            "30d" => Self::Month30d,
            _ => Self::Day24h,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpCallPoint {
    pub(crate) at_ms: f64,
    pub(crate) agent: String,
    pub(crate) duration_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpToolActivity {
    pub(crate) name: String,
    pub(crate) calls: f64,
    pub(crate) failed: f64,
    pub(crate) p50_ms: f64,
    pub(crate) p95_ms: f64,
    pub(crate) last_ms: f64,
    pub(crate) last_error: Option<String>,
    pub(crate) last_error_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpServerActivity {
    pub(crate) name: String,
    pub(crate) calls: f64,
    pub(crate) failed: f64,
    pub(crate) p50_ms: f64,
    pub(crate) p95_ms: f64,
    pub(crate) last_ms: f64,
    pub(crate) series: Vec<f64>,
    pub(crate) failed_series: Vec<f64>,
    pub(crate) tools: Vec<McpToolActivity>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpAgentActivity {
    pub(crate) agent: String,
    pub(crate) calls: f64,
    pub(crate) failed: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpFailure {
    pub(crate) server: String,
    pub(crate) tool: String,
    pub(crate) error: String,
    pub(crate) count: f64,
    pub(crate) last_ms: f64,
    pub(crate) calls: Vec<McpCallPoint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct McpActivity {
    pub(crate) period: String,
    pub(crate) bucket: String,
    pub(crate) starts_ms: Vec<f64>,
    pub(crate) until_ms: f64,
    pub(crate) calls: f64,
    pub(crate) failed: f64,
    pub(crate) p50_ms: f64,
    pub(crate) p95_ms: f64,
    pub(crate) prev_calls: f64,
    pub(crate) prev_failed: f64,
    pub(crate) series: Vec<f64>,
    pub(crate) failed_series: Vec<f64>,
    pub(crate) servers: Vec<McpServerActivity>,
    pub(crate) agents: Vec<McpAgentActivity>,
    pub(crate) failures: Vec<McpFailure>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_conflict_and_period_parse() {
        assert_eq!(McpTransport::parse("http"), McpTransport::Http);
        assert_eq!(McpTransport::parse("sse").as_str(), "sse");
        assert_eq!(McpTransport::parse("weird"), McpTransport::Stdio);
        assert_eq!(ConflictStrategy::parse("keep").as_str(), "keep");
        assert_eq!(McpPeriod::parse("7d"), McpPeriod::Week7d);
        assert_eq!(McpPeriod::Day24h.as_str(), "24h");
    }

    #[test]
    fn server_record_parses_camel_case_fields_with_defaults() {
        let value = serde_json::json!({
            "name": "srv",
            "transport": "http",
            "url": "https://x",
            "env": {"A": "1", "B": "2"},
            "args": ["--x"],
            "paused": true,
            "route": true,
            "agents": ["claude"],
            "disabledTools": ["t1"],
            "startupTimeoutSec": 20,
            "marketId": "m1"
        });
        let record = McpServerRecord::from_value(&value);
        assert_eq!(record.name, "srv");
        assert_eq!(record.transport, McpTransport::Http);
        assert_eq!(record.env.get("A").map(String::as_str), Some("1"));
        assert_eq!(record.args, vec!["--x".to_string()]);
        assert!(record.paused && record.route);
        assert_eq!(record.startup_timeout_sec, Some(20.));
        assert_eq!(record.market_id.as_deref(), Some("m1"));
        assert_eq!(
            McpServerRecord::from_value(&Value::Null),
            McpServerRecord::default()
        );
    }

    #[test]
    fn snapshot_agents_and_store_items_parse_leniently() {
        let value = serde_json::json!({
            "servers": [{"name": "s"}],
            "agents": [{"id": "a", "name": "A", "installed": true, "noRemote": true}],
            "found": [{"agentId": "a", "server": {"name": "s"}}],
            "warnings": [{"agentId": "a", "code": "c"}]
        });
        let snapshot = LibrarySnapshot::from_value(&value);
        assert_eq!(snapshot.servers.len(), 1);
        assert!(snapshot.agents[0].installed);
        assert!(snapshot.agents[0].no_remote);
        assert_eq!(snapshot.found[0].server.name, "s");
        assert_eq!(snapshot.warnings[0].code, "c");

        let item = StoreItem::from_value(&serde_json::json!({
            "id": "i", "name": "n", "transport": "sse", "stars": 3.0,
            "inputs": [{"key": "K", "secret": true}],
            "template": {"name": "t"}
        }));
        assert_eq!(item.transport, McpTransport::Sse);
        assert_eq!(item.stars, Some(3.0));
        assert!(item.inputs[0].secret);
        assert_eq!(item.template.name, "t");
    }
}
