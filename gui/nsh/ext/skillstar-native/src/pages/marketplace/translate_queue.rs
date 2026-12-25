//! 市场描述翻译队列，维护缓存、待译集合与请求代次。

use std::collections::{BTreeMap, BTreeSet};

/// `BATCH_SIZE`（`BATCH_DELAY_MS` 24 留给宿主）。
pub const BATCH_SIZE: usize = 20;

/// `queue_description` 的参数束（避免 8 个位置参数）。
#[derive(Clone, Copy, Debug, Default)]
pub struct QueueDescriptionInput<'a> {
    pub description: &'a str,
    pub localized_description: Option<&'a str>,
    pub zh_locale: bool,
    pub descriptions_enabled: bool,
    pub blocked: bool,
    pub lookup_hit: Option<&'a str>,
    pub needs_translation: bool,
}

/// `queueMarketDescription` 的结果类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueOutcome {
    /// 不排（已本地化 / 空 / 缓存命中 / 非中文 / 关闭 / blocked / 已处理）。
    Skipped,
    /// `lookup` 预热命中：直接记缓存（TS 走 enqueueWarmHit）。
    WarmHit,
    /// 进 pending 队列。
    Queued,
}

/// 翻译队列的全局状态（TS 的 module signals + Sets）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketTranslateState {
    pub cache: BTreeMap<String, String>,
    pub pending: BTreeSet<String>,
    pub inflight: BTreeSet<String>,
    pub rejected: BTreeSet<String>,
    pub session_rejected: bool,
    /// `prefsEpoch`：翻译偏好变化/测试重置时 +1，旧回包据此丢弃。
    pub prefs_epoch: u64,
    /// `prefsGeneration`（响应式代际，用于触发重读）。
    pub generation: u64,
}

impl MarketTranslateState {
    /// `marketTranslatedText`：trim 后的 key 命中缓存（空值当无）。
    pub fn translated_text(&self, source: &str) -> Option<String> {
        let trimmed = source.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.cache.get(trimmed).filter(|value| !value.is_empty()).cloned()
    }

    /// `recordTranslations`：trim 后非空且变了的才写；返回是否有改动。
    pub fn record_translations(&mut self, done: &[(String, String)]) -> bool {
        let mut changed = false;
        for (source, text) in done {
            let src = source.trim();
            let translated = text.trim();
            if src.is_empty() || translated.is_empty() {
                continue;
            }
            if self.cache.get(src).map(String::as_str) == Some(translated) {
                continue;
            }
            self.cache.insert(src.to_string(), translated.to_string());
            changed = true;
        }
        changed
    }

    /// `queueMarketDescription` 的状态判定（桥调用由宿主代劳）。
    pub fn queue_description(&mut self, input: QueueDescriptionInput<'_>) -> QueueOutcome {
        if input
            .localized_description
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
        {
            return QueueOutcome::Skipped;
        }
        let source = input.description.trim();
        if source.is_empty() {
            return QueueOutcome::Skipped;
        }
        if self.cache.contains_key(source) {
            return QueueOutcome::Skipped;
        }
        if !input.zh_locale || !input.descriptions_enabled {
            return QueueOutcome::Skipped;
        }
        if let Some(hit) = input.lookup_hit
            && !hit.trim().is_empty()
        {
            self.record_translations(&[(source.to_string(), hit.to_string())]);
            return QueueOutcome::WarmHit;
        }
        if self.session_rejected || input.blocked {
            return QueueOutcome::Skipped;
        }
        if self.inflight.contains(source)
            || self.pending.contains(source)
            || self.rejected.contains(source)
        {
            return QueueOutcome::Skipped;
        }
        if !input.needs_translation {
            return QueueOutcome::Skipped;
        }
        self.pending.insert(source.to_string());
        QueueOutcome::Queued
    }

    /// `flushQueue` 取批：从 pending 取至多 `BATCH_SIZE` 个（跳缓存/inflight），
    /// 取中的进 inflight。
    pub fn take_batch(&mut self, batch_size: usize) -> Vec<String> {
        if self.pending.is_empty() || self.session_rejected {
            return Vec::new();
        }
        let mut batch = Vec::new();
        let candidates: Vec<String> = self.pending.iter().cloned().collect();
        for src in candidates {
            self.pending.remove(&src);
            if self.cache.contains_key(&src) || self.inflight.contains(&src) {
                continue;
            }
            self.inflight.insert(src.clone());
            batch.push(src);
            if batch.len() >= batch_size {
                break;
            }
        }
        batch
    }

    /// `flushQueue` 的回包：记 done；rejection 置 session_rejected 并标 rejected；
    /// 清这批的 inflight。返回 (记录是否改动, 是否被拒)。
    pub fn complete_batch(
        &mut self,
        batch: &[String],
        done: &[(String, String)],
        rejected: bool,
    ) -> (bool, bool) {
        let changed = self.record_translations(done);
        if rejected {
            self.session_rejected = true;
            for src in batch {
                self.rejected.insert(src.clone());
            }
        }
        for src in batch {
            self.inflight.remove(src);
        }
        (changed, rejected)
    }

    /// `translationPrefsChanged` 的订阅：清空一切并 +1 代际。
    pub fn on_prefs_changed(&mut self) {
        self.prefs_epoch += 1;
        self.pending.clear();
        self.inflight.clear();
        self.rejected.clear();
        self.session_rejected = false;
        self.cache.clear();
        self.generation += 1;
    }

    /// `resetMarketTranslateForTest`：同样清字段（不动 generation）。
    #[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调，对应壳的 resetMarketTranslateForTest 入口）；原样搬来保持契约完整")]
    pub fn reset_for_test(&mut self) {
        self.prefs_epoch += 1;
        self.pending.clear();
        self.inflight.clear();
        self.rejected.clear();
        self.session_rejected = false;
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_translations_trims_dedupes_and_ignores_empty() {
        let mut state = MarketTranslateState::default();
        assert!(!state.record_translations(&[("  ".into(), "x".into())]));
        assert!(state.record_translations(&[(" a ".into(), " A ".into())]));
        assert_eq!(state.translated_text("a").as_deref(), Some("A"));
        assert!(!state.record_translations(&[("a".into(), "A".into())]));
        assert!(state.translated_text("   ").is_none());
    }

    #[test]
    fn queue_description_respects_all_the_early_exits() {
        let mut state = MarketTranslateState::default();
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "d", localized_description: Some("ld"), zh_locale: true, descriptions_enabled: true, blocked: false, lookup_hit: None, needs_translation: true }),
            QueueOutcome::Skipped
        );
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "d", localized_description: None, zh_locale: false, descriptions_enabled: true, blocked: false, lookup_hit: None, needs_translation: true }),
            QueueOutcome::Skipped
        );
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "d", localized_description: None, zh_locale: true, descriptions_enabled: true, blocked: false, lookup_hit: Some("hit"), needs_translation: true }),
            QueueOutcome::WarmHit
        );
        assert_eq!(state.translated_text("d").as_deref(), Some("hit"));
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "e", localized_description: None, zh_locale: true, descriptions_enabled: true, blocked: false, lookup_hit: None, needs_translation: true }),
            QueueOutcome::Queued
        );
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "e", localized_description: None, zh_locale: true, descriptions_enabled: true, blocked: false, lookup_hit: None, needs_translation: true }),
            QueueOutcome::Skipped
        );
    }

    #[test]
    fn take_batch_moves_to_inflight_and_complete_clears_it() {
        let mut state = MarketTranslateState::default();
        state.pending.insert("a".into());
        state.pending.insert("b".into());
        let batch = state.take_batch(1);
        assert_eq!(batch, vec!["a".to_string()]);
        assert!(state.inflight.contains("a"));
        let (changed, rejected) = state.complete_batch(&batch, &[("a".into(), "A".into())], false);
        assert!(changed);
        assert!(!rejected);
        assert!(!state.inflight.contains("a"));
    }

    #[test]
    fn rejection_marks_the_session_and_prefs_change_clears_everything() {
        let mut state = MarketTranslateState::default();
        state.pending.insert("a".into());
        let batch = state.take_batch(20);
        let (_, rejected) = state.complete_batch(&batch, &[], true);
        assert!(rejected);
        assert!(state.session_rejected);
        assert!(state.rejected.contains("a"));
        assert_eq!(
            state.queue_description(QueueDescriptionInput { description: "b", localized_description: None, zh_locale: true, descriptions_enabled: true, blocked: false, lookup_hit: None, needs_translation: true }),
            QueueOutcome::Skipped
        );
        state.on_prefs_changed();
        assert!(state.cache.is_empty() && state.rejected.is_empty());
        assert!(!state.session_rejected);
        assert_eq!(state.prefs_epoch, 1);
    }
}
