#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "performance benchmark harness"
)]

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use ss_accounts::record::Account;
use ss_accounts::store;
use ss_accounts::{PoolSource, scan_pool};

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

fn make_account(i: usize) -> Account {
    let tokens_json = serde_json::json!({
        "accessToken": format!("access-token-bench-{i:05}"),
        "refreshToken": format!("refresh-token-bench-{i:05}"),
        "expiresAt": chrono::Utc::now().timestamp() + 86_400 * 30
    })
    .to_string();
    let enc = ss_accounts::crypto::encrypt(&tokens_json);
    Account {
        id: format!("acct-{i:05}"),
        agent: "codex".to_string(),
        display_name: format!("user-{i:05}@example.com"),
        email: Some(format!("user-{i:05}@example.com")),
        plan: Some("pro".to_string()),
        account_id: Some(format!("uid-{i:05}")),
        credential_kind: ss_accounts::CredentialKind::OAuth,
        tokens_encrypted: enc,
        provider_state_encrypted: None,
        access_fingerprint: Some(format!("afp-{i:05}")),
        refresh_fingerprint: Some(format!("rfp-{i:05}")),
        created_at: 1_700_000_000 + i as i64,
        last_used_at: None,
        requires_reauth: false,
        usage: None,
        auto_check_in: false,
        check_in: None,
    }
}

#[test]
#[ignore = "performance benchmark"]
fn bench_account_store_upsert_and_remove() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    // Pre-seed 50 accounts
    for i in 0..50 {
        store::upsert(&make_account(i)).unwrap();
    }

    let t0 = Instant::now();
    for i in 50..100 {
        let _ = store::upsert_replacing_identity(make_account(i)).unwrap();
    }
    let upsert_elapsed = t0.elapsed();

    let t1 = Instant::now();
    for i in 50..100 {
        store::remove(&format!("acct-{i:05}")).unwrap();
    }
    let remove_elapsed = t1.elapsed();

    println!(
        "BENCH ss-accounts::store_upsert_50_on_50 = {:.3} ms ({:.3} ms/op)",
        upsert_elapsed.as_secs_f64() * 1000.0,
        upsert_elapsed.as_secs_f64() * 1000.0 / 50.0
    );
    println!(
        "BENCH ss-accounts::store_remove_50_on_100 = {:.3} ms ({:.3} ms/op)",
        remove_elapsed.as_secs_f64() * 1000.0,
        remove_elapsed.as_secs_f64() * 1000.0 / 50.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_token_keeper_idle_tick() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    for i in 0..100 {
        store::upsert(&make_account(i)).unwrap();
    }

    let t0 = Instant::now();
    for _ in 0..10 {
        let outcome = ss_accounts::run_due_token_refreshes().unwrap();
        assert_eq!(outcome.attempted, 0);
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-accounts::token_keeper_idle_10x100 = {:.3} ms ({:.3} ms/tick)",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 10.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_pool_scan() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    for i in 0..50 {
        store::upsert(&make_account(i)).unwrap();
    }

    let auth_dir = dir.path().join("cli_proxy_auth");
    fs::create_dir_all(&auth_dir).unwrap();
    for i in 0..100 {
        let payload = serde_json::json!({
            "type": "codex",
            "email": format!("pool-{i:04}@example.com"),
            "account_id": format!("puid-{i:04}"),
            "access_token": format!("pat-{i:04}"),
            "refresh_token": format!("prt-{i:04}"),
            "expired": "2027-12-01T00:00:00Z"
        });
        fs::write(
            auth_dir.join(format!("codex-{i:04}.json")),
            serde_json::to_string(&payload).unwrap(),
        )
        .unwrap();
    }

    let t0 = Instant::now();
    let scan = scan_pool(PoolSource::CliProxyApi, auth_dir.to_string_lossy().as_ref()).unwrap();
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-accounts::pool_scan_100 = {:.3} ms (candidates={})",
        elapsed.as_secs_f64() * 1000.0,
        scan.candidates.len()
    );
}
