//! Native repository and skill queries for a marketplace publisher.

use super::marketplace::{SkillList, ensure_runtime, snapshot_list};
use nsh_core::JsonValue;
use nsh_core::prelude::*;
use ss_marketplace::PublisherRepo;
use ss_marketplace::snapshot::{
    LocalFirstResult, get_publisher_repos_local, get_repo_skills_local, repo_description_progress,
    repo_description_running, reread_repo_skills_local,
};

use nsh_core::element::__private::JsonMap;

/// The publisher-detail seam (`MarketplacePublisher` in TSX).
#[module]
pub struct MarketplacePublisher;

fn repos_result(scope: &str, result: LocalFirstResult<Vec<PublisherRepo>>) -> JsonValue {
    snapshot_list(scope, result, |repo| {
        serde_json::json!({
            "repo": repo.repo,
            "source": repo.source,
            "skillCount": repo.skill_count,
            "installsLabel": repo.installs_label,
            "installs": repo.installs,
        })
    })
}

#[module]
impl MarketplacePublisher {
    /// One publisher's repo board — the hero's dataset
    /// (`get_publisher_repos_local`, publisher/mod.rs). Read-only
    /// local-first. Resolves `{data: [{repo, source, skillCount,
    /// installsLabel, installs}…], snapshotStatus, snapshotUpdatedAt,
    /// error}`.
    pub async fn publisher_repos(publisher_name: String) -> Result<JsonValue, String> {
        ensure_runtime().await?;
        let scope = format!("publisher_repos:{publisher_name}");
        get_publisher_repos_local(&publisher_name)
            .await
            .map(|result| repos_result(&scope, result))
            .map_err(|err| format!("{err:#}"))
    }

    /// One repo's skill grid (`get_repo_skills_local`, publisher/mod.rs
    /// `load_repo_skills_with`). Read-only local-first; also kicks the
    /// domain's background description round (the page polls
    /// `repo_description_state` and re-reads through `reread_repo_skills`).
    /// Same wire shape as `Marketplace.leaderboard`; drop the answer when the
    /// open repo changed while it was in flight.
    pub async fn repo_skills(source: String) -> Result<JsonValue, String> {
        ensure_runtime().await?;
        let scope = format!("repo_skills:{source}");
        get_repo_skills_local(&source)
            .await
            .map(|result| SkillList::Repository.result(&scope, result))
            .map_err(|err| format!("{err:#}"))
    }

    /// Descriptions only (`reread_repo_skills_local`): pulls rows the
    /// in-flight description round has already written. Does not flip the
    /// grid back to a skeleton and does not start another round.
    pub async fn reread_repo_skills(source: String) -> Result<JsonValue, String> {
        ensure_runtime().await?;
        let scope = format!("repo_skills:{source}");
        reread_repo_skills_local(&source)
            .await
            .map(|result| SkillList::Repository.result(&scope, result))
            .map_err(|err| format!("{err:#}"))
    }

    /// The description round's watermark for `source`
    /// (`repo_description_progress` / `repo_description_running`, sync.rs).
    /// Pure in-process counters: how many description pages this process has
    /// written since the round started, and whether it is still fetching.
    /// Resolves `{progress, running}` — the page polls this instead of
    /// sleeping.
    pub fn repo_description_state(source: String) -> Result<JsonValue, String> {
        let mut map = JsonMap::new();
        map.insert(
            "progress".to_owned(),
            JsonValue::from(repo_description_progress(&source)),
        );
        map.insert(
            "running".to_owned(),
            JsonValue::Bool(repo_description_running(&source)),
        );
        Ok(JsonValue::Object(map))
    }
}

#[cfg(test)]
mod tests {
    use super::{MarketplacePublisher, SkillList};
    use ss_core::types::skill::Skill;

    /// The wire shape the grid paints, built from a fixture through the real
    /// serializer (no IO): the page's `parseSkill` reads exactly these keys.
    #[test]
    fn skill_json_carries_the_fields_the_repo_grid_paints() {
        let mut skill = Skill::from_skills_sh(
            "demo".into(),
            String::new(),
            7,
            "acme".into(),
            "https://github.com/acme/skills".into(),
        );
        skill.source = Some("acme/skills".into());
        skill.localized_description = Some("已有译文".into());
        skill.called = Some("original-name".into());
        let json = SkillList::Repository.row(&skill, None);
        assert!(json.get("called").is_none());
        assert_eq!(json["localizedDescription"], "已有译文");
        assert_eq!(json["name"].as_str(), Some("demo"));
        assert_eq!(json["description"].as_str(), Some(""));
        assert_eq!(json["stars"].as_u64(), Some(7));
        assert_eq!(json["installed"].as_bool(), Some(false));
        assert_eq!(json["source"].as_str(), Some("acme/skills"));
        assert_eq!(
            json["gitUrl"].as_str(),
            Some("https://github.com/acme/skills")
        );
        assert_eq!(json["upstreamRemoved"].as_bool(), Some(false));
    }

    /// The description-round watermark is the pure sync.rs counters: zero
    /// progress and not running for a source this process never fetched.
    /// (The async `repo_skills` readers need a tokio runtime this crate's
    /// test binary does not link — the bridge is a thin no-branch wrap, and
    /// the live path runs in the nsh UI tests through the real module.)
    #[test]
    fn repo_description_state_reads_the_round_counters() {
        let state = MarketplacePublisher::repo_description_state("nvidia/skills".to_owned())
            .expect("pure counter read");
        assert_eq!(state["progress"].as_u64(), Some(0));
        assert_eq!(state["running"].as_bool(), Some(false));
    }
}
