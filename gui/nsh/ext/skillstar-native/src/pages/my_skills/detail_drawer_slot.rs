//! 抽屉头徽章、上游块文案、
//! 动作脚状态与 agent 开关状态。

use std::collections::{BTreeMap, BTreeSet};

use crate::i18n::{Locale, t, tf};
use crate::pages::my_skills::detail_facts::{UpstreamNote, description_source};
use crate::pages::my_skills::drawer_translate::{ButtonGate, DrawerTranslateState};
use crate::pages::my_skills::extras_strings::etf;
use crate::pages::my_skills::filters::{AgentProfileRecord, SkillRecord};
use crate::pages::my_skills::skill_card_logic::overwrites_local_changes;
use crate::pages::my_skills::updates::{
    SettledUpdateOutcome, show_skill_update_action, skill_update_in_flight,
};

/// `detail_parts.rs upstream_block` 的文案 / 色彩三分支。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamBlockCopy {
    pub title: String,
    pub body: String,
    pub tone: &'static str,
}

pub fn upstream_block_copy(locale: Locale, note: &UpstreamNote) -> UpstreamBlockCopy {
    match note {
        UpstreamNote::Removed { source, folder } => UpstreamBlockCopy {
            title: t(locale, "detailPanel.upstreamRemovedTitle").to_string(),
            body: if source.is_empty() {
                t(locale, "skillCard.upstreamRemovedHint").to_string()
            } else {
                tf(
                    locale,
                    "detailPanel.upstreamRemovedDesc",
                    &[("source", source.as_str()), ("folder", folder.as_str())],
                )
            },
            tone: "danger",
        },
        UpstreamNote::Renamed { from, to } => UpstreamBlockCopy {
            title: t(locale, "skillCard.upstreamRenamed").to_string(),
            body: tf(
                locale,
                "mySkills.updateIdentityChanged",
                &[("name", from.as_str()), ("upstream", to.as_str())],
            ),
            tone: "danger",
        },
        UpstreamNote::LocalEdits { baseline_missing } => UpstreamBlockCopy {
            title: t(locale, "detailPanel.localChangesTitle").to_string(),
            body: t(
                locale,
                if *baseline_missing {
                    "detailPanel.localChangesUnknown"
                } else {
                    "detailPanel.localChanges"
                },
            )
            .to_string(),
            tone: "warn",
        },
    }
}

/// `atHandle`：作者展示带 @（已带则不重复）。
pub fn at_handle(author: &str) -> String {
    if author.starts_with('@') { author.to_string() } else { format!("@{author}") }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerHeaderBadges {
    pub local: bool,
    pub update_available: bool,
    pub called: Option<String>,
}

/// `DrawerHeader` 的三枚徽章：local / updateAvailable / called（异名才显示）。
pub fn drawer_header_badges(locale: Locale, skill: &SkillRecord) -> DrawerHeaderBadges {
    let called = skill
        .called
        .as_deref()
        .filter(|called| !called.is_empty() && *called != skill.name)
        .map(|called| etf(locale, "mySkills.fromCalled", &[("called", called)]));
    DrawerHeaderBadges {
        local: skill.skill_type == crate::pages::my_skills::filters::SkillType::Local,
        update_available: skill.update_available,
        called,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerActionsState {
    pub updating: bool,
    pub show_update: bool,
    pub update_locked: bool,
    pub removing: bool,
    pub overwrites_local: bool,
    pub update_label_key: Option<&'static str>,
}

/// `DrawerActions` 的 computed 集合。
pub fn drawer_actions_state(
    skill: Option<&SkillRecord>,
    busy_token: Option<&str>,
    updating_batch: &BTreeSet<String>,
    settled: Option<&BTreeMap<String, SettledUpdateOutcome>>,
) -> DrawerActionsState {
    let Some(skill) = skill else {
        return DrawerActionsState::default();
    };
    let updating = skill_update_in_flight(skill, busy_token, updating_batch);
    let show_update = show_skill_update_action(skill, settled);
    let removing = busy_token == Some(format!("uninstall:{}", skill.name).as_str());
    let overwrites_local = overwrites_local_changes(skill);
    let update_label_key = if show_update {
        Some(if updating {
            "common.updating"
        } else if overwrites_local {
            "skillCard.updateOverwritesLocal"
        } else {
            "common.update"
        })
    } else {
        None
    };
    DrawerActionsState {
        updating,
        show_update,
        update_locked: updating || busy_token.is_some(),
        removing,
        overwrites_local,
        update_label_key,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentSectionState {
    pub targetable: Vec<AgentProfileRecord>,
    pub all_on: bool,
    pub busy_master: bool,
}

/// `AgentSection` 的 computed 集合。
pub fn agent_section_state(
    skill: &SkillRecord,
    agents: &[AgentProfileRecord],
    pending: &BTreeSet<String>,
) -> AgentSectionState {
    let targetable: Vec<AgentProfileRecord> =
        agents.iter().filter(|agent| agent.targetable).cloned().collect();
    let links: BTreeSet<&str> = skill.agent_links.iter().map(String::as_str).collect();
    let all_on = !targetable.is_empty()
        && targetable.iter().all(|agent| {
            links.contains(agent.id.as_str()) || links.contains(agent.display_name.as_str())
        });
    let prefix = format!("{}::", skill.name);
    let busy_master = pending.iter().any(|key| key.starts_with(&prefix));
    AgentSectionState { targetable, all_on, busy_master }
}

/// `DrawerAgentRow` 的 linked：agent_links 含 id 或 displayName。
pub fn drawer_agent_linked(skill: &SkillRecord, agent: &AgentProfileRecord) -> bool {
    skill
        .agent_links
        .iter()
        .any(|link| link == &agent.id || link == &agent.display_name)
}

#[derive(Clone, Debug)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct DrawerDescriptionInputs<'a> {
    pub skill: Option<&'a SkillRecord>,
    pub choices: &'a BTreeMap<String, bool>,
    pub descriptions_enabled: bool,
    pub needs: bool,
    pub blocked: bool,
    pub lookup: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct DrawerDescriptionState {
    pub source: Option<String>,
    pub showing: bool,
    pub shown: String,
    pub translated: bool,
    pub gate: ButtonGate,
    pub failure: Option<String>,
    pub show_retry: bool,
    pub translate_tip_key: &'static str,
}

/// `DescriptionSection` 的 computed：原文、译文展示态、按钮门与失败行。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn drawer_description_state(
    locale: Locale,
    inputs: &DrawerDescriptionInputs<'_>,
    session: &DrawerTranslateState,
) -> DrawerDescriptionState {
    let source = inputs.skill.and_then(description_source);
    let showing = inputs.skill.is_some_and(|skill| {
        session.resolve_translate(inputs.choices.get(&skill.name).copied(), inputs.descriptions_enabled)
    });
    let shown = source
        .as_deref()
        .map(|src| session.description_line(src, showing, inputs.lookup))
        .unwrap_or_default();
    let translated = source.as_deref().is_some_and(|src| shown != src);
    let gate = source
        .as_deref()
        .map(|src| session.button_gate(src, showing, inputs.needs, inputs.blocked, inputs.lookup))
        .unwrap_or_default();
    let failure = if showing {
        source.as_deref().and_then(|src| {
            session.failure_line(Some(src), inputs.blocked, inputs.needs, inputs.lookup, locale)
        })
    } else {
        None
    };
    let show_retry = showing
        && source.as_deref().is_some_and(|src| {
            session.transport_failed.as_deref() == Some(src.trim()) && !translated
        });
    DrawerDescriptionState {
        source,
        showing,
        shown,
        translated,
        gate,
        failure,
        show_retry,
        translate_tip_key: if showing { "detailPanel.showOriginal" } else { "detailPanel.translate" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_block_copy_covers_three_kinds() {
        let removed = upstream_block_copy(
            Locale::En,
            &UpstreamNote::Removed { source: "o/r".into(), folder: "f".into() },
        );
        assert_eq!(removed.tone, "danger");
        assert!(removed.body.contains("o/r"));
        let renamed = upstream_block_copy(
            Locale::En,
            &UpstreamNote::Renamed { from: "a".into(), to: "b".into() },
        );
        assert!(renamed.body.contains("a") && renamed.body.contains("b"));
        let edits = upstream_block_copy(Locale::En, &UpstreamNote::LocalEdits { baseline_missing: true });
        assert_eq!(edits.tone, "warn");
        assert_eq!(at_handle("@a"), "@a");
        assert_eq!(at_handle("a"), "@a");
    }

    #[test]
    fn header_badges_and_actions_state() {
        let skill = SkillRecord {
            name: "s".into(),
            called: Some("old".into()),
            update_available: true,
            ..Default::default()
        };
        let badges = drawer_header_badges(Locale::En, &skill);
        assert!(badges.called.is_some());
        assert!(badges.update_available);
        let batch = BTreeSet::from(["s".to_string()]);
        let state = drawer_actions_state(Some(&skill), Some("s"), &batch, None);
        assert!(state.updating && state.show_update && state.update_locked);
        assert_eq!(state.update_label_key, Some("common.updating"));
    }

    #[test]
    fn drawer_description_state_tracks_translation_and_retry() {
        let skill = SkillRecord {
            name: "s".into(),
            description: "hello".into(),
            ..Default::default()
        };
        let choices = BTreeMap::new();
        let inputs = DrawerDescriptionInputs {
            skill: Some(&skill),
            choices: &choices,
            descriptions_enabled: true,
            needs: true,
            blocked: false,
            lookup: Some("你好"),
        };
        let session = DrawerTranslateState::default();
        let state = drawer_description_state(Locale::En, &inputs, &session);
        assert!(state.showing && state.translated);
        assert_eq!(state.shown, "你好");
        assert_eq!(state.translate_tip_key, "detailPanel.showOriginal");
        let inputs_no_lookup = DrawerDescriptionInputs { lookup: None, ..inputs };
        let failed = DrawerTranslateState {
            transport_failed: Some("hello".into()),
            ..Default::default()
        };
        let retry = drawer_description_state(Locale::En, &inputs_no_lookup, &failed);
        assert!(retry.show_retry);
        assert!(retry.failure.is_some());
    }

    #[test]
    fn agent_section_state_and_linked() {
        let skill = SkillRecord { name: "s".into(), agent_links: vec!["a".into()], ..Default::default() };
        let agents = vec![
            AgentProfileRecord { id: "a".into(), display_name: "A".into(), targetable: true, ..Default::default() },
            AgentProfileRecord { id: "b".into(), display_name: "B".into(), targetable: true, ..Default::default() },
        ];
        let state = agent_section_state(&skill, &agents, &BTreeSet::from(["s::x".to_string()]));
        assert_eq!(state.targetable.len(), 2);
        assert!(!state.all_on);
        assert!(state.busy_master);
        assert!(drawer_agent_linked(&skill, &agents[0]));
        assert!(!drawer_agent_linked(&skill, &agents[1]));
    }
}
