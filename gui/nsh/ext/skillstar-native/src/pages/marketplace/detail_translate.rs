//! 管理详情页描述翻译的会话、缓存和重试状态。

use std::collections::BTreeSet;

use crate::i18n::Locale;
use crate::pages::marketplace::market_strings::{mt, mtf};

/// 模型拒绝（FillReport.rejection 的桥形状）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelRejection {
    pub model: String,
    pub detail: String,
}

/// `buttonGate` 的两个布尔。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonGate {
    pub visible: bool,
    pub pending: bool,
}

/// `fill` 回包的三类结果（done 命中 / 模型拒绝 / 传输失败）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillOutcome {
    Done,
    Rejection(ModelRejection),
    Nothing,
}

/// `rejectionMessage`：detail 末尾的 . / 。 去掉后拼文案。
pub fn rejection_message(locale: Locale, model: &str, detail: &str) -> String {
    let trimmed_model = model.trim();
    let trimmed_detail = detail.trim().trim_end_matches(['.', '。']);
    if trimmed_detail.is_empty() {
        return mtf(locale, "detailPanel.translationRejected", &[("model", trimmed_model)]);
    }
    mtf(
        locale,
        "detailPanel.translationRejectedDetail",
        &[("model", trimmed_model), ("detail", trimmed_detail)],
    )
}

/// 详情列的翻译会话状态（createTranslateSession 的字段）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranslateSessionState {
    pub generation: u64,
    pub transport_failed: Option<String>,
    pub rejection: Option<ModelRejection>,
    pub prefs_epoch: u64,
    pub inflight: BTreeSet<String>,
    pub failed: BTreeSet<String>,
}

impl TranslateSessionState {
    fn bump(&mut self) {
        self.generation += 1;
    }

    /// `resolveTranslate`：存储选择优先，否则跟设置开关。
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
            return Some(mt(locale, "detailPanel.translationNeedsConfig"));
        }
        if let Some(rejection) = &self.rejection {
            return Some(rejection_message(locale, &rejection.model, &rejection.detail));
        }
        if let Some(text) = text
            && self.transport_failed.as_deref() == Some(text.trim())
        {
            return Some(mt(locale, "detailPanel.translationFailed"));
        }
        None
    }

    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn rejected(&self) -> bool {
        self.rejection.is_some()
    }

    /// `applyChoice`：返回 next（`!showing`）。从原文翻过去清拒绝与失败标记。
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
            FillOutcome::Nothing => {
                self.mark_transport_failed(&trimmed);
            }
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
    fn rejection_message_trims_and_strips_trailing_punctuation() {
        assert_eq!(
            rejection_message(Locale::ZhCn, " m ", " detail. "),
            "「m」无法翻译：detail。换一个模型后再试。"
        );
        assert_eq!(
            rejection_message(Locale::En, "m", "  "),
            "\"m\" rejected the translation. Pick another model and try again."
        );
    }

    #[test]
    fn resolve_and_description_line_follow_choice_and_lookup() {
        let state = TranslateSessionState::default();
        assert!(state.resolve_translate(None, true));
        assert!(!state.resolve_translate(Some(false), true));
        assert_eq!(state.description_line("t", true, Some("c")), "c");
        assert_eq!(state.description_line("t", true, None), "t");
        assert_eq!(state.description_line("t", false, Some("c")), "t");
    }

    #[test]
    fn button_gate_and_failure_line_cover_blocked_rejection_and_transport() {
        let mut state = TranslateSessionState::default();
        assert_eq!(
            state.button_gate("t", true, true, false, None),
            ButtonGate { visible: true, pending: true }
        );
        state.failed.insert("t".into());
        assert!(!state.button_gate("t", true, true, false, None).pending);
        state.transport_failed = Some("t".into());
        assert_eq!(
            state.failure_line(Some("t"), false, true, None, Locale::ZhCn).as_deref(),
            Some("翻译失败，请检查网络或代理设置后重试。")
        );
        state.rejection = Some(ModelRejection { model: "m".into(), detail: "d".into() });
        assert!(state.rejected());
        assert!(state.failure_line(None, false, false, None, Locale::ZhCn).is_some());
        assert_eq!(
            state.failure_line(None, true, false, None, Locale::ZhCn).as_deref(),
            Some("请先在「设置 → 翻译」填写接口地址、API Key 并选择模型，或切回 Google 机翻。")
        );
    }

    #[test]
    fn apply_choice_clears_rejection_only_when_going_from_original() {
        let mut state = TranslateSessionState {
            rejection: Some(ModelRejection { model: "m".into(), detail: "d".into() }),
            ..Default::default()
        };
        state.failed.insert("t".into());
        let next = state.apply_choice(true);
        assert!(!next);
        assert!(state.rejection.is_some());

        let next = state.apply_choice(false);
        assert!(next);
        assert!(state.rejection.is_none());
        assert!(state.failed.is_empty());
    }

    #[test]
    fn ensure_gate_and_finish_fill_update_the_session_bookkeeping() {
        let mut state = TranslateSessionState::default();
        assert!(state.begin_ensure(" t ", true, false, true, None).is_some());
        assert!(state.begin_ensure("t", true, false, true, None).is_none());
        state.finish_fill("t", FillOutcome::Rejection(ModelRejection::default()));
        assert!(state.rejected());
        assert!(state.inflight.is_empty());

        let mut s2 = TranslateSessionState::default();
        assert!(s2.begin_ensure("t", true, false, true, None).is_some());
        s2.finish_fill("t", FillOutcome::Nothing);
        assert!(s2.failed.contains("t"));
        assert_eq!(s2.transport_failed.as_deref(), Some("t"));
        s2.retry_transport("t");
        assert!(!s2.failed.contains("t"));
        assert_eq!(s2.transport_failed, None);
    }

    #[test]
    fn prefs_change_clears_all_bookkeeping_and_bumps_generation() {
        let mut state = TranslateSessionState {
            rejection: Some(ModelRejection::default()),
            failed: BTreeSet::from(["t".to_string()]),
            inflight: BTreeSet::from(["i".to_string()]),
            ..Default::default()
        };
        let before = state.generation;
        state.on_prefs_changed();
        assert_eq!(state.prefs_epoch, 1);
        assert!(state.rejection.is_none());
        assert!(state.failed.is_empty());
        assert!(state.inflight.is_empty());
        assert_eq!(state.generation, before + 1);
    }
}
