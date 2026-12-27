//! Immutable project-skill deployment plans.
//!
//! A plan is written only for an explicit selection. Scores, expiry, and the
//! plan id are stored beside the hash and are not inputs to it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ss_skills::content::{self, SNAPSHOT_HASH_VERSION};
use ss_skills::projects::observe_project;
use uuid::Uuid;

use super::apply::{DeploymentStatus, Receipt};
use super::approval::{ApprovalRecord, ApprovalSource, load_approval, record_from_skillstar};

const HASH_DOMAIN: &[u8] = b"skillstar.project-skill-plan.v1\0";
const TTL: Duration = Duration::minutes(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanAction {
    Create,
    Already,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSkill {
    pub name: String,
    pub content_hash: String,
    pub action: PlanAction,
}

#[derive(Debug, Clone)]
pub struct PlanDraft {
    pub root: PathBuf,
    pub will_register: bool,
    pub agent_ids: Vec<String>,
    pub skills: Vec<PlanSkill>,
    pub physical_rel: String,
    pub owner_id: String,
    pub affected_agents: Vec<String>,
    pub scores: Vec<f32>,
    pub reranker: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeploymentPlan {
    pub plan_id: String,
    pub plan_hash: String,
    pub root: String,
    pub will_register: bool,
    pub agent_id: String,
    pub skills: Vec<PlanSkill>,
    pub physical_rel: String,
    pub owner_id: String,
    pub affected_agents: Vec<String>,
    pub scores: Vec<f32>,
    pub reranker: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

pub fn create_plan(draft: PlanDraft, now: DateTime<Utc>) -> Result<Option<DeploymentPlan>> {
    if draft.skills.is_empty() {
        return Ok(None);
    }
    if draft.agent_ids.len() != 1 {
        anyhow::bail!("a plan has exactly one agent");
    }
    if draft.skills.len() > 8 {
        anyhow::bail!("a plan has at most 8 skills");
    }
    let agent_id = draft.agent_ids[0].clone();
    let profile_ok = ss_skills::agents::list_profile_specs()
        .iter()
        .any(|profile| profile.id == agent_id && profile.has_project_skills());
    if !profile_ok {
        anyhow::bail!("agent {agent_id} has no project skills");
    }
    for skill in &draft.skills {
        content::validate_skill_name(&skill.name)?;
    }
    let root = draft
        .root
        .to_str()
        .context("project root is not utf-8")?
        .to_string();
    let mut skills = draft.skills;
    skills.sort_by(|left, right| left.name.cmp(&right.name));
    let mut affected = draft.affected_agents;
    affected.sort();
    affected.dedup();
    let plan_hash = plan_hash(
        &root,
        draft.will_register,
        &skills,
        &draft.physical_rel,
        &draft.owner_id,
        &affected,
    );
    let plan = DeploymentPlan {
        plan_id: Uuid::new_v4().to_string(),
        plan_hash,
        root,
        will_register: draft.will_register,
        agent_id,
        skills,
        physical_rel: draft.physical_rel,
        owner_id: draft.owner_id,
        affected_agents: affected,
        scores: draft.scores,
        reranker: draft.reranker,
        created_at: now,
        expires_at: now + TTL,
    };
    write_plan(&plan)?;
    Ok(Some(plan))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PendingPlanOperation {
    pub name: String,
    pub action: PlanAction,
    pub skill_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PendingProjectSkillPlan {
    pub plan_id: String,
    pub plan_hash: String,
    pub canonical_root: String,
    pub is_registered: bool,
    pub owner: String,
    pub affected_agents: Vec<String>,
    pub operations: Vec<PendingPlanOperation>,
    pub expires_at: DateTime<Utc>,
    pub approved: bool,
    pub approval_source: Option<ApprovalSource>,
}

pub fn load_plan(plan_id: &str, now: DateTime<Utc>) -> Result<DeploymentPlan> {
    let path = plan_path(plan_id)?;
    let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
    let plan: DeploymentPlan = serde_json::from_slice(&bytes).context("parse deployment plan")?;
    verify_plan(&plan, plan_id, now)?;
    Ok(plan)
}

/// Read the latest unexpired, unapplied project-skill plan summary for `project_root`.
pub fn pending_project_skill_plan(project_root: &Path) -> Result<Option<PendingProjectSkillPlan>> {
    pending_project_skill_plan_at(project_root, Utc::now())
}

type PlanCacheMap = std::collections::HashMap<PathBuf, (u64, u128, DeploymentPlan)>;

static PLAN_CACHE: std::sync::LazyLock<std::sync::RwLock<PlanCacheMap>> =
    std::sync::LazyLock::new(|| std::sync::RwLock::new(std::collections::HashMap::new()));

fn inspect_plan_cached<R>(path: &Path, f: impl FnOnce(&DeploymentPlan) -> R) -> Option<R> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime_nanos = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let len = meta.len();
    if let Ok(guard) = PLAN_CACHE.read()
        && let Some((c_len, c_mtime, plan)) = guard.get(path)
        && *c_len == len
        && *c_mtime == mtime_nanos
    {
        return Some(f(plan));
    }
    let bytes = std::fs::read(path).ok()?;
    let plan: DeploymentPlan = serde_json::from_slice(&bytes).ok()?;
    let out = f(&plan);
    if let Ok(mut guard) = PLAN_CACHE.write() {
        guard.insert(path.to_path_buf(), (len, mtime_nanos, plan));
    }
    Some(out)
}

pub(crate) fn pending_project_skill_plan_at(
    project_root: &Path,
    now: DateTime<Utc>,
) -> Result<Option<PendingProjectSkillPlan>> {
    if !project_root.exists() {
        return Ok(None);
    }
    let root_str = project_root
        .to_str()
        .context("project root is not utf-8")?;
    let observed = observe_project(root_str)?;
    let canonical_root = observed
        .root
        .to_str()
        .context("canonical project root is not utf-8")?
        .to_string();
    let is_registered = observed.name.is_some();

    let plans_dir = ss_core::infra::paths::state_dir().join("project-skill-plans");
    let entries = match std::fs::read_dir(&plans_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err).with_context(|| format!("read {}", plans_dir.display())),
    };

    let mut seen_paths = std::collections::HashSet::new();
    let mut matching: Vec<(String, DeploymentPlan)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(matched) = inspect_plan_cached(&path, |plan| {
            if plan.plan_id != stem || now > plan.expires_at {
                return None;
            }
            let matches_root = if plan.root == canonical_root {
                true
            } else {
                std::fs::canonicalize(&plan.root).unwrap_or_else(|_| PathBuf::from(&plan.root))
                    == observed.root
            };
            matches_root.then(|| (stem.to_string(), plan.clone()))
        }) else {
            continue;
        };
        seen_paths.insert(path);
        if let Some(pair) = matched {
            matching.push(pair);
        }
    }
    let has_stale = PLAN_CACHE.read().is_ok_and(|guard| {
        guard
            .keys()
            .any(|p| p.starts_with(&plans_dir) && !seen_paths.contains(p))
    });
    if has_stale && let Ok(mut guard) = PLAN_CACHE.write() {
        guard.retain(|p, _| !p.starts_with(&plans_dir) || seen_paths.contains(p));
    }

    matching.sort_by(|left, right| {
        right
            .1
            .created_at
            .cmp(&left.1.created_at)
            .then_with(|| right.1.plan_id.cmp(&left.1.plan_id))
    });
    let Some(latest) = matching
        .into_iter()
        .find_map(|(stem, plan)| verify_plan(&plan, &stem, now).ok().map(|()| plan))
    else {
        return Ok(None);
    };
    if is_plan_applied(&latest.plan_id, &latest.plan_hash) {
        return Ok(None);
    }

    let approval = load_approval(&latest.plan_id)
        .ok()
        .flatten()
        .filter(|record| record.plan_hash == latest.plan_hash);
    let operations = latest
        .skills
        .iter()
        .map(|skill| PendingPlanOperation {
            name: skill.name.clone(),
            action: skill.action,
            skill_path: format!("{}/{}/SKILL.md", latest.physical_rel, skill.name)
                .replace('\\', "/"),
        })
        .collect();

    Ok(Some(PendingProjectSkillPlan {
        plan_id: latest.plan_id,
        plan_hash: latest.plan_hash,
        canonical_root,
        is_registered,
        owner: latest.owner_id,
        affected_agents: latest.affected_agents,
        operations,
        expires_at: latest.expires_at,
        approved: approval.is_some(),
        approval_source: approval.map(|record| record.source),
    }))
}

/// Verify an existing unexpired plan matches `plan_hash` and record a SkillStar approval
/// without deploying skills or registering the project.
pub fn approve_project_skill_plan(plan_id: &str, plan_hash: &str) -> Result<ApprovalRecord> {
    approve_project_skill_plan_at(plan_id, plan_hash, Utc::now())
}

pub(crate) fn approve_project_skill_plan_at(
    plan_id: &str,
    plan_hash: &str,
    now: DateTime<Utc>,
) -> Result<ApprovalRecord> {
    let plan = load_plan(plan_id, now)?;
    if plan.plan_hash != plan_hash {
        anyhow::bail!(
            "deployment plan hash mismatch: expected {}, got {plan_hash}",
            plan.plan_hash
        );
    }
    record_from_skillstar(&plan.plan_id, &plan.plan_hash)
}

fn verify_plan(plan: &DeploymentPlan, expected_id: &str, now: DateTime<Utc>) -> Result<()> {
    if plan.plan_id != expected_id {
        anyhow::bail!("plan id does not match its file");
    }
    if now >= plan.expires_at {
        anyhow::bail!("deployment plan expired");
    }
    let expected = plan_hash(
        &plan.root,
        plan.will_register,
        &plan.skills,
        &plan.physical_rel,
        &plan.owner_id,
        &plan.affected_agents,
    );
    if expected != plan.plan_hash {
        anyhow::bail!("deployment plan hash does not match its contents");
    }
    Ok(())
}

fn is_plan_applied(plan_id: &str, plan_hash: &str) -> bool {
    let receipts_dir = ss_core::infra::paths::state_dir().join("project-skill-receipts");
    let by_plan_dir = receipts_dir.join(".by-plan");
    if by_plan_dir.is_dir() {
        let marker = by_plan_dir.join(format!("{plan_id}.json"));
        if let Ok(bytes) = std::fs::read(&marker)
            && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes)
        {
            return val.get("plan_hash").and_then(|v| v.as_str()) == Some(plan_hash)
                && val.get("applied").and_then(|v| v.as_bool()) == Some(true);
        }
        return false;
    }
    let Ok(entries) = std::fs::read_dir(&receipts_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(receipt) = serde_json::from_slice::<Receipt>(&bytes) else {
            continue;
        };
        if receipt.plan_id == plan_id
            && receipt.plan_hash == plan_hash
            && receipt.deployment_status == DeploymentStatus::Applied
        {
            return true;
        }
    }
    false
}

fn plan_hash(
    root: &str,
    will_register: bool,
    skills: &[PlanSkill],
    physical_rel: &str,
    owner_id: &str,
    affected_agents: &[String],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(HASH_DOMAIN);
    feed(&mut hasher, root.as_bytes());
    hasher.update([u8::from(will_register)]);
    for skill in skills {
        feed(&mut hasher, skill.name.as_bytes());
        feed(&mut hasher, skill.content_hash.as_bytes());
        hasher.update(SNAPSHOT_HASH_VERSION.to_le_bytes());
    }
    feed(&mut hasher, physical_rel.as_bytes());
    feed(&mut hasher, owner_id.as_bytes());
    for agent in affected_agents {
        feed(&mut hasher, agent.as_bytes());
    }
    for skill in skills {
        let action = match skill.action {
            PlanAction::Create => "create",
            PlanAction::Already => "already",
        };
        feed(&mut hasher, action.as_bytes());
    }
    hex_encode(hasher.finalize().as_ref())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0xf) as usize] as char);
    }
    encoded
}

fn feed(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u32).to_le_bytes());
    hasher.update(bytes);
    hasher.update([0]);
}

fn write_plan(plan: &DeploymentPlan) -> Result<()> {
    let path = plan_path(&plan.plan_id)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(plan).context("serialize deployment plan")?;
    std::fs::write(&tmp, &bytes).with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("rename {}", path.display()))?;
    Ok(())
}

fn plan_path(plan_id: &str) -> Result<PathBuf> {
    if plan_id.is_empty()
        || plan_id.contains(['/', '\\'])
        || !plan_id
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() || ch == '-')
    {
        anyhow::bail!("invalid plan id");
    }
    Ok(ss_core::infra::paths::state_dir()
        .join("project-skill-plans")
        .join(format!("{plan_id}.json")))
}

#[cfg(test)]
mod deployment_plan_tests {
    use super::{PlanAction, PlanDraft, PlanSkill, create_plan, load_plan};
    use chrono::{Duration, TimeZone, Utc};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 9, 22, 3, 0, 0).unwrap()
    }

    fn skill(name: &str, action: PlanAction) -> PlanSkill {
        PlanSkill {
            name: name.to_string(),
            content_hash: format!("hash-{name}"),
            action,
        }
    }

    fn draft(skills: Vec<PlanSkill>, agents: Vec<&str>) -> PlanDraft {
        PlanDraft {
            root: PathBuf::from("/tmp/demo"),
            will_register: true,
            agent_ids: agents.into_iter().map(str::to_string).collect(),
            skills,
            physical_rel: ".agents/skills".into(),
            owner_id: "codex".into(),
            affected_agents: vec!["deepseek".into(), "codex".into()],
            scores: vec![0.9],
            reranker: "passthrough".into(),
        }
    }

    struct EnvGuard {
        root: PathBuf,
        home: Option<std::ffi::OsString>,
        data: Option<std::ffi::OsString>,
        _lock: tokio::sync::MutexGuard<'static, ()>,
    }

    impl EnvGuard {
        fn new() -> Self {
            let _lock = futures::executor::block_on(crate::test_support::ENV_LOCK.lock());
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let root = std::env::temp_dir().join(format!("skillstar-plan-{nanos}"));
            fs::create_dir_all(root.join("home")).unwrap();
            fs::create_dir_all(root.join("data")).unwrap();
            let home = std::env::var_os("HOME");
            let data = std::env::var_os("SKILLSTAR_DATA_DIR");
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            unsafe {
                std::env::set_var("HOME", root.join("home"));
                std::env::set_var("SKILLSTAR_DATA_DIR", root.join("data"));
            }
            Self {
                root,
                home,
                data,
                _lock,
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            unsafe {
                match self.home.take() {
                    Some(value) => std::env::set_var("HOME", value),
                    None => std::env::remove_var("HOME"),
                }
                match self.data.take() {
                    Some(value) => std::env::set_var("SKILLSTAR_DATA_DIR", value),
                    None => std::env::remove_var("SKILLSTAR_DATA_DIR"),
                }
            }
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn plan_requires_explicit_selection() {
        let _env = EnvGuard::new();
        let created = create_plan(draft(Vec::new(), vec!["codex"]), now()).unwrap();
        assert!(created.is_none());
        let dir = _env.root.join("data/state/project-skill-plans");
        assert!(!dir.exists() || fs::read_dir(&dir).unwrap().next().is_none());
    }

    #[test]
    fn plan_hash_ignores_scores_and_expiry() {
        let _env = EnvGuard::new();
        let mut first_draft = draft(vec![skill("demo", PlanAction::Create)], vec!["codex"]);
        first_draft.scores = vec![0.1];
        first_draft.reranker = "passthrough".into();
        let mut second_draft = draft(vec![skill("demo", PlanAction::Create)], vec!["codex"]);
        second_draft.scores = vec![0.99];
        second_draft.reranker = "ort".into();
        let first = create_plan(first_draft, now()).unwrap().unwrap();
        let second = create_plan(second_draft, now() + Duration::minutes(3))
            .unwrap()
            .unwrap();
        assert_eq!(first.plan_hash, second.plan_hash);
        assert_ne!(first.expires_at, second.expires_at);
        assert_ne!(first.scores, second.scores);
    }

    #[test]
    fn expired_plan_is_rejected_without_rewriting_it() {
        let _env = EnvGuard::new();
        let plan = create_plan(
            draft(vec![skill("demo", PlanAction::Create)], vec!["codex"]),
            now(),
        )
        .unwrap()
        .unwrap();
        let path = ss_core::infra::paths::state_dir()
            .join("project-skill-plans")
            .join(format!("{}.json", plan.plan_id));
        let before = fs::read(&path).unwrap();
        let err = load_plan(&plan.plan_id, now() + Duration::minutes(16)).unwrap_err();
        assert!(err.to_string().contains("expired"), "{err}");
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn plan_store_follows_skillstar_data_dir() {
        let env = EnvGuard::new();
        let plan = create_plan(
            draft(vec![skill("demo", PlanAction::Already)], vec!["codex"]),
            now(),
        )
        .unwrap()
        .unwrap();
        let path = env
            .root
            .join("data/state/project-skill-plans")
            .join(format!("{}.json", plan.plan_id));
        assert!(path.is_file(), "{}", path.display());
        let loaded = load_plan(&plan.plan_id, now()).unwrap();
        assert_eq!(loaded.plan_hash, plan.plan_hash);
    }

    #[test]
    fn plan_rejects_more_than_one_agent_or_more_than_eight_skills() {
        let _env = EnvGuard::new();
        let two_agents = create_plan(
            draft(
                vec![skill("demo", PlanAction::Create)],
                vec!["codex", "opencode"],
            ),
            now(),
        );
        assert!(two_agents.is_err());
        let nine: Vec<_> = (0..9)
            .map(|index| skill(&format!("skill-{index}"), PlanAction::Create))
            .collect();
        let too_many = create_plan(draft(nine, vec!["codex"]), now());
        assert!(too_many.is_err());
    }

    #[test]
    fn pending_plan_returns_latest_unapplied_and_skips_applied_or_expired() {
        let env = EnvGuard::new();
        let project = env.root.join("project");
        fs::create_dir_all(&project).unwrap();
        let canonical = fs::canonicalize(&project).unwrap();

        assert!(
            super::pending_project_skill_plan_at(&project, now())
                .unwrap()
                .is_none()
        );

        let mut d1 = draft(vec![skill("alpha", PlanAction::Create)], vec!["codex"]);
        d1.root = canonical.clone();
        let p1 = create_plan(d1, now()).unwrap().unwrap();

        let mut d2 = draft(vec![skill("beta", PlanAction::Already)], vec!["codex"]);
        d2.root = canonical.clone();
        let p2 = create_plan(d2, now() + Duration::minutes(2)).unwrap().unwrap();

        let pending = super::pending_project_skill_plan_at(&project, now() + Duration::minutes(3))
            .unwrap()
            .expect("latest pending plan");
        assert_eq!(pending.plan_id, p2.plan_id);
        assert_eq!(pending.plan_hash, p2.plan_hash);
        assert_eq!(pending.canonical_root, canonical.to_string_lossy());
        assert!(!pending.is_registered);
        assert_eq!(pending.owner, "codex");
        assert!(!pending.approved);
        assert_eq!(pending.operations.len(), 1);
        assert_eq!(pending.operations[0].name, "beta");
        assert_eq!(pending.operations[0].skill_path, ".agents/skills/beta/SKILL.md");

        // Approving writes SkillStar approval without deploying, and updates approved status.
        let rec = super::approve_project_skill_plan_at(
            &p2.plan_id,
            &p2.plan_hash,
            now() + Duration::minutes(3),
        )
        .unwrap();
        assert_eq!(rec.plan_id, p2.plan_id);
        assert!(!project.join(".agents").exists());
        let pending_after_approve =
            super::pending_project_skill_plan_at(&project, now() + Duration::minutes(4))
                .unwrap()
                .unwrap();
        assert!(pending_after_approve.approved);

        // Once a receipt exists for the latest plan, neither it nor older p1 is surfaced.
        let receipts_dir = ss_core::infra::paths::state_dir().join("project-skill-receipts");
        fs::create_dir_all(&receipts_dir).unwrap();
        let receipt = crate::apply::Receipt {
            idempotency_key: "r-1".into(),
            plan_id: p2.plan_id.clone(),
            plan_hash: p2.plan_hash.clone(),
            deployment_status: crate::apply::DeploymentStatus::Applied,
            items: Vec::new(),
            project_scope: pending.canonical_root.clone(),
            runtime_visibility: crate::inspect::RuntimeVisibility::Unverified,
            next_action: crate::apply::NextAction::LoadSkill,
        };
        fs::write(
            receipts_dir.join("r-1.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
        assert!(
            super::pending_project_skill_plan_at(&project, now() + Duration::minutes(5))
                .unwrap()
                .is_none()
        );
        assert_ne!(p1.plan_id, p2.plan_id);
    }

    #[test]
    fn approve_project_skill_plan_validates_hash_and_expiry() {
        let env = EnvGuard::new();
        let project = env.root.join("project");
        fs::create_dir_all(&project).unwrap();
        let mut d = draft(vec![skill("demo", PlanAction::Create)], vec!["codex"]);
        d.root = fs::canonicalize(&project).unwrap();
        let plan = create_plan(d, now()).unwrap().unwrap();

        let bad_hash = super::approve_project_skill_plan_at(&plan.plan_id, "wrong-hash", now())
            .unwrap_err();
        assert!(bad_hash.to_string().contains("hash mismatch"), "{bad_hash}");

        let expired = super::approve_project_skill_plan_at(
            &plan.plan_id,
            &plan.plan_hash,
            now() + Duration::minutes(16),
        )
        .unwrap_err();
        assert!(expired.to_string().contains("expired"), "{expired}");
    }
}
