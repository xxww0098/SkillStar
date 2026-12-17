//! 设置分区注册表与布局常量。

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSectionId {
    #[default]
    Agents,
    General,
    Network,
    Translation,
    Storage,
    About,
}

impl SettingsSectionId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::General => "general",
            Self::Network => "network",
            Self::Translation => "translation",
            Self::Storage => "storage",
            Self::About => "about",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "agents" => Self::Agents,
            "general" => Self::General,
            "network" => Self::Network,
            "translation" => Self::Translation,
            "storage" => Self::Storage,
            "about" => Self::About,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsSectionEntry {
    pub id: SettingsSectionId,
    pub dom_id: &'static str,
    pub label_key: &'static str,
    pub subtitle_key: &'static str,
    pub icon: &'static str,
}

/// 设置六大主分区，顺序 = 左侧子菜单顺序。
pub const SETTINGS_SECTIONS: [SettingsSectionEntry; 6] = [
    SettingsSectionEntry { id: SettingsSectionId::Agents, dom_id: "settings-agents", label_key: "settings.agentConnections", subtitle_key: "settings.sub.agents", icon: "bot" },
    SettingsSectionEntry { id: SettingsSectionId::General, dom_id: "settings-general", label_key: "settings.general", subtitle_key: "settings.sub.general", icon: "sliders" },
    SettingsSectionEntry { id: SettingsSectionId::Network, dom_id: "settings-network", label_key: "settings.network", subtitle_key: "settings.sub.network", icon: "globe" },
    SettingsSectionEntry { id: SettingsSectionId::Translation, dom_id: "settings-translation", label_key: "settings.translation", subtitle_key: "settings.sub.translation", icon: "languages" },
    SettingsSectionEntry { id: SettingsSectionId::Storage, dom_id: "settings-storage", label_key: "settings.storage", subtitle_key: "settings.sub.storage", icon: "hardDrive" },
    SettingsSectionEntry { id: SettingsSectionId::About, dom_id: "settings-about", label_key: "settings.about", subtitle_key: "settings.sub.about", icon: "info" },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandaloneSectionEntry {
    pub id: &'static str,
    pub dom_id: &'static str,
    pub label_key: &'static str,
    pub subtitle_key: Option<&'static str>,
    pub icon: &'static str,
}

pub const SKILL_UPDATES_SECTION: StandaloneSectionEntry = StandaloneSectionEntry {
    id: "updates", dom_id: "settings-skill-updates", label_key: "settings.skillUpdates", subtitle_key: None, icon: "refresh",
};
pub const GH_MIRROR_SECTION: StandaloneSectionEntry = StandaloneSectionEntry {
    id: "mirror", dom_id: "settings-mirror", label_key: "settings.githubMirror", subtitle_key: None, icon: "zap",
};
pub const NETWORK_DOCTOR_SECTION: StandaloneSectionEntry = StandaloneSectionEntry {
    id: "doctor", dom_id: "settings-network-doctor", label_key: "settings.networkDoctor", subtitle_key: None, icon: "activity",
};

/// 滚动内容最大宽。
pub const SETTINGS_BODY_W: f32 = 760.0;
/// 次级导航展开标签态宽。
pub const SETTINGS_NAV_W: f32 = 188.0;
/// 次级导航收起图标态宽。
pub const SETTINGS_NAV_COLLAPSED_W: f32 = 48.0;
/// 窄窗口退化为单列堆叠时分区槽底距。
pub const SETTINGS_SECTION_PB: f32 = 28.0;
/// 面板宽度响应式断点：>=720 展示次级导航，>=900 展示导航文字标签。
pub const SETTINGS_NAV_MIN_PANE: f32 = 720.0;
pub const SETTINGS_NAV_LABELS_MIN_PANE: f32 = 900.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_registry_order_domids_and_keys_match_the_ts_registry() {
        let ids: Vec<&str> = SETTINGS_SECTIONS.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["agents", "general", "network", "translation", "storage", "about"]);
        let doms: Vec<&str> = SETTINGS_SECTIONS.iter().map(|s| s.dom_id).collect();
        assert_eq!(doms[0], "settings-agents");
        assert_eq!(doms[5], "settings-about");
        assert_eq!(SettingsSectionId::parse("storage"), Some(SettingsSectionId::Storage));
        assert_eq!(SettingsSectionId::parse("nope"), None);
        assert_eq!(SETTINGS_NAV_MIN_PANE, 720.0);
        assert_eq!(SETTINGS_NAV_LABELS_MIN_PANE, 900.0);
        assert_eq!(SKILL_UPDATES_SECTION.dom_id, "settings-skill-updates");
        assert_eq!(GH_MIRROR_SECTION.label_key, "settings.githubMirror");
        assert_eq!(NETWORK_DOCTOR_SECTION.id, "doctor");
    }
}
