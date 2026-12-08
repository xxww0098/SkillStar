//! One routed stdio server: its child process, its request/response pump.
//!
//! The router starts a stdio server the first time an agent asks something of
//! it and keeps it for `router::IDLE_SECS` after the last use (`Sessions`),
//! as magpie runs a server for Codex's thread instead of letting the agent
//! start one process per server per thread (magpie's `mcp_run.go`).
//!
//! One JSON-RPC message a line on stdin/stdout, ids mapped to the caller's
//! own ids so one child serves every agent of the endpoint. A read timeout
//! closes the session: a wedged server must not wedge every later call.

use crate::model::McpServer;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex, oneshot};

const PROTOCOL_VERSION: &str = "2025-06-18";
const INIT_TIMEOUT: Duration = Duration::from_secs(20);
const STDERR_TAIL: usize = 40;

pub(crate) struct StdioSession {
    name: String,
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    pending: Arc<StdMutex<HashMap<u64, oneshot::Sender<Result<Value>>>>>,
    next_id: AtomicU64,
    stderr_tail: Arc<StdMutex<VecDeque<String>>>,
    closed: Arc<AtomicBool>,
}

impl StdioSession {
    /// Start `server` and answer its initialize handshake.
    pub(crate) async fn open(server: &McpServer) -> Result<Self> {
        if server.command.trim().is_empty() {
            bail!("'{}' is a stdio server with no command", server.name);
        }
        let enriched = ss_core::infra::path_env::enriched_path();
        let path_env = server
            .env
            .get("PATH")
            .map(|value| crate::env_refs::expand_value_for_probe(value, &server.env))
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(enriched);
        let command = crate::env_refs::expand_value_for_probe(&server.command, &server.env);
        let command = crate::probe::resolve_executable_for_probe(&command, &path_env);
        let args: Vec<String> = server
            .args
            .iter()
            .map(|arg| crate::env_refs::expand_value_for_probe(arg, &server.env))
            .collect();
        let mut cmd = Command::new(&command);
        cmd.args(&args)
            .env("PATH", &path_env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (key, value) in &server.env {
            if key == "PATH" {
                continue;
            }
            cmd.env(
                key,
                crate::env_refs::expand_value_for_probe(value, &server.env),
            );
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("could not start '{command}' for '{}'", server.name))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("could not hold the stdin of '{command}'"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("could not read the stdout of '{command}'"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow!("could not read the stderr of '{command}'"))?;
        let session = Self {
            name: server.name.clone(),
            child: Mutex::new(child),
            stdin: Mutex::new(stdin),
            pending: Arc::new(StdMutex::new(HashMap::new())),
            next_id: AtomicU64::new(1),
            stderr_tail: Arc::new(StdMutex::new(VecDeque::new())),
            closed: Arc::new(AtomicBool::new(false)),
        };
        session.pump_stdout(stdout);
        session.pump_stderr(stderr);
        session
            .request(
                "initialize",
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": {
                        "name": "skillstar-router",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                }),
                INIT_TIMEOUT,
            )
            .await
            .with_context(|| format!("'{}' did not finish initialize", server.name))?;
        session
            .notify("notifications/initialized", json!({}))
            .await?;
        Ok(session)
    }

    fn pump_stdout(&self, stdout: tokio::process::ChildStdout) {
        let pending = self.pending.clone();
        let closed = self.closed.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        if line.trim().is_empty() {
                            continue;
                        }
                        let Ok(value) = serde_json::from_str::<Value>(&line) else {
                            continue;
                        };
                        let Some(id) = value.get("id").and_then(Value::as_u64) else {
                            // A notification or a server-initiated request: the
                            // router exposes no server-to-client channel.
                            continue;
                        };
                        let sender = pending.lock().ok().and_then(|mut map| map.remove(&id));
                        let Some(sender) = sender else { continue };
                        let outcome = match value.get("error") {
                            Some(error) => Err(anyhow!("{}", error_message(error))),
                            None => Ok(value.get("result").cloned().unwrap_or(Value::Null)),
                        };
                          // The caller may have timed out already; its answer is then moot.
                          sender.send(outcome).ok();
                      }
                      Ok(None) => break,
                    Err(err) => {
                        tracing::debug!(target: "mcp_router", "a stdio server's stdout failed: {err}");
                        break;
                    }
                }
            }
            closed.store(true, Ordering::SeqCst);
            if let Ok(mut map) = pending.lock() {
                // A waiter that already gave up has dropped its sender; the rest learn the server is gone.
                for (_, sender) in map.drain() {
                    sender.send(Err(anyhow!("the stdio server closed its output"))).ok();
                }
            }
        });
    }

    fn pump_stderr(&self, stderr: tokio::process::ChildStderr) {
        let tail = self.stderr_tail.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::debug!(target: "mcp_router", "stdio server: {line}");
                if let Ok(mut tail) = tail.lock() {
                    if tail.len() == STDERR_TAIL {
                        tail.pop_front();
                    }
                    tail.push_back(line);
                }
            }
        });
    }

    pub(crate) async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        if self.closed.load(Ordering::SeqCst) {
            bail!("the stdio session of '{}' is closed", self.name);
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, sender);
        }
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        if let Err(err) = self.write_line(&message).await {
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
            self.close().await;
            return Err(err);
        }
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(outcome)) => outcome,
            Ok(Err(_)) => Err(anyhow!(
                "'{}' dropped the answer to '{method}'{}",
                self.name,
                self.tail_hint()
            )),
            Err(_) => Err(anyhow!(
                "'{method}' on '{}' timed out after {}s{}",
                self.name,
                timeout.as_secs(),
                self.tail_hint()
            )),
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<()> {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        self.write_line(&message).await
    }

    async fn write_line(&self, message: &Value) -> Result<()> {
        let mut line = serde_json::to_vec(message).context("could not encode a request")?;
        line.push(b'\n');
        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(&line)
            .await
            .with_context(|| format!("could not write to '{}'", self.name))?;
        stdin
            .flush()
            .await
            .with_context(|| format!("could not flush to '{}'", self.name))
    }

    fn tail_hint(&self) -> String {
        let Ok(tail) = self.stderr_tail.lock() else {
            return String::new();
        };
        if tail.is_empty() {
            return String::new();
        }
        let last: Vec<&str> = tail.iter().rev().take(3).map(String::as_str).collect();
        format!("; stderr: {}", last.join(" | "))
    }

    pub(crate) async fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let mut child = self.child.lock().await;
            // A server process that will not stop is left to the operating system.
            child.start_kill().ok();
        }
        if let Ok(mut map) = self.pending.lock() {
            // A waiter that already gave up has dropped its sender; the rest learn the session is gone.
            for (_, sender) in map.drain() {
                sender.send(Err(anyhow!("the stdio session was closed"))).ok();
            }
        }
    }
}

fn error_message(error: &Value) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| error.to_string())
}
