#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "performance benchmark harness"
)]

use std::sync::Mutex;
use std::time::Instant;

use ss_marketplace::snapshot::{self, SnapshotRuntimeConfig};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    prev_data: Option<std::ffi::OsString>,
    prev_hub: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn new(root: &std::path::Path) -> Self {
        let prev_data = std::env::var_os("SKILLSTAR_DATA_DIR");
        let prev_hub = std::env::var_os("SKILLSTAR_HUB_DIR");
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", root.join("data"));
            std::env::set_var("SKILLSTAR_HUB_DIR", root.join("hub"));
        }
        Self { prev_data, prev_hub }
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
            match self.prev_hub.take() {
                Some(v) => std::env::set_var("SKILLSTAR_HUB_DIR", v),
                None => std::env::remove_var("SKILLSTAR_HUB_DIR"),
            }
        }
    }
}

#[test]
#[ignore = "performance benchmark"]
fn bench_marketplace_queries_and_search() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let db_path = dir.path().join("data").join("marketplace.db");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    snapshot::initialize_runtime(SnapshotRuntimeConfig::new(
        db_path.clone(),
        dir.path().join("data"),
        Default::default,
        || Box::pin(async { Ok(Vec::new()) }),
    ))
    .unwrap();

    // Seed 5,000 skills + 900 listings + FTS5 via rusqlite? ss-marketplace does not expose rusqlite in tests,
    // so exercise the public local_first APIs directly after seeding via sqlite3 CLI if available.
    let mut sql = String::with_capacity(512_000);
    sql.push_str("BEGIN;\n");
    for i in 0..5_000 {
        let key = format!("owner-{}/repo-{}/skill-{i:04}", i % 40, i % 20);
        let desc = if i % 4 == 0 {
            format!("Rust performance optimization skill number {i} for database indexing")
        } else {
            String::new()
        };
        let pub_name = format!("owner-{}", i % 40);
        let repo_name = format!("repo-{}", i % 20);
        let name = format!("skill-{i:04}");
        let installs = 10_000 - i;
        let now = "2026-12-25T00:00:00Z";
        sql.push_str(&format!(
            "INSERT OR REPLACE INTO marketplace_skill (skill_key, source, name, git_url, author, publisher_name, repo_name, description, installs, last_seen_remote_at, last_list_sync_at) VALUES ('{key}', '{pub_name}/{repo_name}', '{name}', 'https://github.com/{pub_name}/{repo_name}.git', '{pub_name}', '{pub_name}', '{repo_name}', '{desc}', {installs}, '{now}', '{now}');\n"
        ));
        sql.push_str(&format!(
            "INSERT INTO marketplace_skill_fts(rowid, skill_key, name, description, summary, publisher_name, repo_name) SELECT rowid, skill_key, name, description, '', publisher_name, repo_name FROM marketplace_skill WHERE skill_key = '{key}';\n"
        ));
        if i < 900 {
            let ltype = match i % 3 {
                0 => "leaderboard_all",
                1 => "leaderboard_trending",
                _ => "leaderboard_hot",
            };
            let rank = (i / 3) + 1;
            sql.push_str(&format!(
                "INSERT OR REPLACE INTO marketplace_listing (listing_type, skill_key, rank, updated_at) VALUES ('{ltype}', '{key}', {rank}, '{now}');\n"
            ));
        }
    }
    sql.push_str("INSERT OR REPLACE INTO marketplace_sync_state (scope, last_success_at, last_attempt_at, schema_version) VALUES ('leaderboard_all', '2026-12-25T00:00:00Z', '2026-12-25T00:00:00Z', 16);\n");
    sql.push_str("COMMIT;\n");

    let sql_file = dir.path().join("seed.sql");
    std::fs::write(&sql_file, sql).unwrap();
    let status = std::process::Command::new("sqlite3")
        .arg(&db_path)
        .arg(format!(".read {}", sql_file.display()))
        .status()
        .unwrap();
    assert!(status.success(), "sqlite3 seed failed");

    // Re-open runtime cleanly
    snapshot::initialize().unwrap();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // Benchmark 50 blank searches + 50 keyword FTS5 searches
    let t0 = Instant::now();
    for _ in 0..50 {
        let res = rt.block_on(snapshot::search_local("", Some(20))).unwrap();
        assert!(!res.data.is_empty());
    }
    let blank_elapsed = t0.elapsed();

    let t1 = Instant::now();
    for _ in 0..50 {
        let res = rt
            .block_on(snapshot::search_local("optimization", Some(20)))
            .unwrap();
        assert!(!res.data.is_empty());
    }
    let fts_elapsed = t1.elapsed();

    let t2 = Instant::now();
    for _ in 0..50 {
        let res = rt
            .block_on(snapshot::get_leaderboard_local("all-time"))
            .unwrap();
        assert!(!res.data.is_empty());
    }
    let board_elapsed = t2.elapsed();

    let t3 = Instant::now();
    for _ in 0..20 {
        let _ = snapshot::purge_stale_skills().unwrap();
    }
    let purge_elapsed = t3.elapsed();

    println!(
        "BENCH ss-marketplace::leaderboard_50x = {:.3} ms ({:.3} ms/call)",
        board_elapsed.as_secs_f64() * 1000.0,
        board_elapsed.as_secs_f64() * 1000.0 / 50.0
    );

    println!(
        "BENCH ss-marketplace::search_blank_50x = {:.3} ms ({:.3} ms/call)",
        blank_elapsed.as_secs_f64() * 1000.0,
        blank_elapsed.as_secs_f64() * 1000.0 / 50.0
    );
    println!(
        "BENCH ss-marketplace::search_fts_50x = {:.3} ms ({:.3} ms/call)",
        fts_elapsed.as_secs_f64() * 1000.0,
        fts_elapsed.as_secs_f64() * 1000.0 / 50.0
    );
    println!(
        "BENCH ss-marketplace::purge_stale_20x = {:.3} ms ({:.3} ms/call)",
        purge_elapsed.as_secs_f64() * 1000.0,
        purge_elapsed.as_secs_f64() * 1000.0 / 20.0
    );
}
