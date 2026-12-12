//! One env sandbox for tests that touch account storage or a client's
//! credential file.
//!
//! Every variable that can route a write into the developer's real home is
//! pointed at a temp directory (and restored on drop), while the process-wide
//! lock keeps env-mutating tests serialised. Nothing in this suite can write a
//! real ~/.skillstar, ~/.codex, ~/.claude or Cursor database.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Serialises every test that mutates the process environment.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A temp root plus a sanitised environment, held for one test.
pub(crate) struct Sandbox {
    previous: Vec<(&'static str, Option<OsString>)>,
    temp: tempfile::TempDir,
    _env: std::sync::MutexGuard<'static, ()>,
}

impl Sandbox {
    /// Point the data root and every tool-config path at a temp directory.
    pub(crate) fn new() -> Self {
        let env = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().expect("temp dir for a test sandbox");
        let home = temp.path().join("home");
        let tool_home = temp.path().join("tool-home");
        std::fs::create_dir_all(&home).expect("sandbox home");
        std::fs::create_dir_all(&tool_home).expect("sandbox tool home");
        let overrides: Vec<(&'static str, Option<PathBuf>)> = vec![
            ("HOME", Some(home.clone())),
            ("USERPROFILE", Some(home)),
            ("SKILLSTAR_DATA_DIR", Some(temp.path().join("data"))),
            ("SKILLSTAR_TOOL_SYNC_HOME", Some(tool_home)),
            ("CODEX_HOME", None),
            ("CLAUDE_CONFIG_DIR", None),
            ("GROK_HOME", None),
            // Qoder CN CLI 的配置目录覆盖：测试永远落在沙箱里。
            ("QODERCN_CONFIG_DIR", None),
            ("QODERCN_CLI_HOME", None),
            ("QODERCN_CONFIG_DIR_NAME", None),
            ("SKILLSTAR_XAI_CLIENT_ID", None),
            // Claude Code 浏览器登录借用的 CLI：指向一个不存在的文件，测试就永远不会
            // 拉起开发机上真装着的 claude（清掉它反而会让登录腿去 PATH 上找真的）。
            ("SKILLSTAR_CLAUDE_CLI", Some(temp.path().join("no-claude"))),
            ("XDG_CONFIG_HOME", None),
            ("XDG_DATA_HOME", None),
            ("APPDATA", None),
            // OpenCode 的凭据库覆盖：测试永远落在沙箱里，不读开发机的真库。
            ("OPENCODE_DB", None),
            // DeepSeek Harness 的主目录覆盖：同上，测试不写开发机真实的 ~/.dsh。
            ("DSH_HOME", None),
            // Antigravity 的 OAuth client 与端点覆盖：测试永远用内置值。
            ("SKILLSTAR_ANTIGRAVITY_CLIENT_ID", None),
            ("SKILLSTAR_ANTIGRAVITY_CLIENT_SECRET", None),
            ("SKILLSTAR_ANTIGRAVITY_CLOUD_CODE_URL", None),
            ("ZCODE_CREDENTIAL_SECRET", None),
            ("ZCODE_CREDENTIAL_SECRET_FILE", None),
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
        Self {
            previous,
            temp,
            _env: env,
        }
    }

    /// The temp directory everything is rooted under.
    pub(crate) fn root(&self) -> &Path {
        self.temp.path()
    }

    /// A path inside the tool-config sandbox root
    /// (SKILLSTAR_TOOL_SYNC_HOME), creating nothing.
    pub(crate) fn tool_path(&self, parts: &[&str]) -> PathBuf {
        parts
            .iter()
            .fold(self.temp.path().join("tool-home"), |path, part| {
                path.join(part)
            })
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            for (key, value) in &self.previous {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

/// A token shaped like a provider's own: header.payload.signature, payload
/// unsigned. Only the claims are read, and only for identity hints.
pub(crate) fn jwt_with_claims(claims: serde_json::Value) -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let header = URL_SAFE_NO_PAD.encode(b"{\"alg\":\"none\"}");
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).expect("claims json"));
    format!("{header}.{payload}.signature")
}

/// Write a row's name straight into its record and its index entry, past the
/// store: the way a row an earlier build left behind reads on disk. The row
/// must already be stored.
pub(crate) fn set_disk_display_name(id: &str, name: &str) {
    fn rewrite(path: &Path, patch: impl FnOnce(&mut serde_json::Value)) {
        let mut document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|error| panic!(
                "{}: {error}",
                path.display()
            )))
            .unwrap_or_else(|error| panic!("{}: not JSON: {error}", path.display()));
        patch(&mut document);
        std::fs::write(
            path,
            serde_json::to_vec_pretty(&document).expect("pretty json"),
        )
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }

    rewrite(&crate::store::record_path(id), |record| {
        record["displayName"] = serde_json::json!(name);
    });
    rewrite(&crate::store::index_path(), |entries| {
        let entry = entries
            .as_array_mut()
            .expect("the index is a list")
            .iter_mut()
            .find(|entry| entry["id"] == serde_json::json!(id))
            .unwrap_or_else(|| panic!("no index entry for {id}"));
        entry["displayName"] = serde_json::json!(name);
    });
}

impl Sandbox {
    /// Write a file inside the sandbox root, creating its directories.
    pub(crate) fn write_file(&self, path: &Path, body: impl AsRef<[u8]>) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("sandbox dir");
        }
        std::fs::write(path, body).expect("sandbox file");
    }
}
