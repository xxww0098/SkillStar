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
use ss_skills::deployment;
use ss_skills::install_baseline;
use ss_skills::installed_skill::{self, AgentLinkReader};
use ss_skills::library::{self, LibrarySkillEntry, SkillOrigin};
use ss_skills::local_identity;
use ss_skills::skill_lock::{self, SkillLock, SkillLockEntry, SourceType};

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

fn write_skill(dir: &Path, name: &str, body_bytes: usize) {
    fs::create_dir_all(dir).unwrap();
    let body = "Line of realistic skill documentation for performance benchmarking.\n"
        .repeat((body_bytes / 68).max(4));
    let skill_md = format!(
        "---\nname: {name}\ndescription: Benchmark skill {name} for measuring SkillStar latency\n---\n\n# {name}\n\n{body}"
    );
    fs::write(dir.join("SKILL.md"), skill_md).unwrap();
    fs::write(dir.join("helper.txt"), format!("helper for {name}\n")).unwrap();
}

fn seed_workspace(root: &Path, local_count: usize, remote_count: usize) -> Vec<String> {
    let installed = ss_core::infra::paths::agents_skills_root();
    fs::create_dir_all(&installed).unwrap();

    let mut lock = SkillLock::default();
    let mut names = Vec::with_capacity(local_count + remote_count);

    for i in 0..local_count {
        let name = format!("local-skill-{i:03}");
        let dir = installed.join(&name);
        write_skill(&dir, &name, 4_096);
        let _ = local_identity::ensure_local_identity(&dir).unwrap();
        names.push(name);
    }
    for i in 0..remote_count {
        let name = format!("remote-skill-{i:03}");
        let dir = installed.join(&name);
        write_skill(&dir, &name, 4_096);
        lock.skills.insert(
            name.clone(),
            SkillLockEntry {
                source: format!("bench/repo-{}", i % 8),
                source_type: SourceType::Github,
                source_url: format!("https://github.com/bench/repo-{}.git", i % 8),
                git_ref: Some("main".to_string()),
                skill_path: Some(format!("skills/{name}")),
                skill_folder_hash: Some(format!("{i:040x}")),
                installed_at: "2026-12-01T00:00:00Z".to_string(),
                updated_at: "2026-12-01T00:00:00Z".to_string(),
                extra: Default::default(),
            },
        );
        names.push(name);
    }
    skill_lock::mutate(|current| {
        *current = lock.clone();
        anyhow::Ok(())
    })
    .unwrap()
    .unwrap();

    library::mutate(|lib| {
        for (i, name) in names.iter().enumerate() {
            if i < local_count {
                lib.skills.insert(
                    name.clone(),
                    LibrarySkillEntry {
                        origin: SkillOrigin::Local,
                        installed_at: "2026-12-01T00:00:00Z".to_string(),
                        updated_at: "2026-12-01T00:00:00Z".to_string(),
                        ..Default::default()
                    },
                );
            } else {
                let r = i - local_count;
                lib.skills.insert(
                    name.clone(),
                    LibrarySkillEntry {
                        origin: SkillOrigin::Github,
                        source: Some(format!("bench/repo-{}", r % 8)),
                        source_url: Some(format!("https://github.com/bench/repo-{}.git", r % 8)),
                        git_ref: Some("main".to_string()),
                        folder_hash: Some(format!("{r:040x}")),
                        installed_at: "2026-12-01T00:00:00Z".to_string(),
                        updated_at: "2026-12-01T00:00:00Z".to_string(),
                        ..Default::default()
                    },
                );
            }
        }
        anyhow::Ok(())
    })
    .unwrap()
    .unwrap();

    // Enable 6 agents including shared ~/.agents/skills & secondary agents
    let enabled = [
        "claude-code",
        "codex",
        "cursor",
        "gemini-cli",
        "opencode",
        "antigravity",
    ];
    for id in enabled {
        let _ = agents::toggle_profile(id);
    }

    // Create a few valid symlinks in enabled agent dirs
    let profiles = agents::list_profiles();
    for profile in profiles.iter().filter(|p| p.enabled && p.has_global_skills()) {
        let target_dir = std::path::PathBuf::from(&profile.global_skills_dir);
        fs::create_dir_all(&target_dir).unwrap();
        for name in names.iter().take(15) {
            let link_path = target_dir.join(name);
            if !link_path.exists() {
                #[cfg(unix)]
                let _ = std::os::unix::fs::symlink(installed.join(name), &link_path);
            }
        }
    }

    // Seed a valid v1 subscriptions.json with 3 active subscriptions
    let subs_path = ss_core::infra::paths::channel_subscriptions_path();
    if let Some(parent) = subs_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let subs_json = serde_json::json!({
        "schemaVersion": 1,
        "subscriptions": []
    });
    fs::write(&subs_path, serde_json::to_string_pretty(&subs_json).unwrap()).unwrap();
    let _ = root;
    names
}

#[test]
#[ignore = "performance benchmark"]
fn bench_list_installed_skills_and_link_reader() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());
    let names = seed_workspace(dir.path(), 20, 60);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // Cold list_installed_skills
    installed_skill::invalidate_cache();
    let t0 = Instant::now();
    let skills = rt.block_on(installed_skill::list_installed_skills()).unwrap();
    let cold_elapsed = t0.elapsed();
    assert_eq!(skills.len(), 80);

    // Warm list_installed_skills x 20
    let t1 = Instant::now();
    for _ in 0..20 {
        let list = rt.block_on(installed_skill::list_installed_skills()).unwrap();
        assert_eq!(list.len(), 80);
    }
    let warm_elapsed = t1.elapsed();

    // AgentLinkReader across 80 skills x all profiles
    let profiles = agents::list_profiles();
    let t2 = Instant::now();
    let reader = AgentLinkReader::new(&profiles);
    let mut total_links = 0usize;
    for name in &names {
        total_links += reader.for_skill(name).len();
    }
    let reader_elapsed = t2.elapsed();

    println!(
        "BENCH ss-skills::list_installed_skills_cold_80 = {:.3} ms",
        cold_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-skills::list_installed_skills_warm_20x80 = {:.3} ms ({:.3} ms/call)",
        warm_elapsed.as_secs_f64() * 1000.0,
        warm_elapsed.as_secs_f64() * 1000.0 / 20.0
    );
    println!(
        "BENCH ss-skills::agent_link_reader_80xall = {:.3} ms (links={total_links})",
        reader_elapsed.as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_batch_link_and_unlink_all() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());
    let names = seed_workspace(dir.path(), 0, 40);
    let subset: Vec<String> = names.into_iter().take(40).collect();

    let t0 = Instant::now();
    let _ = deployment::batch_link_skills_to_agent_with_report(&subset, "claude-code").unwrap();
    let link_elapsed = t0.elapsed();

    let t1 = Instant::now();
    let removed = deployment::unlink_all_skills_from_agent("claude-code").unwrap();
    let unlink_elapsed = t1.elapsed();

    // Antigravity mirror case
    let _ = deployment::batch_link_skills_to_agent_with_report(&subset, "antigravity").unwrap();
    let t2 = Instant::now();
    let removed_ag = deployment::unlink_all_skills_from_agent("antigravity").unwrap();
    let unlink_ag_elapsed = t2.elapsed();

    println!(
        "BENCH ss-skills::batch_link_40 = {:.3} ms",
        link_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-skills::unlink_all_40_claude = {:.3} ms (removed={removed})",
        unlink_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-skills::unlink_all_40_antigravity = {:.3} ms (removed={removed_ag})",
        unlink_ag_elapsed.as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_install_baseline_hash() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());
    let installed = ss_core::infra::paths::agents_skills_root();
    let mut names = Vec::with_capacity(20);
    for i in 0..20 {
        let name = format!("hash-skill-{i:02}");
        write_skill(&installed.join(&name), &name, 200_000);
        names.push(name);
    }

    library::mutate(|lib| {
        for name in &names {
            lib.skills.insert(
                name.clone(),
                LibrarySkillEntry {
                    origin: SkillOrigin::Github,
                    baseline_hash: Some("0".repeat(64)),
                    installed_at: "2026-12-01T00:00:00Z".to_string(),
                    updated_at: "2026-12-01T00:00:00Z".to_string(),
                    ..Default::default()
                },
            );
        }
    })
    .unwrap();

    let t0 = Instant::now();
    let mut hashes = 0usize;
    for name in &names {
        let _ = install_baseline::local_content(name);
        hashes += 1;
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-skills::install_baseline_hash_20x200kb = {:.3} ms (ok={hashes})",
        elapsed.as_secs_f64() * 1000.0
    );
}
