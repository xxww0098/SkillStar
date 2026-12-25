//! 卡组卡：glyph + 名称 / 描述 + chips + 技能数 + agent 轨槽位（点击走乐观 toggle）。
//!
//! 对位 Kit 的 deck_card.rs：`missingCount` / `railSlots`（label 按 link state 选 key）/
//! chips 只取前 4 枚（多余 +N more）。卡片带 `deck-card-{id}`、`deck-chips-{id}`、
//! `deck-count-badge` 与逐 agent 的 `deck-rail-{deck}-{agent}` 槽位。

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use crate::{
    chrome,
    i18n::Locale,
    pages::skill_cards::{
        deck_query::{AgentLinkState, AgentRailProfile, DeckRecord, deck_agent_link_state},
        deck_strings::{dt, dtf},
        detail_drawer_actions::{deck_glyph, missing_count},
        state::SkillCardsState,
        view::PageCx,
    },
    theme::{ThemeMode, Token},
};

/// 卡片 chips 行只露前这么多枚成员。
pub(crate) const CHIP_LIMIT: usize = 4;

/// 一个 agent 轨槽位的完整快照（对位 chrome/agentRail 的 AgentRailSlot）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgentRailSlot {
    pub(crate) profile: AgentRailProfile,
    pub(crate) state: AgentLinkState,
    pub(crate) pending: bool,
    pub(crate) label: String,
}

/// link state → 槽位 label 的文案 key（`skillCards.unlinkAllFrom` 等）。
pub(crate) fn label_key_for_state(state: AgentLinkState) -> &'static str {
    match state {
        AgentLinkState::Linked => "skillCards.unlinkAllFrom",
        AgentLinkState::Mixed => "skillCards.linkRemainingTo",
        AgentLinkState::None => "skillCards.linkAllTo",
    }
}

/// `railSlots`：逐 agent 的 {profile, state, pending, label}。
pub(crate) fn rail_slots(
    deck: &DeckRecord,
    agents: &[AgentRailProfile],
    pending: &BTreeSet<String>,
    locale: Locale,
) -> Vec<AgentRailSlot> {
    agents
        .iter()
        .map(|profile| {
            let state = deck_agent_link_state(deck, profile);
            let label = dtf(
                locale,
                label_key_for_state(state),
                &[("agent", &profile.display_name)],
            );
            AgentRailSlot {
                profile: profile.clone(),
                state,
                pending: pending.contains(&format!("{}:{}", deck.id, profile.id)),
                label,
            }
        })
        .collect()
}

/// 卡片 chips 行露出的成员（前 4 枚）。
pub(crate) fn chip_names(deck: &DeckRecord) -> Vec<String> {
    deck.skills.iter().take(CHIP_LIMIT).cloned().collect()
}

/// chips 行放不下的成员数。
pub(crate) fn extra_skill_count(deck: &DeckRecord) -> usize {
    deck.skills.len().saturating_sub(CHIP_LIMIT)
}

/// 一张 deck 卡：glyph + 名称/描述 + chips + 技能数 + agent 轨槽位。
pub(in crate::pages::skill_cards) fn deck_card(
    cx_width: f32,
    deck: &DeckRecord,
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let deck_id = deck.id.clone();
    let selected = state.selected_deck_id.as_deref() == Some(deck.id.as_str());
    let missing = missing_count(deck, &state.installed_skills);
    let slots = rail_slots(deck, &state.rail_agents, &state.link_pending, locale);
    let chips = chip_names(deck);
    let extra = extra_skill_count(deck);
    let open_id = deck_id.clone();
    let description = deck.description.trim().to_string();

    let header = view()
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .px(px(14.0))
        .pt(px(12.0))
        .flex_shrink_0()
        .child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.0))
                .flex_shrink_0()
                .rounded(px(9.0))
                .border_1()
                .border_color(
                    if selected {
                        Token::Accent
                    } else {
                        Token::Border
                    }
                    .color(mode),
                )
                .bg(if selected {
                    Token::AccentSoft
                } else {
                    Token::Well
                }
                .color(mode))
                .text_size(px(15.0))
                .line_height(px(20.0))
                .text_color(Token::Fg.color(mode))
                .child(text(deck_glyph(deck))),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .child(
                    text(deck.name.clone())
                        .text_size(px(13.0))
                        .line_height(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .number_of_lines(1),
                )
                .child(if description.is_empty() {
                    text(dtf(locale, "skillCards.noDescription", &[]))
                        .text_size(px(10.0))
                        .line_height(px(15.0))
                        .text_color(Token::FgMuted.color(mode))
                        .opacity(0.6)
                        .number_of_lines(1)
                } else {
                    text(description.clone())
                        .text_size(px(10.0))
                        .line_height(px(15.0))
                        .text_color(Token::FgMuted.color(mode))
                        .number_of_lines(1)
                }),
        )
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(
                    view()
                        .test_id("deck-count-badge")
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(999.0))
                        .bg(Token::InfoBg.color(mode))
                        .border_1()
                        .border_color(Token::InfoBorder.color(mode))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Info.color(mode))
                        .child(crate::icons::icon("layers", 11.0, Token::Info.color(mode)))
                        .child(text(deck.skills.len().to_string())),
                )
                .child(
                    view()
                        .test_id(&format!("deck-share-{deck_id}"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .child(crate::icons::icon("share", 14.0, Token::FgMuted.color(mode)))
                        .on_press(cx.listener({
                            let share_id = deck_id.clone();
                            move |page, cx, _event: &PressEvent| {
                                page.open_share_for_deck(&share_id, cx);
                                cx.notify();
                            }
                        })),
                )
                .child(more_button(&deck_id, false, state, locale, mode, cx)),
        );

    let mut chip_row = view()
        .test_id(&format!("deck-chips-{deck_id}"))
        .flex()
        .flex_wrap()
        .gap(px(4.0))
        .py(px(2.0));
    for chip in &chips {
        let installed = state.installed_skills.contains(chip);
        chip_row = chip_row.child(
            text(chip.clone())
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(
                    if installed {
                        Token::Border
                    } else {
                        Token::WarnBorder
                    }
                    .color(mode),
                )
                .bg(if installed {
                    Token::CardHover
                } else {
                    Token::WarnBg
                }
                .color(mode))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(
                    if installed {
                        Token::Fg
                    } else {
                        Token::Warn
                    }
                    .color(mode),
                ),
        );
    }
    if extra > 0 {
        chip_row = chip_row.child(
            text(dtf(locale, "common.moreCount", &[("count", &extra.to_string())]))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .px(px(4.0))
                .py(px(2.0))
                .text_color(Token::FgMuted.color(mode)),
        );
    }

    let mut rail = crate::chrome::agent_rail::Rail::new(format!("deck-rail-{deck_id}"), mode);
    for slot in slots {
        let blocked = deck.skills.is_empty() || slot.pending || state.row_busy.is_some();
        let agent_id = slot.profile.id.clone();
        let deck_for_click = deck_id.clone();
        let active = slot.state != AgentLinkState::None;
        let mixed = slot.state == AgentLinkState::Mixed;
        let slot_icon =
            crate::agent_icons::agent_icon_image(&slot.profile.id, mode.is_light(), 16.0, !active);
        // blocked（行上还有别的作业 / toggle 在飞）压过「未链接变淡」。
        let dim = if blocked { 0.45 } else if !active { 0.48 } else { 1.0 };
        rail.push(
            view()
                .test_id(&format!("deck-rail-{deck_id}-{agent_id}"))
                .label(slot.label.clone())
                .tooltip(chrome::tip(slot.label.clone()))
                .flex()
                .items_center()
                .justify_center()
                .size(px(crate::chrome::agent_rail::RAIL_SLOT_SIZE))
                .flex_shrink_0()
                .relative()
                .rounded(px(8.0))
                .border_1()
                .border_color(
                    if active {
                        Token::AccentSoftEdge
                    } else {
                        Token::BorderSoft
                    }
                    .color(mode),
                )
                .bg(if active {
                    Token::AccentSoft.color(mode)
                } else {
                    transparent_black()
                })
                .text_size(px(10.0))
                .text_color(
                    if active {
                        Token::Accent
                    } else {
                        Token::FgMuted
                    }
                    .color(mode),
                )
                .opacity(dim)
                .child(slot_icon)
                // 部分已链接的小圆点。
                .children(mixed.then(|| {
                    view()
                        .test_id(&format!("deck-rail-{deck_id}-{agent_id}-mixed"))
                        .absolute()
                        .top(px(2.0))
                        .right(px(2.0))
                        .size(px(6.0))
                        .rounded_full()
                        .bg(Token::Warn.color(mode))
                }))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    if blocked {
                        return;
                    }
                    page.toggle_deck_agent(&deck_for_click, &agent_id, cx);
                    cx.notify();
                })),
        );
    }

    let list_mode = state.view_list;
    let mut card = view()
        .key(deck_id.clone())
        .test_id(&format!("deck-card-{deck_id}"))
        .flex()
        .flex_col()
        .justify_between()
        .flex_shrink_0()
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .text_color(Token::Fg.color(mode))
        .h(px(crate::layout::SKILL_CARD_H))
        .overflow_hidden()
        .bg(if selected {
            Token::CardActive
        } else {
            Token::Card
        }
        .color(mode))
        .hover(move |s| {
            s.bg(
                if selected {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(mode),
            )
        })
        .child(header)
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .px(px(14.0))
                .pt(px(6.0))
                .pb(px(4.0))
                .overflow_hidden()
                .child(if missing > 0 {
                    view()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .px(px(4.0))
                        .child(crate::icons::icon("alertTriangle", 12.0, Token::Warn.color(mode)))
                        .child(
                            text(dtf(
                                locale,
                                "skillCards.missingCount",
                                &[("count", &missing.to_string())],
                            ))
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(Token::Warn.color(mode)),
                        )
                        .into_element()
                } else {
                    view().into_element()
                })
                .child(chip_row),
        )
        .child(
            view()
                .flex()
                .items_center()
                .h(px(38.0))
                .mx(px(14.0))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(rail),
        );
    if list_mode {
        card = card.w_full();
    } else {
        card = card.w(px(cx_width));
    }
    card.cursor_pointer()
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state_mut().open_deck(&open_id);
            cx.notify();
        }))
        .into_element()
}

/// 卡片与抽屉共用的「更多操作」触发器（`deck-more-{id}` / `deck-drawer-more`）：
/// 开着的是该 deck 的「复制卡组 / 删除卡组」菜单。
pub(in crate::pages::skill_cards) fn more_button(
    id: &str,
    drawer: bool,
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let deck = id.to_owned();
    let busy = state.row_busy.is_some() || !state.link_pending.is_empty();
    let trigger_id = if drawer {
        "deck-drawer-more".to_string()
    } else {
        format!("deck-more-{id}")
    };
    let mut trigger = view()
        .test_id(&trigger_id)
        .label(crate::i18n::t(locale, "common.moreActions").to_string())
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(6.0))
        .hover(move |s| s.bg(Token::PanelHover.color(mode)));
    if busy {
        trigger = trigger.opacity(0.55);
    } else {
        trigger = trigger.cursor_pointer();
    }
    trigger = trigger.child(
        if !drawer && state.row_busy.as_deref() == Some(id) {
            crate::icons::spin(format!("deck-busy-{id}"), "loader", 14.0, Token::FgMuted.color(mode))
        } else {
            crate::icons::icon("ellipsis", 14.0, Token::FgMuted.color(mode))
        },
    );
    let menu = (!busy
        && state.drawer_menu == drawer
        && state.deck_menu_id.as_deref() == Some(id))
    .then(|| deck_actions_menu(id.to_owned(), locale, mode, cx));
    let corner = if drawer {
        chrome::Anchor::TopRight
    } else {
        chrome::Anchor::BottomRight
    };
    let trigger = trigger.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
        if busy {
            return;
        }
        if page.state().drawer_menu != drawer {
            page.state_mut().deck_menu_id = None;
        }
        page.state_mut().drawer_menu = drawer;
        page.toggle_deck_menu(&deck);
        cx.notify();
    }));
    // 「更多」钮 28 高，不是工具栏控件：间隙照 Kit 的写法算（卡上 10、抽屉里往上开 6）。
    let gap = chrome::menu_gap(corner, 28.0);
    chrome::menu_at(trigger, menu, corner, gap, cx, |page| {
        page.state_mut().deck_menu_id = None
    })
}

/// `deck-more-{id}` 展开的「更多操作」菜单：复制卡组 / 删除卡组。
fn deck_actions_menu(
    deck_id: String,
    locale: Locale,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let duplicate_id = deck_id.clone();
    let delete_id = deck_id.clone();
    let menu = view()
        .test_id(&format!("deck-menu-{deck_id}"))
        .flex()
        .flex_col()
        .w(px(162.0))
        .text_size(px(12.0))
        .gap(px(2.0))
        .p(px(4.0))
        .rounded(px(8.0));
    let menu = crate::material::Surface::Floating.style(menu, mode);
    menu.child(
        view()
            .test_id(&format!("deck-menu-duplicate-{deck_id}"))
            .flex()
            .items_center()
            .h(px(30.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(text(dt(locale, "skillCards.duplicateDeck")))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state_mut().deck_menu_id = None;
                page.run_row(&duplicate_id, super::view::jobs::RowAction::Duplicate, cx);
                cx.notify();
            })),
    )
    .child(
        view()
            .test_id(&format!("deck-menu-delete-{deck_id}"))
            .flex()
            .items_center()
            .h(px(30.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .text_color(Token::DangerFg.color(mode))
            .child(text(dt(locale, "skillCards.deleteDeck")))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state_mut().deck_menu_id = None;
                if let Some(deck) = page.state().decks.iter().find(|d| d.id == delete_id) {
                    let id = delete_id.clone();
                    let locale = page.locale;
                    crate::dialog::Confirm {
                        title: dtf(locale, "skillCards.deleteDeckTitle", &[("name", &deck.name)]),
                        body: dt(locale, "skillCards.deleteDeckHint"),
                        ok: crate::i18n::t(locale, "common.delete").into(),
                    }
                    .open(cx, move |page, cx| {
                        page.run_row(&id, super::view::jobs::RowAction::Delete, cx)
                    });
                }
                cx.notify();
            })),
    )
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::{
        AgentLinkState, AgentRailProfile, CHIP_LIMIT, Locale, chip_names, extra_skill_count,
        label_key_for_state, rail_slots,
    };
    use crate::pages::skill_cards::deck_query::DeckRecord;
    use std::collections::BTreeSet;

    fn deck_with(skills: &[&str]) -> DeckRecord {
        DeckRecord {
            id: "d".into(),
            name: "Deck".into(),
            skills: skills.iter().map(|s| (*s).to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn chips_are_capped_at_four_and_report_the_extra() {
        let deck = deck_with(&["a", "b", "c", "d", "e", "f"]);
        assert_eq!(chip_names(&deck).len(), CHIP_LIMIT);
        assert_eq!(extra_skill_count(&deck), 2);
        assert_eq!(extra_skill_count(&deck_with(&["a"])), 0);
    }

    #[test]
    fn rail_slots_map_the_link_state_and_pending_key() {
        let agent = AgentRailProfile {
            id: "codex".into(),
            display_name: "Codex".into(),
            icon: None,
        };
        let mut pending = BTreeSet::new();
        pending.insert("d:codex".to_string());
        let slots = rail_slots(
            &deck_with(&[]),
            std::slice::from_ref(&agent),
            &pending,
            Locale::ZhCn,
        );
        assert_eq!(slots.len(), 1);
        assert!(slots[0].pending);
        assert_eq!(slots[0].state, AgentLinkState::None);
        assert_eq!(
            label_key_for_state(AgentLinkState::Linked),
            "skillCards.unlinkAllFrom"
        );
        assert_eq!(
            label_key_for_state(AgentLinkState::Mixed),
            "skillCards.linkRemainingTo"
        );
        assert_eq!(
            label_key_for_state(AgentLinkState::None),
            "skillCards.linkAllTo"
        );
    }

    #[test]
    fn rail_max_scroll_x_is_zero_until_the_viewport_overflows() {
        assert_eq!(crate::chrome::agent_rail::rail_max_scroll_x(1), 0.0);
        assert!(crate::chrome::agent_rail::rail_max_scroll_x(20) > 0.0);
    }
}
