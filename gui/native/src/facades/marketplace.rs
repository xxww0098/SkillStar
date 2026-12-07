//! Native marketplace queries and installation commands for the nsh market page.

use nsh_core::JsonValue;
use nsh_core::prelude::*;
use ss_core::types::skill::{OfficialPublisher, Skill, SkillCategory, UpstreamChange};
use ss_marketplace::snapshot::{
    self as market_snapshot, LocalFirstResult, get_leaderboard_local, get_publishers_local,
    search_local, sync_marketplace_scope,
};

use nsh_core::element::__private::JsonMap;

/// The marketplace seam (`Marketplace` in TSX).
#[module]
pub struct Marketplace;

pub(super) enum SkillList {
    Catalog,
    Repository,
}

impl SkillList {
    pub(super) fn result(&self, scope: &str, result: LocalFirstResult<Vec<Skill>>) -> JsonValue {
        let config = ss_core::translation::load_config().ok();
        snapshot_list(scope, result, |skill| self.row(skill, config.as_ref()))
    }

    pub(super) fn row(
        &self,
        skill: &Skill,
        config: Option<&ss_core::translation::TranslationConfig>,
    ) -> JsonValue {
        let mut fields = super::skill_row::fields(skill, config);
        let category = match skill.category {
            SkillCategory::Hot => "hot",
            SkillCategory::Popular => "popular",
            SkillCategory::Rising => "rising",
            SkillCategory::New => "new",
            SkillCategory::None => "none",
        };
        fields.insert("category".into(), category.into());
        let removed = matches!(skill.upstream_change, Some(UpstreamChange::Removed { .. }));
        fields.insert("upstreamRemoved".into(), removed.into());
        if matches!(self, Self::Catalog)
            && let Some(name) = &skill.called
        {
            fields.insert("called".into(), name.as_str().into());
        }
        JsonValue::Object(fields)
    }
}

pub(super) fn snapshot_list<T>(
    scope: &str,
    result: LocalFirstResult<Vec<T>>,
    row: impl FnMut(&T) -> JsonValue,
) -> JsonValue {
    let error = result.error.map(|detail| {
        serde_json::json!({
            "kind": result.snapshot_status, "scope": scope, "detail": detail,
        })
    });
    let mut envelope = serde_json::json!({
        "snapshotStatus": result.snapshot_status,
        "snapshotUpdatedAt": result.snapshot_updated_at,
        "error": error,
    });
    envelope["data"] = JsonValue::Array(result.data.iter().map(row).collect());
    envelope
}

fn publishers_result(scope: &str, result: LocalFirstResult<Vec<OfficialPublisher>>) -> JsonValue {
    snapshot_list(scope, result, |publisher| {
        serde_json::json!({
            "name": publisher.name,
            "repo": publisher.repo,
            "repoCount": publisher.repo_count,
            "skillCount": publisher.skill_count,
            "url": publisher.url,
        })
    })
}

/// Standalone nsh sessions can reach the bridge before the product host initializes it.
pub(super) async fn ensure_runtime() -> Result<(), String> {
    blocking(ss_app::bootstrap::init_marketplace_snapshot)
        .await
        .map_err(|join| format!("runtime init task failed: {join}"))?
        .map_err(|err| format!("{err:#}"))
}

#[module]
impl Marketplace {
    /// One leaderboard read — the all/trending/hot tabs
    /// (`get_leaderboard_local`, mod.rs `refresh` query-empty branch).
    /// Read-only local-first: falls back to remote inside the domain.
    /// Resolves `{data, snapshotStatus, snapshotUpdatedAt, error}`.
    pub async fn leaderboard(category: String) -> Result<JsonValue, String> {
        ensure_runtime().await?;
        let scope = format!(
            "leaderboard_{}",
            if category.trim().is_empty() {
                "all".to_owned()
            } else {
                category.trim().to_ascii_lowercase()
            }
        );
        get_leaderboard_local(&category)
            .await
            .map(|result| SkillList::Catalog.result(&scope, result))
            .map_err(|err| format!("{err:#}"))
    }

    /// One search read (`search_local`, limit 50 like mod.rs). Read-only
    /// local-first; the search seed write happens on `sync_scope`, not here.
    /// Same result shape as `leaderboard`.
    pub async fn search(query: String) -> Result<JsonValue, String> {
        ensure_runtime().await?;
        let scope = format!("search_seed:{}", query.trim().to_ascii_lowercase());
        search_local(&query, Some(50))
            .await
            .map(|result| SkillList::Catalog.result(&scope, result))
            .map_err(|err| format!("{err:#}"))
    }

    /// The official publishers list (`get_publishers_local`, the Official
    /// tab's dataset). Read-only local-first. Same result shape with
    /// publisher rows: `{name, repo, repoCount, skillCount, url}`.
    pub async fn publishers() -> Result<JsonValue, String> {
        ensure_runtime().await?;
        get_publishers_local()
            .await
            .map(|result| publishers_result("official_publishers", result))
            .map_err(|err| format!("{err:#}"))
    }

    /// Sync one scope into the local snapshot (`sync_marketplace_scope`,
    /// the toolbar refresh and the banner retry). The scope string comes
    /// from `scope_for`. Also kicks the domain's background description
    /// backfill — the page re-reads once more ~8s later to pick it up
    /// (mod.rs `SYNC_BACKFILL_RELOAD`).
    pub async fn sync_scope(scope: String) -> Result<(), String> {
        ensure_runtime().await?;
        sync_marketplace_scope(&scope)
            .await
            .map(|_| ())
            .map_err(|err| format!("{err:#}"))
    }

    /// Install a skill from its git URL (`GitSkillFacade::install_skill`,
    /// the market card's install action). Runs on the blocking pool like
    /// the GPUI `spawn_domain` job. Resolves with the installed name.
    pub async fn install_skill(url: String, name: String) -> Result<String, String> {
        blocking(move || {
            ss_skills::git_skill::GitSkillFacade::from_file_store()
                .install_skill(url, Some(name))
                .map(|skill| skill.name)
                .map_err(|err| format!("{err:#}"))
        })
        .await
        .map_err(|join| format!("install task failed: {join}"))?
    }

    /// Uninstall the Skill a market row refers to (`skill_install::uninstall_skill`,
    /// the market card's uninstall action after the confirm). The row carries the
    /// upstream `name` and `source`; the installed folder is not always `name`,
    /// because a taken name makes the installer put the Skill in `<name>-<owner>`,
    /// so the folder is resolved the way the row is marked installed. Runs on the
    /// blocking pool. Resolves with the folder that was removed.
    pub async fn uninstall_skill(source: String, name: String) -> Result<String, String> {
        // When the snapshot runtime cannot be set up, or nothing installed
        // answers for the row, fall back to the row's name: nothing is
        // installed under it, so removing only prunes stale entries.
        let _ = ensure_runtime().await;
        let folder = market_snapshot::installed_folder_for(&source, &name)
            .await
            .unwrap_or(name);
        blocking(move || {
            ss_skills::skill_install::uninstall_skill(&folder)
                .map(|_| folder.clone())
                .map_err(|err| format!("{err:#}"))
        })
        .await
        .map_err(|join| format!("uninstall task failed: {join}"))?
    }

    /// Detect whether the Marketplace search bar holds a pasted install command
    /// (`npx skills add ...`, `skillstar install ...`) or a direct GitHub/Git source.
    /// Returns `{ source, raw, skills, wasCommand }` or `null`.
    pub fn parse_direct_source(query: String) -> JsonValue {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return JsonValue::Null;
        }
        let Ok(parsed) = ss_skills::source_resolver::parse_install_input(trimmed) else {
            return JsonValue::Null;
        };
        if !parsed.was_command && !ss_skills::source_resolver::looks_like_direct_source(trimmed) {
            return JsonValue::Null;
        }
        let mut map = JsonMap::new();
        map.insert("source".to_owned(), JsonValue::String(parsed.source));
        map.insert("raw".to_owned(), JsonValue::String(trimmed.to_owned()));
        map.insert(
            "skills".to_owned(),
            JsonValue::Array(parsed.skills.into_iter().map(JsonValue::String).collect()),
        );
        map.insert("wasCommand".to_owned(), JsonValue::Bool(parsed.was_command));
        JsonValue::Object(map)
    }

    /// Seed sparse local search results (<5 hits, subject to 10-minute cooldown)
    /// into the local marketplace SQLite snapshot.
    pub async fn maybe_seed_search(query: String) -> Result<bool, String> {
        ensure_runtime().await?;
        market_snapshot::maybe_seed_sparse_search(&query)
            .await
            .map_err(|err| format!("{err:#}"))
    }
}

#[cfg(test)]
mod tests {
    use super::Marketplace;
    use ss_core::types::skill::Skill;
    use ss_marketplace::SnapshotStatus;

    #[test]
    fn snapshot_list_preserves_structured_errors_and_nullable_metadata() {
        let render = |status, error| {
            super::snapshot_list(
                "leaderboard_all",
                super::LocalFirstResult {
                    data: vec![7],
                    snapshot_status: status,
                    snapshot_updated_at: None,
                    error,
                },
                |value| (*value).into(),
            )
        };
        let failed = render(SnapshotStatus::ErrorFallback, Some("timeout".into()));
        assert_eq!(
            failed,
            serde_json::json!({
                "data": [7], "snapshotStatus": "error_fallback", "snapshotUpdatedAt": null,
                "error": {"kind": "error_fallback", "scope": "leaderboard_all", "detail": "timeout"}
            })
        );
        assert!(render(SnapshotStatus::Fresh, None)["error"].is_null());
    }

    /// The wire shape every reader resolves with: the four keys and the six
    /// status tags the page's banner vocabulary needs. Built from a fixture
    /// through the real serializer (no IO).
    #[test]
    fn skill_json_carries_the_fields_the_card_paints() {
        let mut skill = Skill::from_skills_sh(
            "demo".into(),
            "A demo skill".into(),
            12,
            "acme".into(),
            "https://github.com/acme/demo".into(),
        );
        skill.rank = Some(3);
        skill.source = Some("acme/demo".into());
        skill.called = Some("原始名".into());
        let json = super::SkillList::Catalog.row(&skill, None);
        assert_eq!(json["name"].as_str(), Some("demo"));
        assert_eq!(json["stars"].as_u64(), Some(12));
        assert_eq!(json["installed"].as_bool(), Some(false));
        assert_eq!(json["rank"].as_u64(), Some(3));
        assert_eq!(json["source"].as_str(), Some("acme/demo"));
        assert_eq!(json["called"].as_str(), Some("原始名"));
        assert_eq!(json["upstreamRemoved"].as_bool(), Some(false));
        assert!(json["description"].as_str().is_some());
    }

    #[test]
    fn parse_direct_source_recognizes_commands_and_direct_repos() {
        let cmd = Marketplace::parse_direct_source(
            "npx skills add vercel-labs/agent-skills --skill find-skills".into(),
        );
        assert_eq!(cmd["source"].as_str(), Some("vercel-labs/agent-skills"));
        assert_eq!(cmd["wasCommand"].as_bool(), Some(true));
        assert_eq!(cmd["skills"][0].as_str(), Some("find-skills"));

        let direct = Marketplace::parse_direct_source("acme/skills".into());
        assert_eq!(direct["source"].as_str(), Some("acme/skills"));
        assert_eq!(direct["wasCommand"].as_bool(), Some(false));

        assert!(Marketplace::parse_direct_source("python linter".into()).is_null());
        assert!(Marketplace::parse_direct_source("   ".into()).is_null());
    }

    #[test]
    fn status_tags_cover_the_six_banner_states() {
        use SnapshotStatus::*;
        for (status, tag) in [
            (Fresh, "fresh"),
            (Stale, "stale"),
            (Seeding, "seeding"),
            (Miss, "miss"),
            (ErrorFallback, "error_fallback"),
            (RemoteError, "remote_error"),
        ] {
            let result = super::LocalFirstResult {
                data: Vec::<String>::new(),
                snapshot_status: status,
                snapshot_updated_at: Some("today".into()),
                error: None,
            };
            let json = super::snapshot_list("search", result, |s| s.as_str().into());
            assert_eq!(json["snapshotStatus"], tag);
            assert_eq!(json["snapshotUpdatedAt"], "today");
        }
    }
}
