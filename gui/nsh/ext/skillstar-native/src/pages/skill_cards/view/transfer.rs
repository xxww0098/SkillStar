//! 卡组导入、分享和导出，以及弹窗的开关状态机。工作线程只持有域桥和本次请求的数据。
use nsh_core::prelude::*;

use super::{PageCx, SkillCardsPage};
use crate::{
    events::{ImportSourceRequest, ShellEvent, ToastTone, toast, publish_request_import_source},
    i18n::t,
    pages::skill_cards::{
        deck_import_state::{DeckImportPhase, ImportDone, ParsedShareCode, has_bundle_extension},
        share_sheet_state::ShareCodeOutcome,
    },
};

enum Source {
    Share(ParsedShareCode),
    File(String),
}

impl Source {
    fn install(self, bridge: &dyn crate::pages::skill_cards::bridge::DeckImportBridge)
    -> Result<ImportDone, String> {
        match self {
            Self::Share(payload) => bridge.install_share_code(&payload),
            Self::File(path) => bridge.install_bundle(&path),
        }
    }
}

impl SkillCardsPage {
    pub(in crate::pages::skill_cards) fn open_import(&mut self) {
        self.imports.open();
        self.focus_import = true;
    }
    pub(in crate::pages::skill_cards) fn close_import(&mut self) {
        self.imports.dismiss();
    }
    pub(in crate::pages::skill_cards) fn has_parked_imports(&self) -> bool {
        !self.imports.jobs.is_empty()
    }
    pub(in crate::pages::skill_cards) fn import_jobs(&self) -> Vec<u64> {
        self.imports.jobs.keys().copied().collect()
    }
    pub(in crate::pages::skill_cards) fn resume_import(&mut self, ticket: u64, cx: &PageCx) {
        if !self.imports.resume(ticket) {
            return;
        }
        cx.emit(ShellEvent::SelectPage(crate::nav::PageId::SkillCards));
        cx.notify();
    }
    pub(in crate::pages::skill_cards) fn pick_bundle(&mut self, cx: &PageCx) {
        let epoch = self.imports.ticket;
        crate::chrome::picker::pick(cx, false, move |page, path, cx| {
            if epoch == page.imports.ticket
                && let Some(s) = &mut page.imports.visible
                && s.phase == DeckImportPhase::Input
            {
                s.value = path.clone();
                page.run_import(Source::File(path), cx);
            }
        });
    }
    pub(in crate::pages::skill_cards) fn submit_import(&mut self, cx: &PageCx) {
        let Some(s) = &mut self.imports.visible else {
            return;
        };
        let Some(text) = s.submit_text().map(str::to_owned) else {
            return;
        };
        let Some(bridge) = self.import_bridge.clone() else {
            return;
        };
        let source = match bridge.parse_share_code(&text) {
            Ok(parsed) => Source::Share(parsed),
            Err(message) if bridge.looks_like_share_code(&text) && !has_bundle_extension(&text) => {
                s.fail(message);
                cx.notify();
                return;
            }
            Err(_) if !has_bundle_extension(&text) && bridge.looks_like_repo_source(&text) => {
                let request = ImportSourceRequest {
                    input: text,
                    auto_scan: true,
                };
                self.close_import();
                publish_request_import_source(request);
                cx.notify();
                return;
            }
            Err(_) => Source::File(text.trim_matches(['\'', '"']).to_string()),
        };
        self.run_import(source, cx);
    }
    fn run_import(&mut self, source: Source, cx: &PageCx) {
        let Some(bridge) = self.import_bridge.clone() else {
            return;
        };
        let Some(epoch) = self
            .imports
            .begin(t(self.locale, "skillCards.importRunning"))
        else {
            return;
        };
        let done =
            move |page: &mut Self, outcome: Result<ImportDone, String>, cx: &PageCx| {
                if outcome.is_ok() {
                    cx.emit(ShellEvent::SkillsChanged);
                    crate::pages::skill_cards::detail_drawer_actions::notify_deck_list_changed();
                }
                if page.imports.complete(epoch, outcome) {
                    toast(
                        t(page.locale, "skillCards.importDone").to_owned(),
                        ToastTone::Success,
                    );
                }
                cx.notify();
            };
        if let Some(worker) = bridge.worker(self.locale) {
            // 装了十秒还没完：提示「可以放后台」，弹窗先收。
            cx.spawn_with(|cx| async move {
                timer(std::time::Duration::from_secs(10)).await;
                cx.update(|page| {
                    if page.imports.ticket == epoch
                        && let Some(s) = &mut page.imports.visible
                        && s.phase == DeckImportPhase::Installing
                    {
                        s.slow = true;
                        cx.notify();
                    }
                });
            });
            crate::domain_task::run(cx, move || source.install(worker.as_ref()), done);
        } else {
            done(self, source.install(bridge.as_ref()), cx);
        }
    }

    pub(in crate::pages::skill_cards) fn open_share_for_selected(&mut self, cx: &PageCx) {
        if let Some(id) = self.state.selected_deck_id.clone() {
            self.open_share_for_deck(&id, cx);
        }
    }
    pub(in crate::pages::skill_cards) fn open_share_for_deck(&mut self, id: &str, cx: &PageCx) {
        let Some(deck) = self
            .state
            .decks
            .iter()
            .find(|deck| deck.id == id)
            .map(crate::pages::skill_cards::share_sheet_state::ShareDeck::from)
        else {
            return;
        };
        self.share_copied = false;
        let ticket = self.share.open_share_sheet(deck.clone());
        let Some(bridge) = self.share_bridge.clone() else {
            return;
        };
        let done = move |page: &mut Self,
                         result: Result<ShareCodeOutcome, String>,
                         cx: &PageCx| {
            if !page.share.is_current(ticket) {
                return;
            }
            match result {
                Ok(code) => {
                    page.share.accept_code(ticket, code);
                }
                Err(error) => page.share.error = Some(error),
            }
            cx.notify();
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.build_deck_share_code(&deck), done);
        } else {
            done(self, bridge.build_deck_share_code(&deck), cx);
        }
    }
    pub(in crate::pages::skill_cards) fn export_share(&mut self, cx: &PageCx) {
        let (Some(bridge), Some(deck)) = (self.share_bridge.clone(), self.share.open.clone())
        else {
            return;
        };
        if !self.share.begin_export() {
            return;
        }
        let ticket = self.share.epoch;
        let done = move |page: &mut Self, outcome: Result<String, String>, cx: &PageCx| {
            let path = match outcome {
                Ok(path) => Some(path),
                Err(error) => {
                    toast(error, ToastTone::Error);
                    None
                }
            };
            if page.share.is_current(ticket) {
                page.share.end_export(path);
                cx.notify();
            }
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.export_deck_bundle(&deck, None), done);
        } else {
            done(self, bridge.export_deck_bundle(&deck, None), cx);
        }
    }

    #[allow(dead_code, reason = "Kit 的 getter 原样搬来；复制状态 Kit 里只写不读，这里只有单测在读")]
    pub(in crate::pages::skill_cards) fn share_copied(&self) -> bool {
        self.share_copied
    }

    pub(in crate::pages::skill_cards) fn copy_share_code(&mut self) {
        if self.share.code_text().is_some() {
            self.share_copied = true;
        }
    }

    pub(in crate::pages::skill_cards) fn reveal_share_export(&mut self) {
        let (Some(bridge), Some(path)) =
            (self.share_bridge.clone(), self.share.export_path.clone())
        else {
            return;
        };
        if let Err(error) = bridge.reveal_in_file_manager(&path) {
            toast(error, ToastTone::Error);
        }
    }

    pub(in crate::pages::skill_cards) fn retry_import(&mut self) {
        if let Some(state) = self.imports.visible.as_mut() {
            state.retry();
            self.focus_import = true;
        }
    }

    /// 输入框里的那一份；没有时取最后一个挂在角落的后台作业（画进度卡用）。
    pub(in crate::pages::skill_cards) fn import_state(&self) -> Option<&crate::pages::skill_cards::deck_import_state::DeckImportState> {
        self.imports
            .visible
            .as_ref()
            .or_else(|| self.imports.jobs.values().next_back())
    }

    pub(in crate::pages::skill_cards) fn share_state(&self) -> &crate::pages::skill_cards::share_sheet_state::ShareSheetState {
        &self.share
    }

    /// 卡面 `deck-more-{id}` → 开 / 关该 deck 的「更多操作」菜单。
    pub(in crate::pages::skill_cards) fn toggle_deck_menu(&mut self, deck_id: &str) {
        if self.state.deck_menu_id.as_deref() == Some(deck_id) {
            self.state.deck_menu_id = None;
        } else {
            self.state.deck_menu_id = Some(deck_id.to_string());
        }
    }

    pub(in crate::pages::skill_cards) fn close_share(&mut self) {
        self.share_copied = false;
        self.share.close_share_sheet();
    }

    /// 压住工作区面板的弹窗开着（分享码 / 新建卡组）：壳把它裁进面板里。
    pub(crate) fn workspace_dialog_open(&self) -> bool {
        self.share.open.is_some() || self.create_group.is_some()
    }

    /// 有弹窗压着（`on_decks` 只对卡组页自己开的分享 / 导入算；新建卡组从别的页面也能开）。
    pub(crate) fn dialog_open(&self, on_decks: bool) -> bool {
        self.create_group.is_some()
            || (on_decks
                && (self.share.open.is_some()
                    || self
                        .imports
                        .visible
                        .as_ref()
                        .is_some_and(|s| !s.parked)))
    }

    pub(crate) fn dismiss_dialog(&mut self, cx: &PageCx) {
        if self.share.open.is_some() {
            self.close_share();
        } else if self.create_group.is_some() {
            self.close_create_group();
        } else {
            self.close_import();
        }
        cx.notify();
    }
}

/// 导入对话框当前的开合（`dialog_view::layer` 与 host 的 `modal()` 分派用）。
pub(in crate::pages::skill_cards) fn import_visible(page: &SkillCardsPage) -> bool {
    page.imports
        .visible
        .as_ref()
        .is_some_and(|s| !s.parked)
}
