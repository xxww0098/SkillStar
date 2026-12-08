use crate::snapshot::{InstalledSkillsFuture, SnapshotRuntimeConfig, configure_runtime};
use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;
use std::sync::MutexGuard;

mod part1;
mod part2;
mod part3;
mod part4;
mod part5;
mod part6;
mod part8;
mod part9;

pub(super) struct SnapshotSandbox {
    temp: tempfile::TempDir,
    previous_data_dir: Option<std::ffi::OsString>,
    _lock: MutexGuard<'static, ()>,
}

impl SnapshotSandbox {
    pub(super) fn new() -> Self {
        let lock = crate::test_env_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let temp = tempfile::tempdir().expect("create temp dir");
        configure_runtime(SnapshotRuntimeConfig::new(
            temp.path().join("marketplace.db"),
            temp.path().to_owned(),
            HashSet::new,
            || -> InstalledSkillsFuture { Box::pin(async { Ok(Vec::new()) }) },
        ));
        Self {
            temp,
            previous_data_dir: std::env::var_os("SKILLSTAR_DATA_DIR"),
            _lock: lock,
        }
    }

    pub(super) fn path(&self) -> &Path {
        self.temp.path()
    }
}

impl Drop for SnapshotSandbox {
    fn drop(&mut self) {
        // Release SQLite's Windows file handles before TempDir removes the directory.
        configure_runtime(Default::default());
        // The proxy test temporarily points the process configuration at this fixture.
        if std::env::var_os("SKILLSTAR_DATA_DIR") != self.previous_data_dir {
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            unsafe {
                match &self.previous_data_dir {
                    Some(value) => std::env::set_var("SKILLSTAR_DATA_DIR", value),
                    None => std::env::remove_var("SKILLSTAR_DATA_DIR"),
                }
            }
        }
    }
}

pub(crate) fn with_temp_data_root<F: FnOnce(&Path)>(f: F) {
    f(SnapshotSandbox::new().path());
}

#[test]
fn failed_migration_keeps_legacy_data_and_retries_before_publishing_the_pool() {
    let sandbox = SnapshotSandbox::new();
    let root = sandbox.path().to_owned();
    let legacy = super::legacy_cache_path(&root);
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::fs::write(&legacy, "old cache").unwrap();
    let raw = open_raw_conn(&root.join("marketplace.db"));
    raw.execute_batch("CREATE TABLE marketplace_skill (broken TEXT)").unwrap();
    assert!(super::initialize().is_err());
    assert!(legacy.is_file());
    raw.execute_batch("DROP TABLE marketplace_skill").unwrap();
    drop(raw);
    super::initialize().unwrap();
    assert!(!legacy.exists());

    std::fs::write(&legacy, "created after initialization").unwrap();
    super::initialize().unwrap();
    assert!(legacy.is_file());
    drop(sandbox);
    assert!(!root.exists());
}

pub(crate) fn open_raw_conn(path: &Path) -> Connection {
    Connection::open(path).expect("open raw sqlite")
}
