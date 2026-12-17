//! RealProjectsBridge 的回环：真 ss-skills 项目域 + 自建临时沙盒。
//!
//! 不能用 `ss_skills::test_sandbox`：它只在 `cfg(test)` / `test-support` feature
//! 下编出来，集成测试看不到。这里按它的做法自建临时 HOME / DATA / HUB。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use ss_gui_kit::pages::projects::model::{CopyStateTag, DeployMode};
use ss_gui_kit::pages::projects::real_bridge::real_bridge;

static ENV_LOCK: Mutex<()> = Mutex::new(());
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct IsolatedEnv {
    root: PathBuf,
    previous: Vec<(&'static str, Option<OsString>)>,
}

impl IsolatedEnv {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ss-gui-kit-projects-bridge-{}-{id}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::create_dir_all(root.join("hub")).unwrap();

        let overrides: Vec<(&'static str, Option<PathBuf>)> = vec![
            ("HOME", Some(root.join("home"))),
            ("USERPROFILE", Some(root.join("home"))),
            ("SKILLSTAR_DATA_DIR", Some(root.join("data"))),
            ("SKILLSTAR_HUB_DIR", Some(root.join("hub"))),
            ("SKILLSTAR_TOOL_SYNC_HOME", Some(root.join("tool-home"))),
            ("XDG_STATE_HOME", None),
            ("XDG_CONFIG_HOME", Some(root.join("home").join(".config"))),
            ("CLAUDE_CONFIG_DIR", None),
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
        // SAFETY: integration test; ENV_LOCK is held for the whole IsolatedEnv lifetime.
        unsafe {
            for (key, value) in &overrides {
                match value {
                    Some(path) => std::env::set_var(key, path),
                    None => std::env::remove_var(key),
                }
            }
        }
        reset_caches();
        Self { root, previous }
    }

    fn root(&self) -> &Path {
        &self.root
    }
}

impl Drop for IsolatedEnv {
    fn drop(&mut self) {
        // SAFETY: integration test; ENV_LOCK is still held by the caller.
        unsafe {
            for (key, previous) in &self.previous {
                match previous {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
        reset_caches();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn isolated() -> (MutexGuard<'static, ()>, IsolatedEnv) {
    let guard = ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    (guard, IsolatedEnv::new())
}

fn reset_caches() {
    ss_skills::deployment::invalidate_profile_cache();
    ss_skills::installed_skill::invalidate_cache();
    ss_skills::update_state::reset_for_test();
}

fn enable_agent(id: &str) {
    if !ss_skills::agents::list_profiles()
        .iter()
        .any(|profile| profile.id == id && profile.enabled)
    {
        ss_skills::agents::toggle_profile(id).unwrap();
    }
    reset_caches();
}

#[test]
fn real_projects_bridge_round_trips_save_copy_status_retry_and_forget() {
    let (_guard, env) = isolated();
    enable_agent("codex");

    let hub = ss_core::infra::paths::hub_skills_dir().join("demo");
    std::fs::create_dir_all(&hub).unwrap();
    std::fs::write(hub.join("SKILL.md"), "description: v1").unwrap();

    let root = env.root().join("alpha");
    std::fs::create_dir_all(&root).unwrap();
    let root_str = root.to_str().unwrap().to_string();

    let bridge = real_bridge();
    let agents = BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]);
    let modes = BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]);
    let saved = bridge.save_and_sync(&root_str, &agents, &modes).unwrap();
    assert_eq!(saved.count, 1, "one skill deployed once");

    let registry = bridge.registry().unwrap();
    assert_eq!(registry.projects.len(), 1);
    assert!(!registry.profiles.is_empty(), "builtin roster is present");
    let name = registry.projects[0].name.clone();

    let list = bridge.skills_list(&name).unwrap();
    assert_eq!(list.agents.get("codex"), Some(&vec!["demo".to_string()]));
    assert_eq!(
        list.deploy_modes.get(".agents/skills"),
        Some(&DeployMode::Copy)
    );

    let status = bridge.copy_status(&name).unwrap();
    assert_eq!(status.project.path, root_str);
    assert_eq!(status.copies.len(), 1);
    assert_eq!(status.copies[0].state, CopyStateTag::Current);

    // 改 hub 内容 → stale；retry 把它刷回 current。
    std::fs::write(hub.join("SKILL.md"), "description: v2").unwrap();
    assert_eq!(
        bridge.copy_status(&name).unwrap().copies[0].state,
        CopyStateTag::Stale
    );
    let retried = bridge.retry_copies(&name).unwrap();
    assert_eq!(retried[0].state, CopyStateTag::Current);
    let copy_file = root.join(".agents/skills/demo/SKILL.md");
    assert_eq!(
        std::fs::read_to_string(&copy_file).unwrap(),
        "description: v2"
    );

    // forget_copy 只清记录不动文件。
    bridge.forget_copy(&name, ".agents/skills", "demo").unwrap();
    assert!(bridge.copy_status(&name).unwrap().copies.is_empty());
    assert!(copy_file.exists(), "forget keeps the project file");

    // 改路径后注册表跟着走；remove 只摘登记不动目录。
    let moved = env.root().join("alpha-moved");
    std::fs::rename(&root, &moved).unwrap();
    bridge.update_path(&name, moved.to_str().unwrap()).unwrap();
    assert_eq!(
        bridge.copy_status(&name).unwrap().project.path,
        moved.to_str().unwrap()
    );
    bridge.remove(&name).unwrap();
    assert!(bridge.registry().unwrap().projects.is_empty());
    assert!(moved.exists(), "remove keeps the project directory");
}

#[test]
fn real_projects_bridge_optional_plan_methods_report_absence_and_reject_unknown() {
    let (_guard, env) = isolated();
    let root = env.root().join("plain");
    std::fs::create_dir_all(&root).unwrap();
    let bridge = real_bridge();
    assert!(
        bridge
            .pending_project_skill_plan(root.to_str().unwrap())
            .is_none()
    );
    let approval = bridge
        .approve_project_skill_plan("missing-plan", "sha256:bad")
        .expect("the optional method is implemented");
    assert!(approval.is_err(), "unknown plan must be rejected");
}

#[test]
fn real_projects_bridge_registry_starts_empty_and_registers_a_project() {
    let (_guard, env) = isolated();
    let root = env.root().join("fresh");
    std::fs::create_dir_all(&root).unwrap();
    let bridge = real_bridge();
    assert!(bridge.registry().unwrap().projects.is_empty());
    let entry = bridge.register(root.to_str().unwrap()).unwrap();
    assert_eq!(entry.path, root.to_str().unwrap());
    assert_eq!(bridge.registry().unwrap().projects.len(), 1);
}
