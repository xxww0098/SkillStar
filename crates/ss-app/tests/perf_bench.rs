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

use ss_skills::agents;
use ss_skills::library::{self, LibrarySkillEntry, SkillOrigin};
use ss_skills::projects;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    prev_data: Option<std::ffi::OsString>,
    prev_hub: Option<std::ffi::OsString>,
    prev_home: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn new(root: &Path) -> Self {
        let prev_data = std::env::var_os("SKILLSTAR_DATA_DIR");
        let prev_hub = std::env::var_os("SKILLSTAR_HUB_DIR");
        let prev_home = std::env::var_os("SKILLSTAR_TOOL_SYNC_HOME");
        // SAFETY: serialized by ENV_LOCK across tests in this binary.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", root.join("data"));
            std::env::set_var("SKILLSTAR_HUB_DIR", root.join("hub"));
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", root.join("home"));
        }
        Self {
            prev_data,
            prev_hub,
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
            match self.prev_hub.take() {
                Some(v) => std::env::set_var("SKILLSTAR_HUB_DIR", v),
                None => std::env::remove_var("SKILLSTAR_HUB_DIR"),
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
fn bench_prepare_process_steady_state() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let installed = ss_core::infra::paths::agents_skills_root();
    fs::create_dir_all(&installed).unwrap();

    // 60 installed skills
    library::mutate(|lib| {
        for i in 0..60 {
            let name = format!("skill-{i:03}");
            let sdir = installed.join(&name);
            fs::create_dir_all(&sdir).unwrap();
            fs::write(
                sdir.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: Skill {i}\n---\nBody\n"),
            )
            .unwrap();
            lib.skills.insert(
                name,
                LibrarySkillEntry {
                    origin: SkillOrigin::Github,
                    source: Some("bench/repo".to_string()),
                    source_url: Some("https://github.com/bench/repo.git".to_string()),
                    installed_at: "2026-12-01T00:00:00Z".to_string(),
                    updated_at: "2026-12-01T00:00:00Z".to_string(),
                    ..Default::default()
                },
            );
        }
        anyhow::Ok(())
    })
    .unwrap()
    .unwrap();

    // 6 enabled agents with links
    for id in ["claude-code", "codex", "cursor", "gemini-cli", "opencode", "antigravity"] {
        let _ = agents::toggle_profile(id);
    }

    // 10 registered projects
    for p in 0..10 {
        let pdir = dir.path().join("projects").join(format!("proj-{p:02}"));
        fs::create_dir_all(&pdir).unwrap();
        let _ = projects::register_project(pdir.to_string_lossy().as_ref());
    }

    // Warm first run (creates markers, migrates layout)
    ss_app::bootstrap::prepare_process();

    // Measure 10 steady-state prepare_process() invocations
    let t0 = Instant::now();
    for _ in 0..10 {
        ss_app::bootstrap::prepare_process();
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-app::prepare_process_10x = {:.3} ms ({:.3} ms/call)",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 10.0
    );
}
