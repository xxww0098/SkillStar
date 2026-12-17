//! 「智能体」分区受管技能暂停快照。

use crate::i18n::{t, tf, Locale};
use crate::pages::settings::agent_connections_state::ManagedStateDto;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseStatus {
    Loading,
    Empty,
    Active,
    Paused,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Pause,
    Restore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauseSnapshot {
    pub status: PauseStatus,
    pub active: Vec<String>,
    pub suspended: Vec<String>,
    pub action: Option<PauseAction>,
    pub checked: bool,
}

fn unique_names(names: &[String]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut unique = Vec::new();
    for raw in names {
        let name = raw.trim().to_string();
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        unique.push(name);
    }
    unique
}

/// `pauseSnapshot`：undefined → loading；有 suspended 且无 active → paused 等。
pub fn pause_snapshot(state: Option<&ManagedStateDto>) -> PauseSnapshot {
    let Some(state) = state else {
        return PauseSnapshot {
            status: PauseStatus::Loading,
            active: Vec::new(),
            suspended: Vec::new(),
            action: None,
            checked: false,
        };
    };
    let active = unique_names(&state.active_skill_names);
    let suspended = unique_names(&state.suspended_skill_names);
    let has_active = !active.is_empty();
    let has_suspended = !suspended.is_empty();
    let status = if has_suspended {
        if has_active { PauseStatus::Partial } else { PauseStatus::Paused }
    } else if has_active {
        PauseStatus::Active
    } else {
        PauseStatus::Empty
    };
    PauseSnapshot {
        status,
        active,
        suspended,
        action: if has_suspended {
            Some(PauseAction::Restore)
        } else if has_active {
            Some(PauseAction::Pause)
        } else {
            None
        },
        checked: status == PauseStatus::Active,
    }
}

/// `managedStatusText`：pending → 更新中；各快照状态 → 对应文案。
pub fn managed_status_text(locale: Locale, pending: bool, snapshot: &PauseSnapshot) -> String {
    if pending {
        return t(locale, "settings.managedSkillsUpdating").to_string();
    }
    match snapshot.status {
        PauseStatus::Loading => t(locale, "settings.managedSkillsChecking").to_string(),
        PauseStatus::Empty => t(locale, "settings.noManagedSkills").to_string(),
        PauseStatus::Paused => {
            let count = snapshot.suspended.len().to_string();
            tf(locale, "settings.managedSkillsPausedCount", &[("count", &count)])
        }
        PauseStatus::Partial => {
            let paused = snapshot.suspended.len().to_string();
            let active = snapshot.active.len().to_string();
            tf(locale, "settings.managedSkillsPartialCount", &[("paused", &paused), ("active", &active)])
        }
        PauseStatus::Active => {
            let count = snapshot.active.len().to_string();
            tf(locale, "settings.managedSkillsActiveCount", &[("count", &count)])
        }
    }
}

/// `slug`：非字母数字/连字符 → 连字符（模板 testID 的稳定化）。
pub fn slug(text: &str) -> String {
    text.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' { ch } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_snapshot_handles_empty_active_partial_and_missing() {
        let missing = pause_snapshot(None);
        assert_eq!(missing.status, PauseStatus::Loading);
        assert!(!missing.checked);
        let empty = pause_snapshot(Some(&ManagedStateDto::default()));
        assert_eq!(empty.status, PauseStatus::Empty);
        assert_eq!(empty.action, None);
        let active = pause_snapshot(Some(&ManagedStateDto {
            active_skill_names: vec![" a ".into(), "a".into(), "b".into()],
            suspended_skill_names: vec![],
        }));
        assert_eq!(active.status, PauseStatus::Active);
        assert_eq!(active.active, vec!["a", "b"]);
        assert_eq!(active.action, Some(PauseAction::Pause));
        assert!(active.checked);
        let partial = pause_snapshot(Some(&ManagedStateDto {
            active_skill_names: vec!["a".into()],
            suspended_skill_names: vec!["b".into()],
        }));
        assert_eq!(partial.status, PauseStatus::Partial);
        assert_eq!(partial.action, Some(PauseAction::Restore));
        assert!(!partial.checked);
        let paused = pause_snapshot(Some(&ManagedStateDto {
            active_skill_names: vec![],
            suspended_skill_names: vec!["b".into()],
        }));
        assert_eq!(paused.status, PauseStatus::Paused);
    }

    #[test]
    fn managed_status_text_uses_locale_keys_and_slug_sanitizes() {
        let snap = pause_snapshot(Some(&ManagedStateDto { active_skill_names: vec!["a".into()], ..Default::default() }));
        assert!(!managed_status_text(Locale::En, false, &snap).is_empty());
        assert!(!managed_status_text(Locale::En, true, &snap).is_empty());
        assert_eq!(slug("a b/c"), "a-b-c");
        assert_eq!(slug("agent_1"), "agent-1");
    }
}
