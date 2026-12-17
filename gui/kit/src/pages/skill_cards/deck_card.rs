//! skill_cards 的 卡片。
//!
//! 对位：missingCount / railSlots（AgentRailSlot 的 label 文案按 link state 选 key）/
//! chips 只取前 4 枚（多余 +N more）。卡片带 `deck-card-{id}`、`deck-chips-{id}`、
//! `deck-count-badge` 与逐 agent 的 `deck-rail-{deck}-{agent}` 槽位（点击走乐观 toggle）。

use std::collections::BTreeSet;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::skill_cards::deck_query::{
    AgentLinkState, AgentRailProfile, DeckRecord, deck_agent_link_state,
};
use crate::pages::skill_cards::deck_strings::{dt, dtf};
use crate::pages::skill_cards::detail_drawer_actions::{deck_glyph, missing_count};
use crate::pages::skill_cards::state::SkillCardsState;
use crate::pages::skill_cards::view::SkillCardsPage;
use crate::theme::{ThemeMode, Token};

pub use crate::chrome::agent_rail::{
    RAIL_ARROW_W, RAIL_MAX_VISIBLE, RAIL_SLOT_GAP, RAIL_SLOT_SIZE, RAIL_STEP_PX, RAIL_VIEWPORT_W,
    rail_max_scroll_x,
};

/// 卡片 chips 行只露前这么多枚成员。
pub const CHIP_LIMIT: usize = 4;

/// 一个 agent 轨槽位的完整快照（对位 chrome/agentRail 的 AgentRailSlot）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRailSlot {
    pub profile: AgentRailProfile,
    pub state: AgentLinkState,
    pub pending: bool,
    pub label: String,
}

/// link state → 槽位 label 的文案 key（`skillCards.unlinkAllFrom` 等）。
pub fn label_key_for_state(state: AgentLinkState) -> &'static str {
    match state {
        AgentLinkState::Linked => "skillCards.unlinkAllFrom",
        AgentLinkState::Mixed => "skillCards.linkRemainingTo",
        AgentLinkState::None => "skillCards.linkAllTo",
    }
}

/// `railSlots`：逐 agent 的 {profile, state, pending, label}。
pub fn rail_slots(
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
pub fn chip_names(deck: &DeckRecord) -> Vec<String> {
    deck.skills.iter().take(CHIP_LIMIT).cloned().collect()
}

/// chips 行放不下的成员数。
pub fn extra_skill_count(deck: &DeckRecord) -> usize {
    deck.skills.len().saturating_sub(CHIP_LIMIT)
}

/// 一张 deck 卡：glyph + 名称/描述 + chips + 技能数 + agent 轨槽位。
pub fn deck_card(
    cx_width: Pixels,
    deck: &DeckRecord,
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let deck_id = deck.id.clone();
    let selected = state.selected_deck_id.as_deref() == Some(deck.id.as_str());
    let missing = missing_count(deck, &state.installed_skills);
    let slots = rail_slots(deck, &state.rail_agents, &state.link_pending, locale);
    let chips = chip_names(deck);
    let extra = extra_skill_count(deck);
    let open_id = deck_id.clone();
    let description = deck.description.trim().to_string();

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .px(px(14.0))
        .pt(px(12.0))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.0))
                .flex_shrink_0()
                .rounded(px(9.0))
                .border_1()
                .border_color(if selected {
                    Token::Accent.color(mode)
                } else {
                    Token::Border.color(mode)
                })
                .bg(if selected {
                    Token::AccentSoft.color(mode)
                } else {
                    Token::Well.color(mode)
                })
                .text_size(px(15.0))
                .line_height(px(20.0))
                .text_color(Token::Fg.color(mode))
                .child(deck_glyph(deck)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .line_clamp(1)
                        .child(deck.name.clone()),
                )
                .when(description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(10.0))
                            .line_height(px(15.0))
                            .text_color(Token::FgMuted.color(mode))
                            .opacity(0.6)
                            .line_clamp(1)
                            .child(dtf(locale, "skillCards.noDescription", &[])),
                    )
                })
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(10.0))
                            .line_height(px(15.0))
                            .text_color(Token::FgMuted.color(mode))
                            .line_clamp(1)
                            .child(description.clone()),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(
                    div()
                        .id("deck-count-badge")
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
                        .child(deck.skills.len().to_string())
                        .test_support(),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("deck-share-{}", deck_id)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .rounded(px(6.0))
                        .child(crate::icons::icon(
                            "share",
                            14.0,
                            Token::FgMuted.color(mode),
                        ))
                        .on_click(cx.listener({
                            let share_id = deck_id.clone();
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_share_for_deck(&share_id, cx);
                                cx.notify();
                            }
                        }))
                        .test_support(),
                )
                .child(more_button(&deck_id, false, state, locale, mode, cx)),
        );

    let mut chip_row = div()
        .id(SharedString::from(format!("deck-chips-{}", deck_id)))
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(4.0))
        .py(px(2.0));
    for chip in &chips {
        let installed = state.installed_skills.contains(chip);
        chip_row = chip_row.child(
            div()
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if installed {
                    Token::Border.color(mode)
                } else {
                    Token::WarnBorder.color(mode)
                })
                .bg(if installed {
                    Token::CardHover.color(mode)
                } else {
                    Token::WarnBg.color(mode)
                })
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(if installed {
                    Token::Fg.color(mode)
                } else {
                    Token::Warn.color(mode)
                })
                .child(chip.clone()),
        );
    }
    if extra > 0 {
        chip_row = chip_row.child(
            div()
                .text_size(px(11.0))
                .line_height(px(14.0))
                .px(px(4.0))
                .py(px(2.0))
                .text_color(Token::FgMuted.color(mode))
                .child(dtf(
                    locale,
                    "common.moreCount",
                    &[("count", &extra.to_string())],
                )),
        );
    }

    let mut rail = crate::chrome::agent_rail::Rail::new(format!("deck-rail-{deck_id}"), mode);
    for slot in slots {
        let blocked = deck.skills.is_empty() || slot.pending || state.row_busy.is_some();
        let agent_id = slot.profile.id.clone();
        let deck_for_click = deck_id.clone();
        let active = slot.state != AgentLinkState::None;
        let initial = slot
            .profile
            .display_name
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().to_string())
            .unwrap_or_default();
        let slot_icon =
            crate::agent_icons::agent_icon_image(&slot.profile.id, mode.is_light(), 16.0, !active)
                .unwrap_or_else(|| div().child(initial.clone()).into_any_element());
        rail.push(
            div()
                .id(SharedString::from(format!(
                    "deck-rail-{}-{}",
                    deck_id, agent_id
                )))
                .flex()
                .items_center()
                .justify_center()
                .size(px(RAIL_SLOT_SIZE))
                .flex_shrink_0()
                .relative()
                .cursor_pointer()
                .rounded(px(8.0))
                .border_1()
                .border_color(if active {
                    Token::AccentSoftEdge.color(mode)
                } else {
                    Token::BorderSoft.color(mode)
                })
                .when(active, |this| this.bg(Token::AccentSoft.color(mode)))
                .text_size(px(10.0))
                .text_color(if active {
                    Token::Accent.color(mode)
                } else {
                    Token::FgMuted.color(mode)
                })
                .when(!active, |this| this.opacity(0.48))
                .when(blocked, |el| el.cursor_default().opacity(0.45))
                .tooltip(crate::chrome::tip(slot.label.clone()))
                .aria_label(slot.label.clone())
                .child(slot_icon)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if blocked {
                        return;
                    }
                    this.toggle_deck_agent(&deck_for_click, &agent_id, cx);
                    cx.notify();
                }))
                .when(slot.state == AgentLinkState::Mixed, |this| {
                    this.child(
                        div()
                            .id(SharedString::from(format!(
                                "deck-rail-{}-{}-mixed",
                                deck_id, slot.profile.id
                            )))
                            .absolute()
                            .top(px(2.))
                            .right(px(2.))
                            .size(px(6.))
                            .rounded_full()
                            .bg(Token::Warn.color(mode))
                            .test_support(),
                    )
                })
                .test_support(),
        );
    }

    let list_mode = state.view_list;
    div()
        .id(SharedString::from(format!("deck-card-{}", deck_id)))
        .flex()
        .flex_col()
        .justify_between()
        .hover(move |s| {
            s.bg(if selected {
                Token::CardActiveHover
            } else {
                Token::CardHover
            }
            .color(mode))
        })
        .flex_shrink_0()
        .self_start()
        .rounded(px(16.0))
        .border_1()
        .cursor_pointer()
        .border_color(Token::Border.color(mode))
        .bg(if selected {
            Token::CardActive.color(mode)
        } else {
            Token::Card.color(mode)
        })
        .text_color(Token::Fg.color(mode))
        .flex_shrink_0()
        .h(px(crate::layout::SKILL_CARD_H))
        .when(!list_mode, |this| this.w(cx_width))
        .when(list_mode, |this| this.w_full())
        .overflow_hidden()
        .child(header)
        .child(
            div()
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
                .when(missing > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(4.0))
                            .child(crate::icons::icon(
                                "alertTriangle",
                                12.0,
                                Token::Warn.color(mode),
                            ))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .line_height(px(16.0))
                                    .text_color(Token::Warn.color(mode))
                                    .child(dtf(
                                        locale,
                                        "skillCards.missingCount",
                                        &[("count", &missing.to_string())],
                                    )),
                            ),
                    )
                })
                .child(chip_row),
        )
        .child(
            div()
                .flex()
                .items_center()
                .h(px(38.0))
                .mx(px(14.0))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(rail),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state_mut().open_deck(&open_id);
            cx.notify();
        }))
        .test_support()
        .into_any_element()
}

pub(super) fn more_button(
    id: &str,
    drawer: bool,
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &mut Context<SkillCardsPage>,
) -> Div {
    let deck = id.to_owned();
    let busy = state.row_busy.is_some() || !state.link_pending.is_empty();
    let trigger = div()
        .id(if drawer {
            "deck-drawer-more".to_string()
        } else {
            format!("deck-more-{id}")
        })
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .aria_label(crate::i18n::t(locale, "common.moreActions").to_string())
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .when(busy, |el| el.opacity(0.55).cursor_default())
        .child(if !drawer && state.row_busy.as_deref() == Some(id) {
            crate::icons::spin(
                format!("deck-busy-{id}"),
                "loader",
                14.,
                Token::FgMuted.color(mode),
                cx,
            )
        } else {
            crate::icons::icon("ellipsis", 14., Token::FgMuted.color(mode))
        })
        .on_click(cx.listener(move |page, _, _, cx| {
            cx.stop_propagation();
            if busy {
                return;
            }
            if page.state().drawer_menu != drawer {
                page.state_mut().deck_menu_id = None;
            }
            page.state_mut().drawer_menu = drawer;
            page.toggle_deck_menu(&deck);
            cx.notify();
        }))
        .test_support();
    let menu = (!busy && state.drawer_menu == drawer && state.deck_menu_id.as_deref() == Some(id))
        .then(|| deck_actions_menu(id.to_owned(), locale, mode, cx));
    let corner = if drawer {
        Anchor::TopRight
    } else {
        Anchor::BottomRight
    };
    crate::chrome::menu_at(trigger, menu, corner, cx, |page| {
        page.state_mut().deck_menu_id = None
    })
}

/// `deck-more-{id}` 展开的「更多操作」菜单：复制卡组 / 删除卡组。
fn deck_actions_menu(
    deck_id: String,
    locale: Locale,
    mode: ThemeMode,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let duplicate_id = deck_id.clone();
    let delete_id = deck_id.clone();
    div()
        .id(SharedString::from(format!("deck-menu-{deck_id}")))
        .flex()
        .flex_col()
        .w(px(162.))
        .text_size(px(12.))
        .gap(px(2.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            div()
                .id(SharedString::from(format!("deck-menu-duplicate-{deck_id}")))
                .flex()
                .items_center()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(dt(locale, "skillCards.duplicateDeck"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state_mut().deck_menu_id = None;
                    this.run_row(&duplicate_id, super::view::RowAction::Duplicate, cx);
                    cx.notify();
                }))
                .test_support(),
        )
        .child(
            div()
                .id(SharedString::from(format!("deck-menu-delete-{deck_id}")))
                .flex()
                .items_center()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .text_color(Token::DangerFg.color(mode))
                .child(dt(locale, "skillCards.deleteDeck"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.state_mut().deck_menu_id = None;
                    if let Some(deck) = this.state().decks.iter().find(|d| d.id == delete_id) {
                        let id = delete_id.clone();
                        let locale = this.locale;
                        crate::dialog::Confirm {
                            title: dtf(
                                locale,
                                "skillCards.deleteDeckTitle",
                                &[("name", &deck.name)],
                            ),
                            body: dt(locale, "skillCards.deleteDeckHint"),
                            ok: crate::i18n::t(locale, "common.delete").into(),
                        }
                        .open(
                            locale,
                            this.mode,
                            window,
                            cx,
                            move |page, cx| page.run_row(&id, super::view::RowAction::Delete, cx),
                        );
                    }
                    cx.notify();
                }))
                .test_support(),
        )
        .test_support()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{
        AgentLinkState, AgentRailProfile, CHIP_LIMIT, Locale, chip_names, extra_skill_count,
        label_key_for_state, rail_max_scroll_x, rail_slots,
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
        assert_eq!(rail_max_scroll_x(1), 0.0);
        assert!(rail_max_scroll_x(20) > 0.0);
    }
}
