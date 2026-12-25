//! Deck import dialog 的状态。
//!
//! 对位：Phase（input / installing / completed / failed）、parked / value /
//! progress / error / done 与 begin / finish / fail / park / retry 的相位机。

/// 卡组导入对话框的四态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeckImportPhase {
    #[default]
    Input,
    Installing,
    Completed,
    Failed,
}

impl DeckImportPhase {
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Installing => "installing",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

/// 分享码里的一个成员（wire 字段 n/u/c/p）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareSkill {
    pub name: String,
    pub url: String,
    pub checksum: Option<String>,
    pub optional: Option<bool>,
}

/// `parseShareCode` 的返回（kind 是 "skills" 或 "deck"）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedShareCode {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub skills: Vec<ShareSkill>,
}

/// 完成态里被跳过的条目。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkippedEntry {
    pub name: String,
    pub reason: String,
}

/// 完成态载荷（deck_import.rs 的 ImportDone）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportDone {
    pub flavor: String,
    pub requested: usize,
    pub existing: Vec<String>,
    pub installed: Vec<String>,
    pub skipped: Vec<SkippedEntry>,
    pub name_taken: bool,
}

/// 打开一个对话框实例时的初值。
#[allow(dead_code, reason = "打开导入弹窗时的空初值口径；Kit 里也还没有调用方，原样搬来")]
pub fn empty_done() -> ImportDone {
    ImportDone::default()
}

/// 闭包状态（一个对话框实例一份）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckImportState {
    pub parked: bool,
    pub slow: bool,
    pub value: String,
    pub phase: DeckImportPhase,
    pub progress: String,
    pub error: String,
    pub done: ImportDone,
}

impl Default for DeckImportState {
    fn default() -> Self {
        Self {
            parked: false,
            slow: false,
            value: String::new(),
            phase: DeckImportPhase::Input,
            progress: String::new(),
            error: String::new(),
            done: ImportDone::default(),
        }
    }
}

impl DeckImportState {
    /// `submit` 的门：只允许 input 相位、trim 后非空。
    pub fn submit_text(&self) -> Option<&str> {
        if self.phase != DeckImportPhase::Input {
            return None;
        }
        let text = self.value.trim();
        if text.is_empty() { None } else { Some(text) }
    }

    /// 主按钮的 disabled：`value().trim().length === 0`。
    pub fn submit_disabled(&self) -> bool {
        self.value.trim().is_empty()
    }

    /// `begin(label)`：进 installing 并记进度文案、清 error。
    pub fn begin(&mut self, label: impl Into<String>) {
        self.phase = DeckImportPhase::Installing;
        self.slow = false;
        self.progress = label.into();
        self.error.clear();
    }

    /// `finish(outcome)`：记 summary、进 completed。
    pub fn finish(&mut self, outcome: ImportDone) {
        self.done = outcome;
        self.phase = DeckImportPhase::Completed;
    }

    /// `fail(message)`：记 error、进 failed；parked 的话顺带 unpark。
    pub fn fail(&mut self, message: impl Into<String>) {
        self.error = message.into();
        self.phase = DeckImportPhase::Failed;
        if self.parked {
            self.parked = false;
        }
    }

    /// `park()`：已 parked 时返回 false（重复调用被吞）。
    pub fn park(&mut self) -> bool {
        if self.parked {
            return false;
        }
        self.parked = true;
        true
    }

    /// `retry()`：回到 input 并清 error。
    pub fn retry(&mut self) {
        self.phase = DeckImportPhase::Input;
        self.error.clear();
    }
}

/// `hasBundleExtension`：trim、剥引号、小写后看是否 .ags / .agd。
pub fn has_bundle_extension(text: &str) -> bool {
    let cleaned = text
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_lowercase();
    cleaned.ends_with(".ags") || cleaned.ends_with(".agd")
}

/// 一个前台输入框，多个独立后台任务。请求序号同时隔离选文件和慢任务计时器。
#[derive(Default)]
pub(crate) struct ImportSessions {
    next: u64,
    pub(super) ticket: u64,
    pub(super) visible: Option<DeckImportState>,
    pub(super) jobs: std::collections::BTreeMap<u64, DeckImportState>,
    waiting: std::collections::VecDeque<DeckImportState>,
}

impl ImportSessions {
    pub(super) fn open(&mut self) {
        if self.visible.is_none() {
            self.show(DeckImportState::default());
        }
    }

    fn show(&mut self, state: DeckImportState) {
        self.next = self.next.wrapping_add(1);
        self.ticket = self.next;
        self.visible = Some(state);
    }

    pub(super) fn begin(&mut self, label: &str) -> Option<u64> {
        let state = self.visible.as_mut()?;
        if state.phase != DeckImportPhase::Input {
            return None;
        }
        state.begin(label);
        self.next = self.next.wrapping_add(1);
        self.ticket = self.next;
        Some(self.ticket)
    }

    pub(super) fn dismiss(&mut self) {
        if let Some(mut state) = self.visible.take()
            && state.phase == DeckImportPhase::Installing
        {
            state.park();
            self.jobs.insert(self.ticket, state);
        }
        if let Some(state) = self.waiting.pop_front() {
            self.show(state);
        }
    }

    pub(super) fn resume(&mut self, ticket: u64) -> bool {
        if self.visible.is_some() {
            return false;
        }
        let Some(mut state) = self.jobs.remove(&ticket) else {
            return false;
        };
        state.parked = false;
        self.ticket = ticket;
        self.visible = Some(state);
        true
    }

    /// 后台成功无需重开弹窗。失败不能抢走正在编辑的下一笔导入。
    pub(super) fn complete(&mut self, ticket: u64, result: Result<ImportDone, String>) -> bool {
        if let Some(mut state) = self.jobs.remove(&ticket) {
            match result {
                Ok(_) => return true,
                Err(error) => {
                    state.fail(error);
                    if self.visible.is_some() {
                        self.waiting.push_back(state);
                    } else {
                        self.show(state);
                    }
                }
            }
        } else if self.ticket == ticket
            && let Some(s) = self.visible.as_mut()
            && s.phase == DeckImportPhase::Installing
        {
            match result {
                Ok(done) => s.finish(done),
                Err(error) => s.fail(error),
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_walk_the_four_state_machine() {
        let mut state = DeckImportState::default();
        assert_eq!(state.phase, DeckImportPhase::Input);
        state.value = "  agd-abc  ".into();
        assert_eq!(state.submit_text(), Some("agd-abc"));
        state.begin("importing");
        assert_eq!(state.phase, DeckImportPhase::Installing);
        assert_eq!(state.submit_text(), None);
        assert_eq!(state.progress, "importing");

        state.finish(ImportDone {
            requested: 2,
            ..Default::default()
        });
        assert_eq!(state.phase, DeckImportPhase::Completed);
        assert_eq!(state.done.requested, 2);

        state.fail("boom");
        assert_eq!(state.phase, DeckImportPhase::Failed);
        assert_eq!(state.error, "boom");
        state.retry();
        assert_eq!(state.phase, DeckImportPhase::Input);
        assert!(state.error.is_empty());
    }

    #[test]
    fn park_is_idempotent_and_fail_unparks() {
        let mut state = DeckImportState::default();
        assert!(state.park());
        assert!(!state.park());
        assert!(state.parked);
        state.fail("x");
        assert!(!state.parked);
    }

    #[test]
    fn bundle_extension_handles_quotes_and_case() {
        assert!(has_bundle_extension(" /tmp/a.AGD "));
        assert!(has_bundle_extension("'/tmp/a.ags'"));
        assert!(!has_bundle_extension("ags-code"));
        assert!(!has_bundle_extension("a.ags.txt"));
        assert_eq!(DeckImportPhase::Completed.as_str(), "completed");
    }

    #[test]
    fn submit_disabled_trims_the_field() {
        let mut state = DeckImportState::default();
        assert!(state.submit_disabled());
        state.value = " x ".into();
        assert!(!state.submit_disabled());
    }
}

#[cfg(test)]
mod sessions {
    use super::*;
    fn background(s: &mut ImportSessions, name: &str) -> u64 {
        s.open();
        s.visible.as_mut().unwrap().value = name.to_owned();
        let ticket = s.begin("running").unwrap();
        s.dismiss();
        ticket
    }
    #[test]
    fn background_results_do_not_replace_the_next_input() {
        let mut s = ImportSessions::default();
        let a = background(&mut s, "one.agd");
        let b = background(&mut s, "two.ags");
        s.open();
        s.visible.as_mut().unwrap().value = "new draft".into();
        assert!(!s.resume(b));
        assert!(!s.complete(b, Err("failed".into())));
        assert!(s.complete(a, Ok(ImportDone::default())));
        assert_eq!(s.visible.as_ref().unwrap().value, "new draft");
        s.dismiss();
        let failed = s.visible.as_ref().unwrap();
        assert_eq!(failed.phase, DeckImportPhase::Failed);
        assert_eq!(failed.value, "two.ags");
        assert_eq!(failed.error, "failed");
        assert!(s.jobs.is_empty());
    }
    #[test]
    fn resuming_an_older_job_accepts_only_its_own_completion() {
        let mut s = ImportSessions::default();
        let a = background(&mut s, "one.agd");
        let b = background(&mut s, "two.ags");
        assert!(s.resume(a));
        assert!(!s.resume(b));
        assert!(s.complete(b, Ok(ImportDone::default())));
        assert_eq!(
            s.visible.as_ref().unwrap().phase,
            DeckImportPhase::Installing
        );
        assert!(!s.complete(
            a,
            Ok(ImportDone {
                requested: 3,
                ..Default::default()
            })
        ));
        assert_eq!(s.visible.as_ref().unwrap().done.requested, 3);
        s.dismiss();
        assert!(s.visible.is_none());
    }
}
