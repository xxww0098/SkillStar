//! Read side of installed skills under the D-081 canonical layout.
//!
//! Skills live as real copies in `~/.skillstar/data/skills/installed/<name>`; provenance comes
//! from the install lock (`skill_lock`). Update badges are a `update_state`
//! projection refreshed by comparing lock hashes against upstream trees.

use crate::agents::{self as agent_profile, AgentProfile};
pub use crate::update_state::SkillUpdateState;
use crate::{local_skill, skill_lock, update_state};
use anyhow::Result;
use ss_core::types::{
    Skill, SkillCategory, SkillType, UpstreamChange, extract_github_source_from_url,
    extract_skill_description,
};
use std::collections::HashSet;
use std::sync::{LazyLock, RwLock};
use tracing::warn;

#[derive(Default)]
struct SkillCache {
    revision: u64,
    skills: Option<Vec<Skill>>,
}

impl SkillCache {
    fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.skills = None;
    }

    fn store(&mut self, revision: u64, skills: &[Skill]) {
        // An install may have committed while the filesystem scan was in flight.
        if revision == self.revision {
            self.skills = Some(skills.to_vec());
        }
    }
}

static SKILL_CACHE: LazyLock<RwLock<SkillCache>> = LazyLock::new(RwLock::default);

pub fn invalidate_cache() {
    SKILL_CACHE
        .write()
        .unwrap_or_else(|err| err.into_inner())
        .invalidate();
}

pub fn installed_snapshot_markers() -> HashSet<String> {
    let mut markers = HashSet::new();
    for name in crate::installer::installed_names() {
        markers.insert(name.to_ascii_lowercase());
    }
    for (name, entry) in &skill_lock::load().skills {
        markers.insert(name.to_ascii_lowercase());
        if let Some(source) = extract_github_source_from_url(&entry.source_url)
            && !source.is_empty()
        {
            markers.insert(format!(
                "{}/{}",
                source.to_ascii_lowercase(),
                name.to_ascii_lowercase()
            ));
        }
    }
    markers
}

fn apply_cached_update_states(mut skills: Vec<Skill>) -> Vec<Skill> {
    update_state::apply_to(&mut skills);
    let policy = crate::skill_mutation::policy();
    match policy.managed_skill_repositories() {
        Ok(managed) => {
            if !managed.is_empty() {
                for skill in &mut skills {
                    if managed.contains_key(&skill.name.to_ascii_lowercase()) {
                        // A shared channel owns it: its updates come from the
                        // channel flow, never from the generic update badge.
                        skill.update_available = false;
                        skill.upstream_change = None;
                    }
                }
            }
        }
        // Ownership unknown (corrupt or future-versioned registry). The badge
        // is display-only and write paths re-check the gate, so the computed
        // value stays; zeroing every badge silently did real harm.
        Err(error) => {
            warn!(
                target: "skills",
                "Could not read shared-channel ownership while listing Skills; update badges are left as computed: {error:#}"
            );
        }
    }
    skills
}

pub async fn list_installed_skills() -> Result<Vec<Skill>> {
    let revision = {
        let cache = SKILL_CACHE.read().unwrap_or_else(|err| err.into_inner());
        if let Some(skills) = &cache.skills {
            let result = skills.clone();
            drop(cache);
            return Ok(apply_cached_update_states(result));
        }
        cache.revision
    };

    let lock = skill_lock::load();
    let profiles = agent_profile::list_profile_specs();
    let links = AgentLinkReader::new(&profiles);
    let names = crate::installer::installed_names();
    let hub_dir = ss_core::infra::paths::hub_skills_dir();
    let legacy_local_canonical = ss_core::infra::fs_ops::canonicalize_existing_prefix(
        &ss_core::infra::paths::legacy_local_skills_dir(),
    );
    let local_identities = crate::local_identity::read_local_identities_in_parent(&hub_dir);
    let channel_managed: HashSet<String> = crate::skill_mutation::policy()
        .managed_skill_repositories()
        .map(|map| map.into_keys().collect())
        .unwrap_or_default();

    let built: Vec<Skill> = names
        .iter()
        .map(|name| {
            build_installed_skill(
                name,
                lock.skills.get(name),
                &links,
                &lock,
                &channel_managed,
                &local_identities,
                &legacy_local_canonical,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut skills = apply_cached_update_states(built);
    skills.sort_by(|left, right| left.name.cmp(&right.name));

    SKILL_CACHE
        .write()
        .unwrap_or_else(|err| err.into_inner())
        .store(revision, &skills);

    Ok(skills)
}

/// Refresh update badges by comparing the lock's recorded folder hashes with
/// upstream trees (D-081): grouped by source+ref, GitHub API first, temp
/// clone fallback in `session`. Local/bundle sources and channel-owned skills
/// are skipped.
///
/// Findings are committed against the revision taken before the check, so an
/// update applied while the check ran keeps its authoritative result.
pub async fn refresh_skill_updates_in_session(
    session: &crate::git::transport::GitOperationSession,
) -> Result<Vec<SkillUpdateState>> {
    let since = update_state::stamp();
    let policy = crate::skill_mutation::policy();
    let managed = match policy.managed_skill_repositories() {
        Ok(map) => map,
        Err(error) => {
            warn!(
                target: "skills",
                "Could not read shared-channel ownership; skipped update check: {error:#}"
            );
            return Ok(Vec::new());
        }
    };
    let lock = skill_lock::load();
    let mut entries: Vec<(String, skill_lock::SkillLockEntry)> = Vec::new();
    for (name, entry) in lock.skills {
        if !entry.source_type.is_updatable() {
            continue;
        }
        if managed.contains_key(&name.to_ascii_lowercase()) {
            continue; // channel flow owns it
        }
        entries.push((name, entry));
    }

    let verdicts = crate::update::check_upstream(
        &entries,
        crate::update_api::optional_github_api_token().as_deref(),
        session,
    )
    .await;

    let mut measured = Vec::new();
    for (name, entry) in &entries {
        let state = match verdicts.get(name) {
            Some(crate::update::Upstream::Hash(hash)) => {
                let changed = entry.skill_folder_hash.as_deref() != Some(hash.as_str());
                SkillUpdateState {
                    name: name.clone(),
                    update_available: changed,
                    // A rename the last update attempt found stays on record
                    // while the update is still pending.
                    upstream_change: changed
                        .then(|| match update_state::upstream_change(name) {
                            Some(change @ UpstreamChange::IdentityChanged { .. }) => Some(change),
                            _ => crate::install_baseline::local_change(name),
                        })
                        .flatten(),
                }
            }
            Some(crate::update::Upstream::Removed) => SkillUpdateState {
                name: name.clone(),
                update_available: false,
                upstream_change: Some(UpstreamChange::Removed {
                    suggested_local_name: crate::skill_update::divergence::suggested_local_name(
                        name,
                    ),
                    successor: None,
                }),
            },
            // Unknown (network/API failure) keeps the previous state.
            Some(crate::update::Upstream::Unknown) | None => continue,
        };
        measured.push(state);
    }
    let committed = update_state::commit_scan(since, &measured);
    let mut by_name: std::collections::HashMap<String, SkillUpdateState> = committed
        .into_iter()
        .map(|state| (state.name.clone(), state))
        .collect();
    Ok(entries
        .iter()
        .map(|(name, _)| {
            by_name.remove(name).unwrap_or_else(|| SkillUpdateState {
                name: name.clone(),
                update_available: update_state::get(name).unwrap_or(false),
                upstream_change: update_state::upstream_change(name),
            })
        })
        .collect())
}

/// Lock-free skills (local creations, adopted ones) carry no `updated_at`.
/// The canonical directory's mtime stands in so time ordering and the detail
/// column's updated fact still hold for them.
fn dir_mtime_rfc3339(dir: &std::path::Path) -> Option<String> {
    let modified = std::fs::metadata(dir).ok()?.modified().ok()?;
    chrono::DateTime::<chrono::Utc>::from(modified)
        .to_rfc3339()
        .into()
}

fn build_installed_skill(
    name: &str,
    entry: Option<&skill_lock::SkillLockEntry>,
    links: &AgentLinkReader<'_>,
    lock: &skill_lock::SkillLock,
    channel_managed: &HashSet<String>,
    local_identities: &std::collections::HashMap<String, Option<uuid::Uuid>>,
    legacy_local_canonical: &std::path::Path,
) -> Result<Skill> {
    let dir = ss_core::infra::paths::agents_skill_dir(name);
    let description = extract_skill_description(&dir);
    let agent_links = links.for_skill(name);
    let is_local = local_skill::is_local_skill_with(
        name,
        &dir,
        legacy_local_canonical,
        channel_managed,
        &links.library,
        lock,
        local_identities,
    ) || entry.is_some_and(|entry| matches!(entry.source_type, skill_lock::SourceType::Local));
    Ok(Skill {
        name: name.to_string(),
        description,
        localized_description: None,
        skill_type: if is_local {
            SkillType::Local
        } else {
            SkillType::Hub
        },
        stars: 0,
        installed: true,
        update_available: false,
        upstream_change: None,
        last_updated: entry
            .map(|entry| entry.updated_at.clone())
            .filter(|updated| !updated.trim().is_empty())
            .or_else(|| dir_mtime_rfc3339(&dir))
            .unwrap_or_default(),
        git_url: entry
            .map(|entry| entry.source_url.clone())
            .unwrap_or_default(),
        tree_hash: entry.and_then(|entry| entry.skill_folder_hash.clone()),
        category: SkillCategory::None,
        author: None,
        topics: Vec::new(),
        agent_links: Some(agent_links),
        rank: None,
        source: Some(
            entry
                .map(|entry| entry.source.clone())
                .unwrap_or_else(|| name.to_string()),
        ),
        called: links
            .library
            .skills
            .get(name)
            .and_then(|e| e.called.clone())
            .or_else(|| {
                entry.and_then(|e| {
                    e.extra
                        .get("called")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
            }),
    })
}

/// Agent links for one Skill, read from disk.
///
/// A freshly installed `Skill` carries no links yet, so callers that deploy and
/// then return the Skill must re-read them here instead of guessing.
pub fn agent_links_for(skill_name: &str) -> Vec<String> {
    AgentLinkReader::new(&agent_profile::list_profile_specs()).for_skill(skill_name)
}

struct CachedDir {
    path: std::path::PathBuf,
    entries: HashSet<String>,
}

struct ProfileMeta<'a> {
    profile: &'a AgentProfile,
    is_canonical_root: bool,
    is_shared_agents_root: bool,
    reads_shared_agents_skills: bool,
    dir_idx: Option<usize>,
}

/// One consistent set of deployment records per list or deck refresh.
/// Pre-canonicalizes all managed roots and reads each existing agent directory
/// once instead of issuing tens of thousands of `realpath`/`lstat` syscalls.
pub struct AgentLinkReader<'a> {
    library: crate::library::SkillLibrary,
    roots: crate::deployment::ownership::ManagedRoots,
    profiles_meta: Vec<ProfileMeta<'a>>,
    dirs: Vec<CachedDir>,
    shared_dir_idx: Option<usize>,
    ownership_cache:
        std::cell::RefCell<std::collections::HashMap<(usize, String), bool>>,
}

impl<'a> AgentLinkReader<'a> {
    pub fn new(profiles: &'a [AgentProfile]) -> Self {
        let library = crate::library::load();
        let roots = crate::deployment::ownership::ManagedRoots::current();
        let shared_root_raw = agent_profile::shared_agents_skills_dir();
        let shared_root_canonical =
            ss_core::infra::fs_ops::canonicalize_existing_prefix(&shared_root_raw);

        let mut dirs: Vec<CachedDir> = Vec::new();
        let mut dir_map: std::collections::HashMap<std::path::PathBuf, usize> =
            std::collections::HashMap::new();

        let register_dir = |dirs: &mut Vec<CachedDir>,
                            dir_map: &mut std::collections::HashMap<std::path::PathBuf, usize>,
                            raw: &std::path::Path,
                            canonical: &std::path::Path|
         -> Option<usize> {
            if let Some(&idx) = dir_map.get(canonical) {
                return Some(idx);
            }
            let Ok(read_dir) = std::fs::read_dir(raw) else {
                return None;
            };
            let mut entries = HashSet::new();
            for entry in read_dir.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && !name.starts_with('.')
                {
                    entries.insert(name.to_string());
                }
            }
            let idx = dirs.len();
            dirs.push(CachedDir {
                path: raw.to_path_buf(),
                entries,
            });
            dir_map.insert(canonical.to_path_buf(), idx);
            Some(idx)
        };

        let shared_dir_idx =
            register_dir(&mut dirs, &mut dir_map, &shared_root_raw, &shared_root_canonical);

        let mut profiles_meta = Vec::with_capacity(profiles.len());
        for profile in profiles {
            if !profile.has_global_skills() {
                continue;
            }
            let resolved =
                ss_core::infra::fs_ops::canonicalize_existing_prefix(&profile.global_skills_dir);
            let is_canonical_root =
                resolved == roots.canonical_root || resolved.starts_with(&roots.canonical_root);
            let is_shared_agents_root = resolved == shared_root_canonical;
            let dir_idx = if is_canonical_root {
                None
            } else {
                register_dir(&mut dirs, &mut dir_map, &profile.global_skills_dir, &resolved)
            };
            profiles_meta.push(ProfileMeta {
                profile,
                is_canonical_root,
                is_shared_agents_root,
                reads_shared_agents_skills: agent_profile::agent_reads_shared_agents_skills(
                    &profile.id,
                ),
                dir_idx,
            });
        }

        Self {
            library,
            roots,
            profiles_meta,
            dirs,
            shared_dir_idx,
            ownership_cache: std::cell::RefCell::new(std::collections::HashMap::new()),
        }
    }

    fn is_dir_entry_active(&self, dir_idx: Option<usize>, skill_name: &str) -> bool {
        let Some(idx) = dir_idx else {
            return false;
        };
        let dir = &self.dirs[idx];
        if !dir.entries.contains(skill_name) {
            return false;
        }
        if let Some(&cached) = self
            .ownership_cache
            .borrow()
            .get(&(idx, skill_name.to_string()))
        {
            return cached;
        }
        let target = dir.path.join(skill_name);
        let owned = crate::deployment::ownership::owned_deployment_with_roots(
            &target,
            skill_name,
            &self.roots,
        );
        let active = crate::deployment::shared_coord::is_active_shared_disk_state(owned);
        self.ownership_cache
            .borrow_mut()
            .insert((idx, skill_name.to_string()), active);
        active
    }

    fn any_shared_root_desirer(
        &self,
        skill_name: &str,
        require_enabled_or_non_shared: bool,
    ) -> bool {
        let Some(entry) = self.library.skills.get(skill_name) else {
            return false;
        };
        entry.desired_agents.iter().any(|id| {
            let Some(meta) = self
                .profiles_meta
                .iter()
                .find(|m| m.is_shared_agents_root && m.profile.id == *id)
            else {
                return false;
            };
            if !require_enabled_or_non_shared {
                return true;
            }
            meta.profile.enabled
                || entry
                    .applied
                    .get(id)
                    .is_some_and(|rec| rec.mode != "shared")
        })
    }

    /// Display names of the Agents that see `skill_name`: those holding a
    /// SkillStar deployment of it, plus Agents that read the canonical root
    /// directly while the canonical folder exists (served by the root itself; their
    /// toggle reports `canonical_root_agent` instead of unlinking).
    pub fn for_skill(&self, skill_name: &str) -> Vec<String> {
        let mut links = Vec::with_capacity(2);
        let canonical_present = self.roots.canonical_root.join(skill_name).exists();
        let entry = self.library.skills.get(skill_name);
        let shared_tracked = self.any_shared_root_desirer(skill_name, false);
        let shared_active = self.is_dir_entry_active(self.shared_dir_idx, skill_name)
            && self.any_shared_root_desirer(skill_name, true);

        for meta in &self.profiles_meta {
            let visible = if meta.is_canonical_root {
                canonical_present
            } else {
                let physical_active = self.is_dir_entry_active(meta.dir_idx, skill_name);
                if meta.is_shared_agents_root {
                    if shared_tracked {
                        physical_active
                            && entry.is_some_and(|e| {
                                e.desired_agents.iter().any(|id| id == &meta.profile.id)
                            })
                    } else {
                        physical_active
                    }
                } else {
                    physical_active
                        || (meta.profile.enabled
                            && meta.reads_shared_agents_skills
                            && shared_active
                            && entry.is_some_and(|e| {
                                e.desired_agents.iter().any(|id| id == &meta.profile.id)
                            }))
                }
            };
            if visible {
                links.push(meta.profile.display_name.clone());
            }
        }
        links
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_scan_cannot_repopulate_an_invalidated_snapshot() {
        let mut cache = SkillCache::default();
        let before = cache.revision;
        cache.invalidate();
        cache.store(before, &[]);
        assert!(cache.skills.is_none());
        cache.store(cache.revision, &[]);
        assert!(cache.skills.is_some());
    }

    #[tokio::test]
    async fn local_creation_reaches_the_next_deck_picker_after_a_cached_read() {
        let _sandbox = crate::test_sandbox::Sandbox::new();
        invalidate_cache();
        assert!(list_installed_skills().await.unwrap().is_empty());
        crate::local_skill::create("deck-candidate", None).unwrap();
        let candidates = list_installed_skills().await.unwrap();
        assert!(
            candidates
                .iter()
                .any(|skill| skill.name == "deck-candidate")
        );
        invalidate_cache();
    }

    #[test]
    fn listed_skills_carry_the_recorded_update_state() {
        let _guard = crate::lock_test_env();
        update_state::reset_for_test();

        update_state::commit_scan(
            update_state::stamp(),
            &[
                SkillUpdateState {
                    name: "recorded-update".to_string(),
                    update_available: true,
                    upstream_change: None,
                },
                SkillUpdateState {
                    name: "recorded-current".to_string(),
                    update_available: false,
                    upstream_change: None,
                },
            ],
        );

        let mut unknown = ss_core::types::Skill {
            name: "unknown".to_string(),
            description: String::new(),
            localized_description: None,
            skill_type: SkillType::Hub,
            stars: 0,
            installed: true,
            update_available: false,
            upstream_change: None,
            last_updated: String::new(),
            git_url: String::new(),
            tree_hash: None,
            category: SkillCategory::None,
            author: None,
            topics: Vec::new(),
            agent_links: Some(Vec::new()),
            rank: None,
            source: None,
            called: None,
        };
        unknown.name = "unknown".to_string();
        let skills = apply_cached_update_states(vec![
            {
                let mut s = unknown.clone();
                s.name = "recorded-update".to_string();
                s
            },
            unknown,
        ]);

        assert!(skills[0].update_available);
        assert!(
            !skills[1].update_available,
            "unscanned skills stay as built"
        );
    }
}
