//! 上游详情形状、乐观翻链与未受管跳过文案。

use crate::i18n::{t, Locale};
use crate::pages::my_skills::filters::SkillRecord;

/// `MySkillsDrawer.upstreamNote` 的桥形状。
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/detail_drawer_actions.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub enum UpstreamDetail {
    Removed,
    IdentityChanged { upstream_name: String },
    LocalChanges { baseline_missing: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerSiblingSkill {
    pub name: String,
    pub source: String,
    pub folder_path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModifiedAgentCopyDto {
    pub skill_name: String,
    pub agent_id: String,
    pub agent_display_name: String,
    pub target_dir: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnmanagedAgentEntryDto {
    pub skill_name: String,
    pub agent_id: String,
    pub agent_display_name: String,
    pub target_dir: String,
    pub is_symlink: bool,
    pub can_adopt_to_hub: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerExtrasDto {
    pub called: Option<String>,
    pub beside_skills: Vec<DrawerSiblingSkill>,
    pub modified_copies: Vec<ModifiedAgentCopyDto>,
    pub unmanaged_entries: Vec<UnmanagedAgentEntryDto>,
}

/// commands.rs pending_agents 的键：`skill:::agent`（两个冒号）。
pub fn pending_key(name: &str, agent_id: &str) -> String {
    format!("{name}::{agent_id}")
}

/// `unmanagedSkipActionLabel`：未受管真实目录 / 外来链接才有接管按钮。
pub fn unmanaged_skip_action_label(locale: Locale, code: &str) -> Option<String> {
    match code {
        "unmanaged_real_directory" => Some(t(locale, "skillToggle.backupAndTakeOver").to_string()),
        "foreign_link" => Some(t(locale, "skillToggle.takeOverLink").to_string()),
        _ => None,
    }
}

/// `flipAgentLink` 的纯函数版：返回新 links 与之前的 wasLinked。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn flip_agent_link(links: &[String], display_name: &str, enable: bool) -> (Vec<String>, bool) {
    let was_linked = links.iter().any(|link| link == display_name);
    if enable && !was_linked {
        let mut next = links.to_vec();
        next.push(display_name.to_string());
        (next, was_linked)
    } else if !enable {
        let next = links
            .iter()
            .filter(|link| link.as_str() != display_name)
            .cloned()
            .collect();
        (next, was_linked)
    } else {
        (links.to_vec(), was_linked)
    }
}

/// `restoreAgentLink`：先摘掉再按 wasLinked 放回。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn restore_agent_link(links: &[String], display_name: &str, was_linked: bool) -> Vec<String> {
    let mut next: Vec<String> = links
        .iter()
        .filter(|link| link.as_str() != display_name)
        .cloned()
        .collect();
    if was_linked {
        next.push(display_name.to_string());
    }
    next
}

/// `MySkillsDrawer.toggleAgent` 的返回形状。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToggleOutcome {
    Applied,
    Skipped { code: String, path: String, reason: String },
}

/// `runToggle` 的 skipped 分支落成的通知形态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToggleSkipPresentation {
    TakeOver { label: String },
    ResolveInDrawer { label: String },
    WarningOnly,
}

/// `runToggle` 的 skipped 分支：接管标签（有 ops 时）→ modified_agent_copy 去抽屉 → 普通 warning。
pub fn toggle_skip_presentation(
    locale: Locale,
    outcome: &ToggleOutcome,
    has_take_over: bool,
) -> ToggleSkipPresentation {
    let ToggleOutcome::Skipped { code, .. } = outcome else {
        return ToggleSkipPresentation::WarningOnly;
    };
    if has_take_over
        && let Some(label) = unmanaged_skip_action_label(locale, code)
    {
        return ToggleSkipPresentation::TakeOver { label };
    }
    if code == "modified_agent_copy" {
        return ToggleSkipPresentation::ResolveInDrawer {
            label: t(locale, "skillToggle.resolveInDrawer").to_string(),
        };
    }
    ToggleSkipPresentation::WarningOnly
}

pub const TOGGLE_SKIP_REPLACE_KEY: &str = "skill-toggle-skip";

/// `saveId = link:{name}:{agentId}`。
pub fn save_id(name: &str, agent_id: &str) -> String {
    format!("link:{name}:{agent_id}")
}

/// `runMasterToggle` 的 pending 前缀门：任一 pending 键以 `{name}::` 开头就不发。
pub fn has_pending_for_skill(pending: &std::collections::BTreeSet<String>, name: &str) -> bool {
    let prefix = format!("{name}::");
    pending.iter().any(|key| key.starts_with(&prefix))
}

/// 乐观翻链在 `skills` 列表上的原位修改。找不到该记录返回 None。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn flip_skill_agent_link(
    skills: &mut [SkillRecord],
    name: &str,
    display_name: &str,
    enable: bool,
) -> Option<bool> {
    let index = skills.iter().position(|record| record.name == name)?;
    let (next, was_linked) = flip_agent_link(&skills[index].agent_links, display_name, enable);
    skills[index].agent_links = next;
    Some(was_linked)
}

/// `restoreAgentLink` 在 `skills` 列表上的原位恢复。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/detail_drawer_actions.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn restore_skill_agent_link(
    skills: &mut [SkillRecord],
    name: &str,
    display_name: &str,
    was_linked: bool,
) {
    if let Some(index) = skills.iter().position(|record| record.name == name) {
        skills[index].agent_links =
            restore_agent_link(&skills[index].agent_links, display_name, was_linked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmanaged_skip_label_known_codes_and_none() {
        assert!(unmanaged_skip_action_label(Locale::ZhCn, "unmanaged_real_directory").is_some());
        assert!(unmanaged_skip_action_label(Locale::En, "foreign_link").is_some());
        assert!(unmanaged_skip_action_label(Locale::En, "other").is_none());
        assert_eq!(pending_key("a", "b"), "a::b");
    }

    #[test]
    fn flip_and_restore_agent_link_match_the_ts() {
        let links = vec!["a".to_string()];
        let (next, was) = flip_agent_link(&links, "b", true);
        assert_eq!(next, vec!["a".to_string(), "b".to_string()]);
        assert!(!was);
        let (same, was) = flip_agent_link(&links, "a", true);
        assert_eq!(same, links);
        assert!(was);
        let (removed, _) = flip_agent_link(&links, "a", false);
        assert!(removed.is_empty());
        assert_eq!(restore_agent_link(&removed, "a", true), links);
    }

    #[test]
    fn flip_skill_agent_link_updates_in_place() {
        let mut skills = vec![SkillRecord { name: "s".into(), ..Default::default() }];
        let was = flip_skill_agent_link(&mut skills, "s", "a", true);
        assert_eq!(was, Some(false));
        assert_eq!(skills[0].agent_links, vec!["a".to_string()]);
        assert_eq!(flip_skill_agent_link(&mut skills, "missing", "a", true), None);
    }

    #[test]
    fn toggle_skip_presentation_routes_takeover_then_drawer_then_warning() {
        let skipped = ToggleOutcome::Skipped {
            code: "foreign_link".into(), path: "/p".into(), reason: "".into(),
        };
        assert!(matches!(
            toggle_skip_presentation(Locale::En, &skipped, true),
            ToggleSkipPresentation::TakeOver { .. }
        ));
        assert_eq!(
            toggle_skip_presentation(Locale::En, &skipped, false),
            ToggleSkipPresentation::WarningOnly
        );
        let modified = ToggleOutcome::Skipped {
            code: "modified_agent_copy".into(), path: "/p".into(), reason: "".into(),
        };
        assert!(matches!(
            toggle_skip_presentation(Locale::En, &modified, false),
            ToggleSkipPresentation::ResolveInDrawer { .. }
        ));
        assert_eq!(save_id("s", "a"), "link:s:a");
        let mut pending = std::collections::BTreeSet::new();
        pending.insert(pending_key("s", "a"));
        assert!(has_pending_for_skill(&pending, "s"));
    }
}
