//! Router tests: which servers an endpoint carries, how tool names split, and
//! end-to-end round trips against fake MCP servers (one over Streamable HTTP,
//! one a stdio child that is this very test binary re-executed).

use super::hub::{candidates_of, split_tool_name};
use super::*;
use crate::model::{McpFormat, McpServer, Transport};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn server_json(name: &str) -> Value {
    json!({
        "name": name,
        "transport": "stdio",
        "command": "mcp-fake",
        "route": true,
        "agents": ["claude"],
    })
}

fn library(servers: Vec<Value>) -> LibraryFile {
    serde_json::from_value(json!({
        "version": 1,
        "servers": servers,
        "applied": {},
    }))
    .expect("a library fixture parses")
}

fn parsed(server: Value) -> McpServer {
    serde_json::from_value(server).expect("a server fixture parses")
}

#[test]
fn only_routed_and_selected_servers_are_carried() {
    let mut paused = server_json("paused");
    paused["paused"] = json!(true);
    let mut direct = server_json("direct");
    direct["route"] = json!(false);
    let mut other_agent = server_json("other");
    other_agent["agents"] = json!(["codex"]);
    let library = library(vec![server_json("routed"), paused, direct, other_agent]);

    let names = |agent: Option<&str>| {
        candidates_of(&library, agent, 27316)
            .into_iter()
            .map(|server| server.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(Some("claude")), vec!["routed"]);
    assert_eq!(names(None), vec!["routed", "other"]);
}

#[test]
fn a_server_pointing_at_the_router_is_not_carried() {
    let mut looped = server_json("looped");
    looped["transport"] = json!("http");
    looped["url"] = json!("http://127.0.0.1:27316/mcp/claude");
    let mut elsewhere = server_json("elsewhere");
    elsewhere["transport"] = json!("http");
    elsewhere["url"] = json!("http://127.0.0.1:27316/other");
    let library = library(vec![looped, elsewhere]);
    let names: Vec<String> = candidates_of(&library, None, 27316)
        .into_iter()
        .map(|server| server.name)
        .collect();
    assert_eq!(names, vec!["elsewhere"]);
}

#[test]
fn legacy_sse_servers_stay_direct() {
    let mut sse = server_json("sse");
    sse["transport"] = json!("sse");
    assert!(candidates_of(&library(vec![sse]), None, 27316).is_empty());
}

/// An agent's own bundled server is never carried for it, whatever the library
/// says: an older version could have left the pair in it, marked routed.
#[test]
fn a_server_the_agent_bundles_itself_is_not_carried() {
    let mut bundled = server_json("bundled");
    bundled["command"] = json!(computer_use_command());
    bundled["agents"] = json!(["codex"]);
    let mut ordinary = server_json("ordinary");
    ordinary["agents"] = json!(["codex"]);
    let library = library(vec![bundled, ordinary]);

    let names: Vec<String> = candidates_of(&library, Some("codex"), 27316)
        .into_iter()
        .map(|server| server.name)
        .collect();
    assert_eq!(names, vec!["ordinary"]);
}

/// The launch of Codex's Computer Use bundle, where this machine's Codex keeps it.
fn computer_use_command() -> String {
    let roots = crate::targets::McpPathRoots::from_env();
    crate::targets::builtin_targets(&roots)
        .into_iter()
        .find(|spec| spec.id == "codex")
        .expect("the codex target")
        .primary_path
        .parent()
        .expect("a config directory")
        .join("computer-use/Codex Computer Use.app/Contents/MacOS/SkyComputerUseClient")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn tool_names_split_on_the_longest_server_prefix() {
    let servers = vec![parsed(server_json("a")), parsed(server_json("a__b"))];
    // `a__b__c` belongs to `a__b`, not to `a` with the tool `b__c`.
    let (server, tool) = split_tool_name(&servers, "a__b__c").expect("a known tool");
    assert_eq!(server.name, "a__b");
    assert_eq!(tool, "c");
    let (server, tool) = split_tool_name(&servers, "a__hello").expect("a known tool");
    assert_eq!(server.name, "a");
    assert_eq!(tool, "hello");
    assert!(split_tool_name(&servers, "x__y").is_none());
    assert!(split_tool_name(&servers, "a__").is_none());
}

#[test]
fn a_failed_tool_result_names_its_error() {
    assert_eq!(
        hub::tool_failure(
            &json!({ "isError": true, "content": [{ "type": "text", "text": "nope" }] })
        ),
        Some("nope".to_string())
    );
    assert_eq!(hub::tool_failure(&json!({ "content": [] })), None);
}

const FAKE_TOOLS: [&str; 2] = ["echo", "boom"];

struct FakeRemote {
    address: SocketAddr,
}

/// A Streamable HTTP MCP server: initialize, tools/list, tools/call.
async fn start_fake_remote() -> FakeRemote {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind a fake MCP server");
    let address = listener.local_addr().expect("its address");
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let Some(body) = read_http_body(&mut stream).await else {
                    return;
                };
                let message: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let id = message.get("id").cloned().unwrap_or(Value::Null);
                let method = message.get("method").and_then(Value::as_str).unwrap_or("");
                let answer = match method {
                    "initialize" => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "protocolVersion": "2025-06-18",
                            "capabilities": { "tools": {} },
                            "serverInfo": { "name": "fake-remote", "version": "1.0" },
                        },
                    }),
                    "tools/list" => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "tools": FAKE_TOOLS.iter().map(|name| json!({
                                "name": name,
                                "description": format!("{name} tool"),
                            })).collect::<Vec<_>>(),
                        },
                    }),
                    "tools/call" => {
                        let tool = message["params"]["name"].as_str().unwrap_or("");
                        if tool == "boom" {
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "isError": true,
                                    "content": [{ "type": "text", "text": "boom failed" }],
                                },
                            })
                        } else {
                            let arguments = message["params"]["arguments"].clone();
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "content": [{ "type": "text", "text": arguments.to_string() }],
                                },
                            })
                        }
                    }
                    _ => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32601, "message": "unknown method" },
                    }),
                };
                let body = answer.to_string();
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    FakeRemote { address }
}

async fn read_http_body(stream: &mut tokio::net::TcpStream) -> Option<String> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let Some(head_end) = buffer.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
        let length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        let start = head_end + 4;
        while buffer.len() < start + length {
            let read = stream.read(&mut chunk).await.ok()?;
            if read == 0 {
                break;
            }
            buffer.extend_from_slice(&chunk[..read]);
        }
        let end = (start + length).min(buffer.len());
        return Some(String::from_utf8_lossy(&buffer[start..end]).to_string());
    }
}

struct StartedRouter {
    address: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    handle: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl StartedRouter {
    fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        self.handle.abort();
    }
}

async fn start_router(dir: &Path) -> StartedRouter {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind the router");
    let address = listener.local_addr().expect("its address");
    let state = RouterState::new(address.port(), RouterPaths::at(dir));
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app(state))
            .with_graceful_shutdown(async {
                let _ = stopped.await;
            })
            .await
            .map_err(|err| anyhow::anyhow!("the test router stopped: {err}"))
    });
    StartedRouter {
        address,
        stop: Some(stop),
        handle,
    }
}

fn write_library(dir: &Path, servers: Vec<Value>) {
    std::fs::write(
        dir.join("library.json"),
        json!({ "version": 1, "servers": servers, "applied": {} }).to_string(),
    )
    .expect("write the library fixture");
}

async fn send(address: SocketAddr, path: &str, body: Value) -> (u16, String) {
    let client = reqwest::Client::new();
    let response = client
        .post(format!("http://{address}{path}"))
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .expect("the router answers");
    let status = response.status().as_u16();
    (status, response.text().await.unwrap_or_default())
}

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[tokio::test]
async fn routed_remote_serves_namespaced_tools_and_records_calls() {
    let dir = tempfile::tempdir().expect("a sandbox");
    let remote = start_fake_remote().await;
    write_library(
        dir.path(),
        vec![json!({
            "name": "fake",
            "transport": "http",
            "url": format!("http://{}/mcp", remote.address),
            "route": true,
            "agents": ["claude"],
            "headers": { "x-test": "secret" },
        })],
    );
    let router = start_router(dir.path()).await;

    let (status, body) = send(
        router.address,
        "/mcp/claude",
        request(1, "initialize", json!({ "protocolVersion": "2025-06-18" })),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["result"]["serverInfo"]["name"], "skillstar-router");

    let (status, body) = send(
        router.address,
        "/mcp/claude",
        request(2, "tools/list", json!({})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(names, vec!["fake__echo", "fake__boom"]);

    let (status, body) = send(
        router.address,
        "/mcp/claude",
        request(
            3,
            "tools/call",
            json!({ "name": "fake__echo", "arguments": { "text": "hi" } }),
        ),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    let text = body["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("hi"), "{text}");

    let (_, body) = send(
        router.address,
        "/mcp/claude",
        request(
            4,
            "tools/call",
            json!({ "name": "fake__boom", "arguments": {} }),
        ),
    )
    .await;
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["result"]["isError"], true);

    let log = std::fs::read_to_string(dir.path().join("calls.jsonl")).expect("a call log");
    let calls: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).expect("a call row"))
        .collect();
    assert_eq!(calls.len(), 2, "{log}");
    assert_eq!(calls[0]["agent"], "claude");
    assert_eq!(calls[0]["server"], "fake");
    assert_eq!(calls[0]["tool"], "echo");
    assert_eq!(calls[0]["ok"], true);
    assert_eq!(calls[1]["tool"], "boom");
    assert_eq!(calls[1]["ok"], false);
    assert_eq!(calls[1]["error"], "boom failed");
    assert!(calls[0]["durationMs"].as_u64().is_some());

    router.stop();
}

#[tokio::test]
async fn an_agent_endpoint_carries_only_that_agents_servers() {
    let dir = tempfile::tempdir().expect("a sandbox");
    let remote = start_fake_remote().await;
    write_library(
        dir.path(),
        vec![json!({
            "name": "fake",
            "transport": "http",
            "url": format!("http://{}/mcp", remote.address),
            "route": true,
            "agents": ["claude"],
        })],
    );
    let router = start_router(dir.path()).await;

    let (status, _) = send(router.address, "/mcp/cursor", request(1, "tools/list", json!({}))).await;
    assert_eq!(status, 404);

    let (status, body) = send(
        router.address,
        "/mcp/codex",
        request(2, "tools/list", json!({})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["result"]["tools"].as_array().unwrap().len(), 0);

    let (_, body) = send(
        router.address,
        "/mcp/codex",
        request(
            3,
            "tools/call",
            json!({ "name": "fake__echo", "arguments": {} }),
        ),
    )
    .await;
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["error"]["code"], -32602);

    router.stop();
}

#[tokio::test]
async fn a_web_page_origin_and_a_get_are_refused() {
    let dir = tempfile::tempdir().expect("a sandbox");
    let router = start_router(dir.path()).await;
    let client = reqwest::Client::new();

    let response = client
        .post(format!("http://{}/mcp/claude", router.address))
        .header("origin", "https://example.com")
        .header("content-type", "application/json")
        .body(request(1, "ping", json!({})).to_string())
        .send()
        .await
        .expect("an answer");
    assert_eq!(response.status().as_u16(), 403);

    let response = client
        .get(format!("http://{}/mcp/claude", router.address))
        .send()
        .await
        .expect("an answer");
    assert_eq!(response.status().as_u16(), 405);

    let (status, _) = send(
        router.address,
        "/mcp/claude",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await;
    assert_eq!(
        status, 202,
        "a notification alone is accepted with no answer"
    );

    router.stop();
}

#[tokio::test]
async fn a_disabled_tool_is_neither_listed_nor_routable() {
    let dir = tempfile::tempdir().expect("a sandbox");
    let remote = start_fake_remote().await;
    write_library(
        dir.path(),
        vec![json!({
            "name": "fake",
            "transport": "http",
            "url": format!("http://{}/mcp", remote.address),
            "route": true,
            "agents": ["claude"],
            "disabledTools": ["boom"],
        })],
    );
    let router = start_router(dir.path()).await;

    let (_, body) = send(
        router.address,
        "/mcp/claude",
        request(2, "tools/list", json!({})),
    )
    .await;
    let body: Value = serde_json::from_str(&body).unwrap();
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(names, vec!["fake__echo"]);

    let (_, body) = send(
        router.address,
        "/mcp/claude",
        request(
            3,
            "tools/call",
            json!({ "name": "fake__boom", "arguments": {} }),
        ),
    )
    .await;
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["error"]["code"], -32602);
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("disabled"),
        "{body}"
    );

    router.stop();
}
#[tokio::test]
async fn routed_stdio_server_answers_through_a_child_process() {
    let executable = std::env::current_exe().expect("the test binary's path");
    let dir = tempfile::tempdir().expect("a sandbox");
    write_library(
        dir.path(),
        vec![json!({
            "name": "local",
            "transport": "stdio",
            "command": executable.to_string_lossy(),
            "args": ["--exact", "router::tests::fake_stdio_server", "--nocapture"],
            "env": { "SKILLSTAR_FAKE_STDIO": "1" },
            "route": true,
            "agents": ["claude"],
        })],
    );
    let router = start_router(dir.path()).await;

    let (status, body) = send(
        router.address,
        "/mcp/claude",
        request(2, "tools/list", json!({})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let body: Value = serde_json::from_str(&body).unwrap();
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(names, vec!["local__echo"]);

    let (_, body) = send(
        router.address,
        "/mcp/claude",
        request(
            3,
            "tools/call",
            json!({ "name": "local__echo", "arguments": { "text": "pong" } }),
        ),
    )
    .await;
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["result"]["content"][0]["text"], "pong");

    router.stop();
}

/// The stdio MCP server the test above routes: a re-executed copy of this
/// test binary, running only this test, speaking JSON-RPC on stdin/stdout.
/// It is a no-op in a normal test run (the variable is unset).
#[test]
fn fake_stdio_server() {
    if std::env::var("SKILLSTAR_FAKE_STDIO").as_deref() != Ok("1") {
        return;
    }
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let Some(id) = message.get("id").cloned() else {
            continue;
        };
        let answer = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "fake-stdio", "version": "1.0" },
                },
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [{ "name": "echo", "description": "echoes" }],
                },
            }),
            "tools/call" => {
                let text = message["params"]["arguments"]["text"]
                    .as_str()
                    .unwrap_or("");
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                    },
                })
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": "unknown method" },
            }),
        };
        let _ = writeln!(stdout, "{answer}");
        let _ = stdout.flush();
    }
}

// Keep the unused-import checker quiet about fixtures that only some tests use.
#[allow(dead_code, reason = "fixtures that only some tests use")]
fn _fixture_types() {
    let _ = (McpFormat::Claude, Transport::Stdio, server_json("x"));
}
