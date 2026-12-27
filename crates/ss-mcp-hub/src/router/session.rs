//! Router session registry: one live session per routed server.
//!
//! A session opens the first time an agent asks something of the server and
//! closes after `router::IDLE_SECS` with nothing asked of it, or as soon as the
//! server's library entry changes (a new command, URL, or header must not ride
//! on a process or connection started for the old one).

use super::{IDLE_SECS, remote, stdio};
use crate::model::{McpServer, Transport};
use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

pub(crate) enum Session {
    Stdio(stdio::StdioSession),
    Remote(remote::RemoteSession),
}

impl Session {
    pub(crate) async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        match self {
            Self::Stdio(session) => session.request(method, params, timeout).await,
            Self::Remote(session) => session.request(method, params, timeout).await,
        }
    }

    pub(crate) async fn close(&self) {
        match self {
            Self::Stdio(session) => session.close().await,
            Self::Remote(session) => session.close().await,
        }
    }
}

struct Open {
    fingerprint: String,
    session: Arc<Session>,
    last_used: AtomicU64,
}

impl Open {
    fn touch(&self) {
        self.last_used.store(now_ms(), Ordering::SeqCst);
    }
}

pub(crate) struct Sessions {
    idle: Duration,
    open: Mutex<HashMap<String, Arc<Open>>>,
}

impl Sessions {
    pub(crate) fn new() -> Self {
        Self {
            idle: Duration::from_secs(IDLE_SECS),
            open: Mutex::new(HashMap::new()),
        }
    }

    /// The live session of `server`, opened now when there is none for this
    /// exact definition.
    pub(crate) async fn get_or_open(&self, server: &McpServer) -> Result<Arc<Session>> {
        let fingerprint = fingerprint(server);
        {
            let mut open = self.open.lock().await;
            if let Some(entry) = open.get(&server.name).cloned() {
                if entry.fingerprint == fingerprint {
                    entry.touch();
                    return Ok(entry.session.clone());
                }
                open.remove(&server.name);
                entry.session.close().await;
            }
        }
        let session = Arc::new(open_session(server).await?);
        let mut open = self.open.lock().await;
        if let Some(entry) = open.get(&server.name).cloned() {
            if entry.fingerprint == fingerprint {
                entry.touch();
                return Ok(entry.session.clone());
            }
            open.remove(&server.name);
            entry.session.close().await;
        }
        open.insert(
            server.name.clone(),
            Arc::new(Open {
                fingerprint,
                session: session.clone(),
                last_used: AtomicU64::new(now_ms()),
            }),
        );
        Ok(session)
    }

    /// Drop `server`'s session so the next request opens a fresh one.
    pub(crate) async fn invalidate(&self, server: &str) {
        let stale = self.open.lock().await.remove(server);
        if let Some(stale) = stale {
            stale.session.close().await;
        }
    }

    /// Close every session idle longer than the window.
    pub(crate) async fn reap(&self) {
        let now = now_ms();
        let idle = self.idle.as_millis() as u64;
        let mut stale = Vec::new();
        {
            let mut open = self.open.lock().await;
            open.retain(|name, entry| {
                if now.saturating_sub(entry.last_used.load(Ordering::SeqCst)) > idle {
                    stale.push((name.clone(), entry.session.clone()));
                    false
                } else {
                    true
                }
            });
        }
        for (name, session) in stale {
            tracing::debug!(target: "mcp_router", "closing the idle session of '{name}'");
            session.close().await;
        }
    }
}

async fn open_session(server: &McpServer) -> Result<Session> {
    match server.transport {
        Transport::Stdio => Ok(Session::Stdio(stdio::StdioSession::open(server).await?)),
        Transport::Http => Ok(Session::Remote(remote::RemoteSession::open(server).await?)),
        // Rendered directly into agent configs by the sync layer: proxying a
        // legacy SSE stream is not part of this endpoint's contract.
        Transport::Sse => anyhow::bail!(
            "'{}' speaks the legacy SSE transport, which the router does not proxy",
            server.name
        ),
    }
}

/// Process/connection-only fingerprint so unrelated metadata edits (`agents`,
/// `disabled_tools`, `updated_at`) never kill and cold-restart a live stdio server.
fn fingerprint(server: &McpServer) -> String {
    serde_json::to_string(&(
        &server.transport,
        &server.command,
        &server.args,
        &server.env,
        &server.url,
        &server.headers,
    ))
    .unwrap_or_default()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}
