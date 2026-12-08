//! MCP call log and activity aggregation.
//!
//! Every tool call that passes through the MCP router is appended to
//! `data/mcp/calls.jsonl`, one JSON object a line, and summarised into
//! [`McpActivity`] for `skillstar mcp calls` and the GUI's call-monitor tab.
//! The log keeps two generations — `calls.jsonl` and `calls.1.jsonl` — so a
//! rollover drops only the oldest calls instead of the whole history.
//!
//! Logging must never fail the call it describes: write errors are swallowed.
//! Reading skips lines it cannot parse instead of failing the whole view.

mod activity;
mod store;

#[cfg(test)]
mod tests;

pub use activity::{
    McpActivity, McpAgentCalls, McpCallPoint, McpFailure, McpServerActivity, McpToolActivity,
};

use crate::error::McpHubResult;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use ss_core::infra::paths::{mcp_calls_path, mcp_calls_previous_path, mcp_data_dir};
use std::path::Path;

/// Periods the activity view understands, shortest first.
pub const PERIODS: [&str; 3] = ["24h", "7d", "30d"];

/// Period used when a caller passes one this module does not know.
pub const DEFAULT_PERIOD: &str = "7d";

/// One tool call as it lands in the log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCallRecord {
    /// Unix milliseconds at which the call started.
    pub at_ms: i64,
    /// Calling agent, as named by `/mcp/<agent>`; empty when unknown.
    pub agent: String,
    /// Downstream server name.
    pub server: String,
    /// Downstream tool name, without the router's `<server>__` prefix.
    pub tool: String,
    /// Call latency in milliseconds.
    pub duration_ms: u64,
    /// Whether the call returned a successful tool result.
    pub ok: bool,
    /// Failure message of a failed call; absent for successful ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Append `record` to the global call log.
///
/// Disk trouble must never break the call it describes: a write error is
/// swallowed and the call goes on.
pub fn record_call(record: &McpCallRecord) {
    store::append(&mcp_calls_path(), &mcp_calls_previous_path(), record);
}

/// The call activity of `period` up to now, in the machine's local time.
pub fn activity_now(period: &str) -> McpActivity {
    activity_at(period, Local::now())
}

/// The call activity of `period` up to `now`.
pub fn activity_at(period: &str, now: DateTime<Local>) -> McpActivity {
    activity_in(&mcp_data_dir(), period, now)
}

/// Delete both generations of the global log; a missing log is not an error.
pub fn clear_calls() -> McpHubResult<()> {
    store::clear(&mcp_calls_path(), &mcp_calls_previous_path())
}

/// [`record_call`] against an explicit `data/mcp/` directory.
///
/// The router passes its own resolved directory when it has one, so tests and
/// sandboxed runs record nowhere near the real log.
pub(crate) fn record_call_in(dir: &Path, record: &McpCallRecord) {
    let (current, previous) = store::paths_in(dir);
    store::append(&current, &previous, record);
}

/// [`activity_at`] against an explicit data directory.
pub(crate) fn activity_in(dir: &Path, period: &str, now: DateTime<Local>) -> McpActivity {
    activity::activity(dir, period, now)
}

/// [`clear_calls`] against an explicit data directory.
///
/// Test seam: production callers go through [`clear_calls`].
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "production callers go through `clear_calls`; only tests pass a directory")
)]
pub(crate) fn clear_calls_in(dir: &Path) -> McpHubResult<()> {
    let (current, previous) = store::paths_in(dir);
    store::clear(&current, &previous)
}
