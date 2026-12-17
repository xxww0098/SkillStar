//! 行级保存状态。
//!
//! 乐观编辑的每一行只带一个阶段；重试闭包留在独立的 map（这里用 `retries` 布尔代表有重试），
//! saved 的自动清除由调用方在 `SAVED_MS` 之后调 `expire_saved`。

use std::collections::{BTreeMap, BTreeSet};

pub const SAVED_MS: u64 = 1600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavePhase {
    Saving,
    Saved,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveMark {
    pub phase: SavePhase,
    pub reason: Option<String>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SaveStatusStore {
    marks: BTreeMap<String, SaveMark>,
    retries: BTreeSet<String>,
    saved_timers: BTreeSet<String>,
}

impl SaveStatusStore {
    pub fn begin_save(&mut self, id: &str) {
        self.saved_timers.remove(id);
        self.retries.remove(id);
        self.marks.insert(id.to_string(), SaveMark { phase: SavePhase::Saving, reason: None });
    }

    pub fn finish_save(&mut self, id: &str) {
        self.saved_timers.remove(id);
        self.retries.remove(id);
        self.marks.insert(id.to_string(), SaveMark { phase: SavePhase::Saved, reason: None });
        self.saved_timers.insert(id.to_string());
    }

    pub fn fail_save(&mut self, id: &str, reason: &str, has_retry: bool) {
        self.saved_timers.remove(id);
        if has_retry { self.retries.insert(id.to_string()); } else { self.retries.remove(id); }
        self.marks.insert(id.to_string(), SaveMark { phase: SavePhase::Failed, reason: Some(reason.to_string()) });
    }

    pub fn save_mark(&self, id: &str) -> Option<&SaveMark> {
        self.marks.get(id)
    }

    pub fn has_retry(&self, id: &str) -> bool {
        self.retries.contains(id)
    }

    pub fn retry_save(&self, id: &str) -> bool {
        self.retries.contains(id)
    }

    /// `SAVED_MS` 之后调用：只有仍是 Saved 的那条才清掉。
    pub fn expire_saved(&mut self, id: &str) {
        if !self.saved_timers.remove(id) { return; }
        if self.marks.get(id).is_some_and(|mark| mark.phase == SavePhase::Saved) {
            self.marks.remove(id);
        }
    }

    pub fn saved_timer_count(&self) -> usize { self.saved_timers.len() }
    pub fn mark_count(&self) -> usize { self.marks.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_status_runs_saving_saved_then_expires() {
        let mut store = SaveStatusStore::default();
        store.begin_save("a");
        assert_eq!(store.save_mark("a").map(|m| m.phase), Some(SavePhase::Saving));
        store.finish_save("a");
        assert_eq!(store.save_mark("a").map(|m| m.phase), Some(SavePhase::Saved));
        assert_eq!(store.saved_timer_count(), 1);
        store.expire_saved("a");
        assert!(store.save_mark("a").is_none());
    }

    #[test]
    fn failure_keeps_reason_and_retry_then_begin_clears_retry() {
        let mut store = SaveStatusStore::default();
        store.fail_save("b", "nope", true);
        let mark = store.save_mark("b").unwrap();
        assert_eq!(mark.phase, SavePhase::Failed);
        assert_eq!(mark.reason.as_deref(), Some("nope"));
        assert!(store.has_retry("b"));
        assert!(store.retry_save("b"));
        store.begin_save("b");
        assert!(!store.has_retry("b"));
        assert_eq!(store.save_mark("b").map(|m| m.phase), Some(SavePhase::Saving));
    }
}
