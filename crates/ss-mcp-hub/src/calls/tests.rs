use super::store;
use super::*;
use chrono::{DateTime, Local, TimeZone};
use std::fs;
use std::path::{Path, PathBuf};

fn local(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
    Local
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .unwrap()
}

fn at(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).earliest().unwrap()
}

fn record(
    at_ms: i64,
    server: &str,
    tool: &str,
    agent: &str,
    duration_ms: u64,
    ok: bool,
) -> McpCallRecord {
    McpCallRecord {
        at_ms,
        agent: agent.to_string(),
        server: server.to_string(),
        tool: tool.to_string(),
        duration_ms,
        ok,
        error: if ok { None } else { Some("boom".to_string()) },
    }
}

fn failed(at_ms: i64, server: &str, tool: &str, error: &str) -> McpCallRecord {
    McpCallRecord {
        error: Some(error.to_string()),
        ..record(at_ms, server, tool, "claude", 5, false)
    }
}

fn write(dir: &Path, records: &[McpCallRecord]) {
    for call in records {
        record_call_in(dir, call);
    }
}

fn lines(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

#[test]
fn one_camel_case_line_per_call() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            record(1_000, "github", "search", "claude", 12, true),
            record(2_000, "github", "search", "claude", 30, false),
        ],
    );

    let text = fs::read_to_string(dir.path().join("calls.jsonl")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("\"atMs\":1000"), "{}", lines[0]);
    assert!(lines[0].contains("\"durationMs\":12"), "{}", lines[0]);
    assert!(
        !lines[0].contains("\"error\""),
        "a successful call omits the error: {}",
        lines[0]
    );
    assert!(lines[1].contains("\"error\":\"boom\""), "{}", lines[1]);

    let parsed: McpCallRecord = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(
        parsed,
        record(2_000, "github", "search", "claude", 30, false)
    );
}

#[test]
fn window_records_count_and_the_previous_window_compares() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    let empty = activity_in(dir.path(), "7d", now);
    assert_eq!(empty.starts_ms.len(), 7);
    assert_eq!(empty.series.len(), 7);
    assert_eq!(empty.failed_series.len(), 7);
    assert_eq!(empty.until_ms, now.timestamp_millis());
    assert_eq!(empty.calls, 0);
    assert_eq!(empty.p50_ms, 0);
    assert_eq!(empty.p95_ms, 0);

    let since = empty.starts_ms[0];
    let span = now.timestamp_millis() - since;
    let now_ms = now.timestamp_millis();
    write(
        dir.path(),
        &[
            record(since + 1_000, "alpha", "one", "claude", 10, true),
            record(since - span + 1_000, "alpha", "one", "claude", 20, false),
            record(since - span - 1_000, "alpha", "one", "claude", 30, true),
            record(now_ms + 1_000, "alpha", "one", "claude", 40, true),
        ],
    );

    let activity = activity_in(dir.path(), "7d", now);
    assert_eq!(activity.calls, 1);
    assert_eq!(activity.failed, 0);
    assert_eq!(activity.prev_calls, 1);
    assert_eq!(activity.prev_failed, 1);
    assert_eq!(activity.series[0], 1);
    assert_eq!(activity.series.iter().sum::<u64>(), 1);
}

#[test]
fn hour_buckets_align_to_local_hours() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 55);
    let empty = activity_in(dir.path(), "24h", now);
    assert_eq!(empty.period, "24h");
    assert_eq!(empty.bucket, "hour");
    assert_eq!(empty.starts_ms.len(), 24);
    assert_eq!(empty.series.len(), 24);
    assert_eq!(empty.until_ms, now.timestamp_millis());
    let this_hour = local(2026, 3, 15, 12, 0).timestamp_millis();
    assert_eq!(empty.starts_ms[23], this_hour);
    assert_eq!(at(empty.starts_ms[0]), local(2026, 3, 14, 13, 0));
    for pair in empty.starts_ms.windows(2) {
        assert_eq!(pair[1] - pair[0], 3_600_000);
    }

    let hour = 3_600_000;
    write(
        dir.path(),
        &[
            record(
                empty.starts_ms[0] + 30 * 60_000,
                "alpha",
                "one",
                "claude",
                10,
                true,
            ),
            record(this_hour + 5 * 60_000, "alpha", "one", "claude", 20, true),
            record(this_hour + 50 * 60_000, "alpha", "one", "claude", 30, true),
            record(
                this_hour - hour + 30 * 60_000,
                "alpha",
                "one",
                "claude",
                40,
                true,
            ),
        ],
    );
    let activity = activity_in(dir.path(), "24h", now);
    assert_eq!(activity.calls, 4);
    assert_eq!(activity.series[0], 1);
    assert_eq!(activity.series[22], 1);
    assert_eq!(activity.series[23], 2);
}

#[test]
fn day_buckets_align_to_local_midnights() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 9, 30);
    for (period, days) in [("7d", 7usize), ("30d", 30)] {
        let activity = activity_in(dir.path(), period, now);
        assert_eq!(activity.period, period);
        assert_eq!(activity.bucket, "day");
        assert_eq!(activity.starts_ms.len(), days);
        assert_eq!(activity.series.len(), days);
        assert_eq!(
            activity.starts_ms[days - 1],
            local(2026, 3, 15, 0, 0).timestamp_millis()
        );
        let dates: Vec<_> = activity
            .starts_ms
            .iter()
            .map(|ms| at(*ms).date_naive())
            .collect();
        assert_eq!(
            dates[0],
            chrono::NaiveDate::from_ymd_opt(2026, 3, 15).unwrap()
                - chrono::Duration::days(days as i64 - 1)
        );
        for pair in dates.windows(2) {
            assert_eq!(pair[1], pair[0] + chrono::Duration::days(1));
        }
    }
}

#[test]
fn latencies_use_nearest_rank_percentiles() {
    let now = local(2026, 3, 15, 12, 0);
    let when = local(2026, 3, 14, 9, 0).timestamp_millis();

    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            record(when, "alpha", "one", "claude", 40, true),
            record(when, "alpha", "one", "claude", 10, true),
            record(when, "alpha", "one", "claude", 30, true),
            record(when, "alpha", "one", "claude", 20, true),
        ],
    );
    let activity = activity_in(dir.path(), "7d", now);
    // n = 4: p50 -> ceil(2) - 1 = 1, p95 -> ceil(3.8) - 1 = 3.
    assert_eq!((activity.p50_ms, activity.p95_ms), (20, 40));
    assert_eq!(
        (activity.servers[0].p50_ms, activity.servers[0].p95_ms),
        (20, 40)
    );
    assert_eq!(
        (
            activity.servers[0].tools[0].p50_ms,
            activity.servers[0].tools[0].p95_ms,
        ),
        (20, 40)
    );

    let dir = tempfile::tempdir().unwrap();
    let calls: Vec<McpCallRecord> = (1..=100)
        .map(|ms| record(when, "alpha", "one", "claude", ms, true))
        .collect();
    write(dir.path(), &calls);
    let activity = activity_in(dir.path(), "7d", now);
    assert_eq!((activity.p50_ms, activity.p95_ms), (50, 95));
}

#[test]
fn servers_tools_and_agents_aggregate_and_sort() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    let when = local(2026, 3, 14, 9, 0).timestamp_millis();
    write(
        dir.path(),
        &[
            record(when, "alpha", "beta_tool", "claude", 10, true),
            record(when + 1, "alpha", "alpha_tool", "claude", 20, true),
            record(when + 2, "alpha", "alpha_tool", "codex", 30, false),
            record(when + 3, "beta", "one", "claude", 40, true),
            record(when + 4, "beta", "one", "claude", 50, true),
            record(when + 5, "beta", "one", "claude", 60, true),
            record(when + 6, "gamma", "one", "claude", 70, true),
        ],
    );

    let activity = activity_in(dir.path(), "7d", now);
    assert_eq!(activity.calls, 7);
    assert_eq!(activity.failed, 1);
    let names: Vec<&str> = activity.servers.iter().map(|row| &row.name[..]).collect();
    assert_eq!(names, ["alpha", "beta", "gamma"]);

    let alpha = activity
        .servers
        .iter()
        .find(|row| row.name == "alpha")
        .unwrap();
    assert_eq!(alpha.calls, 3);
    assert_eq!(alpha.failed, 1);
    assert_eq!(alpha.last_ms, when + 2);
    assert_eq!(alpha.series.len(), 7);
    assert_eq!(alpha.failed_series.iter().sum::<u64>(), 1);
    let tools: Vec<(&str, u64)> = alpha
        .tools
        .iter()
        .map(|tool| (&tool.name[..], tool.calls))
        .collect();
    assert_eq!(tools, [("alpha_tool", 2), ("beta_tool", 1)]);

    let alpha_tool = alpha
        .tools
        .iter()
        .find(|tool| tool.name == "alpha_tool")
        .unwrap();
    assert_eq!(alpha_tool.last_error.as_deref(), Some("boom"));
    assert_eq!(alpha_tool.last_error_ms, when + 2);
    assert_eq!(alpha_tool.last_ms, when + 2);
    let beta_tool = alpha
        .tools
        .iter()
        .find(|tool| tool.name == "beta_tool")
        .unwrap();
    assert_eq!(beta_tool.last_error, None);
    assert_eq!(beta_tool.last_error_ms, 0);

    let agents: Vec<(&str, u64, u64)> = activity
        .agents
        .iter()
        .map(|row| (&row.agent[..], row.calls, row.failed))
        .collect();
    assert_eq!(agents, [("claude", 6, 0), ("codex", 1, 1)]);
}

#[test]
fn failures_group_by_message_and_keep_the_newest_calls() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    let when = local(2026, 3, 14, 9, 0).timestamp_millis();

    // One repeated failure ten times, then 21 single-message groups.
    let mut calls: Vec<McpCallRecord> = (0..10)
        .map(|i| failed(when + 200 + i, "alpha", "one", "timeout"))
        .collect();
    calls.extend((0..21).map(|i| failed(when + 100 + i, "alpha", "two", &format!("err-{i}"))));
    write(dir.path(), &calls);

    let activity = activity_in(dir.path(), "7d", now);
    assert_eq!(activity.failed, 31);
    // 22 groups, the 20 most recent kept: err-0 and err-1 are the two dropped.
    assert_eq!(activity.failures.len(), 20);
    assert_eq!(activity.failures[0].error, "timeout");
    assert!(
        activity
            .failures
            .iter()
            .all(|group| group.error != "err-0" && group.error != "err-1")
    );

    let repeated = activity
        .failures
        .iter()
        .find(|group| group.error == "timeout")
        .unwrap();
    assert_eq!(repeated.count, 10);
    assert_eq!(repeated.last_ms, when + 209);
    // Only the newest eight calls are kept, newest first.
    assert_eq!(repeated.calls.len(), 8);
    assert_eq!(repeated.calls[0].at_ms, when + 209);
    assert!(
        repeated
            .calls
            .windows(2)
            .all(|pair| pair[0].at_ms > pair[1].at_ms)
    );
    assert_eq!(repeated.calls[0].agent, "claude");

    let single = activity
        .failures
        .iter()
        .find(|group| group.error == "err-20")
        .unwrap();
    assert_eq!(single.count, 1);
    assert_eq!(single.calls.len(), 1);
}

#[test]
fn unreadable_lines_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    let good = serde_json::to_string(&record(
        now.timestamp_millis() - 3_600_000,
        "alpha",
        "one",
        "claude",
        10,
        true,
    ))
    .unwrap();
    let content = [r#"not json"#, "", r#"{"atMs":"#, good.as_str()].join("\n") + "\n";
    fs::write(dir.path().join("calls.jsonl"), content).unwrap();

    // A line that is not even UTF-8 must not hide the lines around it.
    let mut bytes = fs::read(dir.path().join("calls.jsonl")).unwrap();
    bytes.extend_from_slice(&[0xff, 0xfe, b'\n']);
    fs::write(dir.path().join("calls.jsonl"), bytes).unwrap();

    let activity = activity_in(dir.path(), "7d", now);
    assert_eq!(activity.calls, 1);
    assert_eq!(activity.servers.len(), 1);

    // A missing log reads as no calls rather than failing.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(activity_in(empty.path(), "7d", now).calls, 0);
}

#[test]
fn append_rolls_the_log_over_at_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let (current, previous): (PathBuf, PathBuf) = store::paths_in(dir.path());
    let call = record(1_000, "alpha", "one", "claude", 10, true);
    let max_bytes = 1;

    store::append_with_limit(&current, &previous, max_bytes, &call);
    assert!(current.exists());
    assert!(!previous.exists());
    store::append_with_limit(&current, &previous, max_bytes, &call);
    assert!(current.exists());
    assert!(previous.exists());
    assert_eq!(lines(&current), 1);
    assert_eq!(lines(&previous), 1);
    // Both generations are read back.
    assert_eq!(store::read_all(&current, &previous).len(), 2);
}

#[test]
fn rotate_if_full_waits_for_the_limit_and_replaces_the_previous_generation() {
    let dir = tempfile::tempdir().unwrap();
    let (current, previous): (PathBuf, PathBuf) = store::paths_in(dir.path());
    fs::write(&current, "x".repeat(10)).unwrap();

    assert!(!store::rotate_if_full(&current, &previous, 11).unwrap());
    assert!(current.exists());
    assert!(!previous.exists());

    assert!(store::rotate_if_full(&current, &previous, 10).unwrap());
    assert!(!current.exists());
    assert_eq!(fs::read_to_string(&previous).unwrap(), "x".repeat(10));

    // The generation before the previous one is dropped, not kept.
    fs::write(&current, "y".repeat(10)).unwrap();
    assert!(store::rotate_if_full(&current, &previous, 10).unwrap());
    assert_eq!(fs::read_to_string(&previous).unwrap(), "y".repeat(10));

    // A missing current generation is not a rollover.
    assert!(!store::rotate_if_full(&current, &previous, 10).unwrap());
}

#[test]
fn clear_removes_both_generations() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    let when = now.timestamp_millis() - 3_600_000;
    let (current, previous): (PathBuf, PathBuf) = store::paths_in(dir.path());

    write(
        dir.path(),
        &[record(when, "alpha", "one", "claude", 10, true)],
    );
    store::rotate(&current, &previous).unwrap();
    assert!(previous.exists());
    write(
        dir.path(),
        &[record(when, "alpha", "two", "claude", 20, true)],
    );
    assert_eq!(activity_in(dir.path(), "7d", now).calls, 2);

    clear_calls_in(dir.path()).unwrap();
    assert!(!current.exists());
    assert!(!previous.exists());
    assert_eq!(activity_in(dir.path(), "7d", now).calls, 0);
    // Clearing an already empty log is fine.
    clear_calls_in(dir.path()).unwrap();
}

#[test]
fn an_unknown_period_reads_as_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let now = local(2026, 3, 15, 12, 0);
    assert_eq!(PERIODS, ["24h", "7d", "30d"]);
    assert_eq!(DEFAULT_PERIOD, "7d");

    let activity = activity_in(dir.path(), "90d", now);
    assert_eq!(activity.period, "7d");
    assert_eq!(activity.bucket, "day");
    assert_eq!(activity.starts_ms.len(), 7);
    assert_eq!(activity.until_ms, now.timestamp_millis());
    assert_eq!(activity.p50_ms, 0);
    assert_eq!(activity.p95_ms, 0);
    assert!(activity.servers.is_empty());
    assert!(activity.agents.is_empty());
    assert!(activity.failures.is_empty());
}
