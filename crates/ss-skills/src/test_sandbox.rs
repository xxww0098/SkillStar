//! One env sandbox for tests that touch Skill storage.
//!
//! Every variable that can route a write into the developer's real home is set
//! (or cleared) together and restored on drop, while holding the crate-wide
//! env lock so env-mutating tests stay serialized.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct Sandbox {
    previous: Vec<(&'static str, Option<OsString>)>,
    temp: tempfile::TempDir,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Sandbox {
    /// Data and hub roots re-rooted under a temp dir (the usual dev/test layout).
    #[expect(clippy::new_without_default, reason = "a sandbox re-roots the process's data directories and environment; it is entered on purpose, never made as a default value")]
    pub fn new() -> Self {
        Self::build(true)
    }

    /// Production layout: only `HOME`/`USERPROFILE` point at a temp dir and the
    /// data/hub overrides are cleared, so the canonical root is the real-shape
    /// `$HOME/.skillstar/data/skills/installed`.
    pub fn production() -> Self {
        Self::build(false)
    }

    fn build(isolated_roots: bool) -> Self {
        let guard = crate::lock_test_env();
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let roots = |path: &str| isolated_roots.then(|| temp.path().join(path));
        let overrides: Vec<(&'static str, Option<PathBuf>)> = vec![
            ("HOME", Some(home.clone())),
            ("USERPROFILE", Some(home.clone())),
            ("SKILLSTAR_DATA_DIR", roots("data")),
            ("SKILLSTAR_HUB_DIR", roots("hub")),
            (
                "SKILLSTAR_TOOL_SYNC_HOME",
                Some(temp.path().join("tool-home")),
            ),
            ("XDG_STATE_HOME", None),
            ("XDG_CONFIG_HOME", Some(home.join(".config"))),
            ("CLAUDE_CONFIG_DIR", None),
            // Other Agent homes that would otherwise point a sweep or deploy
            // at the developer's real directories.
            ("APPDATA", None),
            ("AUTOHAND_HOME", None),
            ("DSH_HOME", None),
            ("GROK_HOME", None),
            ("HERMES_HOME", None),
            ("REASONIX_HOME", None),
            ("VIBE_HOME", None),
        ];
        let previous = overrides
            .iter()
            .map(|(key, _)| (*key, std::env::var_os(key)))
            .collect();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            for (key, value) in &overrides {
                match value {
                    Some(path) => std::env::set_var(key, path),
                    None => std::env::remove_var(key),
                }
            }
        }
        reset_caches();
        Self {
            previous,
            temp,
            _guard: guard,
        }
    }

    pub fn home(&self) -> PathBuf {
        self.temp.path().join("home")
    }

    pub fn root(&self) -> &Path {
        self.temp.path()
    }

    /// Enable an Agent profile the way the Settings switch does.
    pub fn enable_agent(&self, id: &str) {
        if !crate::agents::list_profiles()
            .iter()
            .any(|profile| profile.id == id && profile.enabled)
        {
            crate::agents::toggle_profile(id).unwrap();
        }
        reset_caches();
    }
}

fn reset_caches() {
    crate::deployment::invalidate_profile_cache();
    crate::installed_skill::invalidate_cache();
    crate::update_state::reset_for_test();
}

/// Set a file's or a directory's modification time to ten seconds past the
/// epoch — long before every age threshold the sweeps use.
///
/// `File::open` followed by `set_times` only works on unix: Windows opens
/// without `FILE_FLAG_BACKUP_SEMANTICS`, so it cannot open a directory at all,
/// and a read-only handle lacks `FILE_WRITE_ATTRIBUTES` for any target.
pub fn backdate(path: &Path) {
    let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10);
    let times = std::fs::FileTimes::new().set_modified(when);
    #[cfg(windows)]
    let file = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        std::fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    };
    #[cfg(not(windows))]
    let file = std::fs::File::open(path);
    file.unwrap().set_times(times).unwrap();
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        reset_caches();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            for (key, previous) in self.previous.drain(..).rev() {
                match previous {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}
