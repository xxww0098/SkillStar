//! Deck share sheet 的状态。
//!
//! 对位：open / code / codeRemote / codeLocal / exporting / exportPath 与
//! epoch 代际门（慢 lookup 落地前先比 ticket）和 openShareSheet / closeShareSheet /
//! generateCode / runExport 的状态段。

use std::collections::BTreeMap;

use crate::pages::skill_cards::deck_query::DeckRecord;

/// The deck fields the share sheet needs（`ShareDeck`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareDeck {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub skills: Vec<String>,
    pub skill_sources: BTreeMap<String, String>,
}

impl From<&DeckRecord> for ShareDeck {
    fn from(deck: &DeckRecord) -> Self {
        Self {
            name: deck.name.clone(),
            description: deck.description.clone(),
            icon: deck.icon.clone(),
            skills: deck.skills.clone(),
            skill_sources: deck.skill_sources.clone(),
        }
    }
}

/// `SkillCardsShare.buildDeckShareCode` 的返回。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareCodeOutcome {
    pub code: String,
    pub remote_count: usize,
    pub local_count: usize,
}

/// Share sheet 的全局状态（一个 host 一份）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareSheetState {
    pub open: Option<ShareDeck>,
    pub code: Option<String>,
    pub error: Option<String>,
    pub code_remote: usize,
    pub code_local: usize,
    pub exporting: bool,
    pub export_path: Option<String>,
    /// 代际：已关闭的 sheet 的慢回包不能落进下一张 sheet。
    pub epoch: u64,
}

impl ShareSheetState {
    /// `openShareSheet`：epoch+1，清 code 计数与导出路径，返回本次 ticket。
    pub fn open_share_sheet(&mut self, deck: ShareDeck) -> u64 {
        self.epoch += 1;
        self.open = Some(deck);
        self.code = None;
        self.error = None;
        self.code_remote = 0;
        self.code_local = 0;
        self.exporting = false;
        self.export_path = None;
        self.epoch
    }

    /// `closeShareSheet`：epoch+1 并清 open。
    pub fn close_share_sheet(&mut self) {
        self.epoch += 1;
        self.open = None;
    }

    /// `generateCode` 的成功段：ticket 还是当前代就落 code，否则丢掉。
    pub fn accept_code(&mut self, ticket: u64, outcome: ShareCodeOutcome) -> bool {
        if ticket != self.epoch {
            return false;
        }
        self.code = Some(outcome.code);
        self.code_remote = outcome.remote_count;
        self.code_local = outcome.local_count;
        true
    }

    /// ticket 是否还是当前代（`if (ticket !== epoch) return`）。
    pub fn is_current(&self, ticket: u64) -> bool {
        ticket == self.epoch
    }

    /// `copyCode` 的门：code 还没生成时直接 bail。
    pub fn code_text(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// `runExport` 的门：exporting 时吞掉按压，sheet 没开也 bail。
    pub fn begin_export(&mut self) -> bool {
        if self.exporting || self.open.is_none() {
            return false;
        }
        self.exporting = true;
        true
    }

    /// `runExport` 的收尾（成功给 path、失败不设）：exporting 都落回 false。
    pub fn end_export(&mut self, path: Option<String>) {
        if let Some(path) = path {
            self.export_path = Some(path);
        }
        self.exporting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck() -> ShareDeck {
        ShareDeck {
            name: "D".into(),
            skills: vec!["a".into()],
            ..Default::default()
        }
    }

    #[test]
    fn open_and_close_bump_the_epoch_and_reset_the_fields() {
        let mut state = ShareSheetState {
            code: Some("old".into()),
            export_path: Some("/x".into()),
            ..Default::default()
        };
        let ticket = state.open_share_sheet(deck());
        assert_eq!(ticket, 1);
        assert!(state.code.is_none());
        assert!(state.export_path.is_none());
        assert!(state.open.is_some());
        state.close_share_sheet();
        assert_eq!(state.epoch, 2);
        assert!(state.open.is_none());
    }

    #[test]
    fn a_stale_ticket_cannot_land_its_code() {
        let mut state = ShareSheetState::default();
        let ticket = state.open_share_sheet(deck());
        state.close_share_sheet();
        assert!(!state.accept_code(
            ticket,
            ShareCodeOutcome {
                code: "c".into(),
                remote_count: 1,
                local_count: 0
            }
        ));
        assert!(state.code.is_none());

        let ticket2 = state.open_share_sheet(deck());
        assert!(state.accept_code(
            ticket2,
            ShareCodeOutcome {
                code: "c".into(),
                remote_count: 1,
                local_count: 2
            }
        ));
        assert_eq!(state.code.as_deref(), Some("c"));
        assert_eq!(state.code_local, 2);
        assert!(!state.is_current(ticket));
    }

    #[test]
    fn export_gate_swallows_presses_and_always_clears_exporting() {
        let mut state = ShareSheetState::default();
        assert!(!state.begin_export());
        state.open_share_sheet(deck());
        assert!(state.begin_export());
        assert!(!state.begin_export());
        state.end_export(Some("/tmp/a.agd".into()));
        assert!(!state.exporting);
        assert_eq!(state.export_path.as_deref(), Some("/tmp/a.agd"));
    }

    #[test]
    fn share_deck_reads_the_deck_record_fields() {
        let record = DeckRecord {
            name: "Deck".into(),
            skills: vec!["s".into()],
            ..Default::default()
        };
        let share = ShareDeck::from(&record);
        assert_eq!(share.name, "Deck");
        assert_eq!(share.skills, vec!["s".to_string()]);
    }
}
