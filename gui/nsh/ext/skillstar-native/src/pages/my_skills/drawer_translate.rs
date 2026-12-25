//! 技能详情抽屉的描述翻译与会话状态。

use std::collections::BTreeSet;

use crate::i18n::Locale;
use crate::pages::my_skills::reader_strings::{reader_rejection_message, rt};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelRejection {
    pub model: String,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonGate {
    pub visible: bool,
    pub pending: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillOutcome {
    Done,
    Rejection(ModelRejection),
    Nothing,
}

/// `rejectionMessage`（走 readerStrings 的译文文案）。
pub fn rejection_message(locale: Locale, model: &str, detail: &str) -> String {
    reader_rejection_message(locale, model, detail)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerTranslateState {
    pub generation: u64,
    pub transport_failed: Option<String>,
    pub rejection: Option<ModelRejection>,
    pub prefs_epoch: u64,
    pub inflight: BTreeSet<String>,
    pub failed: BTreeSet<String>,
}

impl DrawerTranslateState {
    fn bump(&mut self) {
        self.generation += 1;
    }

    /// `resolveTranslate`：存储的 per-skill 选择优先，否则跟设置开关。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn resolve_translate(&self, choice: Option<bool>, descriptions_enabled: bool) -> bool {
        choice.unwrap_or(descriptions_enabled)
    }

    /// `descriptionLine`：开着译文显示缓存行，未命中显示原文。
    pub fn description_line(&self, text: &str, showing: bool, lookup: Option<&str>) -> String {
        if !showing {
            return text.to_string();
        }
        lookup.unwrap_or(text).to_string()
    }

    /// `buttonGate`：visible=needs_translation；pending=显示译文且引擎可用且未落地。
    pub fn button_gate(
        &self,
        text: &str,
        showing: bool,
        needs: bool,
        blocked: bool,
        lookup: Option<&str>,
    ) -> ButtonGate {
        let visible = needs;
        let pending = showing
            && !blocked
            && needs
            && lookup.is_none()
            && self.rejection.is_none()
            && !self.failed.contains(text.trim());
        ButtonGate { visible, pending }
    }

    /// `failureLine`：blocked 配置提示 / 模型拒绝 / 传输失败文案。
    pub fn failure_line(
        &self,
        text: Option<&str>,
        blocked: bool,
        needs: bool,
        lookup: Option<&str>,
        locale: Locale,
    ) -> Option<String> {
        if text.is_some() && lookup.is_some() {
            return None;
        }
        if blocked && (text.is_none() || needs) {
            return Some(rt(locale, "detailPanel.translationNeedsConfig"));
        }
        if let Some(rejection) = &self.rejection {
            return Some(rejection_message(locale, &rejection.model, &rejection.detail));
        }
        if let Some(text) = text
            && self.transport_failed.as_deref() == Some(text.trim())
        {
            return Some(rt(locale, "detailPanel.translationFailed"));
        }
        None
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn rejected(&self) -> bool {
        self.rejection.is_some()
    }

    /// `applyChoice`：返回 next（!showing）。从原文翻过去清拒绝与失败标记。
    pub fn apply_choice(&mut self, showing: bool) -> bool {
        let next = !showing;
        if !showing {
            self.rejection = None;
            self.failed.clear();
        }
        self.transport_failed = None;
        self.bump();
        next
    }

    /// `ensureTranslation` 的门；可排时返回 trim 后的 source 并记 inflight。
    pub fn begin_ensure(
        &mut self,
        text: &str,
        showing: bool,
        blocked: bool,
        needs: bool,
        lookup: Option<&str>,
    ) -> Option<String> {
        if !showing || self.rejection.is_some() || blocked {
            return None;
        }
        let trimmed = text.trim();
        if trimmed.is_empty() || !needs {
            return None;
        }
        if lookup.is_some() || self.inflight.contains(trimmed) || self.failed.contains(trimmed) {
            return None;
        }
        self.inflight.insert(trimmed.to_string());
        Some(trimmed.to_string())
    }

    /// `fill` 回包：Done → 清失败；Rejection → 钉住；Nothing → 记传输失败。
    pub fn finish_fill(&mut self, text: &str, outcome: FillOutcome) {
        let trimmed = text.trim().to_string();
        self.inflight.remove(&trimmed);
        match outcome {
            FillOutcome::Rejection(rejection) => {
                self.rejection = Some(rejection);
            }
            FillOutcome::Done => {
                self.failed.remove(&trimmed);
                if self.transport_failed.as_deref() == Some(trimmed.as_str()) {
                    self.transport_failed = None;
                }
            }
            FillOutcome::Nothing => self.mark_transport_failed(&trimmed),
        }
        self.bump();
    }

    /// `catch` 路径：清 inflight，记传输失败。
    pub fn fail_transport(&mut self, text: &str) {
        let trimmed = text.trim().to_string();
        self.inflight.remove(&trimmed);
        self.mark_transport_failed(&trimmed);
        self.bump();
    }

    fn mark_transport_failed(&mut self, trimmed: &str) {
        self.failed.insert(trimmed.to_string());
        self.transport_failed = Some(trimmed.to_string());
    }

    /// `retryTransport`：清失败标记后返回 trim 后的 source（调用方再 ensure）。
    pub fn retry_transport(&mut self, text: &str) -> String {
        let trimmed = text.trim().to_string();
        self.failed.remove(&trimmed);
        self.transport_failed = None;
        self.bump();
        trimmed
    }

    /// `onPrefsChanged`：清空会话簿记并 bump。
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn on_prefs_changed(&mut self) {
        self.prefs_epoch += 1;
        self.inflight.clear();
        self.failed.clear();
        self.rejection = None;
        self.transport_failed = None;
        self.bump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_rejection_message_uses_reader_strings() {
        assert_eq!(
            rejection_message(Locale::En, "m", "detail."),
            "\"m\" can't translate this: detail. Pick another model and try again."
        );
        assert!(rejection_message(Locale::ZhCn, "m", "").contains('m'));
    }

    #[test]
    fn drawer_gate_and_failure_line_match_the_contract() {
        let mut state = DrawerTranslateState::default();
        assert_eq!(state.button_gate("t", true, true, false, None), ButtonGate { visible: true, pending: true });
        state.failed.insert("t".into());
        assert!(!state.button_gate("t", true, true, false, None).pending);
        state.transport_failed = Some("t".into());
        assert!(state.failure_line(Some("t"), false, true, None, Locale::En).is_some());
        state.rejection = Some(ModelRejection { model: "m".into(), detail: "d".into() });
        assert!(state.rejected());
        assert!(state.failure_line(None, false, false, None, Locale::En).is_some());
    }

    #[test]
    fn drawer_apply_choice_and_bookkeeping() {
        let mut state = DrawerTranslateState::default();
        assert!(state.apply_choice(false));
        assert!(state.begin_ensure(" t ", true, false, true, None).is_some());
        assert!(state.begin_ensure("t", true, false, true, None).is_none());
        state.finish_fill("t", FillOutcome::Nothing);
        assert!(state.failed.contains("t"));
        state.retry_transport("t");
        assert!(!state.failed.contains("t"));
        state.on_prefs_changed();
        assert_eq!(state.prefs_epoch, 1);
        assert_eq!(state.generation, 4);
    }
}
