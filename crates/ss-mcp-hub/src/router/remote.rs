//! A routed remote server: Streamable HTTP passthrough.
//!
//! The library's URL and headers stay here; the agent config only names the
//! router, so a secret header is written once into `library.json` instead of
//! into agent files. `Mcp-Session-Id` is kept across calls and renewed once
//! when a server reports it expired (Streamable HTTP's session semantics).

use crate::model::McpServer;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const PROTOCOL_VERSION: &str = "2025-06-18";

struct Held {
    session_id: Option<String>,
    initialized: bool,
}

pub(crate) struct RemoteSession {
    name: String,
    url: String,
    headers: BTreeMap<String, String>,
    client: reqwest::Client,
    init: Mutex<()>,
    held: Mutex<Held>,
    next_id: AtomicU64,
}

struct Reply {
    status: reqwest::StatusCode,
    session_id: Option<String>,
    body: String,
}

impl RemoteSession {
    pub(crate) async fn open(server: &McpServer) -> Result<Self> {
        let url = crate::env_refs::expand_value_for_probe(&server.url, &server.env);
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            bail!(
                "'{}' is a remote server whose URL is not http(s): {url}",
                server.name
            );
        }
        let headers = server
            .headers
            .iter()
            .map(|(key, value)| {
                (
                    key.clone(),
                    crate::env_refs::expand_value_for_probe(value, &server.env),
                )
            })
            .collect();
        let client =
            ss_core::infra::http_client::probe_http_client_for_url(&url, Duration::from_secs(60))
                .context("could not build the router's HTTP client")?;
        Ok(Self {
            name: server.name.clone(),
            url,
            headers,
            client,
            init: Mutex::new(()),
            held: Mutex::new(Held {
                session_id: None,
                initialized: false,
            }),
            next_id: AtomicU64::new(2),
        })
    }

    pub(crate) async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        let deadline = Instant::now() + timeout;
        let work = async {
            self.ensure_initialized(deadline).await?;
            let mut retried = false;
            loop {
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                let message = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": method,
                    "params": params.clone(),
                });
                let reply = self.post(&message, deadline).await?;
                if reply.status == reqwest::StatusCode::NOT_FOUND && !retried {
                    let had_session = self.held.lock().await.session_id.is_some();
                    if had_session {
                        retried = true;
                        self.reset().await;
                        self.ensure_initialized(deadline).await?;
                        continue;
                    }
                }
                if reply.status == reqwest::StatusCode::UNAUTHORIZED
                    || reply.status == reqwest::StatusCode::FORBIDDEN
                {
                    bail!(
                        "'{}' refused the request (HTTP {}): {}",
                        self.name,
                        reply.status.as_u16(),
                        clip(&reply.body)
                    );
                }
                if !reply.status.is_success() {
                    bail!(
                        "'{}' answered HTTP {} for '{method}': {}",
                        self.name,
                        reply.status.as_u16(),
                        clip(&reply.body)
                    );
                }
                return pick_response(&reply.body, id);
            }
        };
        tokio::time::timeout(timeout, work).await.map_err(|_| {
            anyhow!(
                "'{method}' on '{}' timed out after {}s",
                self.name,
                timeout.as_secs()
            )
        })?
    }

    async fn ensure_initialized(&self, deadline: Instant) -> Result<()> {
        let _guard = self.init.lock().await;
        if self.held.lock().await.initialized {
            return Ok(());
        }
        let message = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {
                    "name": "skillstar-router",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            },
        });
        let reply = self.post(&message, deadline).await?;
        if !reply.status.is_success() {
            bail!(
                "'{}' answered HTTP {} to initialize: {}",
                self.name,
                reply.status.as_u16(),
                clip(&reply.body)
            );
        }
        pick_response(&reply.body, 1)?;
        let session_id = reply.session_id.clone();
        let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let _ = self
            .post_with_session(&notification, session_id.as_deref(), deadline)
            .await?;
        let mut held = self.held.lock().await;
        held.session_id = session_id;
        held.initialized = true;
        Ok(())
    }

    async fn post(&self, message: &Value, deadline: Instant) -> Result<Reply> {
        let session_id = self.held.lock().await.session_id.clone();
        self.post_with_session(message, session_id.as_deref(), deadline)
            .await
    }

    async fn post_with_session(
        &self,
        message: &Value,
        session_id: Option<&str>,
        deadline: Instant,
    ) -> Result<Reply> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("the request timed out before it was sent");
        }
        let mut request = self
            .client
            .post(&self.url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(
                reqwest::header::ACCEPT,
                "application/json, text/event-stream",
            )
            .timeout(remaining)
            .json(message);
        for (key, value) in &self.headers {
            request = request.header(key.as_str(), value.as_str());
        }
        if let Some(session_id) = session_id {
            request = request.header("mcp-session-id", session_id);
        }
        let response = request
            .send()
            .await
            .with_context(|| format!("could not reach '{}'", self.name))?;
        let status = response.status();
        let session_id = response
            .headers()
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = response.text().await.unwrap_or_default();
        Ok(Reply {
            status,
            session_id,
            body,
        })
    }

    async fn reset(&self) {
        let mut held = self.held.lock().await;
        held.session_id = None;
        held.initialized = false;
    }

    pub(crate) async fn close(&self) {}
}

/// The JSON-RPC answer to `id`, from a JSON body or an event stream.
fn pick_response(body: &str, id: u64) -> Result<Value> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        bail!("the MCP server sent an empty answer");
    }
    let mut payloads = Vec::new();
    match serde_json::from_str::<Value>(trimmed) {
        Ok(value) => payloads.push(value),
        Err(_) => {
            for block in trimmed.split("\n\n") {
                let mut data = String::new();
                for line in block.lines() {
                    let line = line.strip_suffix('\r').unwrap_or(line);
                    if let Some(rest) = line.strip_prefix("data:") {
                        if !data.is_empty() {
                            data.push('\n');
                        }
                        data.push_str(rest.trim_start());
                    }
                }
                if data.is_empty() {
                    continue;
                }
                if let Ok(value) = serde_json::from_str::<Value>(&data) {
                    payloads.push(value);
                }
            }
        }
    }
    for payload in payloads {
        let candidates: Vec<&Value> = match &payload {
            Value::Array(items) => items.iter().collect(),
            other => vec![other],
        };
        for candidate in candidates {
            if candidate.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = candidate.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("the MCP server refused the request");
                bail!("{message}");
            }
            return Ok(candidate.get("result").cloned().unwrap_or(Value::Null));
        }
    }
    bail!("the MCP server answered without the request it was given");
}

fn clip(body: &str) -> String {
    let body = body.trim();
    if body.len() <= 300 {
        return body.to_string();
    }
    let mut end = 300;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &body[..end])
}
