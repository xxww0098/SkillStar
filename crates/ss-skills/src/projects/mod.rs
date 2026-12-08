//! Project-level skill configuration management.
//!
//! All config data lives in SkillStar's data directory (`skillstar/projects/`).
//! Project directories receive symlinks or explicit directory copies.
//!
//! This module is the frozen public façade. Behaviour lives in cohesive
//! submodules: `index` (project registry), `store` (skills-list persistence),
//! `sync` (deployment), `refresh` (copy-deploy upkeep),
//! `package_skills` (read-only `package.json` skills preview). The
//! `project_manifest::*` paths and signatures are stable for all consumers.

mod binding;
mod facts;
mod helpers;
mod index;
mod owner;
mod package_skills;
mod refresh;
mod store;
mod strict;
mod sync;
mod types;
mod upkeep;
pub mod write_lock;

pub use types::{
    CascadeUpdateSummary, ProjectCopyRecord, ProjectCopySnapshot, ProjectCopyState,
    ProjectDeployMode, ProjectEntry, SkillsList,
};
pub use types::{ensure_project_root_exists, prune_deploy_modes_for_agents};

pub use binding::{ObservedProject, contained_child, observe_project, register_canonical_project};
pub use facts::{
    PhysicalSkillRow, ProjectSkillFacts, SkillDiskKind, SkillPresence, inspect_project_skills,
};
pub use index::{list_projects, register_project, remove_project, update_project_path};
pub use owner::{SharedPathOwner, shared_path_owner};
pub use package_skills::{
    PackageSkillsPreview, UninstallPlan, plan_package_skills_uninstall, preview_package_skills,
};
pub use refresh::refresh_stale_copies;
pub use store::{load_skills_list, save_skills_list};
pub use strict::{
    StrictEnableReport, StrictSkillReport, StrictSkillStatus, classify_project_skill,
    enable_project_skills_strict,
};
pub use sync::{
    add_skills_to_project_with_mode, full_sync, remove_skill_from_all_projects, save_and_sync,
};
pub use upkeep::{
    forget_project_copy, inspect_project_copies, inspect_project_copy_status,
    inspect_project_rules, retry_project_copies,
};

// ── Cascade update: refresh copy-deployed skills across all projects ──

/// After a hub skill is updated, push the new content into every project that
/// deploys it via **copy** mode. Symlink deployments already track the hub live
/// and need no action; [`refresh_stale_copies`] handles the per-project diff
/// (it is idempotent — skills whose content matches the hub are skipped).
///
/// Only projects whose `skills-list.json` references at least one of the
/// updated skills are touched. Returns the names of projects that actually had
/// a copy refreshed plus any projects that could not be reconciled.
pub fn cascade_skill_update_to_projects(skills: &[String]) -> CascadeUpdateSummary {
    let mut summary = CascadeUpdateSummary::default();
    if skills.is_empty() {
        return summary;
    }

    let projects = match index::load_index_strict() {
        Ok(index) => index.projects,
        Err(error) => {
            summary
                .failures
                .push(format!("Project registry: {error:#}"));
            return summary;
        }
    };
    for project in projects {
        let skills_list = match store::load_skills_list_strict(&project.name) {
            Ok(Some(list)) => list,
            Ok(None) => continue,
            Err(error) => {
                summary
                    .failures
                    .push(format!("{}: {error:#}", project.name));
                continue;
            }
        };

        let touches_updated_skill = skills_list
            .agents
            .values()
            .flatten()
            .any(|deployed| skills.iter().any(|updated| updated == deployed));
        if !touches_updated_skill {
            continue;
        }

        match refresh::refresh_stale_copies_strict(&project.path, skills) {
            Ok(report) => {
                if report.refreshed > 0 {
                    summary.projects_updated.push(project.name.clone());
                }
                summary.failures.extend(
                    report
                        .failures
                        .into_iter()
                        .map(|failure| format!("{}: {failure}", project.name)),
                );
            }
            Err(err) => {
                summary.failures.push(format!("{}: {err:#}", project.name));
                tracing::warn!(
                    target: "sync",
                    project = %project.name,
                    error = %format!("{err:#}"),
                    "Cascade refresh failed for project"
                );
            }
        }
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result};
    use ss_core::infra::paths as fs_paths;
    use std::collections::HashMap;
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        crate::lock_test_env()
    }

    fn set_env<K: AsRef<OsStr>, V: AsRef<OsStr>>(key: K, value: V) {
        // SAFETY: test helper; every caller holds the test env lock while it runs.
        unsafe { std::env::set_var(key, value) }
    }

    fn remove_env<K: AsRef<OsStr>>(key: K) {
        // SAFETY: test helper; every caller holds the test env lock while it runs.
        unsafe { std::env::remove_var(key) }
    }

    #[test]
    fn full_sync_removes_symlinks_for_deselected_agents() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-sync-remove")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: test")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;

            let mut first_agents = HashMap::new();
            first_agents.insert("claude".to_string(), vec!["demo-skill".to_string()]);
            first_agents.insert("codex".to_string(), vec!["demo-skill".to_string()]);
            let first = SkillsList {
                agents: first_agents,
                deploy_modes: HashMap::new(),
                updated_at: chrono::Utc::now().to_rfc3339(),
            };
            full_sync(&project_path.to_string_lossy(), &first, None)?;

            let claude_link = project_path.join(".claude/skills/demo-skill");
            let codex_link = project_path.join(".agents/skills/demo-skill");
            assert!(
                claude_link.is_symlink(),
                "expected initial symlink to exist"
            );
            assert!(
                codex_link.is_symlink(),
                "expected initial codex symlink to exist"
            );

            // Second sync: deselect all agents. Pass previous agents as cleanup
            // to mirror the diff that save_and_sync computes in production.
            let cleanup = vec!["claude".to_string(), "codex".to_string()];
            let second = SkillsList {
                agents: HashMap::new(),
                deploy_modes: HashMap::new(),
                updated_at: chrono::Utc::now().to_rfc3339(),
            };
            full_sync(&project_path.to_string_lossy(), &second, Some(&cleanup))?;

            assert!(
                claude_link.symlink_metadata().is_err(),
                "expected stale symlink to be removed after deselecting agent"
            );
            assert!(
                codex_link.symlink_metadata().is_err(),
                "expected stale universal symlink to be removed after deselecting agent"
            );
            assert!(
                !project_path.join(".claude/skills").exists(),
                "expected empty .claude/skills directory to be pruned"
            );
            assert!(
                !project_path.join(".claude").exists(),
                "expected empty .claude directory to be pruned"
            );
            assert!(
                !project_path.join(".agents/skills").exists(),
                "expected empty .agents/skills directory to be pruned"
            );
            assert!(
                !project_path.join(".agents").exists(),
                "expected empty .agents directory to be pruned"
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn save_and_sync_prunes_zero_skill_agents_without_creating_empty_dirs() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-sync-empty-agent")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: test")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;
            let project_path_str = project_path.to_string_lossy().to_string();

            let initial_agents =
                HashMap::from([("claude".to_string(), vec!["demo-skill".to_string()])]);
            save_and_sync(&project_path_str, initial_agents, HashMap::new())?;

            let claude_link = project_path.join(".claude/skills/demo-skill");
            assert!(
                claude_link.is_symlink(),
                "expected initial skill deployment"
            );

            let emptied_agents = HashMap::from([
                ("claude".to_string(), Vec::new()),
                ("codex".to_string(), Vec::new()),
            ]);
            let (project_name, count) =
                save_and_sync(&project_path_str, emptied_agents, HashMap::new())?;

            assert_eq!(count, 0, "expected no skills to be synced");

            let skills_list = load_skills_list(&project_name)
                .expect("expected persisted skills list after empty sync");
            assert!(
                skills_list.agents.is_empty(),
                "expected zero-skill agents to be pruned from metadata"
            );
            assert!(
                claude_link.symlink_metadata().is_err(),
                "expected prior skill deployment to be removed"
            );
            assert!(
                !project_path.join(".claude/skills").exists(),
                "expected .claude/skills to be pruned after last skill removal"
            );
            assert!(
                !project_path.join(".claude").exists(),
                "expected .claude to be pruned after last skill removal"
            );
            assert!(
                !project_path.join(".codex").exists(),
                "expected unused codex folder to never be created"
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    /// A stale copy must be refreshed *as a copy*. Re-deploying it through a
    /// symlink-first path would silently discard the deploy mode the user
    /// picked, while `deploy_modes` still records `copy`.
    #[test]
    fn refresh_stale_copies_keeps_the_deployment_a_copy() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-refresh-copy")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: v1")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;
            let project_path_str = project_path.to_string_lossy().to_string();

            let agents = HashMap::from([("claude".to_string(), vec!["demo-skill".to_string()])]);
            let deploy_modes =
                HashMap::from([(".claude/skills".to_string(), types::ProjectDeployMode::Copy)]);
            save_and_sync(&project_path_str, agents, deploy_modes)?;

            let deployed = project_path.join(".claude/skills/demo-skill");
            assert!(
                !deployed.is_symlink(),
                "expected the initial deployment to be a copy"
            );

            // Drift the hub so the refresh has something to do.
            std::fs::write(hub_skill.join("SKILL.md"), "description: v2")?;
            assert_eq!(refresh_stale_copies(&project_path_str)?, 1);

            assert!(
                !deployed.is_symlink(),
                "refreshing a stale copy must not downgrade it to a symlink"
            );
            assert_eq!(
                std::fs::read_to_string(deployed.join("SKILL.md"))?,
                "description: v2",
                "expected the copy to carry the new hub content"
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn remove_skill_from_all_projects_cleans_metadata_and_symlinks() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-remove-skill")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: test")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;

            let mut agents = HashMap::new();
            agents.insert("claude".to_string(), vec!["demo-skill".to_string()]);
            save_and_sync(&project_path.to_string_lossy(), agents, HashMap::new())?;

            let project = list_projects()
                .into_iter()
                .find(|project| project.path == project_path.to_string_lossy())
                .expect("expected project to be registered");
            let link_path = project_path.join(".claude/skills/demo-skill");
            assert!(
                link_path.is_symlink(),
                "expected project skill symlink before cleanup"
            );

            let touched = remove_skill_from_all_projects("demo-skill")?;
            assert!(
                touched.iter().any(|name| name == &project.name),
                "expected cleanup to report the touched project"
            );

            let skills_list = load_skills_list(&project.name)
                .expect("expected project skills list to remain readable");
            assert!(
                skills_list.agents.is_empty(),
                "expected removed skill to be pruned from project metadata"
            );
            assert!(
                link_path.symlink_metadata().is_err(),
                "expected project skill symlink to be removed"
            );
            assert!(
                !project_path.join(".claude/skills").exists(),
                "expected empty project skill directory to be pruned"
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn add_skills_to_project_rejects_invalid_explicit_agents() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-add-invalid-agent")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: test")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;

            let skills = vec!["demo-skill".to_string()];
            let agents = vec!["nonexistent-agent".to_string()];
            let err = add_skills_to_project_with_mode(
                &project_path.to_string_lossy(),
                &skills,
                &agents,
                ProjectDeployMode::Symlink,
            )
            .expect_err("expected invalid explicit agent selection to fail");
            assert!(
                err.to_string()
                    .contains("No valid project-level agents selected"),
                "unexpected error: {err}"
            );
            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn add_skills_to_shared_universal_path_uses_one_owner_and_honors_copy_mode() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-add-shared-copy")?;
        let previous_home = std::env::var_os("HOME");
        let previous_data_dir = std::env::var_os("SKILLSTAR_DATA_DIR");
        set_env("HOME", temp_root.join("home"));
        set_env("SKILLSTAR_DATA_DIR", temp_root.join("data"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: shared copy")?;

            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;
            let agents = vec!["codex".to_string(), "opencode".to_string()];
            let skills = vec!["demo-skill".to_string()];

            let deployed = add_skills_to_project_with_mode(
                &project_path.to_string_lossy(),
                &skills,
                &agents,
                ProjectDeployMode::Copy,
            )?;
            assert_eq!(deployed, 1, "shared physical path must be deployed once");

            let target = project_path.join(".agents/skills/demo-skill");
            assert!(target.join("SKILL.md").is_file());
            assert!(
                !ss_core::infra::fs_ops::is_link(&target),
                "explicit copy mode must create an independent directory"
            );
            assert!(!project_path.join(".codex/skills/demo-skill").exists());

            let entry = register_project(&project_path.to_string_lossy())?;
            let manifest = load_skills_list(&entry.name).context("missing project manifest")?;
            let universal_owners = manifest
                .agents
                .keys()
                .filter(|id| matches!(id.as_str(), "codex" | "opencode"))
                .count();
            assert_eq!(
                universal_owners, 1,
                "shared path must have one manifest owner"
            );
            assert_eq!(
                manifest.deploy_modes.get(".agents/skills"),
                Some(&ProjectDeployMode::Copy)
            );
            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        match previous_data_dir {
            Some(value) => set_env("SKILLSTAR_DATA_DIR", value),
            None => remove_env("SKILLSTAR_DATA_DIR"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn add_skills_to_project_does_not_create_dirs_for_empty_or_missing_skills() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-add-empty-skills")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let project_path = temp_root.join("workspace").join("demo-project");
            std::fs::create_dir_all(&project_path)?;
            let agents = vec!["claude".to_string(), "codex".to_string()];

            let empty_count = add_skills_to_project_with_mode(
                &project_path.to_string_lossy(),
                &[],
                &agents,
                ProjectDeployMode::Symlink,
            )?;
            assert_eq!(empty_count, 0);

            let missing = vec!["missing-skill".to_string()];
            let missing_count = add_skills_to_project_with_mode(
                &project_path.to_string_lossy(),
                &missing,
                &agents,
                ProjectDeployMode::Symlink,
            )?;
            assert_eq!(missing_count, 0);

            assert!(
                !project_path.join(".claude").exists(),
                "empty deploy must not create Claude project folders"
            );
            assert!(
                !project_path.join(".agents").exists(),
                "missing skills must not create universal project folders"
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    #[test]
    fn cascade_refreshes_copy_deployed_skill_and_reports_project() -> Result<()> {
        let _guard = env_lock();

        let temp_root = make_temp_root("project-cascade")?;
        let previous_home = std::env::var_os("HOME");
        set_env("HOME", temp_root.join("home"));
        #[cfg(windows)]
        let previous_userprofile = std::env::var_os("USERPROFILE");
        #[cfg(windows)]
        set_env("USERPROFILE", temp_root.join("home"));

        let result = (|| -> Result<()> {
            let hub_skill = fs_paths::hub_skills_dir().join("demo-skill");
            std::fs::create_dir_all(&hub_skill)?;
            std::fs::write(hub_skill.join("SKILL.md"), "description: v1")?;

            // Copy-deploy demo-skill into a project (deploy_modes => Copy).
            let project_path = temp_root.join("workspace").join("copy-project");
            std::fs::create_dir_all(&project_path)?;
            let project_path_str = project_path.to_string_lossy().to_string();

            let claude_profile = crate::agents::list_profiles()
                .into_iter()
                .find(|p| p.id == "claude")
                .expect("claude profile must exist");
            let mut deploy_modes = HashMap::new();
            deploy_modes.insert(
                claude_profile.project_skills_rel.clone(),
                ProjectDeployMode::Copy,
            );
            let skills_list = SkillsList {
                agents: HashMap::from([("claude".to_string(), vec!["demo-skill".to_string()])]),
                deploy_modes,
                updated_at: chrono::Utc::now().to_rfc3339(),
            };
            register_project(&project_path_str)?;
            let project_name = ensure_project_root_exists(&project_path_str)
                .ok()
                .and_then(|_| {
                    list_projects()
                        .into_iter()
                        .find(|p| p.path == project_path_str)
                        .map(|p| p.name)
                })
                .expect("registered project must resolve a name");
            save_skills_list(&project_name, &skills_list)?;
            full_sync(&project_path_str, &skills_list, None)?;

            let deployed = project_path
                .join(&claude_profile.project_skills_rel)
                .join("demo-skill")
                .join("SKILL.md");
            assert!(
                deployed.is_file() && !ss_core::infra::fs_ops::is_link(&deployed),
                "expected a real copied file, not a symlink"
            );
            assert_eq!(std::fs::read_to_string(&deployed)?, "description: v1");

            // A second project that does NOT use the skill must be untouched.
            let other_path = temp_root.join("workspace").join("other-project");
            std::fs::create_dir_all(&other_path)?;
            register_project(&other_path.to_string_lossy())?;

            // Update the hub content, then cascade.
            std::fs::write(hub_skill.join("SKILL.md"), "description: v2-updated")?;
            let summary = cascade_skill_update_to_projects(&["demo-skill".to_string()]);

            assert_eq!(
                std::fs::read_to_string(&deployed)?,
                "description: v2-updated",
                "copy-deployed skill should be refreshed to new hub content"
            );
            assert!(
                summary
                    .projects_updated
                    .iter()
                    .any(|name| name.contains("copy-project")),
                "cascade summary should report the refreshed project, got {:?}",
                summary.projects_updated
            );
            assert!(
                !summary
                    .projects_updated
                    .iter()
                    .any(|name| name.contains("other-project")),
                "projects not using the skill must not be reported"
            );
            assert!(summary.failures.is_empty());

            // Strict cascades must surface a referenced copy whose hub source
            // vanished instead of silently accepting a stale deployment.
            let mut missing_source_list = skills_list.clone();
            missing_source_list
                .agents
                .get_mut("claude")
                .unwrap()
                .push("missing-hub".to_string());
            save_skills_list(&project_name, &missing_source_list)?;
            let missing_copy = project_path
                .join(&claude_profile.project_skills_rel)
                .join("missing-hub");
            std::fs::create_dir_all(&missing_copy)?;
            std::fs::write(missing_copy.join("SKILL.md"), "description: stale")?;
            crate::deployment::ownership::mark_copy_for_test(&missing_copy, "missing-hub");

            let failed = cascade_skill_update_to_projects(&["missing-hub".to_string()]);
            assert!(
                failed
                    .failures
                    .iter()
                    .any(|failure| failure.contains("hub source is missing")),
                "strict cascade must expose copy reconciliation failures: {:?}",
                failed.failures
            );

            Ok(())
        })();

        match previous_home {
            Some(value) => set_env("HOME", value),
            None => remove_env("HOME"),
        }
        #[cfg(windows)]
        match previous_userprofile {
            Some(value) => set_env("USERPROFILE", value),
            None => remove_env("USERPROFILE"),
        }
        let _ = std::fs::remove_dir_all(&temp_root);

        result
    }

    fn make_temp_root(suffix: &str) -> Result<PathBuf> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("failed to read system time")?
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "skillstar-project-manifest-{}-{}-{}",
            suffix,
            std::process::id(),
            stamp
        ));
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("failed to create temp dir: {}", dir.display()))?;
        Ok(dir)
    }
}
