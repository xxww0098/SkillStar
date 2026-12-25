//! 批量选择胶囊的判定与门。

use std::collections::{BTreeMap, BTreeSet};

use crate::pages::my_skills::detail_facts::description_source;
use crate::pages::my_skills::filters::{AgentProfileRecord, SkillRecord};

pub const SELECTION_BAR_INSET: f32 = 12.0;
pub const LINK_AGENTS_VISIBLE: usize = 6;
pub const LINK_AGENTS_VIEW_H: f32 = 198.0;

/// 翻译门。测试注入替身。
pub trait TranslationGate {
    fn needs_translation(&self, source: &str) -> bool;
    fn cached_translation(&self, source: &str) -> Option<String>;
}

/// `translateIdleNames`：选中 + 需译 + 排除「已请求且缓存命中」后的名字。
pub fn translate_idle_names(
    skills_to_scan: &[SkillRecord],
    batch: &BTreeSet<String>,
    choices: &BTreeMap<String, bool>,
    global_on: bool,
    gate: &dyn TranslationGate,
) -> Vec<String> {
    let mut idle = Vec::new();
    for skill in skills_to_scan {
        if !batch.contains(&skill.name) {
            continue;
        }
        let Some(source) = description_source(skill) else {
            continue;
        };
        if !gate.needs_translation(&source) {
            continue;
        }
        let requested = choices.get(&skill.name).copied().unwrap_or(global_on);
        if requested && gate.cached_translation(&source).is_some() {
            continue;
        }
        idle.push(skill.name.clone());
    }
    idle
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectAllFace {
    pub all: bool,
    pub some: bool,
    pub icon: &'static str,
}

/// `selectAllFace`：全选三态（square / squareMinus / squareCheck）。
pub fn select_all_face(filtered: &[SkillRecord], batch: &BTreeSet<String>) -> SelectAllFace {
    let all = !filtered.is_empty() && filtered.iter().all(|skill| batch.contains(&skill.name));
    let some = !batch.is_empty() && !all;
    SelectAllFace {
        all,
        some,
        icon: if all { "squareCheck" } else if some { "squareMinus" } else { "square" },
    }
}

/// `updatesInSelection`：选中的卡里待更新的数量。
pub fn updates_in_selection(skills_to_scan: &[SkillRecord], batch: &BTreeSet<String>) -> usize {
    skills_to_scan
        .iter()
        .filter(|skill| batch.contains(&skill.name) && skill.update_available)
        .count()
}

/// `targetableAgents`：facade 的 targetable 位（enabled 且有全局技能目录）。
pub fn targetable_agents(records: &[AgentProfileRecord]) -> Vec<AgentProfileRecord> {
    records
        .iter()
        .filter(|profile| profile.targetable)
        .cloned()
        .collect()
}

/// `toggleSelectAll`：全选态清整个批次，否则把过滤集全名并入。
pub fn toggle_select_all(batch: &mut BTreeSet<String>, filtered: &[SkillRecord]) {
    if select_all_face(filtered, batch).all {
        batch.clear();
        return;
    }
    for skill in filtered {
        batch.insert(skill.name.clone());
    }
}

/// `SelectionBarSlot` 的挂载门：空批次不挂浮层。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn selection_bar_visible(batch: &BTreeSet<String>) -> bool {
    !batch.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Gate;
    impl TranslationGate for Gate {
        fn needs_translation(&self, source: &str) -> bool {
            !source.contains("中文")
        }
        fn cached_translation(&self, source: &str) -> Option<String> {
            (source == "cached").then(|| "缓存".to_string())
        }
    }

    fn skill(name: &str, description: &str) -> SkillRecord {
        SkillRecord { name: name.into(), description: description.into(), ..Default::default() }
    }

    #[test]
    fn idle_names_gate_selected_needs_and_cache() {
        let skills = vec![skill("a", "hello"), skill("b", "中文"), skill("c", "cached")];
        let batch = BTreeSet::from(["a".to_string(), "b".to_string(), "c".to_string()]);
        let choices = BTreeMap::from([("c".to_string(), true)]);
        assert_eq!(translate_idle_names(&skills, &batch, &choices, false, &Gate), vec!["a".to_string()]);
    }

    #[test]
    fn select_all_face_three_states_and_toggle() {
        let filtered = vec![skill("a", "x"), skill("b", "y")];
        let mut batch = BTreeSet::new();
        assert_eq!(select_all_face(&filtered, &batch).icon, "square");
        toggle_select_all(&mut batch, &filtered);
        assert_eq!(select_all_face(&filtered, &batch).icon, "squareCheck");
        batch.remove("a");
        assert_eq!(select_all_face(&filtered, &batch).icon, "squareMinus");
        toggle_select_all(&mut batch, &filtered);
        assert_eq!(select_all_face(&filtered, &batch).icon, "squareCheck");
        toggle_select_all(&mut batch, &filtered);
        assert!(batch.is_empty());
        assert!(!selection_bar_visible(&batch));
    }

    #[test]
    fn updates_and_targetable_agents() {
        let mut skills = vec![skill("a", "x"), skill("b", "y")];
        skills[0].update_available = true;
        let batch = BTreeSet::from(["a".to_string(), "b".to_string()]);
        assert_eq!(updates_in_selection(&skills, &batch), 1);
        let profiles = vec![
            AgentProfileRecord { id: "a".into(), targetable: true, ..Default::default() },
            AgentProfileRecord { id: "b".into(), targetable: false, ..Default::default() },
        ];
        assert_eq!(targetable_agents(&profiles).len(), 1);
    }
}
