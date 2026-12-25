//! 卡组级 toggle 和行操作（复制 / 删除 / 整组链接）的后台任务。
use super::{PageCx, SkillCardsPage};
use crate::{events, pages::skill_cards::deck_query::link_report_notice};

/// 行操作（`deck-menu-*` / `deck-drawer-link-all`）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::pages::skill_cards) enum RowAction {
    LinkAll,
    Duplicate,
    Delete,
}

impl SkillCardsPage {
    /// 乐观 toggle：先把状态翻过去（`toggle_agent_for_deck`），回包有问题再回滚。
    pub(in crate::pages::skill_cards) fn toggle_deck_agent(
        &mut self,
        deck_id: &str,
        agent_id: &str,
        cx: &PageCx,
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
                    Ok(report) => link_report_notice(&report, page.locale)
                        .map(|text| (text, events::ToastTone::Warning)),
                    Err(error) => Some((error, events::ToastTone::Error)),
                };
                if let Some((text, tone)) = issue {
                    page.state.rollback_agent(&before, &agent);
                    events::toast(text, tone);
                }
                page.state.finish_link_toggle(&before.id, &agent);
                page.links_changed(cx);
            },
        );
    }

    /// 行操作：门上排他（一次只有一行在忙），完成后按动作补读快照。
    pub(in crate::pages::skill_cards) fn run_row(&mut self, deck_id: &str, action: RowAction, cx: &PageCx) {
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
                        if let Some(notice) = link_report_notice(&report, page.locale) {
                            events::toast(notice, events::ToastTone::Warning);
                        }
                    }
                    Ok(None) => {
                        if action == RowAction::Delete
                            && page.state.selected_deck_id.as_ref() == Some(&id)
                        {
                            page.state.selected_deck_id = None;
                        }
                    }
                    Err(error) => events::toast(error, events::ToastTone::Error),
                }
                if action == RowAction::LinkAll {
                    page.links_changed(cx);
                } else {
                    page.reload_snapshot(cx);
                }
            },
        );
    }
}
