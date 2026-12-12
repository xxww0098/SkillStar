//! Process-wide storage isolation for native bridge tests.

use std::ffi::OsString;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use tempfile::TempDir;

/// The one environment lock of this crate's test binary. A test holds it for
/// as long as it changes the process environment, so environment writes never
/// overlap; tests that only read the environment do not take it.
static ENV_LOCK: Mutex<()> = Mutex::new(());

pub(crate) struct IsolatedDataDir {
    previous: Vec<(&'static str, Option<OsString>)>,
    temp: TempDir,
    _lock: MutexGuard<'static, ()>,
}

impl IsolatedDataDir {
    pub(crate) fn new() -> Self {
        Self::with_paths(&[
            ("SKILLSTAR_HUB_DIR", None),
            ("HOME", Some("home")),
            ("USERPROFILE", Some("home")),
            ("SKILLSTAR_TOOL_SYNC_HOME", Some("home")),
            ("SKILLSTAR_DATA_DIR", Some("data")),
        ])
    }

    /// Each value is a directory under the fixture root. None clears an inherited override.
    pub(crate) fn with_paths(paths: &[(&'static str, Option<&str>)]) -> Self {
        let lock = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut fixture = Self {
            previous: Vec::with_capacity(paths.len()),
            temp: tempfile::tempdir().expect("create bridge test directory"),
            _lock: lock,
        };
        for &(key, relative) in paths {
            let path = relative.map(|relative| fixture.root().join(relative));
            if let Some(dir) = &path {
                std::fs::create_dir_all(dir).expect("create fixture directory");
            }
            fixture.previous.push((key, std::env::var_os(key)));
            // SAFETY: bridge tests changing these roots hold ENV_LOCK until restoration.
            unsafe {
                match path {
                    Some(path) => std::env::set_var(key, path),
                    None => std::env::remove_var(key),
                }
            }
        }
        ss_skills::deployment::invalidate_profile_cache();
        fixture
    }

    pub(crate) fn root(&self) -> &Path {
        self.temp.path()
    }
}

impl Drop for IsolatedDataDir {
    fn drop(&mut self) {
        // Drop the pooled SQLite handles before removing the fixture on Windows.
        ss_marketplace::snapshot::configure_runtime(Default::default());
        for (key, value) in self.previous.drain(..).rev() {
            // SAFETY: _lock is released after Drop and the temporary directory.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
        ss_skills::deployment::invalidate_profile_cache();
    }
}

/// Put one account holding a live OAuth token in the isolated account store,
/// the way a finished login leaves it. Tests use it to prove a feature does
/// not borrow an account's credential.
pub(crate) fn store_oauth_account(id: &str, agent: &str) {
    let tokens = serde_json::json!({
        "access_token": "oauth-access-token-of-a-stored-account",
        "refresh_token": "oauth-refresh-token-of-a-stored-account",
        "token_type": "Bearer",
    });
    let account = ss_accounts::record::Account {
        id: id.to_owned(),
        agent: agent.to_owned(),
        display_name: "stored@example.test".to_owned(),
        email: Some("stored@example.test".to_owned()),
        plan: None,
        account_id: None,
        credential_kind: ss_accounts::CredentialKind::OAuth,
        tokens_encrypted: ss_accounts::crypto::encrypt(&tokens.to_string()),
        provider_state_encrypted: None,
        access_fingerprint: None,
        refresh_fingerprint: None,
        created_at: 1_000,
        last_used_at: None,
        requires_reauth: false,
        usage: None,
        auto_check_in: false,
        check_in: None,
    };
    ss_accounts::store::upsert(&account).expect("store the account");
}

#[test]
fn unwinding_restores_the_environment_and_removes_temporary_files() {
    const KEY: &str = "SKILLSTAR_BRIDGE_TEST_UNWIND";
    let original = std::env::var_os(KEY);
    let fixture = IsolatedDataDir::with_paths(&[(KEY, Some("temporary"))]);
    let root = fixture.root().to_owned();
    assert_eq!(std::env::var_os(KEY), Some(root.join("temporary").into()));
    let outcome = std::panic::catch_unwind(move || {
        let _fixture = fixture;
        panic!("simulate an interrupted test");
    });
    assert!(outcome.is_err());
    assert_eq!(std::env::var_os(KEY), original);
    assert!(!root.exists());
}

#[test]
fn default_layout_isolates_installed_skills_and_agent_files() {
    let fixture = IsolatedDataDir::new();
    let data = fixture.root().join("data");
    assert_eq!(ss_core::infra::paths::data_root(), data);
    assert_eq!(
        ss_core::infra::paths::agents_skills_root(),
        data.join("data/skills/installed")
    );
    assert_eq!(
        ss_core::infra::paths::tool_sync_home_override(),
        Some(fixture.root().join("home"))
    );
}
