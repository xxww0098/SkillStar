//! 技能卡片的来源和副标题。

use std::collections::{BTreeMap, BTreeSet};

use crate::chrome::source::distinct_source;
use crate::i18n::{Locale, t, tf};
use crate::pages::my_skills::filters::{
    AgentProfileRecord, SkillRecord, SkillType, UpstreamChange,
};
use crate::pages::my_skills::updates::{
    SettledUpdateOutcome, UpstreamProblemKind, effective_upstream_problem,
    show_skill_update_action, skill_update_in_flight,
};
use crate::repo_avatar::sanitize_github_owner;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillSource {
    Url { label: String, url: String },
    Text { label: String },
    Folder { label: String, path: Option<String> },
}

impl SkillSource {
    pub fn label(&self) -> &str {
        match self {
            Self::Url { label, .. } | Self::Text { label } | Self::Folder { label, .. } => label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSubtitle {
    pub label: String,
    pub full_path: Option<String>,
}

pub use crate::chrome::source::{browser_url, github_page_url};

/// `displayHomePath`：把前导用户主目录折算为 `~`（仅在路径边界匹配）。
pub fn display_home_path(raw: &str, home: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let clean_home = home.trim_end_matches(['\\', '/']);
    if clean_home.is_empty() {
        return trimmed.to_string();
    }
    if trimmed == clean_home {
        return "~".to_string();
    }
    if let Some(rest) = trimmed.strip_prefix(clean_home)
        && (rest.starts_with('/') || rest.starts_with('\\'))
    {
        return format!("~{rest}");
    }
    trimmed.to_string()
}

/// `formatLocalSubtitle`：压缩本地目录路径以适配卡面副标题。
pub fn format_local_subtitle(locale: Locale, raw_path: Option<&str>, home: &str) -> LocalSubtitle {
    let full = display_home_path(raw_path.unwrap_or(""), home);
    if full.is_empty() {
        return LocalSubtitle {
            label: t(locale, "skillCard.localFolder").to_string(),
            full_path: None,
        };
    }
    let sep = if full.contains('\\') && !full.contains('/') {
        "\\"
    } else {
        "/"
    };
    let parts: Vec<&str> = full
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    if full.chars().count() <= 28 || parts.len() <= 3 {
        return LocalSubtitle {
            label: full.clone(),
            full_path: Some(full),
        };
    }
    let leaf = parts[parts.len() - 1];
    let leading_slash = full.starts_with('/');
    let drive = parts[0].len() == 2
        && parts[0]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        && parts[0].ends_with(':');
    let head = if parts[0] == "~" || drive {
        format!("{}{}{}", parts[0], sep, parts.get(1).copied().unwrap_or(""))
    } else if leading_slash {
        format!("{sep}{}", parts[0])
    } else {
        parts[0].to_string()
    };
    LocalSubtitle {
        label: format!("{head}{sep}…{sep}{leaf}"),
        full_path: Some(full),
    }
}

fn local_folder_source(skill: &SkillRecord, home: &str, locale: Locale) -> SkillSource {
    let sub = format_local_subtitle(locale, skill.local_path.as_deref(), home);
    SkillSource::Folder {
        label: sub.label,
        path: sub.full_path,
    }
}

fn is_local_only_source(source: &str) -> bool {
    let lower = source.to_lowercase();
    lower.starts_with("local/") || lower.starts_with("bundle/")
}

/// `skillSource`：在线技能优先展示与技能名不同的仓库路径，退回 @author 或
/// HTTP 远端地址；本地技能 / 离线包展示本地目录标识。
pub fn skill_source(skill: &SkillRecord, home: &str, locale: Locale) -> SkillSource {
    if skill.skill_type == SkillType::Local {
        return local_folder_source(skill, home, locale);
    }
    if let Some(repo) = distinct_source(skill.source.as_deref(), &skill.name) {
        let http_url =
            browser_url(Some(skill.git_url.as_str())).or_else(|| browser_url(Some(repo.as_str())));
        if let Some(url) = http_url {
            return SkillSource::Url { label: repo, url };
        }
        if is_local_only_source(&repo) {
            return local_folder_source(skill, home, locale);
        }
        if let Some(url) = github_page_url(&repo) {
            return SkillSource::Url { label: repo, url };
        }
        return SkillSource::Text { label: repo };
    }
    let author = skill
        .author
        .as_deref()
        .unwrap_or("")
        .trim()
        .trim_start_matches('@');
    if !author.is_empty() {
        return match sanitize_github_owner(Some(author)) {
            Some(handle) => SkillSource::Url {
                label: format!("@{author}"),
                url: format!("https://github.com/{handle}"),
            },
            None => SkillSource::Text {
                label: format!("@{author}"),
            },
        };
    }
    if let Some(url) = browser_url(Some(skill.git_url.as_str())) {
        return SkillSource::Url {
            label: url.clone(),
            url,
        };
    }
    local_folder_source(skill, home, locale)
}

/// `skillSubtitle`：卡面副标题文本（来源 chip 的标签）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn skill_subtitle(skill: &SkillRecord, home: &str, locale: Locale) -> String {
    skill_source(skill, home, locale).label().to_string()
}

/// `overwritesLocalChanges`：upstream_change.kind === "local_changes"。
pub fn overwrites_local_changes(skill: &SkillRecord) -> bool {
    matches!(
        skill.upstream_change,
        Some(UpstreamChange::LocalChanges { .. })
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillStatusPill {
    None,
    UpstreamProblem {
        kind: UpstreamProblemKind,
    },
    Update {
        updating: bool,
        label_key: &'static str,
    },
}

/// `StatusPill` 的判定：问题牌 → 更新牌 → 无。
pub fn skill_status_pill(
    skill: &SkillRecord,
    settled: Option<&BTreeMap<String, SettledUpdateOutcome>>,
    busy: Option<&str>,
    updating_batch: &BTreeSet<String>,
) -> SkillStatusPill {
    if let Some(kind) = effective_upstream_problem(skill, settled) {
        return SkillStatusPill::UpstreamProblem { kind };
    }
    if show_skill_update_action(skill, settled) {
        let updating = skill_update_in_flight(skill, busy, updating_batch);
        let label_key = if updating {
            "common.updating"
        } else if overwrites_local_changes(skill) {
            "skillCard.updateOverwritesLocal"
        } else {
            "common.update"
        };
        return SkillStatusPill::Update {
            updating,
            label_key,
        };
    }
    SkillStatusPill::None
}

/// `problem() === "removed" ? ...` 的文案键。
pub fn upstream_problem_label_key(kind: UpstreamProblemKind) -> &'static str {
    match kind {
        UpstreamProblemKind::Removed => "skillCard.upstreamRemoved",
        UpstreamProblemKind::IdentityChanged => "skillCard.upstreamRenamed",
    }
}

/// `Description` 的文案选择：per-skill choice 不为 false 且 localized 可用就用它，
/// 否则原文；都空则 `skillCard.noDescription`。
pub fn description_text(
    skill: &SkillRecord,
    choice: Option<bool>,
    cached_translation: Option<&str>,
    locale: Locale,
) -> String {
    let localized = skill
        .localized_description
        .clone()
        .or_else(|| cached_translation.map(str::to_string));
    let use_localized = choice != Some(false) && localized.is_some();
    let text = if use_localized {
        localized.unwrap_or_default()
    } else {
        skill.description.clone()
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        t(locale, "skillCard.noDescription").to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRailSlot {
    pub profile_id: String,
    pub display_name: String,
    pub icon: Option<String>,
    pub linked: bool,
    pub pending: bool,
    pub label: String,
}

/// `CardFooter` 的 railSlots：targetable profiles × agent_links 命中（id 或
/// displayName）× pending（`name::profile.id`）。
pub fn card_rail_slots(
    skill: &SkillRecord,
    profiles: &[AgentProfileRecord],
    pending: &BTreeSet<String>,
    locale: Locale,
) -> Vec<SkillRailSlot> {
    let links: BTreeSet<&str> = skill.agent_links.iter().map(String::as_str).collect();
    profiles
        .iter()
        .filter(|profile| profile.targetable)
        .map(|profile| {
            let linked = links.contains(profile.id.as_str())
                || links.contains(profile.display_name.as_str());
            let pending_key = format!("{}::{}", skill.name, profile.id);
            let label = tf(
                locale,
                if linked {
                    "skillCard.unlinkAgent"
                } else {
                    "skillCard.linkAgent"
                },
                &[("agent", profile.display_name.as_str())],
            );
            SkillRailSlot {
                profile_id: profile.id.clone(),
                display_name: profile.display_name.clone(),
                icon: profile.icon.clone(),
                linked,
                pending: pending.contains(&pending_key),
                label,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_url_and_github_page_url_strip_and_validate() {
        assert_eq!(
            browser_url(Some("https://github.com/o/r.git/")),
            Some("https://github.com/o/r".into())
        );
        assert_eq!(browser_url(Some("ftp://x")), None);
        assert_eq!(
            github_page_url("o/r"),
            Some("https://github.com/o/r".into())
        );
        assert_eq!(github_page_url("bad owner/r"), None);
        assert_eq!(github_page_url("only"), None);
    }

    #[test]
    fn display_home_path_and_long_local_subtitle() {
        assert_eq!(display_home_path("/Users/xxww/x", "/Users/xxww"), "~/x");
        let sub = format_local_subtitle(
            Locale::En,
            Some("/Users/xxww/.skillstar/skills/orca-cli-extra-long"),
            "/Users/xxww",
        );
        assert_eq!(sub.label, "~/.skillstar/…/orca-cli-extra-long");
        assert!(sub.full_path.is_some());
    }

    #[test]
    fn skill_source_prefers_source_then_author_then_folder() {
        let skill = SkillRecord {
            name: "orca".into(),
            source: Some("owner/repo".into()),
            git_url: "https://github.com/owner/repo.git".into(),
            ..Default::default()
        };
        assert!(matches!(
            skill_source(&skill, "/h", Locale::En),
            SkillSource::Url { .. }
        ));
        let by_author = SkillRecord {
            author: Some("@alice".into()),
            ..Default::default()
        };
        assert_eq!(skill_subtitle(&by_author, "/h", Locale::En), "@alice");
        let local = SkillRecord {
            skill_type: SkillType::Local,
            ..Default::default()
        };
        assert!(matches!(
            skill_source(&local, "/h", Locale::En),
            SkillSource::Folder { .. }
        ));
    }

    #[test]
    fn status_pill_classifies_problem_update_and_none() {
        let mut skill = SkillRecord {
            name: "s".into(),
            update_available: true,
            ..Default::default()
        };
        assert_eq!(
            skill_status_pill(&skill, None, None, &BTreeSet::new()),
            SkillStatusPill::Update {
                updating: false,
                label_key: "common.update"
            }
        );
        skill.upstream_change = Some(UpstreamChange::LocalChanges {
            baseline_missing: None,
        });
        assert_eq!(
            skill_status_pill(&skill, None, None, &BTreeSet::new()),
            SkillStatusPill::Update {
                updating: false,
                label_key: "skillCard.updateOverwritesLocal"
            }
        );
        let busy = "s".to_string();
        let batch = BTreeSet::from(["s".to_string()]);
        assert_eq!(
            skill_status_pill(&skill, None, Some(&busy), &batch),
            SkillStatusPill::Update {
                updating: true,
                label_key: "common.updating"
            }
        );
        let removed = SkillRecord {
            upstream_change: Some(UpstreamChange::Removed),
            ..Default::default()
        };
        assert_eq!(
            skill_status_pill(&removed, None, None, &BTreeSet::new()),
            SkillStatusPill::UpstreamProblem {
                kind: UpstreamProblemKind::Removed
            }
        );
        assert_eq!(
            upstream_problem_label_key(UpstreamProblemKind::Removed),
            "skillCard.upstreamRemoved"
        );
        assert!(!overwrites_local_changes(&SkillRecord::default()));
    }

    #[test]
    fn description_text_prefers_localized_then_falls_back_to_no_description() {
        let skill = SkillRecord {
            description: " raw ".into(),
            localized_description: Some("译文".into()),
            ..Default::default()
        };
        assert_eq!(description_text(&skill, None, None, Locale::En), "译文");
        assert_eq!(
            description_text(&skill, Some(false), None, Locale::En),
            "raw"
        );
        let cached = SkillRecord {
            description: " raw ".into(),
            ..Default::default()
        };
        assert_eq!(
            description_text(&cached, None, Some("cache"), Locale::En),
            "cache"
        );
        let empty = SkillRecord::default();
        assert_eq!(
            description_text(&empty, None, None, Locale::En),
            t(Locale::En, "skillCard.noDescription")
        );
    }

    #[test]
    fn card_rail_slots_match_links_and_pending() {
        let skill = SkillRecord {
            name: "s".into(),
            agent_links: vec!["a".into()],
            ..Default::default()
        };
        let profiles = vec![
            AgentProfileRecord {
                id: "a".into(),
                display_name: "A".into(),
                targetable: true,
                ..Default::default()
            },
            AgentProfileRecord {
                id: "b".into(),
                display_name: "B".into(),
                targetable: true,
                ..Default::default()
            },
            AgentProfileRecord {
                id: "c".into(),
                display_name: "C".into(),
                targetable: false,
                ..Default::default()
            },
        ];
        let pending = BTreeSet::from(["s::b".to_string()]);
        let slots = card_rail_slots(&skill, &profiles, &pending, Locale::En);
        assert_eq!(slots.len(), 2);
        assert!(slots[0].linked);
        assert!(slots[1].pending);
        assert!(!slots[1].linked);
    }
}
