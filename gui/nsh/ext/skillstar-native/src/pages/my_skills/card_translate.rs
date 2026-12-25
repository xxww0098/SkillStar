//! 卡片描述翻译队列与会话缓存。

use std::collections::{BTreeMap, BTreeSet};

use crate::pages::my_skills::filters::SkillRecord;

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const BATCH_SIZE: usize = 20;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/card_translate.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const BATCH_DELAY_MS: u64 = 24;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct CardTranslateState {
    pub cache: BTreeMap<String, String>,
    pub pending_queue: BTreeSet<String>,
    pub inflight_sources: BTreeSet<String>,
    pub rejected_sources: BTreeSet<String>,
    pub pending_warm_hits: BTreeMap<String, String>,
    pub session_rejected: bool,
    pub prefs_epoch: u64,
    pub generation: u64,
}

/// `isChineseLocale`：locale tag 以 zh 开头。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn is_chinese_locale(tag: &str) -> bool {
    tag.starts_with("zh")
}

/// `cardTranslatedText`：trim 后非空且在会话缓存里有非空译文。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn card_translated_text(cache: &BTreeMap<String, String>, source: &str) -> Option<String> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return None;
    }
    cache.get(trimmed).filter(|text| !text.is_empty()).cloned()
}

/// `shouldAuto` 的门：choice===true，或 choice===undefined 且全局开关 + 中文。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn should_auto_translate(
    choice: Option<bool>,
    descriptions_enabled: bool,
    chinese: bool,
) -> bool {
    if choice == Some(false) {
        return false;
    }
    choice == Some(true) || (descriptions_enabled && chinese)
}

/// `fillSelectedDescriptions` 的 unique：trim、去空、跳过已有缓存，保序去重。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn dedupe_sources(sources: &[String], cache: &BTreeMap<String, String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in sources {
        let trimmed = raw.trim();
        if trimmed.is_empty() || cache.contains_key(trimmed) {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// `applyDoneToSignals`：trim 后的 (source, text)；空源或空译文丢弃。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn normalized_done(done: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (source, text) in done {
        let src = source.trim();
        let text = text.trim();
        if src.is_empty() || text.is_empty() {
            continue;
        }
        out.push((src.to_string(), text.to_string()));
    }
    out
}

/// `applyDoneToSignals` 的 skills 回填：description.trim() 命中才改 localized_description。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn apply_done_to_skills(skills: &mut [SkillRecord], done: &[(String, String)]) -> bool {
    let map: BTreeMap<String, String> = normalized_done(done).into_iter().collect();
    if map.is_empty() {
        return false;
    }
    let mut changed = false;
    for skill in skills.iter_mut() {
        let key = skill.description.trim();
        if let Some(hit) = map.get(key)
            && skill.localized_description.as_deref() != Some(hit.as_str())
        {
            skill.localized_description = Some(hit.clone());
            changed = true;
        }
    }
    changed
}

impl CardTranslateState {
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn bump(&mut self) {
        self.generation += 1;
    }

    /// 当前缓存里的译文（`cardTranslatedText` 的状态版）。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn translated_text(&self, source: &str) -> Option<String> {
        card_translated_text(&self.cache, source)
    }

    /// `recordCardTranslations` / `applyDoneToSignals` 的缓存写：空 done 不动。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn record_translations(&mut self, done: &[(String, String)]) -> bool {
        let normalized = normalized_done(done);
        if normalized.is_empty() {
            return false;
        }
        for (source, text) in &normalized {
            self.cache.insert(source.clone(), text.clone());
        }
        true
    }

    /// `flushQueue` 的取批：跳过已缓存与 inflight，最多 BATCH_SIZE，记 inflight。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn take_batch(&mut self) -> Vec<String> {
        let mut batch = Vec::new();
        let pending: Vec<String> = self.pending_queue.iter().cloned().collect();
        for src in pending {
            self.pending_queue.remove(&src);
            if self.cache.contains_key(&src) || self.inflight_sources.contains(&src) {
                continue;
            }
            self.inflight_sources.insert(src.clone());
            batch.push(src);
            if batch.len() >= BATCH_SIZE {
                break;
            }
        }
        batch
    }

    /// `flushQueue` 的 finally：清 inflight；拒绝时整批记 rejected 并钉 sessionRejected。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn finish_batch(&mut self, batch: &[String], rejection: bool) {
        if rejection {
            self.session_rejected = true;
            for src in batch {
                self.rejected_sources.insert(src.clone());
            }
        }
        for src in batch {
            self.inflight_sources.remove(src);
        }
    }

    /// `translationPrefsChanged` 的整表清空（缓存、队列、拒绝态）。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn on_prefs_changed(&mut self) {
        self.prefs_epoch += 1;
        self.pending_queue.clear();
        self.inflight_sources.clear();
        self.rejected_sources.clear();
        self.pending_warm_hits.clear();
        self.session_rejected = false;
        self.cache.clear();
        self.bump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_locale_and_auto_gate() {
        assert!(is_chinese_locale("zh-CN"));
        assert!(!is_chinese_locale("en"));
        assert!(should_auto_translate(Some(true), false, false));
        assert!(should_auto_translate(None, true, true));
        assert!(!should_auto_translate(Some(false), true, true));
        assert!(!should_auto_translate(None, false, true));
    }

    #[test]
    fn cache_lookup_record_and_skills_patch() {
        let mut state = CardTranslateState::default();
        assert!(state.record_translations(&[(" src ".into(), " txt ".into())]));
        assert_eq!(state.translated_text("src").as_deref(), Some("txt"));
        assert_eq!(state.translated_text("  "), None);

        let mut skills = vec![SkillRecord { description: "src".into(), ..Default::default() }];
        assert!(apply_done_to_skills(&mut skills, &[("src".into(), "txt".into())]));
        assert_eq!(skills[0].localized_description.as_deref(), Some("txt"));
        assert!(!apply_done_to_skills(&mut skills, &[("src".into(), "txt".into())]));
    }

    #[test]
    fn take_batch_dedupes_and_finish_marks_rejection() {
        let mut state = CardTranslateState::default();
        state.pending_queue.insert("a".into());
        state.pending_queue.insert("b".into());
        state.cache.insert("b".into(), "B".into());
        assert_eq!(state.take_batch(), vec!["a".to_string()]);
        assert!(state.inflight_sources.contains("a"));
        state.finish_batch(&["a".to_string()], true);
        assert!(state.session_rejected);
        assert!(state.rejected_sources.contains("a"));
        assert!(!state.inflight_sources.contains("a"));
        state.on_prefs_changed();
        assert_eq!(state.prefs_epoch, 1);
        assert!(state.cache.is_empty());
        assert_eq!(dedupe_sources(&["a".into(), " a ".into(), "".into()], &BTreeMap::new()), vec!["a".to_string()]);
    }
}
