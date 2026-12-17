//! 加载智能体名册和设置页的初始配置。

use crate::pages::settings::agent_connections_state::{
    AgentProfileDto, DeployMode, DeployModesDto,
};
use crate::pages::settings::bridge;
use crate::pages::settings::settings_state::proxy_form_from_dto;
use crate::pages::settings::view::SettingsPageState;

pub(super) fn load_agent_registry() -> (Vec<AgentProfileDto>, DeployModesDto) {
    let profiles = ss_skills::agents::list_profiles();
    let agents = profiles
        .iter()
        .map(|profile| AgentProfileDto {
            id: profile.id.clone(),
            display_name: profile.display_name.clone(),
            icon: profile.icon.clone(),
            global_skills_dir: profile.global_skills_dir.to_string_lossy().to_string(),
            project_skills_rel: profile.project_skills_rel.clone(),
            installed: profile.installed,
            enabled: profile.enabled,
            synced_count: profile.synced_count as f64,
        })
        .collect();
    let default_mode = match ss_skills::agents::get_default_deploy_mode() {
        ss_skills::agents::AgentDeployMode::Copy => DeployMode::Copy,
        ss_skills::agents::AgentDeployMode::Symlink => DeployMode::Symlink,
    };
    let overrides = ss_skills::agents::get_agent_deploy_mode_overrides()
        .into_iter()
        .map(|(id, mode)| {
            (
                id,
                match mode {
                    ss_skills::agents::AgentDeployMode::Copy => DeployMode::Copy,
                    ss_skills::agents::AgentDeployMode::Symlink => DeployMode::Symlink,
                },
            )
        })
        .collect();
    let disallow_junction = profiles
        .iter()
        .filter(|profile| ss_skills::agents::agent_disallows_junction(&profile.id))
        .map(|profile| profile.id.clone())
        .collect();

    (
        agents,
        DeployModesDto {
            default_mode,
            overrides,
            disallow_junction,
        },
    )
}

/// 智能体列表和受管技能目录在进入智能体分区时加载。
pub fn load_settings_state() -> SettingsPageState {
    let mut state = SettingsPageState::default();
    // 首屏把落盘的设置也读回来。
    state.prefs = bridge::load_gui_prefs();
    state.proxy = bridge::load_proxy();
    state.proxy_form = proxy_form_from_dto(&state.proxy);
    state.translation = bridge::load_translation();
    state.llm_key_saved = bridge::load_llm_key_saved();
    state.skill_updates = bridge::load_skill_updates();
    state.mirror_config = bridge::load_mirror_config();
    state.mirror_custom_url = state.mirror_config.custom_url.clone().unwrap_or_default();
    state.mirror_presets = bridge::load_mirror_presets();
    state
}
