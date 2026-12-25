//! skill_cards 的 deck 数据模型与纯判定。
//!
//! 与原 `matchesDeckQuery` 逐字符同款。
//! JSON 收窄（parseDeck / parseSnapshot / parseLinkReport）留给桥接线时再做——
//! 这里的类型就是收窄后的形。

use std::collections::BTreeMap;

use crate::i18n::Locale;
use crate::pages::skill_cards::deck_strings::dtf;

/// `AgentRailProfile`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentRailProfile {
    pub id: String,
    pub display_name: String,
    pub icon: Option<String>,
}

/// `AgentLinkState`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentLinkState {
    None,
    Mixed,
    Linked,
}

impl AgentLinkState {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            AgentLinkState::None => "none",
            AgentLinkState::Mixed => "mixed",
            AgentLinkState::Linked => "linked",
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "none" => Some(AgentLinkState::None),
            "mixed" => Some(AgentLinkState::Mixed),
            "linked" => Some(AgentLinkState::Linked),
            _ => None,
        }
    }
}

/// 一个技能卡组（`ss_skills::skill_group::SkillGroup` 的 serde 字段名）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub skills: Vec<String>,
    pub skill_sources: BTreeMap<String, String>,
    pub default_agent: String,
    /// Agent ids this deck is explicitly linked to; None reads as unlinked.
    pub agent_links: Option<Vec<String>>,
    /// Actual on-disk links per installed member skill.
    pub member_agent_links: Option<BTreeMap<String, Vec<String>>>,
    /// Exact per-agent link state computed from installed members.
    pub agent_link_states: Option<BTreeMap<String, AgentLinkState>>,
    pub created_at: String,
    pub updated_at: String,
}

/// 一次 `SkillCards.snapshot()` 的回包。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckSnapshot {
    pub decks: Vec<DeckRecord>,
    pub installed_skills: Vec<String>,
    pub agents: Vec<AgentRailProfile>,
}

/// `SkillCards.toggle_deck_agent` 的 `AgentLinkReport` 单条问题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkIssue {
    pub agent_id: String,
    pub skill: String,
    pub reason: String,
}

/// `SkillCards.toggle_deck_agent` 的 `AgentLinkReport`。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkReport {
    /// `[agentId, skill]` pairs now in the requested state.
    pub applied: Vec<(String, String)>,
    pub skipped: Vec<LinkIssue>,
    pub failed: Vec<LinkIssue>,
}

/// Unified case-insensitive match against both agent `id` and `displayName`.
pub fn matches_agent_ref(links: &[String], profile: &AgentRailProfile) -> bool {
    let id_lower = profile.id.trim().to_lowercase();
    let name_lower = profile.display_name.trim().to_lowercase();
    links.iter().any(|raw| {
        let trimmed = raw.trim().to_lowercase();
        (!id_lower.is_empty() && trimmed == id_lower)
            || (!name_lower.is_empty() && trimmed == name_lower)
    })
}

/// Compute exact deck link state ("none" | "mixed" | "linked") for an agent.
pub fn deck_agent_link_state(deck: &DeckRecord, profile: &AgentRailProfile) -> AgentLinkState {
    if let Some(precomputed) = deck
        .agent_link_states
        .as_ref()
        .and_then(|states| states.get(&profile.id))
    {
        return *precomputed;
    }
    let declared = matches_agent_ref(deck.agent_links.as_deref().unwrap_or(&[]), profile);
    if !declared {
        return AgentLinkState::None;
    }
    if let Some(members) = &deck.member_agent_links
        && !members.is_empty()
    {
        let linked = members
            .values()
            .filter(|links| matches_agent_ref(links, profile))
            .count();
        return if linked == members.len() {
            AgentLinkState::Linked
        } else {
            AgentLinkState::Mixed
        };
    }
    AgentLinkState::Linked
}

/// Clicking `none` or `mixed` requests enable=true; only `linked` unlinks.
pub fn next_enable_for_agent_state(state: AgentLinkState) -> bool {
    state != AgentLinkState::Linked
}

/// `query.rs` `matches_deck_query` parity: trim, lowercase, substring on
/// name / description / contained skills.
pub fn matches_deck_query(deck: &DeckRecord, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    deck.name.to_lowercase().contains(&q)
        || deck.description.to_lowercase().contains(&q)
        || deck
            .skills
            .iter()
            .any(|skill| skill.to_lowercase().contains(&q))
}

/// `notify.rs agent_link_notice` parity: the first failure with its skill→agent
/// and reason, then the skipped count; None when everything applied.
pub fn link_report_notice(report: &LinkReport, locale: Locale) -> Option<String> {
    let total = report.applied.len() + report.skipped.len() + report.failed.len();
    let mut parts: Vec<String> = Vec::new();
    if let Some(first) = report.failed.first() {
        let head = dtf(
            locale,
            "skillCards.batchTogglePartialFailed",
            &[
                ("failed", &report.failed.len().to_string()),
                ("total", &total.to_string()),
            ],
        );
        parts.push(format!(
            "{head}: {} → {}: {}",
            first.skill, first.agent_id, first.reason
        ));
    }
    if !report.skipped.is_empty() {
        parts.push(dtf(
            locale,
            "skillCards.batchTogglePartialSkipped",
            &[
                ("skipped", &report.skipped.len().to_string()),
                ("total", &total.to_string()),
            ],
        ));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, name: &str) -> AgentRailProfile {
        AgentRailProfile {
            id: id.into(),
            display_name: name.into(),
            icon: None,
        }
    }

    fn issue(agent: &str, skill: &str, reason: &str) -> LinkIssue {
        LinkIssue {
            agent_id: agent.into(),
            skill: skill.into(),
            reason: reason.into(),
        }
    }

    #[test]
    fn matches_agent_ref_is_case_insensitive_and_trims() {
        let p = profile("codex", "Codex CLI");
        assert!(matches_agent_ref(&["  CODEX ".into()], &p));
        assert!(matches_agent_ref(&["codex cli".into()], &p));
        assert!(!matches_agent_ref(&["other".into()], &p));
        assert!(!matches_agent_ref(&[], &p));
    }

    #[test]
    fn deck_agent_link_state_prefers_precomputed_then_member_links() {
        let p = profile("codex", "Codex");
        let mut deck = DeckRecord::default();
        assert_eq!(deck_agent_link_state(&deck, &p), AgentLinkState::None);

        deck.agent_links = Some(vec!["codex".into()]);
        assert_eq!(deck_agent_link_state(&deck, &p), AgentLinkState::Linked);

        deck.member_agent_links = Some(BTreeMap::from([
            ("a".to_string(), vec!["codex".to_string()]),
            ("b".to_string(), vec![]),
        ]));
        assert_eq!(deck_agent_link_state(&deck, &p), AgentLinkState::Mixed);

        deck.agent_link_states = Some(BTreeMap::from([(
            "codex".to_string(),
            AgentLinkState::None,
        )]));
        assert_eq!(deck_agent_link_state(&deck, &p), AgentLinkState::None);
    }

    #[test]
    fn next_enable_is_true_for_none_and_mixed_only() {
        assert!(next_enable_for_agent_state(AgentLinkState::None));
        assert!(next_enable_for_agent_state(AgentLinkState::Mixed));
        assert!(!next_enable_for_agent_state(AgentLinkState::Linked));
    }

    #[test]
    fn matches_deck_query_checks_name_description_and_skills() {
        let deck = DeckRecord {
            name: "Frontend".into(),
            description: "UI helpers".into(),
            skills: vec!["react".into(), "css".into()],
            ..Default::default()
        };
        assert!(matches_deck_query(&deck, " "));
        assert!(matches_deck_query(&deck, "front"));
        assert!(matches_deck_query(&deck, "ui help"));
        assert!(matches_deck_query(&deck, "REACT"));
        assert!(!matches_deck_query(&deck, "backend"));
    }

    #[test]
    fn link_report_notice_mentions_first_failure_then_skipped() {
        let report = LinkReport {
            applied: vec![("codex".into(), "a".into())],
            skipped: vec![issue("claude", "b", "name occupied")],
            failed: vec![issue("codex", "c", "boom")],
        };
        let notice = link_report_notice(&report, Locale::En).unwrap();
        assert!(notice.contains("1/3"));
        assert!(notice.contains("c → codex: boom"));
        assert!(notice.contains("1/3 links"));

        assert_eq!(link_report_notice(&LinkReport::default(), Locale::En), None);
    }
}
