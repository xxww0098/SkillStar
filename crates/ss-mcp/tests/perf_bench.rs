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

use chrono::{Duration, Utc};
use ss_mcp::plan::{self, PlanAction, PlanDraft, PlanSkill};
use ss_mcp::ranker::{RankedCandidate, SkillReranker};
use ss_mcp::recommend::{RecommendRequest, Selection, recommend_project_skills};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct IdentityReranker;
impl SkillReranker for IdentityReranker {
    fn rerank(&self, _query: &str, candidates: Vec<RankedCandidate>) -> Vec<RankedCandidate> {
        candidates
    }
}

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
fn bench_recommend_project_skills() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let project = dir.path().join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();

    let installed = ss_core::infra::paths::agents_skills_root();
    fs::create_dir_all(&installed).unwrap();
    let body = "Detailed instructions for rust async debugging, sqlite indexing, and react ui optimization.\n".repeat(45);
    for i in 0..80 {
        let name = format!("bench-skill-{i:03}");
        let sdir = installed.join(&name);
        fs::create_dir_all(&sdir).unwrap();
        let topic = match i % 4 {
            0 => "rust sqlite indexing optimization",
            1 => "typescript react frontend testing",
            2 => "git release workflow packaging",
            _ => "mcp router security auditing",
        };
        fs::write(
            sdir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Skill {i} for {topic}\n---\n\n{body}"),
        )
        .unwrap();
    }

    let req = RecommendRequest {
        project_path: project.to_string_lossy().into_owned(),
        query: "rust sqlite indexing optimization".to_string(),
        constraints: vec![],
        focus_paths: vec![],
        selection: Some(Selection {
            agent_id: "codex".to_string(),
            skill_names: vec!["bench-skill-000".to_string(), "bench-skill-004".to_string()],
        }),
        catalog_scope: "installed".to_string(),
    };
    let now = Utc::now();

    let t0 = Instant::now();
    let first = recommend_project_skills(req.clone(), &IdentityReranker, now).unwrap();
    let cold_elapsed = t0.elapsed();
    assert!(!first.candidates.is_empty());

    let t1 = Instant::now();
    for _ in 0..20 {
        let res = recommend_project_skills(req.clone(), &IdentityReranker, now).unwrap();
        assert!(!res.candidates.is_empty());
    }
    let warm_elapsed = t1.elapsed();

    println!(
        "BENCH ss-mcp::recommend_cold_80 = {:.3} ms",
        cold_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-mcp::recommend_warm_20x80 = {:.3} ms ({:.3} ms/call)",
        warm_elapsed.as_secs_f64() * 1000.0,
        warm_elapsed.as_secs_f64() * 1000.0 / 20.0
    );
}

#[test]
#[ignore = "performance benchmark"]
fn bench_pending_project_skill_plan() {
    let _lock = ENV_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let _env = EnvGuard::new(dir.path());

    let project = dir.path().join("project");
    fs::create_dir_all(&project).unwrap();

    let now = Utc::now();
    // Create 200 historical plans + 200 dummy receipts
    let plans_dir = dir.path().join("data").join("state").join("project-skill-plans");
    let receipts_dir = dir.path().join("data").join("state").join("project-skill-receipts");
    fs::create_dir_all(&plans_dir).unwrap();
    fs::create_dir_all(&receipts_dir).unwrap();

    for i in 0..200 {
        let ts = now - Duration::minutes(30 + i);
        let draft = PlanDraft {
            root: project.clone(),
            will_register: false,
            agent_ids: vec!["codex".to_string()],
            skills: vec![PlanSkill {
                name: format!("skill-{i:03}"),
                content_hash: format!("{i:064x}"),
                action: PlanAction::Create,
            }],
            physical_rel: ".claude/skills".to_string(),
            owner_id: "codex".to_string(),
            affected_agents: vec!["codex".to_string()],
            scores: vec![1.0],
            reranker: "none".to_string(),
        };
        let created = plan::create_plan(draft, ts).unwrap().unwrap();
        let receipt = serde_json::json!({
            "plan_id": created.plan_id,
            "idempotency_key": format!("idem-{i:04}"),
            "applied_at": ts.to_rfc3339(),
            "skills": []
        });
        fs::write(
            receipts_dir.join(format!("idem-{i:04}.json")),
            serde_json::to_string(&receipt).unwrap(),
        )
        .unwrap();
    }

    // One fresh active plan
    let active = plan::create_plan(
        PlanDraft {
            root: project.clone(),
            will_register: false,
            agent_ids: vec!["codex".to_string()],
            skills: vec![PlanSkill {
                name: "active-skill".to_string(),
                content_hash: "a".repeat(64),
                action: PlanAction::Create,
            }],
            physical_rel: ".claude/skills".to_string(),
            owner_id: "codex".to_string(),
            affected_agents: vec!["codex".to_string()],
            scores: vec![1.0],
            reranker: "none".to_string(),
        },
        now,
    )
    .unwrap()
    .unwrap();

    let t0 = Instant::now();
    for _ in 0..20 {
        let found = plan::pending_project_skill_plan(&project).unwrap();
        assert_eq!(found.unwrap().plan_id, active.plan_id);
    }
    let elapsed = t0.elapsed();
    println!(
        "BENCH ss-mcp::pending_plan_20x_200hist = {:.3} ms ({:.3} ms/call)",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / 20.0
    );
}
