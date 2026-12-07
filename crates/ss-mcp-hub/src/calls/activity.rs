//! Aggregation of the MCP call log into the activity view.
//!
//! Mirrors magpie's `usage.MCPActivityOf`: the window is a fixed number of
//! buckets ending now — local hours over a day, local days over a week or a
//! month — the equally long window just before it is counted separately for
//! comparison, and failures are grouped by (server, tool, message) so one
//! error repeating all week is one line rather than a page of copies.
//!
//! A record outside the two windows counts for nothing: it is either older
//! than the comparison window or stamped later than `now` (another clock),
//! so the view never claims history it cannot draw.

use super::McpCallRecord;
use super::store;
use chrono::{DateTime, Duration, Local, LocalResult, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// How many failure groups the activity lists.
const FAILURES_KEPT: usize = 20;
/// How many recent calls one failure group keeps.
const FAILURE_CALLS_KEPT: usize = 8;
/// Longest daylight-saving gap searched when a local midnight does not exist.
const DST_GAP_MINUTES: i64 = 180;

/// The MCP call activity of one period: totals, per-bucket series, and the
/// breakdown by server, tool, agent and failure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpActivity {
    /// The period read back: `24h`, `7d` or `30d` (unknown ones read as `7d`).
    pub period: String,
    /// `hour` or `day`.
    pub bucket: String,
    /// Each bucket's start in unix milliseconds, oldest first.
    pub starts_ms: Vec<i64>,
    /// Unix milliseconds the window ends at (the `now` it was read with).
    pub until_ms: i64,
    /// Calls in the window.
    pub calls: u64,
    /// Failed calls in the window.
    pub failed: u64,
    /// Median call latency in milliseconds, 0 with no calls.
    pub p50_ms: u64,
    /// 95th percentile call latency in milliseconds, 0 with no calls.
    pub p95_ms: u64,
    /// Calls in the equally long window just before this one.
    pub prev_calls: u64,
    /// Failed calls in the equally long window just before this one.
    pub prev_failed: u64,
    /// Calls per bucket, aligned with `starts_ms`.
    pub series: Vec<u64>,
    /// Failed calls per bucket, aligned with `starts_ms`.
    pub failed_series: Vec<u64>,
    /// Servers called, most called first.
    pub servers: Vec<McpServerActivity>,
    /// Calling agents, most calls first.
    pub agents: Vec<McpAgentCalls>,
    /// Failed calls grouped by message, most recent group first.
    pub failures: Vec<McpFailure>,
}

/// One downstream server's calls and its tools'.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerActivity {
    pub name: String,
    pub calls: u64,
    pub failed: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    /// The server's most recent call in the window, 0 when it had none.
    pub last_ms: i64,
    pub series: Vec<u64>,
    pub failed_series: Vec<u64>,
    /// The server's tools, most called first.
    pub tools: Vec<McpToolActivity>,
}

/// One tool's calls under the name its server gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolActivity {
    pub name: String,
    pub calls: u64,
    pub failed: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    /// The tool's most recent call in the window, 0 when it had none.
    pub last_ms: i64,
    /// The message of the tool's most recent failure, absent while it has none.
    pub last_error: Option<String>,
    /// When that failure happened, 0 while the tool has none.
    pub last_error_ms: i64,
}

/// How many calls one agent made in the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpAgentCalls {
    pub agent: String,
    pub calls: u64,
    pub failed: u64,
}

/// The calls of one tool that failed with one message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpFailure {
    pub server: String,
    pub tool: String,
    pub error: String,
    /// How many calls failed this way in the window, including the ones whose
    /// point fell off `calls`.
    pub count: u64,
    /// The group's most recent failure.
    pub last_ms: i64,
    /// The group's most recent failures, newest first, at most
    /// `FAILURE_CALLS_KEPT`.
    pub calls: Vec<McpCallPoint>,
}

/// One failed call: when, who made it and how long it took.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCallPoint {
    pub at_ms: i64,
    pub agent: String,
    pub duration_ms: u64,
}

/// The activity of `period` read from the log in `dir` up to `now`.
pub(crate) fn activity(dir: &Path, period: &str, now: DateTime<Local>) -> McpActivity {
    let (current, previous) = store::paths_in(dir);
    aggregate(&store::read_all(&current, &previous), period, now)
}

/// Fold `records` into the activity of `period` up to `now`.
pub(crate) fn aggregate(
    records: &[McpCallRecord],
    period: &str,
    now: DateTime<Local>,
) -> McpActivity {
    let layout = layout(period, now);
    let buckets = layout.starts_ms.len();
    let since_ms = layout.starts_ms.first().copied().unwrap_or_default();
    let now_ms = now.timestamp_millis();
    // The comparison window is as long as this one, just before it.
    let span_ms = (now_ms - since_ms).max(0);
    let prev_since_ms = since_ms - span_ms;

    let mut total = Acc::new(buckets);
    let mut prev_calls = 0u64;
    let mut prev_failed = 0u64;
    let mut servers: HashMap<&str, ServerAcc<'_>> = HashMap::new();
    let mut agents: HashMap<&str, AgentAcc> = HashMap::new();
    let mut failures: HashMap<(&str, &str, &str), FailureAcc> = HashMap::new();

    for record in records {
        if record.at_ms > now_ms || record.at_ms < prev_since_ms {
            continue;
        }
        if record.at_ms < since_ms {
            prev_calls += 1;
            if !record.ok {
                prev_failed += 1;
            }
            continue;
        }
        let bucket = bucket_of(&layout.starts_ms, record.at_ms);
        total.add(record, bucket);

        let server = servers
            .entry(record.server.as_str())
            .or_insert_with(|| ServerAcc::new(buckets));
        server.acc.add(record, bucket);
        let tool = server
            .tools
            .entry(record.tool.as_str())
            .or_insert_with(|| ToolAcc::new(buckets));
        tool.acc.add(record, bucket);

        let agent = agents.entry(record.agent.as_str()).or_default();
        agent.calls += 1;
        if record.ok {
            continue;
        }
        agent.failed += 1;
        if record.at_ms >= tool.last_error_ms {
            tool.last_error = record.error.clone();
            tool.last_error_ms = record.at_ms;
        }
        failures
            .entry((
                record.server.as_str(),
                record.tool.as_str(),
                record.error.as_deref().unwrap_or(""),
            ))
            .or_default()
            .add(record);
    }

    let mut server_rows: Vec<McpServerActivity> = servers
        .into_iter()
        .map(|(name, server)| {
            let ServerAcc { mut acc, tools } = server;
            let (p50_ms, p95_ms) = acc.percentiles();
            let mut tool_rows: Vec<McpToolActivity> = tools
                .into_iter()
                .map(|(tool_name, tool)| {
                    let ToolAcc {
                        mut acc,
                        last_error,
                        last_error_ms,
                    } = tool;
                    let (tool_p50_ms, tool_p95_ms) = acc.percentiles();
                    McpToolActivity {
                        name: tool_name.to_string(),
                        calls: acc.calls,
                        failed: acc.failed,
                        p50_ms: tool_p50_ms,
                        p95_ms: tool_p95_ms,
                        last_ms: acc.last_ms,
                        last_error,
                        last_error_ms,
                    }
                })
                .collect();
            let Acc {
                calls,
                failed,
                last_ms,
                series,
                failed_series,
                ..
            } = acc;
            tool_rows.sort_by(|a, b| by_calls_then_name(a.calls, &a.name, b.calls, &b.name));
            McpServerActivity {
                name: name.to_string(),
                calls,
                failed,
                p50_ms,
                p95_ms,
                last_ms,
                series,
                failed_series,
                tools: tool_rows,
            }
        })
        .collect();
    server_rows.sort_by(|a, b| by_calls_then_name(a.calls, &a.name, b.calls, &b.name));

    let mut agent_rows: Vec<McpAgentCalls> = agents
        .into_iter()
        .map(|(agent, acc)| McpAgentCalls {
            agent: agent.to_string(),
            calls: acc.calls,
            failed: acc.failed,
        })
        .collect();
    agent_rows.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.agent.cmp(&b.agent)));

    let mut failure_rows: Vec<McpFailure> = failures
        .into_iter()
        .map(|((server, tool, error), mut acc)| {
            acc.calls
                .sort_by_key(|point| std::cmp::Reverse(point.at_ms));
            acc.calls.truncate(FAILURE_CALLS_KEPT);
            McpFailure {
                server: server.to_string(),
                tool: tool.to_string(),
                error: error.to_string(),
                count: acc.count,
                last_ms: acc.last_ms,
                calls: acc.calls,
            }
        })
        .collect();
    failure_rows.sort_by(|a, b| {
        b.last_ms
            .cmp(&a.last_ms)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.server.cmp(&b.server))
            .then_with(|| a.tool.cmp(&b.tool))
            .then_with(|| a.error.cmp(&b.error))
    });
    failure_rows.truncate(FAILURES_KEPT);

    let (p50_ms, p95_ms) = total.percentiles();
    let Acc {
        calls,
        failed,
        series,
        failed_series,
        ..
    } = total;
    McpActivity {
        period: layout.period.to_string(),
        bucket: layout.bucket.to_string(),
        starts_ms: layout.starts_ms,
        until_ms: now_ms,
        calls,
        failed,
        p50_ms,
        p95_ms,
        prev_calls,
        prev_failed,
        series,
        failed_series,
        servers: server_rows,
        agents: agent_rows,
        failures: failure_rows,
    }
}

/// One period's bucket layout.
struct Layout {
    /// The period to read back: unknown periods read as `7d`.
    period: &'static str,
    /// `hour` or `day`.
    bucket: &'static str,
    /// Each bucket's start in unix milliseconds, oldest first.
    starts_ms: Vec<i64>,
}

fn layout(period: &str, now: DateTime<Local>) -> Layout {
    match period {
        "24h" => {
            let hour = now
                .with_minute(0)
                .and_then(|hour| hour.with_second(0))
                .and_then(|hour| hour.with_nanosecond(0))
                .unwrap_or(now);
            let starts_ms = (0..24)
                .map(|i| (hour - Duration::hours(23 - i)).timestamp_millis())
                .collect();
            Layout {
                period: "24h",
                bucket: "hour",
                starts_ms,
            }
        }
        "30d" => Layout {
            period: "30d",
            bucket: "day",
            starts_ms: day_starts_ms(now, 30),
        },
        _ => Layout {
            period: "7d",
            bucket: "day",
            starts_ms: day_starts_ms(now, 7),
        },
    }
}

/// The local midnights of the `days` days ending today, oldest first.
fn day_starts_ms(now: DateTime<Local>, days: i64) -> Vec<i64> {
    let today = now.date_naive();
    (0..days)
        .map(|i| {
            let date = today - Duration::days(days - 1 - i);
            local_ms(NaiveDateTime::new(date, NaiveTime::MIN))
        })
        .collect()
}

/// A local wall-clock time as unix milliseconds.
///
/// A local midnight can be skipped by a daylight-saving jump; the bucket then
/// starts at the first minute that does exist instead of panicking.
fn local_ms(naive: NaiveDateTime) -> i64 {
    for shift in 0..=DST_GAP_MINUTES {
        match (naive + Duration::minutes(shift)).and_local_timezone(Local) {
            LocalResult::Single(local) => return local.timestamp_millis(),
            LocalResult::Ambiguous(first, _) => return first.timestamp_millis(),
            LocalResult::None => {}
        }
    }
    naive.and_utc().timestamp_millis()
}

/// The bucket a call falls into: the last start not after it.
fn bucket_of(starts_ms: &[i64], at_ms: i64) -> usize {
    let last = starts_ms.len().saturating_sub(1);
    starts_ms
        .partition_point(|&start| start <= at_ms)
        .saturating_sub(1)
        .min(last)
}

/// Calls most first, then the row name, so equal counts still order stably.
fn by_calls_then_name(
    a_calls: u64,
    a_name: &str,
    b_calls: u64,
    b_name: &str,
) -> std::cmp::Ordering {
    b_calls.cmp(&a_calls).then_with(|| a_name.cmp(b_name))
}

/// Nearest-rank percentile: the value at index `ceil(p / 100 * n) - 1`.
fn nearest_rank(sorted: &[u64], p: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let n = sorted.len();
    let rank = (p * n).div_ceil(100);
    sorted[rank.saturating_sub(1).min(n - 1)]
}

/// One row's running totals while records are folded in.
struct Acc {
    calls: u64,
    failed: u64,
    last_ms: i64,
    series: Vec<u64>,
    failed_series: Vec<u64>,
    durations: Vec<u64>,
}

impl Acc {
    fn new(buckets: usize) -> Self {
        Self {
            calls: 0,
            failed: 0,
            last_ms: 0,
            series: vec![0; buckets],
            failed_series: vec![0; buckets],
            durations: Vec::new(),
        }
    }

    fn add(&mut self, record: &McpCallRecord, bucket: usize) {
        self.calls += 1;
        self.series[bucket] += 1;
        if !record.ok {
            self.failed += 1;
            self.failed_series[bucket] += 1;
        }
        self.durations.push(record.duration_ms);
        self.last_ms = self.last_ms.max(record.at_ms);
    }

    /// The median and 95th percentile latency by nearest rank; 0 with no calls.
    fn percentiles(&mut self) -> (u64, u64) {
        self.durations.sort_unstable();
        (
            nearest_rank(&self.durations, 50),
            nearest_rank(&self.durations, 95),
        )
    }
}

/// One server's totals and its tools'.
struct ServerAcc<'a> {
    acc: Acc,
    tools: HashMap<&'a str, ToolAcc>,
}

impl<'a> ServerAcc<'a> {
    fn new(buckets: usize) -> Self {
        Self {
            acc: Acc::new(buckets),
            tools: HashMap::new(),
        }
    }
}

/// One tool's totals and its most recent failure.
struct ToolAcc {
    acc: Acc,
    last_error: Option<String>,
    last_error_ms: i64,
}

impl ToolAcc {
    fn new(buckets: usize) -> Self {
        Self {
            acc: Acc::new(buckets),
            last_error: None,
            last_error_ms: 0,
        }
    }
}

/// One agent's totals.
#[derive(Default)]
struct AgentAcc {
    calls: u64,
    failed: u64,
}

/// One failing tool's calls under one message.
#[derive(Default)]
struct FailureAcc {
    count: u64,
    last_ms: i64,
    calls: Vec<McpCallPoint>,
}

impl FailureAcc {
    fn add(&mut self, record: &McpCallRecord) {
        self.count += 1;
        self.last_ms = self.last_ms.max(record.at_ms);
        self.calls.push(McpCallPoint {
            at_ms: record.at_ms,
            agent: record.agent.clone(),
            duration_ms: record.duration_ms,
        });
    }
}
