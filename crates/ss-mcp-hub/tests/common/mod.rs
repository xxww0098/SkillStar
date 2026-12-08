//! Shared by the `ss-mcp-hub` integration tests: a home directory and a data
//! directory of their own, so nothing a test writes reaches the real ones.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

use ss_mcp_hub::McpServer;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use tempfile::TempDir;

/// The one environment lock of this crate's test binary. A test holds it for
/// as long as it changes the process environment, so environment writes never
/// overlap; tests that only read the environment do not take it.
static TEST_ENV_LOCK: Mutex<()> = Mutex::new(());

pub struct SandboxEnv {
    _lock: std::sync::MutexGuard<'static, ()>,
    // Only has to outlive the test: dropping it would delete the directory under the library.
    _data_dir: TempDir,
    home_dir: TempDir,
}

impl SandboxEnv {
    /// Point `SKILLSTAR_DATA_DIR` and `SKILLSTAR_TOOL_SYNC_HOME` at fresh temporary directories.
    pub fn enter() -> Self {
        let lock = TEST_ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let data_dir = TempDir::new().unwrap();
        let home_dir = TempDir::new().unwrap();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", data_dir.path());
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", home_dir.path());
        }
        Self {
            _lock: lock,
            _data_dir: data_dir,
            home_dir,
        }
    }

    /// The home directory every agent config resolves under.
    pub fn home(&self) -> &Path {
        self.home_dir.path()
    }
}

impl Drop for SandboxEnv {
    fn drop(&mut self) {
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::remove_var("SKILLSTAR_DATA_DIR");
            std::env::remove_var("SKILLSTAR_TOOL_SYNC_HOME");
        }
    }
}

/// A stdio server with one env reference and one literal, bound to `agents`.
pub fn stdio_server(name: &str, agents: &[&str]) -> McpServer {
    let mut env = BTreeMap::new();
    env.insert("MY_API_TOKEN".into(), "${MY_API_TOKEN}".into());
    env.insert("LOG_LEVEL".into(), "info".into());
    McpServer {
        name: name.into(),
        transport: ss_mcp_hub::Transport::Stdio,
        command: "npx".into(),
        args: vec!["-y".into(), "@modelcontextprotocol/server-memory".into()],
        env,
        agents: agents.iter().map(|s| (*s).into()).collect(),
        ..Default::default()
    }
}

/// A file that went in with a BOM and CRLF line endings comes out with both, and no stray LF.
pub fn assert_preserved_encoding(disk_raw: &[u8]) {
    assert!(disk_raw.starts_with(b"\xEF\xBB\xBF"), "BOM preserved");
    let disk_str = String::from_utf8_lossy(&disk_raw[3..]);
    assert!(disk_str.contains("\r\n"), "CRLF preserved");
    assert!(!disk_str.replace("\r\n", "").contains('\n'), "no stray LF");
}
