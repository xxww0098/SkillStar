//! Native commands consumed by the deck detail drawer.

use super::skill_cards::{SkillCards, run_link_job};
use nsh_core::{JsonValue, prelude::*};
use ss_skills::workflows::skill_group_links;

/// The deck-detail-drawer seam (`SkillCardsDrawer` in TSX).
#[module]
pub struct SkillCardsDrawer;

#[module]
impl SkillCardsDrawer {
    /// Link (`enable` true) or unlink every installed member of the deck
    /// `deckId` on the agent `agentId`, then record the deck's rail for that
    /// agent — `skill_group_links::set_deck_agent` (the drawer's per-agent
    /// switch, detail_drawer.rs `toggle_agent_for_deck`). The rail keeps its
    /// old state for the agent when every link attempt failed or was
    /// skipped. Resolves with the link report the notice assembler reads.
    pub async fn set_deck_agent(
        deck_id: String,
        agent_id: String,
        enable: bool,
    ) -> Result<JsonValue, String> {
        SkillCards::toggle_deck_agent(deck_id, agent_id, enable).await
    }

    /// Deploy-all: link the deck `deckId` into every enabled global agent
    /// and add each agent that received at least one skill to the rail —
    /// `skill_group_links::link_deck_to_enabled_agents` (the drawer's
    /// 「全部链接」 button, detail_drawer.rs `deploy_all_for_deck`). The
    /// batch the card footer cannot express. Resolves with the link report.
    pub async fn link_deck_to_enabled_agents(deck_id: String) -> Result<JsonValue, String> {
        run_link_job(move || skill_group_links::link_deck_to_enabled_agents(&deck_id)).await
    }

    /// Duplicate the deck `deckId` (`skill_group::duplicate_group`, the
    /// drawer's more-menu 「复制卡组」). Resolves with the copy's id.
    pub async fn duplicate_deck(deck_id: String) -> Result<JsonValue, String> {
        SkillCards::duplicate_deck(deck_id).await
    }

    /// Delete the deck `deckId` (`skill_group::delete_group`, the drawer's
    /// more-menu 「删除卡组…」 after the name-confirm dialog). Hub skills
    /// stay intact — the domain only drops the group record. Resolves when
    /// the store is written.
    pub async fn delete_deck(deck_id: String) -> Result<(), String> {
        SkillCards::delete_deck(deck_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::SkillCardsDrawer;
    use ss_skills::skill_group;

    use crate::test_support::IsolatedDataDir;

    fn seed_deck(members: &[&str]) -> skill_group::SkillGroup {
        skill_group::create_group(
            "demo".into(),
            "A deck under test".into(),
            "\u{1f4bb}".into(),
            members.iter().map(|m| m.to_string()).collect(),
            Default::default(),
        )
        .expect("seed deck")
    }

    #[tokio::test(flavor = "current_thread")]
    async fn drawer_jobs_write_the_store() {
        let _iso = IsolatedDataDir::new();
        let group = seed_deck(&["alpha"]);

        // Duplicate: the copy lands beside its source with the same members.
        let copy_id = SkillCardsDrawer::duplicate_deck(group.id.clone())
            .await
            .expect("duplicate in the isolated store");
        let copy_id = copy_id
            .as_str()
            .expect("duplicate returns the new id")
            .to_owned();
        assert_ne!(copy_id, group.id);
        assert_eq!(skill_group::list_groups().len(), 2);

        // The rail toggle on a deck with no installed members still records
        // the rail (nothing was attempted for the agent — `rail_may_change`),
        // the domain rule the drawer's switch relies on.
        let report = SkillCardsDrawer::set_deck_agent(group.id.clone(), "claude".into(), true)
            .await
            .expect("toggle is not an error on an empty install");
        assert_eq!(report["applied"].as_array().map(Vec::len), Some(0));
        assert_eq!(report["skipped"].as_array().map(Vec::len), Some(0));
        assert_eq!(report["failed"].as_array().map(Vec::len), Some(0));
        let links = skill_group::list_groups()[0]
            .agent_links
            .clone()
            .unwrap_or_default();
        assert!(links.iter().any(|id| id == "claude"), "rail recorded");

        // Toggling back off clears the rail entry the same way.
        SkillCardsDrawer::set_deck_agent(group.id.clone(), "claude".into(), false)
            .await
            .expect("untoggle");
        let links = skill_group::list_groups()[0]
            .agent_links
            .clone()
            .unwrap_or_default();
        assert!(!links.iter().any(|id| id == "claude"), "rail cleared");

        // Deploy-all with no enabled agents is a no-op, never an error.
        let report = SkillCardsDrawer::link_deck_to_enabled_agents(group.id.clone())
            .await
            .expect("deploy-all without agents is not an error");
        assert_eq!(report["applied"].as_array().map(Vec::len), Some(0));
        assert_eq!(report["skipped"].as_array().map(Vec::len), Some(0));
        assert_eq!(report["failed"].as_array().map(Vec::len), Some(0));

        // Delete: the round trip empties the store (Hub skills untouched —
        // the domain only drops group records).
        SkillCardsDrawer::delete_deck(copy_id)
            .await
            .expect("delete the copy");
        SkillCardsDrawer::delete_deck(group.id)
            .await
            .expect("delete the original");
        assert!(skill_group::list_groups().is_empty());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn missing_deck_jobs_surface_the_domain_error() {
        let _iso = IsolatedDataDir::new();
        let copy = SkillCardsDrawer::duplicate_deck("no-such-deck".into())
            .await
            .unwrap_err();
        let delete = SkillCardsDrawer::delete_deck("no-such-deck".into())
            .await
            .unwrap_err();
        assert!(copy.contains("no-such-deck"), "{copy}");
        assert!(delete.contains("no-such-deck"), "{delete}");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn busy_transaction_rejects_drawer_link_before_writing() {
        let _iso = IsolatedDataDir::new();
        let group = seed_deck(&["alpha"]);
        let _busy =
            ss_skills::skill_update::try_acquire_update_transaction_lock(std::time::Duration::ZERO)
                .unwrap();
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            SkillCardsDrawer::set_deck_agent(group.id, "claude".into(), true),
        )
        .await
        .expect("busy deck operations return while the lock is held")
        .unwrap_err();
        assert!(error.contains("skill update transaction lock"), "{error}");
        assert!(
            skill_group::list_groups()[0]
                .agent_links
                .as_deref()
                .unwrap_or_default()
                .is_empty()
        );
    }
}
