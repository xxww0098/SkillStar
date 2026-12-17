//! MCP 页共享类型。
//!
//! 记录 / 活动 / 备份 / 路由状态的镜像结构，加宽容的 JSON 解析辅助。

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpTransport {
    #[default]
    Stdio,
    Http,
    Sse,
}

impl McpTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Http => "http",
            Self::Sse => "sse",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "http" => Self::Http,
            "sse" => Self::Sse,
            _ => Self::Stdio,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictStrategy {
    #[default]
    Rename,
    Replace,
    Keep,
}

impl ConflictStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rename => "rename",
            Self::Replace => "replace",
            Self::Keep => "keep",
        }
    }

    pub fn parse(value: &str) -> Self {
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
pub struct McpServerRecord {
    pub name: String,
    pub transport: McpTransport,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub paused: bool,
    pub route: bool,
    pub agents: Vec<String>,
    pub disabled_tools: Vec<String>,
    pub startup_timeout_sec: Option<f64>,
    pub market_id: Option<String>,
    pub updated_at: Option<String>,
}

impl McpServerRecord {
    pub fn from_value(value: &Value) -> Self {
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
pub struct McpAgentTarget {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub shared_here: bool,
    pub config_path: String,
    pub format: String,
    pub no_remote: bool,
    pub no_sse: bool,
    pub supports_tools_off: bool,
    pub supports_startup_timeout: bool,
    pub notes: Option<String>,
}

impl McpAgentTarget {
    pub fn from_value(value: &Value) -> Self {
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
pub struct FoundServer {
    pub agent_id: String,
    pub agent_name: String,
    pub config_path: String,
    pub format: String,
    pub server: McpServerRecord,
}

impl FoundServer {
    pub fn from_value(value: &Value) -> Self {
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
pub struct SyncWarning {
    pub agent_id: String,
    pub path: String,
    pub code: String,
    pub message: String,
}

impl SyncWarning {
    pub fn from_value(value: &Value) -> Self {
        Self {
            agent_id: text(value, "agentId"),
            path: text(value, "path"),
            code: text(value, "code"),
            message: text(value, "message"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibrarySnapshot {
    pub servers: Vec<McpServerRecord>,
    pub agents: Vec<McpAgentTarget>,
    pub found: Vec<FoundServer>,
    pub warnings: Vec<SyncWarning>,
}

impl LibrarySnapshot {
    pub fn from_value(value: &Value) -> Self {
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
pub struct LibraryDelta {
    pub servers: Vec<McpServerRecord>,
    pub warnings: Vec<SyncWarning>,
}

impl LibraryDelta {
    pub fn from_value(value: &Value) -> Self {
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
pub struct DiscoveredTool {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckResult {
    pub ok: bool,
    pub server_name: String,
    pub server_version: String,
    pub tools: Vec<DiscoveredTool>,
    pub error: Option<String>,
    pub duration_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectSnippet {
    pub agent_id: String,
    pub agent_name: String,
    pub rel_path: String,
    pub format: String,
    pub content: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoreInputSpec {
    pub key: String,
    pub where_field: String,
    pub label: String,
    pub description: String,
    pub placeholder: String,
    pub secret: bool,
    pub required: bool,
    pub format: String,
}

impl StoreInputSpec {
    pub fn from_value(value: &Value) -> Self {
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
pub struct StoreItem {
    pub id: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub publisher: String,
    pub icon: String,
    pub homepage: String,
    pub transport: McpTransport,
    pub runs: String,
    pub sign_in: bool,
    pub featured: bool,
    pub match_by_addr: bool,
    pub source: String,
    pub stars: Option<f64>,
    pub have: Option<String>,
    pub inputs: Vec<StoreInputSpec>,
    pub template: McpServerRecord,
}

impl StoreItem {
    pub fn from_value(value: &Value) -> Self {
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
pub struct StoreSearchResponse {
    pub items: Vec<StoreItem>,
    pub online_used: bool,
    pub online_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoreInstallRequest {
    pub item: StoreItem,
    pub name: Option<String>,
    pub values: BTreeMap<String, String>,
    pub agents: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedPasteResult {
    pub servers: Vec<McpServerRecord>,
    pub detected_kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupEntry {
    pub id: String,
    pub file_name: String,
    pub target_path: Option<String>,
    pub created_at: String,
    pub size_bytes: u64,
    pub existed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupRestoreResult {
    pub id: String,
    pub target_path: String,
    pub removed_new_file: bool,
    pub restored_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct McpRouterStatus {
    pub enabled: bool,
    pub port: u32,
    pub running: bool,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct McpRouterConfigResult {
    pub status: McpRouterStatus,
    pub warning: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpPeriod {
    #[default]
    Day24h,
    Week7d,
    Month30d,
}

impl McpPeriod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day24h => "24h",
            Self::Week7d => "7d",
            Self::Month30d => "30d",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "7d" => Self::Week7d,
            "30d" => Self::Month30d,
            _ => Self::Day24h,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpCallPoint {
    pub at_ms: f64,
    pub agent: String,
    pub duration_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpToolActivity {
    pub name: String,
    pub calls: f64,
    pub failed: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub last_ms: f64,
    pub last_error: Option<String>,
    pub last_error_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpServerActivity {
    pub name: String,
    pub calls: f64,
    pub failed: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub last_ms: f64,
    pub series: Vec<f64>,
    pub failed_series: Vec<f64>,
    pub tools: Vec<McpToolActivity>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpAgentActivity {
    pub agent: String,
    pub calls: f64,
    pub failed: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpFailure {
    pub server: String,
    pub tool: String,
    pub error: String,
    pub count: f64,
    pub last_ms: f64,
    pub calls: Vec<McpCallPoint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct McpActivity {
    pub period: String,
    pub bucket: String,
    pub starts_ms: Vec<f64>,
    pub until_ms: f64,
    pub calls: f64,
    pub failed: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub prev_calls: f64,
    pub prev_failed: f64,
    pub series: Vec<f64>,
    pub failed_series: Vec<f64>,
    pub servers: Vec<McpServerActivity>,
    pub agents: Vec<McpAgentActivity>,
    pub failures: Vec<McpFailure>,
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
