//! Asynchronous `ProjectsDomain` bridge module exposed to the TSX Projects page.
//! Reuses `crate::pages::projects::real_bridge::RealProjectsBridge` on `blocking`
//! worker threads so zero domain logic is duplicated.

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::pages::projects::{
    bridge::ProjectsBridge,
    model::{
        AgentProfileRecord, CopyRecord, CopyStatusSnapshot, DeployMode, PendingProjectSkillPlan,
        PlanAction, PlanApprovalSource, ProjectEntry, RegistrySnapshot,
    },
    real_bridge::RealProjectsBridge,
};

/// Register `ProjectsDomain` in `"skillstar-native"`.
pub fn register(registry: &mut Registry) {
    registry.module::<ProjectsDomain>();
}

/// Project registry, skill assignment, copy upkeep, and MCP plan approval API.
#[module]
pub struct ProjectsDomain;

#[module]
impl ProjectsDomain {
    /// Load registered projects, agent profiles, and installed hub skill names as JSON.
    pub async fn load_registry() -> Result<String, String> {
        run_blocking(|| RealProjectsBridge.registry().map(registry_json)).await
    }

    /// Load a project's agent-to-skills map and per-path deploy modes as JSON.
    pub async fn load_skills_list(project: String) -> Result<String, String> {
        run_blocking(move || {
            let snap = RealProjectsBridge.skills_list(&project)?;
            let deploy_modes: serde_json::Map<String, Value> = snap
                .deploy_modes
                .into_iter()
                .map(|(k, v)| (k, Value::String(v.as_str().to_owned())))
                .collect();
            Ok(json!({
                "agents": snap.agents,
                "deployModes": deploy_modes,
            })
            .to_string())
        })
        .await
    }

    /// Inspect project copy status and matching deployment rules as JSON.
    pub async fn load_copy_status(project: String) -> Result<String, String> {
        run_blocking(move || RealProjectsBridge.copy_status(&project).map(copy_status_json)).await
    }

    /// Save agent skill assignments and deploy modes, then sync project copies.
    pub async fn save_and_sync(
        path: String,
        agents_json: String,
        deploy_modes_json: String,
    ) -> Result<u32, String> {
        run_blocking(move || {
            let agents = parse_agents_map(&agents_json)?;
            let deploy_modes = parse_deploy_modes(&deploy_modes_json)?;
            let res = RealProjectsBridge.save_and_sync(&path, &agents, &deploy_modes)?;
            Ok(res.count as u32)
        })
        .await
    }

    /// Retry synchronization for stale or missing project skill copies.
    pub async fn retry_copies(project: String) -> Result<String, String> {
        run_blocking(move || {
            let records = RealProjectsBridge.retry_copies(&project)?;
            Ok(Value::Array(records.into_iter().map(copy_record_val).collect()).to_string())
        })
        .await
    }

    /// Forget a tracked copy record without deleting files on disk.
    pub async fn forget_copy(
        project: String,
        rel: String,
        skill: String,
    ) -> Result<bool, String> {
        run_blocking(move || {
            RealProjectsBridge.forget_copy(&project, &rel, &skill)?;
            Ok(true)
        })
        .await
    }

    /// Register a new project directory path and return its record JSON.
    pub async fn register_project(path: String) -> Result<String, String> {
        run_blocking(move || RealProjectsBridge.register(&path).map(|e| project_val(&e).to_string()))
            .await
    }

    /// Update the root directory path of an existing registered project.
    pub async fn update_project_path(name: String, path: String) -> Result<bool, String> {
        run_blocking(move || {
            RealProjectsBridge.update_path(&name, &path)?;
            Ok(true)
        })
        .await
    }

    /// Remove a project entry from the registry (files on disk stay untouched).
    pub async fn remove_project(name: String) -> Result<bool, String> {
        run_blocking(move || {
            RealProjectsBridge.remove(&name)?;
            Ok(true)
        })
        .await
    }

    /// Check for an active pending MCP project skill plan under `project_root`.
    pub async fn pending_project_skill_plan(project_root: String) -> Result<String, String> {
        run_blocking(move || {
            let val = RealProjectsBridge
                .pending_project_skill_plan(&project_root)
                .map(|p| pending_plan_val(&p))
                .unwrap_or(Value::Null);
            Ok(val.to_string())
        })
        .await
    }

    /// Record desktop approval for a pending MCP project skill plan.
    pub async fn approve_project_skill_plan(
        plan_id: String,
        plan_hash: String,
    ) -> Result<String, String> {
        run_blocking(move || {
            let res = RealProjectsBridge
                .approve_project_skill_plan(&plan_id, &plan_hash)
                .ok_or_else(|| "approval bridge unavailable".to_owned())??;
            Ok(json!({
                "planId": res.plan_id,
                "planHash": res.plan_hash,
                "source": match res.source {
                    PlanApprovalSource::Skillstar => "skillstar",
                    PlanApprovalSource::Elicitation => "elicitation",
                },
                "recordedAt": res.recorded_at,
            })
            .to_string())
        })
        .await
    }

    /// Open the native OS directory picker dialog; returns `""` when cancelled.
    pub async fn pick_folder(prompt: String) -> Result<String, String> {
        let dialog = if prompt.is_empty() {
            file_dialog()
        } else {
            file_dialog().title(prompt)
        };
        match dialog.open_folder().await {
            Ok(Some(path)) => Ok(path.to_string_lossy().into_owned()),
            Ok(None) => Ok(String::new()),
            Err(err) => Err(err),
        }
    }
}

async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    match blocking(work).await {
        Ok(res) => res,
        Err(err) => Err(err.to_string()),
    }
}

fn project_val(entry: &ProjectEntry) -> Value {
    json!({
        "name": entry.name,
        "path": entry.path,
        "createdAt": entry.created_at,
    })
}

fn profile_val(profile: &AgentProfileRecord) -> Value {
    json!({
        "id": profile.id,
        "displayName": profile.display_name,
        "icon": profile.icon,
        "projectSkillsRel": profile.project_skills_rel,
        "hasProjectSkills": profile.has_project_skills,
        "enabled": profile.enabled,
    })
}

fn registry_json(snap: RegistrySnapshot) -> String {
    json!({
        "projects": snap.projects.iter().map(project_val).collect::<Vec<_>>(),
        "profiles": snap.profiles.iter().map(profile_val).collect::<Vec<_>>(),
        "hubSkills": snap.hub_skills,
    })
    .to_string()
}

fn copy_record_val(record: CopyRecord) -> Value {
    json!({
        "projectName": record.project_name,
        "relativePath": record.relative_path,
        "skillName": record.skill_name,
        "state": record.state.as_str(),
        "detail": record.detail,
    })
}

fn copy_status_json(snap: CopyStatusSnapshot) -> String {
    let deploy_modes: serde_json::Map<String, Value> = snap
        .deploy_modes
        .into_iter()
        .map(|(k, v)| (k, Value::String(v.as_str().to_owned())))
        .collect();
    json!({
        "project": project_val(&snap.project),
        "agents": snap.agents,
        "deployModes": deploy_modes,
        "copies": snap.copies.into_iter().map(copy_record_val).collect::<Vec<_>>(),
        "rules": snap.rules,
    })
    .to_string()
}

fn pending_plan_val(plan: &PendingProjectSkillPlan) -> Value {
    json!({
        "planId": plan.plan_id,
        "planHash": plan.plan_hash,
        "canonicalRoot": plan.canonical_root,
        "isRegistered": plan.is_registered,
        "owner": plan.owner,
        "affectedAgents": plan.affected_agents,
        "operations": plan.operations.iter().map(|op| json!({
            "name": op.name,
            "action": match op.action {
                PlanAction::Create => "create",
                PlanAction::Already => "already",
            },
            "skillPath": op.skill_path,
        })).collect::<Vec<_>>(),
        "expiresAt": plan.expires_at,
        "approved": plan.approved,
        "approvalSource": plan.approval_source.map(|s| match s {
            PlanApprovalSource::Skillstar => "skillstar",
            PlanApprovalSource::Elicitation => "elicitation",
        }),
    })
}

fn parse_agents_map(raw: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let Some(obj) = val.as_object() else {
        return Err("agents JSON must be an object".to_owned());
    };
    let mut out = BTreeMap::new();
    for (agent, skills_val) in obj {
        let skills = skills_val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        out.insert(agent.clone(), skills);
    }
    Ok(out)
}

fn parse_deploy_modes(raw: &str) -> Result<BTreeMap<String, DeployMode>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let Some(obj) = val.as_object() else {
        return Err("deployModes JSON must be an object".to_owned());
    };
    let mut out = BTreeMap::new();
    for (rel, mode_val) in obj {
        let mode = match mode_val.as_str() {
            Some("copy") => DeployMode::Copy,
            _ => DeployMode::Symlink,
        };
        out.insert(rel.clone(), mode);
    }
    Ok(out)
}
