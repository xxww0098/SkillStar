//! What the router exposes: which servers an endpoint carries, how their tools
//! are named, where a call goes, and what its call-log row says.
//!
//! Tool naming is magpie's `hubNamed`: `<server>__<tool>`. A name is split back
//! by the longest matching server prefix, so a server whose name contains the
//! separator still resolves.

use super::RouterState;
use super::rpc::{Batch, RpcError};
use crate::model::{LibraryFile, McpServer, Transport};
use crate::targets::McpPathRoots;
use crate::targets::paths::is_app_owned_internal;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

/// Separator between a server's name and its tool's (magpie's `hubSep`).
pub(crate) const SEPARATOR: &str = "__";

const LIST_TIMEOUT: Duration = Duration::from_secs(10);
const CALL_TIMEOUT: Duration = Duration::from_secs(300);
const TOOLS_TTL: Duration = Duration::from_secs(60);
const TOOL_PAGES: usize = 8;
const ERROR_CLIP: usize = 2000;

#[derive(Clone)]
pub(crate) struct CachedTools {
    fingerprint: String,
    expires: Instant,
    tools: Vec<Value>,
}

pub(crate) type ToolsCache = Arc<Mutex<HashMap<String, CachedTools>>>;

/// One answer a request message; notifications and client responses are
/// skipped, which is what makes a notification-only POST answer 202.
pub(crate) async fn dispatch(state: &RouterState, agent: Option<&str>, batch: Batch) -> Vec<Value> {
    let mut answers = Vec::with_capacity(batch.messages.len());
    for message in batch.messages {
        let Some(id) = message.id.clone().filter(|id| !id.is_null()) else {
            continue;
        };
        let Some(method) = message.method.as_deref() else {
            continue;
        };
        let result = match method {
            "initialize" => Ok(initialize_result(&message.params)),
            "ping" => Ok(json!({})),
            "tools/list" => list_tools(state, agent).await,
            "tools/call" => call_tool(state, agent, &message.params).await,
            other => Err(RpcError::method_not_found(other)),
        };
        answers.push(match result {
            Ok(result) => super::rpc::success(id, result),
            Err(error) => error.response(id),
        });
    }
    answers
}

fn initialize_result(params: &Value) -> Value {
    let protocol_version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("2025-06-18");
    json!({
        "protocolVersion": protocol_version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": {
            "name": "skillstar-router",
            "title": "SkillStar MCP Router",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": "Every tool here belongs to one of the MCP servers SkillStar routes. A tool is named <server>__<tool>; call it with the whole name, and SkillStar hands it to that server.",
    })
}

async fn list_tools(state: &RouterState, agent: Option<&str>) -> Result<Value, RpcError> {
    let servers = candidates(state, agent);
    let mut set = tokio::task::JoinSet::new();
    for server in servers {
        let state = state.clone();
        set.spawn(async move { tools_of(&state, &server).await });
    }
    let mut tools = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(mut listed)) => tools.append(&mut listed),
            Ok(Err(err)) => {
                tracing::debug!(target: "mcp_router", "a server is left out of tools/list: {err:#}");
            }
            Err(err) => {
                tracing::debug!(target: "mcp_router", "a tools/list task was lost: {err}");
            }
        }
    }
    Ok(json!({ "tools": tools }))
}

async fn tools_of(state: &RouterState, server: &McpServer) -> anyhow::Result<Vec<Value>> {
    let fingerprint = fingerprint(server);
    {
        let cache = state.tools_cache.lock().await;
        if let Some(entry) = cache.get(&server.name)
            && entry.fingerprint == fingerprint
            && entry.expires > Instant::now()
        {
            return Ok(entry.tools.clone());
        }
    }
    let session = state.sessions.get_or_open(server).await?;
    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..TOOL_PAGES {
        let params = match &cursor {
            Some(cursor) => json!({ "cursor": cursor }),
            None => json!({}),
        };
        let result = session.request("tools/list", params, LIST_TIMEOUT).await?;
        let Some(page) = result.get("tools").and_then(Value::as_array) else {
            break;
        };
        for tool in page {
            let Some(name) = tool.get("name").and_then(Value::as_str) else {
                continue;
            };
            if server
                .disabled_tools
                .iter()
                .any(|disabled| disabled == name)
            {
                continue;
            }
            let mut tool = tool.clone();
            if let Some(object) = tool.as_object_mut() {
                object.insert(
                    "name".into(),
                    Value::String(format!("{}{SEPARATOR}{name}", server.name)),
                );
            }
            tools.push(tool);
        }
        cursor = result
            .get("nextCursor")
            .and_then(Value::as_str)
            .map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    state.tools_cache.lock().await.insert(
        server.name.clone(),
        CachedTools {
            fingerprint,
            expires: Instant::now() + TOOLS_TTL,
            tools: tools.clone(),
        },
    );
    Ok(tools)
}

async fn call_tool(
    state: &RouterState,
    agent: Option<&str>,
    params: &Value,
) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("tools/call needs a tool name"))?;
    let servers = candidates(state, agent);
    let (server, tool) = split_tool_name(&servers, name).ok_or_else(|| {
        RpcError::invalid_params(format!("no tool named '{name}' at this endpoint"))
    })?;
    if server
        .disabled_tools
        .iter()
        .any(|disabled| disabled == tool)
    {
        return Err(RpcError::invalid_params(format!(
            "'{tool}' is disabled on '{}'",
            server.name
        )));
    }
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let started = Instant::now();
    let outcome = match state.sessions.get_or_open(server).await {
        Ok(session) => {
            session
                .request(
                    "tools/call",
                    json!({ "name": tool, "arguments": arguments }),
                    CALL_TIMEOUT,
                )
                .await
        }
        Err(err) => Err(err),
    };
    let failure = match &outcome {
        Ok(value) => tool_failure(value),
        Err(err) => Some(format!("{err:#}")),
    };
    record_call(
        state,
        agent.unwrap_or(""),
        &server.name,
        tool,
        started.elapsed().as_millis() as u64,
        failure.clone(),
    );
    match outcome {
        Ok(value) => Ok(value),
        Err(err) => {
            state.sessions.invalidate(&server.name).await;
            Err(RpcError::internal(format!(
                "'{}' could not answer '{tool}': {err:#}",
                server.name
            )))
        }
    }
}

/// The servers an endpoint carries: routed, active, and (for `/mcp/<agent>`)
/// selected for that agent. A server whose URL points back at this router is
/// never carried: it would call itself. Nor is one the agent bundles itself,
/// whatever the library says: the agent runs it directly, outside the call log.
pub(crate) fn candidates(state: &RouterState, agent: Option<&str>) -> Vec<McpServer> {
    candidates_of(&state.paths.library_file(), agent, state.port)
}

pub(crate) fn candidates_of(
    library: &LibraryFile,
    agent: Option<&str>,
    port: u16,
) -> Vec<McpServer> {
    let roots = McpPathRoots::from_env();
    library
        .servers
        .iter()
        .filter(|server| !server.paused && server.route)
        .filter(|server| server.transport != Transport::Sse)
        .filter(|server| match agent {
            Some(agent) => {
                server.agents.iter().any(|id| id == agent)
                    && !is_app_owned_internal(&roots, agent, server)
            }
            None => true,
        })
        .filter(|server| !points_at_router(server, port))
        .cloned()
        .collect()
}

fn points_at_router(server: &McpServer, port: u16) -> bool {
    if !server.transport.is_remote() {
        return false;
    }
    let Ok(url) = url::Url::parse(&server.url) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host == "127.0.0.1"
        || host == "::1"
        || host == "[::1]";
    loopback && url.port_or_known_default() == Some(port) && url.path().starts_with("/mcp")
}

/// `<server>__<tool>` back to its server and the server's own tool name.
pub(crate) fn split_tool_name<'a>(
    servers: &'a [McpServer],
    name: &'a str,
) -> Option<(&'a McpServer, &'a str)> {
    servers
        .iter()
        .filter_map(|server| {
            let tool = name
                .strip_prefix(&server.name)?
                .strip_prefix(SEPARATOR)?;
            (!tool.is_empty()).then_some((server, tool))
        })
        .max_by_key(|(server, _)| server.name.len())
}

/// What a failed call said: a tool result carrying `isError`, or nothing.
pub(crate) fn tool_failure(value: &Value) -> Option<String> {
    if value.get("isError").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let text = value
        .get("content")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().find_map(|item| {
                if item.get("type").and_then(Value::as_str) != Some("text") {
                    return None;
                }
                item.get("text").and_then(Value::as_str)
            })
        })
        .map(str::to_string);
    Some(text.unwrap_or_else(|| "the tool answered isError".to_string()))
}

fn record_call(
    state: &RouterState,
    agent: &str,
    server: &str,
    tool: &str,
    duration_ms: u64,
    failure: Option<String>,
) {
    let record = crate::calls::McpCallRecord {
        at_ms: now_ms(),
        agent: agent.to_string(),
        server: server.to_string(),
        tool: tool.to_string(),
        duration_ms,
        ok: failure.is_none(),
        error: failure.map(|message| clip_message(&message)),
    };
    match state.paths.data_dir() {
        Some(dir) => crate::calls::record_call_in(dir, &record),
        None => crate::calls::record_call(&record),
    }
}

fn clip_message(message: &str) -> String {
    let message = message.trim();
    if message.chars().count() <= ERROR_CLIP {
        return message.to_string();
    }
    message.chars().take(ERROR_CLIP).collect()
}

/// Tools-cache fingerprint: includes connection fields plus `disabled_tools`
/// so toggling a disabled tool refreshes `tools/list` without restarting stdio.
fn fingerprint(server: &McpServer) -> String {
    serde_json::to_string(&(
        &server.transport,
        &server.command,
        &server.args,
        &server.env,
        &server.url,
        &server.headers,
        &server.disabled_tools,
    ))
    .unwrap_or_default()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
