//! 卡组工作区与卡片交互。导入和分享由 transfer 管理。
use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::skill_cards::bridge::{
    CreateGroupBridge, DeckImportBridge, DeckShareBridge, SkillCardsBridge,
};
use crate::pages::skill_cards::create_group_state::CreateGroupState;
use crate::pages::skill_cards::deck_import_state::DeckImportState;
use crate::pages::skill_cards::deck_import_state::has_bundle_extension;
use crate::pages::skill_cards::deck_strings::dt;
use crate::pages::skill_cards::share_sheet_state::{ShareDeck, ShareSheetState};
use crate::pages::skill_cards::state::SkillCardsState;
use crate::theme::{ThemeMode, Token};

#[derive(Default)]
struct SnapshotLoad {
    active: Option<bool>,
    dirty: bool,
    pending: bool,
    gate: crate::delayed_flag::DelayedGate,
    origin: Option<std::time::Instant>,
    timer: Option<Task<()>>,
}

#[derive(Default)]
pub struct SkillCardsPage {
    pub board_scroll: crate::scroll_top::BoardScroll,
    pub board_width: crate::card_shell::BoardWidth,
    state: SkillCardsState,
    pub(crate) locale: Locale,
    pub(crate) mode: ThemeMode,
    create_group: Option<CreateGroupState>,
    editor_epoch: u64,
    imports: super::deck_import_state::ImportSessions,
    pub(super) focus_import: std::cell::Cell<bool>,
    pub(super) focus_editor: std::cell::Cell<bool>,
    share: ShareSheetState,
    skill_bridge: Option<Rc<dyn SkillCardsBridge>>,
    create_bridge: Option<Rc<dyn CreateGroupBridge>>,
    import_bridge: Option<Rc<dyn DeckImportBridge>>,
    share_bridge: Option<Rc<dyn DeckShareBridge>>,
    share_copied: bool,
    pub(crate) bus: Option<Entity<crate::events::ShellEventBus>>,
    snapshot_epoch: u64,
    snapshot: SnapshotLoad,
}

#[derive(Clone, Copy)]
pub(super) enum RowAction {
    LinkAll,
    Duplicate,
    Delete,
}

mod board;
mod editor;
mod transfer;

impl SkillCardsPage {
    pub fn new(state: SkillCardsState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    pub fn state(&self) -> &SkillCardsState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut SkillCardsState {
        &mut self.state
    }

    pub fn create_group_state(&self) -> Option<&CreateGroupState> {
        self.create_group.as_ref()
    }

    pub fn create_group_state_mut(&mut self) -> Option<&mut CreateGroupState> {
        self.create_group.as_mut()
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn set_skill_bridge(&mut self, bridge: Rc<dyn SkillCardsBridge>) {
        self.skill_bridge = Some(bridge);
    }

    pub fn set_create_bridge(&mut self, bridge: Rc<dyn CreateGroupBridge>) {
        self.create_bridge = Some(bridge);
    }

    pub fn import_state_mut(&mut self) -> Option<&mut DeckImportState> {
        self.imports.visible.as_mut()
    }

    pub fn set_import_bridge(&mut self, bridge: Rc<dyn DeckImportBridge>) {
        self.import_bridge = Some(bridge);
    }

    pub fn set_share_bridge(&mut self, bridge: Rc<dyn DeckShareBridge>) {
        self.share_bridge = Some(bridge);
    }

    /// `SkillCards.snapshot`：走桥重读全量快照，成功后替换 state。
    pub fn refresh(&mut self) -> bool {
        let Some(bridge) = self.skill_bridge.clone() else {
            return false;
        };
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        match bridge.snapshot() {
            Ok(snapshot) => {
                self.state.apply_snapshot(&snapshot);
                true
            }
            Err(error) => {
                crate::events::toast(error, crate::events::ToastTone::Error);
                false
            }
        }
    }

    fn dispatch<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&dyn SkillCardsBridge) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) {
        let Some(bridge) = self.skill_bridge.clone() else {
            return;
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), done);
        } else {
            done(self, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }

    pub(crate) fn defer_snapshots(&mut self) {
        self.snapshot.active = Some(false);
        self.snapshot.dirty = true;
    }

    pub(crate) fn is_active(&self) -> bool {
        self.snapshot.active == Some(true)
    }

    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.snapshot.active = Some(active);
        self.update_placeholder(cx);
        if active {
            self.read_if_dirty(cx);
        }
        cx.notify();
    }

    fn update_placeholder(&mut self, cx: &mut Context<Self>) {
        let loading = self.is_active() && !self.state.loaded;
        let now = cx.background_executor().now();
        let millis = now
            .saturating_duration_since(*self.snapshot.origin.get_or_insert(now))
            .as_millis() as u64;
        self.snapshot.gate.set_active(loading, millis);
        self.snapshot.timer = self.snapshot.gate.next_deadline().map(|deadline| {
            let delay = cx
                .background_executor()
                .timer(std::time::Duration::from_millis(
                    deadline.saturating_sub(millis),
                ));
            cx.spawn(async move |page, cx| {
                delay.await;
                // Closing the window releases the page and the pending timer.
                page.update(cx, |page, cx| {
                    page.snapshot.gate.poll(deadline);
                    cx.notify();
                })
                .ok();
            })
        });
    }

    /// Off-page changes and bursts of events during a scan need only one follow-up.
    pub(crate) fn reload_snapshot(&mut self, cx: &mut Context<Self>) {
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        self.snapshot.dirty = true;
        self.read_if_dirty(cx);
    }

    fn read_if_dirty(&mut self, cx: &mut Context<Self>) {
        if self.snapshot.active == Some(false)
            || !self.snapshot.dirty
            || self.snapshot.pending
            || self.state.row_busy.is_some()
            || !self.state.link_pending.is_empty()
            || self.skill_bridge.is_none()
        {
            return;
        }
        let epoch = self.snapshot_epoch;
        self.snapshot.pending = true;
        self.snapshot.dirty = false;
        self.dispatch(
            cx,
            |bridge| bridge.snapshot(),
            move |page, result, cx| {
                page.snapshot.pending = false;
                if page.snapshot_epoch == epoch {
                    match result {
                        Ok(snapshot) => page.state.apply_snapshot(&snapshot),
                        Err(error) => {
                            page.state.loaded = true;
                            crate::events::toast(error, crate::events::ToastTone::Error);
                        }
                    }
                    page.update_placeholder(cx);
                }
                page.read_if_dirty(cx);
            },
        );
    }

    fn links_changed(&mut self, cx: &mut Context<Self>) {
        super::detail_drawer_actions::notify_deck_list_changed();
        if !self.state.link_pending.is_empty() {
            return;
        }
        if let Some(bus) = self.bus.clone() {
            self.reload_snapshot(cx);
            bus.update(cx, |_, cx| {
                cx.emit(crate::events::ShellEvent::GroupsChanged)
            });
        }
    }

    pub(super) fn toggle_deck_agent(
        &mut self,
        deck_id: &str,
        agent_id: &str,
        cx: &mut Context<Self>,
    ) {
        if self.state.row_busy.is_some() {
            return;
        }
        let Some(before) = self
            .state
            .decks
            .iter()
            .find(|deck| deck.id == deck_id && !deck.skills.is_empty())
            .cloned()
        else {
            return;
        };
        let Some(enable) = self.state.toggle_agent_for_deck(deck_id, agent_id) else {
            return;
        };
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        let agent = agent_id.to_owned();
        let id = deck_id.to_owned();
        let target = agent.clone();
        self.dispatch(
            cx,
            move |bridge| bridge.toggle_deck_agent(&id, &target, enable),
            move |page, result, cx| {
                let issue = match result {
                    Ok(report) => super::deck_query::link_report_notice(&report, page.locale)
                        .map(|text| (text, crate::events::ToastTone::Warning)),
                    Err(error) => Some((error, crate::events::ToastTone::Error)),
                };
                if let Some((text, tone)) = issue {
                    page.state.rollback_agent(&before, &agent);
                    crate::events::toast(text, tone);
                }
                page.state.finish_link_toggle(&before.id, &agent);
                page.links_changed(cx);
            },
        );
    }

    pub(super) fn run_row(&mut self, deck_id: &str, action: RowAction, cx: &mut Context<Self>) {
        if self.skill_bridge.is_none()
            || !self.state.link_pending.is_empty()
            || !self.state.begin_row_job(deck_id)
        {
            return;
        }
        self.snapshot_epoch = self.snapshot_epoch.wrapping_add(1);
        let target = deck_id.to_owned();
        let id = target.clone();
        self.dispatch(
            cx,
            move |bridge| match action {
                RowAction::LinkAll => bridge.link_all(&target).map(Some),
                RowAction::Delete => bridge.delete_deck(&target).map(|()| None),
                RowAction::Duplicate => bridge.duplicate_deck(&target).map(|()| None),
            },
            move |page, result, cx| {
                page.state.finish_row_job();
                match result {
                    Ok(Some(report)) => {
                        if let Some(notice) =
                            super::deck_query::link_report_notice(&report, page.locale)
                        {
                            crate::events::toast(notice, crate::events::ToastTone::Warning);
                        }
                    }
                    Ok(None) => {
                        if matches!(action, RowAction::Delete)
                            && page.state.selected_deck_id.as_ref() == Some(&id)
                        {
                            page.state.selected_deck_id = None;
                        }
                    }
                    Err(error) => crate::events::toast(error, crate::events::ToastTone::Error),
                }
                if matches!(action, RowAction::LinkAll) && page.bus.is_some() {
                    page.links_changed(cx);
                } else {
                    page.reload_snapshot(cx);
                }
            },
        );
    }

    pub fn share_copied(&self) -> bool {
        self.share_copied
    }

    pub fn copy_share_code(&mut self) {
        if self.share.code_text().is_some() {
            self.share_copied = true;
        }
    }

    pub fn reveal_share_export(&mut self) {
        let (Some(bridge), Some(path)) =
            (self.share_bridge.clone(), self.share.export_path.clone())
        else {
            return;
        };
        if let Err(error) = bridge.reveal_in_file_manager(&path) {
            crate::events::toast(error, crate::events::ToastTone::Error);
        }
    }

    pub fn retry_import(&mut self) {
        if let Some(state) = self.imports.visible.as_mut() {
            state.retry();
            self.focus_import.set(true);
        }
    }

    pub fn import_state(&self) -> Option<&DeckImportState> {
        self.imports
            .visible
            .as_ref()
            .or_else(|| self.imports.jobs.values().next_back())
    }

    pub fn share_state(&self) -> &ShareSheetState {
        &self.share
    }

    /// 卡面 `deck-more-{id}` → 开 / 关该 deck 的「更多操作」菜单。
    pub fn toggle_deck_menu(&mut self, deck_id: &str) {
        if self.state.deck_menu_id.as_deref() == Some(deck_id) {
            self.state.deck_menu_id = None;
        } else {
            self.state.deck_menu_id = Some(deck_id.to_string());
        }
    }

    pub fn close_share(&mut self) {
        self.share_copied = false;
        self.share.close_share_sheet();
    }
}

impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for SkillCardsPage {}

impl Render for SkillCardsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        let mut root = crate::toolbar::page_root(cx)
            .id("skill-cards-page")
            .size_full()
            .flex()
            .flex_col()
            .child(crate::caption::band(self.page_bar(cx), caption))
            .child(
                crate::chrome::workspace_pane(self.mode)
                    .id("decks-content")
                    .child(self.content(cx)),
            );
        if self.bus.is_none() {
            root = root.children(self.dialog_layer(cx));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::{Rc, SkillCardsBridge, SkillCardsPage};
    use crate::pages::skill_cards::deck_query::{DeckSnapshot, LinkReport};
    use gpui_kit::{AppContext, TestAppContext};
    use std::{cell::Cell, time::Duration};

    struct Reads(Rc<Cell<usize>>);
    impl SkillCardsBridge for Reads {
        fn snapshot(&self) -> Result<DeckSnapshot, String> {
            self.0.set(self.0.get() + 1);
            Ok(DeckSnapshot::default())
        }
        fn toggle_deck_agent(&self, _: &str, _: &str, _: bool) -> Result<LinkReport, String> {
            Err("unexpected write during a read-only snapshot test".into())
        }
        fn link_all(&self, _: &str) -> Result<LinkReport, String> {
            Err("unexpected write during a read-only snapshot test".into())
        }
        fn duplicate_deck(&self, _: &str) -> Result<(), String> {
            Err("unexpected write during a read-only snapshot test".into())
        }
        fn delete_deck(&self, _: &str) -> Result<(), String> {
            Err("unexpected write during a read-only snapshot test".into())
        }
    }

    #[gpui_kit::test]
    fn hidden_page_waits_for_activation_and_combines_invalidations(cx: &mut TestAppContext) {
        let calls = Rc::new(Cell::new(0));
        let page = cx.new(|_| SkillCardsPage::default());
        page.update(cx, |p, cx| {
            p.set_skill_bridge(Rc::new(Reads(calls.clone())));
            p.defer_snapshots();
            p.reload_snapshot(cx);
            p.reload_snapshot(cx);
            assert_eq!(calls.get(), 0);
            p.set_active(true, cx);
            assert_eq!(calls.get(), 1);
            assert!(p.state.loaded);
            p.set_active(false, cx);
            p.set_active(true, cx);
            assert_eq!(calls.get(), 1);
            p.set_active(false, cx);
            p.reload_snapshot(cx);
            p.reload_snapshot(cx);
            assert_eq!(calls.get(), 1);
            p.set_active(true, cx);
            assert_eq!(calls.get(), 2);
        });
    }

    #[gpui_kit::test]
    fn first_load_waits_before_showing_and_holds_the_skeleton(cx: &mut TestAppContext) {
        let page = cx.new(|_| SkillCardsPage::default());
        page.update(cx, |p, cx| {
            p.defer_snapshots();
            p.set_active(true, cx);
        });
        let advance = |cx: &mut TestAppContext, ms, expected| {
            cx.executor().advance_clock(Duration::from_millis(ms));
            cx.run_until_parked();
            cx.update(|cx| assert_eq!(page.read(cx).snapshot.gate.is_shown(), expected));
        };
        cx.run_until_parked();
        advance(cx, 299, false);
        advance(cx, 1, true);
        page.update(cx, |p, cx| {
            p.set_skill_bridge(Rc::new(Reads(Rc::default())));
            p.reload_snapshot(cx);
            assert!(p.state.loaded);
        });
        advance(cx, 499, true);
        advance(cx, 1, false);
    }
}
