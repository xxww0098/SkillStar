#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "performance benchmark harness"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use chrono::{Duration, Local};
use serde_json::json;
use ss_mcp_hub::calls::{self, McpCallRecord};
use ss_mcp_hub::edit::jsonc::patch_json_path;
use ss_mcp_hub::library::sync::sync_library_with_roots;
use ss_mcp_hub::model::{LibraryFile, McpServer, Transport};
use ss_mcp_hub::store;
use ss_mcp_hub::targets::McpPathRoots;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    prev_data: Option<std::ffi::OsString>,
    prev_home: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn new(root: &Path) -> Self {
        let prev_data = std::env::var_os("SKILLSTAR_DATA_DIR");
        let prev_home = std::env::var_os("SKILLSTAR_TOOL_SYNC_HOME");
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", root.join("data"));
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", root.join("home"));
        }
        Self {
            prev_data,
            prev_home,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            match self.prev_data.take() {
                Some(v) => std::env::set_var("SKILLSTAR_DATA_DIR", v),
                None => std::env::remove_var("SKILLSTAR_DATA_DIR"),
            }
            match self.prev_home.take() {
                Some(v) => std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", v),
                None => std::env::remove_var("SKILLSTAR_TOOL_SYNC_HOME"),
            }
        }
    }
}

#[test]
#[ignore = "performance benchmark"]
fn bench_jsonc_patch_large_claude_json() {
    // Build ~1.5 MB realistic ~/.claude.json with thousands of project history strings
    let mut projects = serde_json::Map::new();
    for i in 0..400 {
        let history: Vec<serde_json::Value> = (0..12)
            .map(|j| {
                json!({
                    "display": format!("Refactor module {i} step {j} with \"quoted\" paths and detailed notes for benchmarking JSONC scanning"),
                    "pastedContents": {}
                })
            })
            .collect();
        projects.insert(
            format!("/Users/dev/workspace/project-{i:04}"),
            json!({
                "allowedTools": ["Read", "Write", "Bash"],
                "history": history,
                "mcpServers": {}
            }),
        );
    }
    let doc = json!({
        "numStartups": 42,
        "projects": projects,
        "mcpServers": {
            "existing": { "command": "npx", "args": ["-y", "demo"] }
        }
    });
    let src = serde_json::to_string_pretty(&doc).unwrap();
    let val = json!({ "command": "npx", "args": ["-y", "@modelcontextprotocol/server-filesystem", "/tmp"] });

    let t0 = Instant::now();
    let mut cur = src;
    for i in 0..20 {
        let key = format!("bench-server-{i:02}");
        cur = patch_json_path(&cur, &["mcpServers"], &key, Some(&val)).unwrap();
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-mcp-hub::jsonc_patch_20x_1.5mb = {:.3} ms ({:.3} ms/patch, size={} bytes)",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 20.0,
        cur.len()
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_sync_library_batch() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());
    let roots = McpPathRoots::from_sandbox(dir.path().join("home"));
    fs::create_dir_all(&roots.home_dir).unwrap();

    let agents = vec![
        "claude-code".to_string(),
        "codex".to_string(),
        "cursor".to_string(),
        "opencode".to_string(),
        "goose".to_string(),
    ];
    let servers: Vec<McpServer> = (0..15)
        .map(|i| McpServer {
            name: format!("srv-{i:02}"),
            transport: Transport::Stdio,
            command: "npx".to_string(),
            args: vec!["-y".to_string(), format!("mcp-server-{i:02}")],
            env: BTreeMap::from([("MODE".to_string(), "bench".to_string())]),
            agents: agents.clone(),
            ..Default::default()
        })
        .collect();
    let mut lib = LibraryFile {
        servers,
        ..Default::default()
    };

    let t0 = Instant::now();
    let warnings = sync_library_with_roots(&roots, &mut lib).unwrap();
    let first_elapsed = t0.elapsed();
    assert!(warnings.is_empty(), "warnings: {warnings:?}");

    // Second pass with one server modified across all 5 agents
    lib.servers[0].args.push("--verbose".to_string());
    let t1 = Instant::now();
    let warnings2 = sync_library_with_roots(&roots, &mut lib).unwrap();
    let second_elapsed = t1.elapsed();
    assert!(warnings2.is_empty(), "warnings2: {warnings2:?}");

    println!(
        "BENCH ss-mcp-hub::sync_library_cold_15x5 = {:.3} ms",
        first_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-mcp-hub::sync_library_update1_15x5 = {:.3} ms",
        second_elapsed.as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_mcp_store_search() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let queries = ["", "github", "postgres", "filesystem", "browser", "search", "slack", "docker", "memory", "aws"];
    let t0 = Instant::now();
    let mut total_items = 0usize;
    for _ in 0..5 {
        for q in queries {
            let res = rt.block_on(store::query_store(q, false, 30)).unwrap();
            total_items += res.items.len();
        }
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-mcp-hub::store_search_50x = {:.3} ms ({:.3} ms/query, items={total_items})",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 50.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_calls_activity_aggregation() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let mcp_dir = ss_core::infra::paths::mcp_data_dir();
    fs::create_dir_all(&mcp_dir).unwrap();
    let current = mcp_dir.join("calls.jsonl");
    let previous = mcp_dir.join("calls.1.jsonl");
    let now = Local::now();
    let now_ms = now.timestamp_millis();

    let mut cur_buf = String::with_capacity(3_000_000);
    let mut prev_buf = String::with_capacity(3_000_000);
    for i in 0..40_000 {
        let age_hours = if i < 36_000 {
            48 + (i % 600)
        } else {
            i % 20
        };
        let rec = McpCallRecord {
            at_ms: now_ms - (Duration::hours(age_hours as i64).num_milliseconds()),
            agent: format!("agent-{}", i % 5),
            server: format!("server-{}", i % 10),
            tool: format!("tool-{}", i % 25),
            duration_ms: ((i * 37) % 1500) as u64,
            ok: i % 19 != 0,
            error: if i % 19 == 0 {
                Some("timeout waiting for response".to_string())
            } else {
                None
            },
        };
        let line = serde_json::to_string(&rec).unwrap();
        if i < 20_000 {
            prev_buf.push_str(&line);
            prev_buf.push('\n');
        } else {
            cur_buf.push_str(&line);
            cur_buf.push('\n');
        }
    }
    fs::write(&previous, prev_buf).unwrap();
    fs::write(&current, cur_buf).unwrap();

    let t0 = Instant::now();
    let a24 = calls::activity_at("24h", now);
    let d24_elapsed = t0.elapsed();

    let t1 = Instant::now();
    let a30 = calls::activity_at("30d", now);
    let d30_elapsed = t1.elapsed();

    println!(
        "BENCH ss-mcp-hub::calls_activity_24h_40k = {:.3} ms (calls={})",
        d24_elapsed.as_secs_f64() * 1000.0,
        a24.calls
    );
    println!(
        "BENCH ss-mcp-hub::calls_activity_30d_40k = {:.3} ms (calls={})",
        d30_elapsed.as_secs_f64() * 1000.0,
        a30.calls
    );
}
