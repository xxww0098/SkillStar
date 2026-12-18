//! 设置搜索索引。

use crate::i18n::Locale;
use crate::pages::settings::sections::{SettingsSectionId, SETTINGS_SECTIONS};
use crate::pages::settings::settings_strings::st;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsMatch {
    pub section: SettingsSectionId,
    pub key: String,
}

const AGENTS_ENTRIES: [&[&str]; 2] = [
    &["defaultDeployMode", "defaultDeployModeHint", "deployModeSymlink", "deployModeCopy"],
    &["agentConnections", "searchAgentsPlaceholder", "agentDeployMode"],
];
const GENERAL_ENTRIES: [&[&str]; 6] = [
    &["backgroundStyle", "appearanceHint", "group.appearance", "backgroundPaper", "backgroundCurrent"],
    &["language", "languageHint"],
    &["backgroundRun", "backgroundRunHint"],
    &["trayQuota", "trayQuotaHint"],
    &["dockIcon", "dockIconHint"],
    &["skillUpdates", "skillUpdatesHint", "skillUpdatesAuto", "skillUpdatesInterval"],
];
const NETWORK_ENTRIES: [&[&str]; 3] = [
    &["networkProxy", "proxyHint", "proxyType", "proxyHost", "proxyPort", "proxyUsername", "proxyPassword", "proxyBypass"],
    &["githubMirror", "githubMirrorConfig", "mirrorHint", "mirrorTest"],
    &["networkDoctor", "networkDoctorHint"],
];
const TRANSLATION_ENTRIES: [&[&str]; 4] = [
    &["tranDescriptions", "tranDescriptionsHint"],
    &["tranSkillMd", "tranSkillMdHint"],
    &["tranTarget", "tranTargetHint"],
    &["group.translationEngine", "tranEngine", "tranEngineMachineHint", "tranEngineLlmHint", "tranLlmBaseUrl", "tranLlmKey", "tranLlmModel"],
];
const STORAGE_ENTRIES: [&[&str]; 4] = [
    &["storageTotal", "storageRootData", "storageRootHub", "viewPathStructure"],
    &["group.storageDirectories", "repoCache", "cleanAllCaches"],
    &["skillHealth", "repairHint", "intakeAdopt"],
    &["backupsTitle", "backupsSubtitle", "backupsRestore"],
];
const ABOUT_ENTRIES: [&[&str]; 2] = [
    &["checkUpdate", "updateAvailableTitle", "updateDownload", "updateInstall", "updateViewRelease", "sub.about"],
    &["group.toolchain", "gitInstall", "ghInstall"],
];

fn entries_for(id: SettingsSectionId) -> &'static [&'static [&'static str]] {
    match id {
        SettingsSectionId::Agents => &AGENTS_ENTRIES,
        SettingsSectionId::General => &GENERAL_ENTRIES,
        SettingsSectionId::Network => &NETWORK_ENTRIES,
        SettingsSectionId::Translation => &TRANSLATION_ENTRIES,
        SettingsSectionId::Storage => &STORAGE_ENTRIES,
        SettingsSectionId::About => &ABOUT_ENTRIES,
    }
}

/// `searchSettings(query)` 的 Rust 版：空查询 → 六个分区；否则匹配分区名或任一条目。
pub fn search_settings(locale: Locale, query: &str) -> Vec<SettingsMatch> {
    let words: Vec<String> = query.trim().to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut matches = Vec::new();
    for section in SETTINGS_SECTIONS {
        let section_name = st(locale, section.label_key);
        let contains = |parts: &[String]| {
            let text = parts.join(" ").to_lowercase();
            words.iter().all(|word| text.contains(word.as_str()))
        };
        if words.is_empty()
            || contains(&[section_name.clone(), section.id.as_str().to_string()])
        {
            matches.push(SettingsMatch { section: section.id, key: section.label_key.to_string() });
            continue;
        }
        let mut section_matches = Vec::new();
        for group in entries_for(section.id) {
            // Dock 图标那一行只在 macOS 的常规设置里画。
            if group[0] == "dockIcon" && !cfg!(target_os = "macos") {
                continue;
            }
            let title = group[0];
            let mut parts = vec![section_name.clone()];
            for key in group.iter() {
                parts.push((*key).to_string());
            }
            for key in group.iter() {
                parts.push(st(locale, &format!("settings.{key}")));
            }
            if contains(&parts) {
                // 标题就带着关键词的排在只有提示文字命中的前面：搜「dock」先给「Dock 图标」，
                // 再给提示里提到 Dock 的「后台运行」。回车选的是第一条。
                let titled = contains(&[
                    section_name.clone(),
                    st(locale, &format!("settings.{title}")),
                ]);
                section_matches.push((
                    titled,
                    SettingsMatch {
                        section: section.id,
                        key: format!("settings.{title}"),
                    },
                ));
            }
        }
        section_matches.sort_by_key(|(titled, _)| !*titled);
        matches.extend(section_matches.into_iter().map(|(_, hit)| hit));
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_lists_six_sections_and_keyword_matches_an_entry() {
        let all = search_settings(Locale::En, "");
        assert_eq!(all.len(), 6);
        assert_eq!(all[0].key, "settings.agentConnections");
        let hits = search_settings(Locale::En, "deploy");
        assert!(hits.iter().any(|m| m.key == "settings.defaultDeployMode"));
        let none = search_settings(Locale::En, "zzzzzz-no-such-setting");
        assert!(none.is_empty());
    }

    #[test]
    fn dock_icon_is_searchable_only_where_the_row_is_drawn() {
        let hits = search_settings(Locale::En, "dock");
        if cfg!(target_os = "macos") {
            // 「后台运行」的提示里也讲到 Dock：标题带关键词的那一行排在前面，回车选的是它。
            assert_eq!(hits.len(), 2);
            assert_eq!(hits[0].key, "settings.dockIcon");
            assert_eq!(hits[1].key, "settings.backgroundRun");
        } else {
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].key, "settings.backgroundRun");
        }
    }

    #[test]
    fn a_title_match_outranks_a_hint_match_in_the_same_section() {
        let hits = search_settings(Locale::En, "language");
        assert_eq!(hits[0].key, "settings.language");
        // 「后台运行」的提示里写着「技能更新」，条目顺序又在前面：带标题的「技能更新」仍排第一。
        let hits = search_settings(Locale::ZhCn, "更新");
        let position = |key: &str| hits.iter().position(|m| m.key == key).expect(key);
        assert!(position("settings.skillUpdates") < position("settings.backgroundRun"));
    }
}
