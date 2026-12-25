//! 设置分区注册表与布局常量。
#![allow(
    dead_code,
    reason = "注册表按 Kit sections.rs 原样落盘：独立分区条目与响应式常量在 Kit 里同样只被本文件引用（Kit 页面尚未接线），留着给 parity 单测钉 id、文案键与断点数值"
)]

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

/// 左侧导航一行的高和行距：导航的行与滑到选中行上的框（`settings-nav-box`）共用。
pub const NAV_ROW_H: f32 = 38.0;
pub const NAV_ROW_GAP: f32 = 4.0;

/// 选中框离导航顶部的距离：分区排第几就往下挪几行。框靠位移滑过去，无头引擎的布局读不到
/// 位移，这里只管槽位（Kit 的 `Glide::position` 按同一个数写 `top`）。
pub fn nav_box_offset(section: SettingsSectionId) -> f32 {
    let slot = SETTINGS_SECTIONS
        .iter()
        .position(|entry| entry.id == section)
        .unwrap_or(0);
    (NAV_ROW_H + NAV_ROW_GAP) * slot as f32
}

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

    /// 选中框落在当前分区的那一行：一格 42 pt（38 + 4），六个分区各占一格，顺序同
    /// [`SETTINGS_SECTIONS`]。2026-12-22 真机上查出 nsh 版漏了这一段位移，框钉在第一行不动。
    #[test]
    fn the_nav_box_lands_on_the_active_sections_row() {
        assert_eq!(nav_box_offset(SettingsSectionId::Agents), 0.0);
        assert_eq!(nav_box_offset(SettingsSectionId::General), 42.0);
        assert_eq!(nav_box_offset(SettingsSectionId::Network), 84.0);
        assert_eq!(nav_box_offset(SettingsSectionId::Translation), 126.0);
        assert_eq!(nav_box_offset(SettingsSectionId::Storage), 168.0);
        assert_eq!(nav_box_offset(SettingsSectionId::About), 210.0);
    }
}
