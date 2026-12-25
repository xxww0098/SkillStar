//! 卡组状态、筛选与智能体链接的乐观更新。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::pages::skill_cards::deck_query::{
    AgentLinkState, AgentRailProfile, DeckRecord, DeckSnapshot, deck_agent_link_state,
    matches_deck_query, next_enable_for_agent_state,
};

/// skill_cards 页的工作态（`decks` / `installedSkills` / `railAgents` / `searchQuery` /
/// `viewList` / `loaded` / `selectedDeckId` / `rowBusy` / `linkPending`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillCardsState {
    pub decks: Vec<DeckRecord>,
    pub installed_skills: HashSet<String>,
    pub rail_agents: Vec<AgentRailProfile>,
    pub search_query: String,
    pub view_list: bool,
    pub loaded: bool,
    pub selected_deck_id: Option<String>,
    /// Deck id whose copy or delete is in flight. None when idle.
    pub row_busy: Option<String>,
    /// Deck id whose "more actions" menu is open. None when closed.
    pub deck_menu_id: Option<String>,
    pub drawer_menu: bool,
    /// `${deckId}:${agentId}` slots that already accepted a toggle.
    pub link_pending: BTreeSet<String>,
}

fn string_records_equal(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> bool {
    a == b
}

fn member_agent_links_equal(
    a: &Option<BTreeMap<String, Vec<String>>>,
    b: &Option<BTreeMap<String, Vec<String>>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// `decksEqual`：逐字段（含 skills / agentLinks / skillSources / agentLinkStates / memberAgentLinks）。
pub fn decks_equal(a: &DeckRecord, b: &DeckRecord) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.description == b.description
        && a.icon == b.icon
        && a.default_agent == b.default_agent
        && a.created_at == b.created_at
        && a.updated_at == b.updated_at
        && a.skills == b.skills
        && a.agent_links == b.agent_links
        && string_records_equal(&a.skill_sources, &b.skill_sources)
        && a.agent_link_states.clone().unwrap_or_default()
            == b.agent_link_states.clone().unwrap_or_default()
        && member_agent_links_equal(&a.member_agent_links, &b.member_agent_links)
}

/// `mergeDecks`：值相同就复用旧条目（Rust 里退化成「相等则留下 prev 的值」）。
pub fn merge_decks(prev: &[DeckRecord], next: &[DeckRecord]) -> Vec<DeckRecord> {
    if prev.len() == next.len()
        && prev
            .iter()
            .zip(next.iter())
            .all(|(old, new)| decks_equal(old, new))
    {
        return prev.to_vec();
    }
    next.to_vec()
}

/// `mergeAgents`：id / displayName / icon 都没变就复用。
pub fn merge_agents(prev: &[AgentRailProfile], next: &[AgentRailProfile]) -> Vec<AgentRailProfile> {
    if prev.len() == next.len()
        && prev.iter().zip(next.iter()).all(|(old, new)| {
            old.id == new.id && old.display_name == new.display_name && old.icon == new.icon
        })
    {
        return prev.to_vec();
    }
    next.to_vec()
}

/// `filterDecks`：`matchesDeckQuery` 的过滤结果。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/skill_cards/state.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn filter_decks(all: &[DeckRecord], query: &str) -> Vec<DeckRecord> {
    all.iter()
        .filter(|deck| matches_deck_query(deck, query))
        .cloned()
        .collect()
}

/// `findDeck`。
pub fn find_deck<'a>(all: &'a [DeckRecord], id: Option<&str>) -> Option<&'a DeckRecord> {
    let id = id?;
    all.iter().find(|deck| deck.id == id)
}

impl SkillCardsState {
    pub(super) fn matching_decks(&self) -> impl Iterator<Item = (usize, &DeckRecord)> {
        self.decks
            .iter()
            .enumerate()
            .filter(|(_, deck)| matches_deck_query(deck, &self.search_query))
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn filtered_decks(&self) -> Vec<&DeckRecord> {
        self.matching_decks().map(|(_, deck)| deck).collect()
    }

    pub fn selected_deck(&self) -> Option<&DeckRecord> {
        find_deck(&self.decks, self.selected_deck_id.as_deref())
    }

    /// `refresh` 的成功段：三项快照合并、失效选中清掉、loaded 置真。
    pub fn apply_snapshot(&mut self, snapshot: &DeckSnapshot) {
        self.decks = merge_decks(&self.decks, &snapshot.decks);
        self.installed_skills = snapshot.installed_skills.iter().cloned().collect();
        self.rail_agents = merge_agents(&self.rail_agents, &snapshot.agents);
        if let Some(id) = self.selected_deck_id.as_deref()
            && !snapshot.decks.iter().any(|deck| deck.id == id)
        {
            self.selected_deck_id = None;
        }
        self.loaded = true;
    }

    /// `openDeck`：点同一张卡再点是取消选中。
    pub fn open_deck(&mut self, deck_id: &str) {
        if self.selected_deck_id.as_deref() == Some(deck_id) {
            self.selected_deck_id = None;
        } else {
            self.selected_deck_id = Some(deck_id.to_string());
        }
    }

    /// `setViewList`。
    pub fn set_view_list(&mut self, list: bool) {
        self.view_list = list;
    }

    /// `toggleAgentForDeck` 的乐观翻转（不含 async 回包）：返回 enable。
    /// 已在 `linkPending` 的槽位返回 None（重按被吞）。
    pub fn toggle_agent_for_deck(&mut self, deck_id: &str, agent_id: &str) -> Option<bool> {
        let key = format!("{deck_id}:{agent_id}");
        if self.link_pending.contains(&key) {
            return None;
        }
        let current = self.decks.iter().find(|deck| deck.id == deck_id)?.clone();
        let profile = self
            .rail_agents
            .iter()
            .find(|agent| agent.id == agent_id)
            .cloned()
            .unwrap_or_else(|| AgentRailProfile {
                id: agent_id.to_string(),
                display_name: agent_id.to_string(),
                icon: None,
            });
        let prev_state = deck_agent_link_state(&current, &profile);
        let enable = next_enable_for_agent_state(prev_state);
        let next_links: Vec<String> = if enable {
            let mut links = current.agent_links.clone().unwrap_or_default();
            if !links.iter().any(|link| link == agent_id) {
                links.push(agent_id.to_string());
            }
            links
        } else {
            let id_lower = profile.id.trim().to_lowercase();
            let name_lower = profile.display_name.trim().to_lowercase();
            current
                .agent_links
                .clone()
                .unwrap_or_default()
                .into_iter()
                .filter(|link| {
                    let lower = link.trim().to_lowercase();
                    lower != id_lower && lower != name_lower
                })
                .collect()
        };
        let next_states = current.agent_link_states.clone().map(|mut states| {
            states.insert(
                agent_id.to_string(),
                if enable {
                    AgentLinkState::Linked
                } else {
                    AgentLinkState::None
                },
            );
            states
        });
        if let Some(deck) = self.decks.iter_mut().find(|deck| deck.id == deck_id) {
            deck.agent_links = Some(next_links);
            deck.agent_link_states = next_states;
        }
        self.link_pending.insert(key);
        Some(enable)
    }

    /// A different switch on this deck may already have completed.
    pub(super) fn rollback_agent(&mut self, before: &DeckRecord, agent_id: &str) {
        let Some(deck) = self.decks.iter_mut().find(|deck| deck.id == before.id) else {
            return;
        };
        let profile = self.rail_agents.iter().find(|p| p.id == agent_id);
        let matches = |link: &String| {
            profile.map_or_else(
                || link == agent_id,
                |p| super::deck_query::matches_agent_ref(std::slice::from_ref(link), p),
            )
        };
        let mut links = deck.agent_links.take().unwrap_or_default();
        links.retain(|id| !matches(id));
        for (i, link) in before.agent_links.iter().flatten().enumerate() {
            if matches(link) {
                links.insert(i.min(links.len()), link.clone());
            }
        }
        deck.agent_links = (!links.is_empty() || before.agent_links.is_some()).then_some(links);
        if let Some(states) = &mut deck.agent_link_states {
            if let Some(previous) = before
                .agent_link_states
                .as_ref()
                .and_then(|map| map.get(agent_id))
            {
                states.insert(agent_id.to_owned(), *previous);
            } else {
                states.remove(agent_id);
            }
        }
    }

    /// toggle 的回包落地：清掉 `linkPending` 的槽位。
    pub fn finish_link_toggle(&mut self, deck_id: &str, agent_id: &str) {
        self.link_pending.remove(&format!("{deck_id}:{agent_id}"));
    }

    /// `runRowJob` 的门：已经有在飞的就不接（false），否则占上 `rowBusy`（true）。
    pub fn begin_row_job(&mut self, deck_id: &str) -> bool {
        if self.row_busy.is_some() {
            return false;
        }
        self.row_busy = Some(deck_id.to_string());
        true
    }

    pub fn finish_row_job(&mut self) {
        self.row_busy = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(id: &str) -> DeckRecord {
        DeckRecord {
            id: id.into(),
            name: format!("Deck {id}"),
            ..Default::default()
        }
    }

    #[test]
    fn filter_and_selection_helpers_follow_the_page_getters() {
        let state = SkillCardsState {
            decks: vec![deck("a"), deck("b")],
            ..Default::default()
        };
        assert_eq!(state.filtered_decks().len(), 2);
        let state = SkillCardsState {
            search_query: "zzz".into(),
            ..state
        };
        assert!(state.filtered_decks().is_empty());

        let mut state = SkillCardsState {
            decks: vec![deck("a"), deck("b")],
            ..Default::default()
        };
        state.open_deck("a");
        assert_eq!(state.selected_deck().unwrap().id, "a");
        state.open_deck("a");
        assert!(state.selected_deck().is_none());
    }

    #[test]
    fn apply_snapshot_merges_and_drops_a_stale_selection() {
        let mut state = SkillCardsState {
            decks: vec![deck("a")],
            selected_deck_id: Some("gone".into()),
            ..Default::default()
        };
        state.apply_snapshot(&DeckSnapshot {
            decks: vec![deck("a"), deck("b")],
            installed_skills: vec!["x".into()],
            agents: vec![],
        });
        assert_eq!(state.decks.len(), 2);
        assert!(state.installed_skills.contains("x"));
        assert!(state.selected_deck_id.is_none());
        assert!(state.loaded);
    }

    #[test]
    fn rollback_preserves_other_agent_changes_and_restores_a_mixed_slot() {
        let before = DeckRecord {
            id: "a".into(),
            agent_links: Some(vec!["codex".into()]),
            agent_link_states: Some(BTreeMap::from([("codex".into(), AgentLinkState::Mixed)])),
            ..Default::default()
        };
        let mut state = SkillCardsState {
            decks: vec![before.clone()],
            ..Default::default()
        };
        assert_eq!(state.toggle_agent_for_deck("a", "codex"), Some(true));
        assert_eq!(state.toggle_agent_for_deck("a", "claude"), Some(true));
        state.finish_link_toggle("a", "claude");
        state.rollback_agent(&before, "codex");
        state.finish_link_toggle("a", "codex");
        assert_eq!(
            state.decks[0].agent_links,
            Some(vec!["codex".into(), "claude".into()])
        );
        assert_eq!(
            state.decks[0].agent_link_states,
            Some(BTreeMap::from([
                ("codex".into(), AgentLinkState::Mixed),
                ("claude".into(), AgentLinkState::Linked)
            ]))
        );
        assert!(state.link_pending.is_empty());
    }

    #[test]
    fn toggle_agent_for_deck_is_optimistic_and_guards_link_pending() {
        let mut state = SkillCardsState {
            decks: vec![DeckRecord {
                id: "a".into(),
                name: "A".into(),
                ..Default::default()
            }],
            rail_agents: vec![AgentRailProfile {
                id: "codex".into(),
                display_name: "Codex".into(),
                icon: None,
            }],
            ..Default::default()
        };
        assert_eq!(state.toggle_agent_for_deck("a", "codex"), Some(true));
        assert_eq!(state.decks[0].agent_links, Some(vec!["codex".to_string()]));
        assert_eq!(state.toggle_agent_for_deck("a", "codex"), None);
        state.finish_link_toggle("a", "codex");
        assert_eq!(state.toggle_agent_for_deck("a", "codex"), Some(false));
        assert_eq!(state.decks[0].agent_links, Some(vec![]));
    }

    #[test]
    fn row_job_gate_is_exclusive() {
        let mut state = SkillCardsState::default();
        assert!(state.begin_row_job("a"));
        assert!(!state.begin_row_job("b"));
        state.finish_row_job();
        assert!(state.begin_row_job("b"));
    }
}
