//! 卡组导入、分享和导出。工作线程只持有域桥和本次请求的数据。
use super::*;
use crate::events::{ImportSourceRequest, ShellEvent, ToastTone, toast};
use crate::i18n::t;
use crate::pages::skill_cards::{
    deck_import_state::{DeckImportPhase, ImportDone, ParsedShareCode},
    share_sheet_state::ShareCodeOutcome,
};
use std::time::Duration;

enum Source {
    Share(ParsedShareCode),
    File(String),
}

impl Source {
    fn install(self, bridge: &dyn DeckImportBridge) -> Result<ImportDone, String> {
        match self {
            Self::Share(payload) => bridge.install_share_code(&payload),
            Self::File(path) => bridge.install_bundle(&path),
        }
    }
}

impl SkillCardsPage {
    pub fn open_import(&mut self) {
        self.imports.open();
        self.focus_import.set(true);
    }
    pub fn close_import(&mut self) {
        self.imports.dismiss();
    }
    pub(crate) fn has_parked_imports(&self) -> bool {
        !self.imports.jobs.is_empty()
    }
    pub(crate) fn import_jobs(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        self.imports
            .jobs
            .keys()
            .enumerate()
            .map(|(index, &ticket)| super::super::deck_import_view::parked(self, ticket, index, cx))
            .collect()
    }
    pub(in crate::pages::skill_cards) fn resume_import(
        &mut self,
        ticket: u64,
        cx: &mut Context<Self>,
    ) {
        if !self.imports.resume(ticket) {
            return;
        }
        if let Some(bus) = &self.bus {
            bus.update(cx, |_, cx| {
                cx.emit(ShellEvent::SelectPage(crate::nav::PageId::SkillCards))
            });
        }
        cx.notify();
    }
    pub(in crate::pages::skill_cards) fn pick_bundle(&self, cx: &mut Context<Self>) {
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
    pub fn submit_import(&mut self, cx: &mut Context<Self>) {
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
                if let Some(bus) = &self.bus {
                    bus.update(cx, |_, cx| {
                        cx.emit(ShellEvent::RequestImportSource(request))
                    });
                } else {
                    crate::events::publish_request_import_source(request);
                }
                cx.notify();
                return;
            }
            Err(_) => Source::File(text.trim_matches(['\'', '"']).to_string()),
        };
        self.run_import(source, cx);
    }
    fn run_import(&mut self, source: Source, cx: &mut Context<Self>) {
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
            move |page: &mut Self, outcome: Result<ImportDone, String>, cx: &mut Context<Self>| {
                if outcome.is_ok() {
                    if let Some(bus) = &page.bus {
                        bus.update(cx, |_, cx| cx.emit(ShellEvent::SkillsChanged));
                    } else {
                        page.reload_snapshot(cx);
                    }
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
            cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(10))
                    .await;
                if let Some(page) = page.upgrade() {
                    page.update(cx, |p, cx| {
                        if p.imports.ticket == epoch
                            && let Some(s) = &mut p.imports.visible
                            && s.phase == DeckImportPhase::Installing
                        {
                            s.slow = true;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
            crate::domain_task::run(cx, move || source.install(worker.as_ref()), done);
        } else {
            done(self, source.install(bridge.as_ref()), cx)
        }
    }

    pub fn open_share_for_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.selected_deck_id.clone() {
            self.open_share_for_deck(&id, cx);
        }
    }
    pub fn open_share_for_deck(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(deck) = self
            .state
            .decks
            .iter()
            .find(|deck| deck.id == id)
            .map(ShareDeck::from)
        else {
            return;
        };
        self.share_copied = false;
        let ticket = self.share.open_share_sheet(deck.clone());
        let Some(bridge) = self.share_bridge.clone() else {
            return;
        };
        let done = move |p: &mut Self,
                         result: Result<ShareCodeOutcome, String>,
                         cx: &mut Context<Self>| {
            if !p.share.is_current(ticket) {
                return;
            }
            match result {
                Ok(code) => {
                    p.share.accept_code(ticket, code);
                }
                Err(error) => p.share.error = Some(error),
            }
            cx.notify();
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.build_deck_share_code(&deck), done);
        } else {
            done(self, bridge.build_deck_share_code(&deck), cx)
        }
    }
    pub fn export_share(&mut self, cx: &mut Context<Self>) {
        let (Some(bridge), Some(deck)) = (self.share_bridge.clone(), self.share.open.clone())
        else {
            return;
        };
        if !self.share.begin_export() {
            return;
        }
        let ticket = self.share.epoch;
        let done =
            move |page: &mut Self, outcome: Result<String, String>, cx: &mut Context<Self>| {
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
            done(self, bridge.export_deck_bundle(&deck, None), cx)
        }
    }
}

impl SkillCardsPage {
    pub(crate) fn in_shell(bus: Entity<crate::events::ShellEventBus>) -> Self {
        Self {
            bus: Some(bus),
            ..Default::default()
        }
    }
    pub(crate) fn workspace_dialog_open(&self) -> bool {
        self.share.open.is_some() || self.create_group.is_some()
    }
    pub(crate) fn dialog_open(&self, on_decks: bool) -> bool {
        self.create_group.is_some()
            || (on_decks
                && (self.share.open.is_some()
                    || self.imports.visible.as_ref().is_some_and(|s| !s.parked)))
    }
    pub(crate) fn dismiss_dialog(&mut self, cx: &mut Context<Self>) {
        if self.share.open.is_some() {
            self.close_share();
        } else if self.create_group.is_some() {
            self.close_create_group();
        } else {
            self.close_import();
        }
        cx.notify();
    }
    pub(crate) fn dialog_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::pages::skill_cards::{create_group_view, deck_import_view, share_sheet_view};
        let (id, veil, card) = if self.share.open.is_some() {
            (
                "share-sheet-layer",
                "share-veil",
                share_sheet_view::share_sheet_dialog_interactive(self, cx),
            )
        } else if self.create_group.is_some() {
            (
                "group-editor-layer",
                "group-editor-veil",
                create_group_view::create_group_dialog_interactive(self, cx),
            )
        } else if self.imports.visible.is_some() {
            (
                "deck-import-layer",
                "deck-import-veil",
                deck_import_view::deck_import_dialog_interactive(self, cx),
            )
        } else if self.has_parked_imports() {
            return Some(
                div()
                    .absolute()
                    .top(px(62.))
                    .right(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(self.import_jobs(cx))
                    .into_any_element(),
            );
        } else {
            return None;
        };
        Some(
            div()
                .id(id)
                .absolute()
                .inset_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .when(!self.workspace_dialog_open(), |el| el.p(px(20.)))
                .bg(self.mode.veil())
                .child(
                    div()
                        .id(veil)
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                        .test_support(),
                )
                .child(card)
                .test_support()
                .into_any_element(),
        )
    }
}
