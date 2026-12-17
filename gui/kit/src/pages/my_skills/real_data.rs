//! 从 ss-skills 装载已安装的技能、智能体、仓库收藏和翻译配置。

use std::collections::BTreeMap;

use ss_core::translation::{self, TranslationConfig};
use ss_core::types::{Skill, SkillType as CoreSkillType, UpstreamChange as CoreUpstreamChange};

use crate::pages::my_skills::filters::{
    AgentProfileRecord, MySkillsScope, SkillRecord, SkillType, UpstreamChange,
};
use crate::pages::my_skills::state::{GitHubStatus, MySkillsState};

fn map_skill(skill: &Skill, config: Option<&TranslationConfig>) -> SkillRecord {
    let localized_description = translation::localized_description(skill, config);
    let skill_type = match skill.skill_type {
        CoreSkillType::Local => SkillType::Local,
        CoreSkillType::Hub => SkillType::Hub,
    };
    let upstream_change = match &skill.upstream_change {
        None => None,
        Some(CoreUpstreamChange::Removed { .. }) => Some(UpstreamChange::Removed),
        Some(CoreUpstreamChange::IdentityChanged { upstream_name }) => {
            Some(UpstreamChange::IdentityChanged {
                upstream_name: upstream_name.clone(),
            })
        }
        Some(CoreUpstreamChange::LocalChanges { baseline_missing }) => {
            Some(UpstreamChange::LocalChanges {
                baseline_missing: Some(*baseline_missing),
            })
        }
    };
    let local_path = ss_skills::content::resolve_skill_folder(&skill.name).map(|path| {
        let text = path.to_string_lossy();
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
    });
    SkillRecord {
        name: skill.name.clone(),
        description: skill.description.clone(),
        localized_description,
        skill_type,
        stars: skill.stars,
        installed: skill.installed,
        update_available: skill.update_available,
        upstream_change,
        last_updated: skill.last_updated.clone(),
        git_url: skill.git_url.clone(),
        author: skill.author.clone(),
        agent_links: skill.agent_links.clone().unwrap_or_default(),
        rank: skill.rank,
        source: skill.source.clone(),
        called: skill.called.clone(),
        local_path,
    }
}

fn map_profile(profile: &ss_skills::agents::AgentProfile) -> AgentProfileRecord {
    AgentProfileRecord {
        id: profile.id.clone(),
        display_name: profile.display_name.clone(),
        icon: Some(profile.icon.clone()),
        enabled: profile.enabled,
        targetable: profile.enabled && profile.has_global_skills(),
    }
}

pub(crate) fn load_profiles() -> Vec<AgentProfileRecord> {
    ss_skills::agents::list_profile_specs()
        .iter()
        .map(map_profile)
        .collect()
}

/// 首次快照：安装技能、agent profiles、repo favorites、描述翻译偏好。
pub fn load_my_skills_state() -> MySkillsState {
    let mut state = MySkillsState::default();
    let config = translation::load_config().ok();
    match futures::executor::block_on(ss_skills::installed_skill::list_installed_skills()) {
        Ok(skills) => {
            state.skills = skills
                .iter()
                .map(|skill| map_skill(skill, config.as_ref()))
                .collect();
        }
        Err(error) => {
            state.loading = false;
            state.error = Some(format!("{error:#}"));
            return state;
        }
    }
    state.profiles = load_profiles();
    match ss_skills::repo_favorites::load() {
        ss_skills::repo_favorites::LoadedFavorites::Ready(sources) => {
            state.favorite_repos = sources;
        }
        ss_skills::repo_favorites::LoadedFavorites::NewerVersion => {
            state.favorites_locked = true;
        }
    }
    if let Some(config) = config.as_ref() {
        let mut choices = BTreeMap::new();
        for (name, on) in &config.description_choices {
            choices.insert(name.clone(), *on);
        }
        state.description_choices = choices;
    }
    let _ = MySkillsScope::Local;
    let _ = GitHubStatus {
        state: String::new(),
        login: None,
    };
    state.loading = false;
    state
}
