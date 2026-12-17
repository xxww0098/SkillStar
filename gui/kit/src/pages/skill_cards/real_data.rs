//! 从 ss-skills 加载卡组、已安装技能和可部署的智能体。

use std::collections::{BTreeMap, HashMap, HashSet};

use ss_skills::agents::AgentProfile;
use ss_skills::skill_group::{self, SkillGroup};

use crate::pages::skill_cards::deck_query::{
    AgentLinkState, AgentRailProfile, DeckRecord, DeckSnapshot,
};

fn canonical_agent_id(raw: &str, profiles: &[AgentProfile]) -> String {
    let trimmed = raw.trim();
    profiles
        .iter()
        .find(|profile| {
            profile.id.eq_ignore_ascii_case(trimmed)
                || profile.display_name.eq_ignore_ascii_case(trimmed)
        })
        .map(|profile| profile.id.clone())
        .unwrap_or_else(|| trimmed.to_owned())
}

fn matches_agent_ref(links: &[String], profile: &AgentProfile) -> bool {
    links.iter().any(|link| {
        let trimmed = link.trim();
        trimmed.eq_ignore_ascii_case(&profile.id)
            || trimmed.eq_ignore_ascii_case(&profile.display_name)
    })
}

fn deck_record(
    group: &SkillGroup,
    installed_links: &HashMap<String, Vec<String>>,
    targetable: &[&AgentProfile],
) -> DeckRecord {
    let mut member_agent_links = BTreeMap::new();
    let mut installed_member_links: Vec<&[String]> = Vec::new();
    let mut seen_members = HashSet::new();
    for skill_name in &group.skills {
        let lower = skill_name.trim().to_ascii_lowercase();
        if !seen_members.insert(lower.clone()) {
            continue;
        }
        if let Some(links) = installed_links.get(&lower) {
            member_agent_links.insert(skill_name.clone(), links.clone());
            installed_member_links.push(links.as_slice());
        }
    }
    let declared_links = group.agent_links.as_deref().unwrap_or(&[]);
    let mut agent_link_states = BTreeMap::new();
    for profile in targetable {
        let declared = matches_agent_ref(declared_links, profile);
        let state = if !declared {
            AgentLinkState::None
        } else if installed_member_links.is_empty() {
            AgentLinkState::Linked
        } else {
            let linked_count = installed_member_links
                .iter()
                .filter(|links| matches_agent_ref(links, profile))
                .count();
            if linked_count == installed_member_links.len() {
                AgentLinkState::Linked
            } else {
                AgentLinkState::Mixed
            }
        };
        agent_link_states.insert(profile.id.clone(), state);
    }
    DeckRecord {
        id: group.id.clone(),
        name: group.name.clone(),
        description: group.description.clone(),
        icon: group.icon.clone(),
        skills: group.skills.clone(),
        skill_sources: group
            .skill_sources
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        default_agent: group.default_agent.clone(),
        agent_links: Some(group.agent_links.clone().unwrap_or_default()),
        member_agent_links: Some(member_agent_links),
        agent_link_states: Some(agent_link_states),
        created_at: group.created_at.clone(),
        updated_at: group.updated_at.clone(),
    }
}

/// 当前完整快照：decks + installed skills + targetable agent rail。
///
/// 读取领域快照，不依赖当前页面状态。
pub fn load_skill_cards_snapshot() -> DeckSnapshot {
    let decks = skill_group::list_groups();
    let installed = ss_skills::installer::installed_names();
    let profiles = ss_skills::agents::list_profile_specs();
    let targetable: Vec<&AgentProfile> = profiles
        .iter()
        .filter(|profile| profile.has_global_skills() && profile.enabled)
        .collect();
    let members: HashSet<_> = decks
        .iter()
        .flat_map(|deck| deck.skills.iter().map(|n| n.trim().to_ascii_lowercase()))
        .collect();
    let reader = ss_skills::installed_skill::AgentLinkReader::new(&profiles);
    let installed_links: HashMap<String, Vec<String>> = installed
        .iter()
        .filter(|name| members.contains(&name.trim().to_ascii_lowercase()))
        .map(|name| {
            let links = reader
                .for_skill(name)
                .into_iter()
                .map(|raw| canonical_agent_id(&raw, &profiles))
                .collect::<Vec<_>>();
            (name.trim().to_ascii_lowercase(), links)
        })
        .collect();
    let agents = targetable
        .iter()
        .map(|profile| AgentRailProfile {
            id: profile.id.clone(),
            display_name: profile.display_name.clone(),
            icon: Some(profile.icon.clone()),
        })
        .collect();
    DeckSnapshot {
        decks: decks
            .iter()
            .map(|group| deck_record(group, &installed_links, &targetable))
            .collect(),
        installed_skills: installed,
        agents,
    }
}
