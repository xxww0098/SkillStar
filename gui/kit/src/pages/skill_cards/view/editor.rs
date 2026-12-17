//! 草稿归卡组页持有。切换或关闭编辑器时使旧的候选列表失效。
use super::*;
use crate::events::{ShellEvent, ToastTone, toast};
use crate::pages::skill_cards::create_group_logic::DeckDraft;

impl SkillCardsPage {
    pub(crate) fn open_with_members(&mut self, names: &[String], cx: &mut Context<Self>) {
        self.prepare_group(CreateGroupState::new(None, Some(names), None), cx);
    }

    pub fn open_create_group(&mut self, cx: &mut Context<Self>) {
        self.prepare_group(CreateGroupState::default(), cx);
    }

    pub(in crate::pages::skill_cards) fn edit_selected(&mut self, cx: &mut Context<Self>) {
        let Some(deck) = self.state.selected_deck() else {
            return;
        };
        let draft = DeckDraft {
            id: deck.id.clone(),
            name: deck.name.clone(),
            description: deck.description.clone(),
            icon: deck.icon.clone(),
            skills: deck.skills.clone(),
        };
        self.prepare_group(CreateGroupState::new(None, None, Some(&draft)), cx);
    }

    fn editor_task<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&dyn CreateGroupBridge) -> Result<T, String> + Send + 'static,
        finish: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
    ) {
        let Some(bridge) = self.create_bridge.clone() else {
            return;
        };
        let epoch = self.editor_epoch;
        let apply = move |page: &mut Self, result, cx: &mut Context<Self>| {
            if page.editor_epoch == epoch && page.create_group.is_some() {
                finish(page, result, cx);
            }
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || work(worker.as_ref()), apply);
        } else {
            apply(self, work(bridge.as_ref()), cx);
            cx.notify();
        }
    }

    fn prepare_group(&mut self, state: CreateGroupState, cx: &mut Context<Self>) {
        if self.create_group.as_ref().is_some_and(|s| s.busy) {
            return;
        }
        self.editor_epoch = self.editor_epoch.wrapping_add(1);
        let exclude = state.editing_id.clone();
        self.create_group = Some(state);
        self.focus_editor.set(true);
        cx.notify();
        self.editor_task(
            cx,
            |b| b.installed_skill_rows(),
            |page, result, _| {
                if let Some(draft) = page.create_group.as_mut() {
                    match result {
                        Ok(rows) => draft.set_rows(rows),
                        Err(error) => toast(error, ToastTone::Error),
                    }
                }
            },
        );
        self.editor_task(
            cx,
            move |b| b.existing_deck_names(exclude.as_deref()),
            |page, result, _| {
                if let Some(draft) = page.create_group.as_mut() {
                    match result {
                        Ok(names) => draft.set_existing_names(names),
                        Err(error) => toast(error, ToastTone::Error),
                    }
                }
            },
        );
    }

    pub fn submit_create_group(&mut self, cx: &mut Context<Self>) {
        if self.create_bridge.is_none() {
            return;
        }
        let Some(payload) = self
            .create_group
            .as_mut()
            .and_then(CreateGroupState::begin_submit)
        else {
            return;
        };
        self.editor_task(
            cx,
            move |b| b.commit_deck(payload),
            |page, result, cx| match result {
                Ok(()) => {
                    page.create_group = None;
                    page.reload_snapshot(cx);
                    super::super::detail_drawer_actions::notify_deck_list_changed();
                    if let Some(bus) = &page.bus {
                        bus.update(cx, |_, cx| cx.emit(ShellEvent::GroupsChanged));
                    }
                }
                Err(error) => {
                    if let Some(state) = &mut page.create_group {
                        state.commit_failed(error);
                    }
                }
            },
        );
    }

    pub fn close_create_group(&mut self) {
        if self.create_group.as_ref().is_some_and(|s| s.busy) {
            return;
        }
        self.create_group = None;
        self.editor_epoch = self.editor_epoch.wrapping_add(1);
    }
}
