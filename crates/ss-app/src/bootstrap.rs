//! Startup shared by the CLI and the desktop shell.
//!
//! skillstar mcp serve must not call this. Marketplace snapshot init opens
//! SQLite and is not part of the stdio handshake.

use std::path::PathBuf;

use ss_marketplace::snapshot::{self, InstalledSkillsFuture};

/// Migrations, one-time legacy cleanup, and marketplace snapshot wiring.
/// Failures in snapshot init are logged; they must not block CLI or GUI startup.
pub fn prepare_process() {
    ss_core::infra::migration::migrate_legacy_paths();
    ss_skills::storage_migration::migrate_local_skills();
    ss_skills::storage_migration::migrate_installed_skills();
    ss_skills::storage_migration::migrate_v3_local_to_installed();
    ss_skills::legacy_cleanup::run_once();
    // Repair, not a read: Skill listing no longer writes links on every call.
    ss_skills::local_skill::reconcile_hub_symlinks();
    if let Err(err) = init_marketplace_snapshot() {
        tracing::error!(target: "marketplace_snapshot", "init failed: {err}");
    }
}

/// Configure the production data sources and initialize the snapshot for the current roots.
pub fn init_marketplace_snapshot() -> anyhow::Result<()> {
    init_marketplace_at(
        ss_core::infra::paths::marketplace_db_path(),
        ss_core::infra::paths::data_root(),
    )
}

fn init_marketplace_at(db_path: PathBuf, data_root: PathBuf) -> anyhow::Result<()> {
    snapshot::initialize_runtime(snapshot::SnapshotRuntimeConfig::new(
        db_path,
        data_root,
        ss_skills::installed_skill::installed_snapshot_markers,
        || -> InstalledSkillsFuture {
            Box::pin(ss_skills::installed_skill::list_installed_skills())
        },
    ))
}

pub async fn refresh_marketplace_startup() -> anyhow::Result<()> {
    tokio::task::spawn_blocking(init_marketplace_snapshot).await??;
    snapshot::refresh_startup_scopes_if_needed().await
}

/// Background work that exists only while the GUI process is alive.
///
/// `product_version` is the binary's product version (the repo-root
/// `Cargo.toml` `[package]` version) — the value the release check compares
/// against GitHub Releases.
pub fn spawn_gui_background(handle: &tokio::runtime::Handle, product_version: &'static str) {
    handle.spawn_blocking(ss_core::translation::warm_cache);
    handle.spawn(async {
        if let Err(err) = refresh_marketplace_startup().await {
            tracing::error!(target: "marketplace_snapshot", "startup refresh failed: {err}");
        }
    });
    // The MCP router serves only while the preference says so; an agent's
    // routed entries stop answering when the app quits, which is why the shell
    // stays resident after its window closes (D-115).
    crate::mcp_router::spawn(handle);
    crate::channel_wake::spawn(handle);
    crate::skill_wake::spawn(handle);
    crate::release_check_wake::spawn(handle, product_version);
    crate::checkin_wake::spawn(handle);
    crate::token_keeper_wake::spawn(handle);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ReleaseSnapshot;

    impl Drop for ReleaseSnapshot {
        fn drop(&mut self) {
            snapshot::configure_runtime(Default::default());
        }
    }

    #[test]
    fn runtime_config_wires_marketplace_paths() {
        // Flips the process-wide SKILLSTAR_DATA_DIR: serialize with the other
        // tests that do, or the two sides of each assertion can land on
        // different sandboxes (2026-11-24).
        let _env_lock = futures::executor::block_on(crate::test_support::ENV_LOCK.lock());
        let temp = tempfile::tempdir().unwrap();
        let _release_snapshot = ReleaseSnapshot;
        let prev = std::env::var_os("SKILLSTAR_DATA_DIR");
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
        }

        let result = init_marketplace_snapshot();
        let database = ss_core::infra::paths::marketplace_db_path();

        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            match prev {
                Some(value) => std::env::set_var("SKILLSTAR_DATA_DIR", value),
                None => std::env::remove_var("SKILLSTAR_DATA_DIR"),
            }
        }
        result.expect("initialize the isolated marketplace");
        assert!(database.starts_with(temp.path()) && database.is_file());
    }

    #[test]
    fn concurrent_init_and_retry_after_switching_roots() {
        let _lock = futures::executor::block_on(crate::test_support::ENV_LOCK.lock());
        let temp = tempfile::tempdir().unwrap();
        let _release_snapshot = ReleaseSnapshot;
        let first = temp.path().join("first");
        let second = temp.path().join("blocked");
        let open = |root: &std::path::Path| {
            init_marketplace_at(root.join("marketplace.db"), root.to_owned())
        };
        std::thread::scope(|scope| {
            let a = scope.spawn(|| open(&first));
            let b = scope.spawn(|| open(&first));
            a.join().unwrap().unwrap();
            b.join().unwrap().unwrap();
        });
        std::fs::write(&second, "not a directory").unwrap();
        assert!(open(&second).is_err());
        open(&first).unwrap();
        snapshot::initialize().expect("reads use the restored first root");
        std::fs::remove_file(&second).unwrap();
        open(&second).unwrap();
        assert!(second.join("marketplace.db").is_file());
    }
}
