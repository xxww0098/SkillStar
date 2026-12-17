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
    let mut lookup_failures = 0usize;
    let mut first_failure: Option<String> = None;
    for skill in &mut skills {
        match policy.managed_repository_for_skill(&skill.name) {
            // A shared channel owns it: its updates come from the channel flow,
            // never from the generic update badge.
            Ok(Some(_)) => {
                skill.update_available = false;
                skill.upstream_change = None;
            }
            Ok(None) => {}
            // Ownership unknown (corrupt or future-versioned registry). The
            // badge is display-only and write paths re-check the gate, so the
            // computed value stays; zeroing every badge silently did real harm.
            Err(error) => {
                lookup_failures += 1;
                first_failure.get_or_insert_with(|| format!("{error:#}"));
            }
        }
    }
    if let Some(error) = first_failure {
        warn!(
            target: "skills",
            failures = lookup_failures,
            "Could not read shared-channel ownership while listing Skills; update badges are left as computed: {error}"
        );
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

    let built: Vec<Skill> = names
        .iter()
        .map(|name| build_installed_skill(name, lock.skills.get(name), &links))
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
    let lock = skill_lock::load();
    let mut entries: Vec<(String, skill_lock::SkillLockEntry)> = Vec::new();
    for (name, entry) in lock.skills {
        if !entry.source_type.is_updatable() {
            continue;
        }
        match policy.managed_repository_for_skill(&name) {
            Ok(Some(_)) => continue, // channel flow owns it
            Ok(None) => {}
            Err(error) => {
                warn!(
                    target: "skills",
                    "Could not read shared-channel ownership for '{name}'; skipped its update check: {error:#}"
                );
                continue;
            }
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
) -> Result<Skill> {
    let dir = ss_core::infra::paths::agents_skill_dir(name);
    let description = extract_skill_description(&dir);
    let agent_links = links.for_skill(name);
    let is_local = local_skill::is_local_skill(name)
        || entry.is_some_and(|entry| matches!(entry.source_type, skill_lock::SourceType::Local));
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
        called: crate::library::called_name(name).or_else(|| {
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

/// One consistent set of deployment records per list or deck refresh.
pub struct AgentLinkReader<'a> {
    profiles: &'a [AgentProfile],
    library: crate::library::SkillLibrary,
}
impl<'a> AgentLinkReader<'a> {
    pub fn new(profiles: &'a [AgentProfile]) -> Self {
        Self {
            profiles,
            library: crate::library::load(),
        }
    }
    /// Display names of the Agents that see `skill_name`: those holding a
    /// SkillStar deployment of it, plus Agents that read the canonical root
    /// directly while the canonical folder exists (served by the root itself; their
    /// toggle reports `canonical_root_agent` instead of unlinking).
    pub fn for_skill(&self, skill_name: &str) -> Vec<String> {
        let mut links = Vec::with_capacity(2); // most skills link to 1-2 agents
        let canonical_present = ss_core::infra::paths::agents_skills_root()
            .join(skill_name)
            .exists();
        let profiles = self.profiles;
        for profile in profiles {
            if !profile.has_global_skills() {
                continue;
            }
            let visible = if crate::deployment::targets_canonical_root(&profile.global_skills_dir) {
                canonical_present
            } else {
                crate::deployment::shared_coord::is_skill_visible_for_profile(
                    profile,
                    skill_name,
                    &self.library,
                    profiles,
                )
            };
            if visible {
                links.push(profile.display_name.clone());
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
