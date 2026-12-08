//! Loopback MCP router: one Streamable HTTP endpoint that carries every
//! `route`d server of the external MCP library, and the call log's write path.
//!
//! Why it exists (magpie's `/mcp/magpie/hub/<agent>` is the reference): an
//! agent gets one endpoint instead of writing one entry per server, secrets in
//! `library.json` (a header, an env value) stop landing in agent configs,
//! and every tool call passes a place that can name it, time it and record it
//! ([`crate::calls`]).
//!
//! Wire shape: POST JSON-RPC (MCP Streamable HTTP with JSON answers; no
//! server-sent stream, no session cookie). GET and DELETE answer 405. The
//! listener is loopback-only and a request carrying an `Origin` header is
//! refused, so a web page cannot reach the user's configured servers
//! (magpie's `mcpProxy` guard).
//!
//! Tools are named `<server>__<tool>` (magpie's `hubNamed`): `tools/list`
//! merges every carried server's tools and `tools/call` routes by that prefix.
//!
//! Endpoints:
//! - `/mcp/<agent>` — that agent's servers (its `agents` list), its name in
//!   every call-log row;
//! - `/mcp` — every routed server, for a client configured by hand;
//! - `/healthz` — `ok` while the round trip works ([`status`] probes it).
//!
//! Off by default: `config/mcp_router.json` holds the switch and the port
//! (`ss_core::config::mcp_router`). The GUI process supervises it
//! (`ss_app::mcp_router`); `skillstar mcp route` runs it in the foreground.

mod hub;
mod remote;
mod rpc;
mod session;
mod stdio;

use crate::model::LibraryFile;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// Seconds a session is kept with nothing asked of it (magpie's `runIdle`).
pub(crate) const IDLE_SECS: u64 = 15 * 60;

/// How often the supervisor re-reads its preference, and how long it waits
/// after a failed bind before trying again.
const RECHECK: Duration = Duration::from_secs(3);
const HEALTH_TIMEOUT: Duration = Duration::from_millis(250);
const SESSION_SWEEP: Duration = Duration::from_secs(60);

/// Where the router reads its library and writes its call log.
#[derive(Debug, Clone)]
pub struct RouterPaths {
    data: Option<PathBuf>,
}

impl RouterPaths {
    /// The application's own roots (`~/.skillstar`).
    pub fn global() -> Self {
        Self { data: None }
    }

    /// An explicit `data/mcp/` directory: the seam the router's own tests use,
    /// so nothing they do reaches the real library or call log.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self {
            data: Some(dir.into()),
        }
    }

    pub(crate) fn library_file(&self) -> LibraryFile {
        if let Some(dir) = &self.data {
            return std::fs::read_to_string(dir.join("library.json"))
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or_default();
        }
        crate::library::read_library_unlocked().unwrap_or_default()
    }

    /// `Some(dir)` when this router writes its call log outside the app roots.
    pub(crate) fn data_dir(&self) -> Option<&Path> {
        self.data.as_deref()
    }
}

/// What to serve: the port, and where the library lives.
#[derive(Debug, Clone)]
pub struct RouterConfig {
    pub port: u16,
    pub paths: RouterPaths,
}

impl RouterConfig {
    /// The application's library and call log on `port`.
    pub fn new(port: u16) -> Self {
        Self {
            port,
            paths: RouterPaths::global(),
        }
    }
}

/// What the GUI shows: the preference, where it points, and whether a router
/// answers there now (it may be off, or the port may belong to something else).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouterStatus {
    pub enabled: bool,
    pub port: u16,
    pub running: bool,
    pub url: String,
}

/// `http://127.0.0.1:<port>` — the base an agent's entries name.
pub fn base_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// The endpoint written into `agent`'s config for a routed server.
pub fn agent_url(port: u16, agent: &str) -> String {
    format!("{}/mcp/{agent}", base_url(port))
}

/// Read the preference and ask the port whether the router is up.
pub fn status() -> RouterStatus {
    let config = ss_core::config::mcp_router::load();
    RouterStatus {
        enabled: config.enabled,
        port: config.port,
        running: probe_health(config.port),
        url: base_url(config.port),
    }
}

fn probe_health(port: u16) -> bool {
    use std::io::{Read, Write};
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&address, HEALTH_TIMEOUT) else {
        return false;
    };
    // Without a read timeout a probe could hang on a port that accepts and never answers.
    if stream.set_read_timeout(Some(HEALTH_TIMEOUT)).is_err() {
        return false;
    }
    if stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut answer = [0_u8; 32];
    match stream.read(&mut answer) {
        Ok(read) => {
            let head = &answer[..read];
            head.starts_with(b"HTTP/1.1 200") || head.starts_with(b"HTTP/1.0 200")
        }
        Err(_) => false,
    }
}

#[derive(Clone)]
pub(crate) struct RouterState {
    pub(crate) port: u16,
    pub(crate) paths: RouterPaths,
    pub(crate) sessions: Arc<session::Sessions>,
    pub(crate) tools_cache: hub::ToolsCache,
}

impl RouterState {
    fn new(port: u16, paths: RouterPaths) -> Self {
        Self {
            port,
            paths,
            sessions: Arc::new(session::Sessions::new()),
            tools_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

fn app(state: RouterState) -> Router {
    Router::new()
        .route("/mcp", post(mcp_root).get(not_allowed).delete(not_allowed))
        .route(
            "/mcp/{agent}",
            post(mcp_agent).get(not_allowed).delete(not_allowed),
        )
        .route("/healthz", get(health))
        .with_state(state)
}

async fn mcp_root(State(state): State<RouterState>, headers: HeaderMap, body: Bytes) -> Response {
    mcp(state, None, headers, body).await
}

async fn mcp_agent(
    State(state): State<RouterState>,
    AxumPath(agent): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    mcp(state, Some(agent), headers, body).await
}

async fn mcp(
    state: RouterState,
    agent: Option<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if headers.contains_key(header::ORIGIN) {
        return (
            StatusCode::FORBIDDEN,
            "the MCP router answers agents, not web pages: an Origin header was sent",
        )
            .into_response();
    }
    let batch = match rpc::parse(&body) {
        Ok(batch) => batch,
        Err(err) => return json_response(StatusCode::BAD_REQUEST, &err.response()),
    };
    let is_batch = batch.is_batch;
    let agent = agent.as_deref().map(crate::targets::canonical_agent_id);
    if agent.is_some_and(|id| !crate::targets::paths::is_supported_agent(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let answers = hub::dispatch(&state, agent, batch).await;
    if answers.is_empty() {
        return StatusCode::ACCEPTED.into_response();
    }
    let payload = if is_batch {
        Value::Array(answers)
    } else {
        answers.into_iter().next().unwrap_or(Value::Null)
    };
    json_response(StatusCode::OK, &payload)
}

async fn not_allowed() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST")],
        "POST JSON-RPC messages here (MCP Streamable HTTP)",
    )
        .into_response()
}

async fn health() -> Response {
    (StatusCode::OK, "ok").into_response()
}

fn json_response(status: StatusCode, value: &Value) -> Response {
    let body = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// Serve until the process is interrupted (`skillstar mcp route`).
pub async fn serve(config: RouterConfig) -> anyhow::Result<()> {
    serve_with_shutdown(config, async {
        // Without a Ctrl-C source the router keeps serving until it is killed:
        // an error here must not read as "interrupted".
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    })
    .await
}

/// Serve `config` on loopback until `shutdown` resolves.
pub async fn serve_with_shutdown(
    config: RouterConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", config.port))
        .await
        .map_err(|err| {
            anyhow::anyhow!(
                "the MCP router could not bind 127.0.0.1:{}: {err}",
                config.port
            )
        })?;
    let state = RouterState::new(config.port, config.paths);
    let sessions = state.sessions.clone();
    let sweeper = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(SESSION_SWEEP);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            sessions.reap().await;
        }
    });
    let served = axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown)
        .await;
    sweeper.abort();
    served.map_err(|err| anyhow::anyhow!("the MCP router stopped: {err}"))
}

/// The GUI process's half of the switch: serve while the preference says so,
/// on the port it names, and stop as soon as either changes.
pub async fn supervise() {
    let mut last_error: Option<String> = None;
    loop {
        let preference = ss_core::config::mcp_router::load();
        if !preference.enabled {
            tokio::time::sleep(RECHECK).await;
            continue;
        }
        let port = preference.port;
        let shutdown = async move {
            let mut ticker = tokio::time::interval(RECHECK);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                let now = ss_core::config::mcp_router::load();
                if !now.enabled || now.port != port {
                    return;
                }
            }
        };
        match serve_with_shutdown(RouterConfig::new(port), shutdown).await {
            Ok(()) => last_error = None,
            Err(err) => {
                let message = format!("{err:#}");
                if last_error.as_deref() != Some(message.as_str()) {
                    tracing::warn!(target: "mcp_router", "{message}");
                    last_error = Some(message);
                }
            }
        }
        tokio::time::sleep(RECHECK).await;
    }
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod tests;
