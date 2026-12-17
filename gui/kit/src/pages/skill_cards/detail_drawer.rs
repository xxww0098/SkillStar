//! 卡组详情的标题、操作、成员及智能体链接。
use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::chrome::detail;
use crate::i18n::Locale;
use crate::pages::skill_cards::deck_query::{AgentLinkState, deck_agent_link_state};
use crate::pages::skill_cards::deck_strings::dtf;
use crate::pages::skill_cards::detail_drawer_actions::{deck_glyph, missing_count};
use crate::pages::skill_cards::state::SkillCardsState;
use crate::pages::skill_cards::view::SkillCardsPage;
use crate::theme::{ThemeMode, Token};

pub fn detail_drawer(
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let Some(deck) = state.selected_deck() else {
        return div().into_any_element();
    };
    let deck_id = deck.id.clone();
    let glyph = deck_glyph(deck);
    let skill_count = dtf(
        locale,
        "skillCards.skillsCount",
        &[("count", &deck.skills.len().to_string())],
    );
    let missing = missing_count(deck, &state.installed_skills);

    let label = |key: &str| crate::i18n::t(locale, key).to_string();
    let busy = state.row_busy.is_some() || !state.link_pending.is_empty();
    let blocked = busy || deck.skills.is_empty();
    let description = deck.description.trim();
    let mut members = detail::scroll("deck-detail-scroll")
        .min_w(px(0.0))
        .line_height(px(14.))
        .flex()
        .flex_col()
        .pt(px(12.))
        .child(
            div()
                .text_size(px(11.))
                .text_color(Token::FgMuted.color(mode))
                .pb(px(8.))
                .when(description.is_empty(), |el| el.italic().opacity(0.6))
                .child(if description.is_empty() {
                    label("skillCards.noDescription")
                } else {
                    description.to_string()
                }),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(Token::FgMuted.color(mode))
                .pb(px(4.))
                .child(label("skillCards.deckSkills")),
        )
        .when(deck.skills.is_empty(), |el| {
            el.child(
                div()
                    .id("deck-members-empty")
                    .px(px(8.))
                    .py(px(6.))
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(label("skillCards.deckEmpty"))
                    .test_support(),
            )
        });
    for skill in &deck.skills {
        let installed = state.installed_skills.contains(skill);
        let (glyph, tone) = if installed {
            ("checkCircle", Token::Ok)
        } else {
            ("alertTriangle", Token::Warn)
        };
        members = members.child(
            div()
                .id(format!("deck-member-{skill}"))
                .h(px(36.))
                .flex_shrink_0()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(11.))
                .text_color(if installed { Token::Fg } else { Token::FgMuted }.color(mode))
                .child(
                    div()
                        .id(format!("deck-member-{glyph}-{skill}"))
                        .child(crate::icons::icon(glyph, 13., tone.color(mode)))
                        .test_support(),
                )
                .child(div().min_w(px(0.)).truncate().child(skill.clone()))
                .test_support(),
        );
    }
    let mut agents = div().flex().flex_col().gap(px(6.));
    for agent in &state.rail_agents {
        let link_state = deck_agent_link_state(deck, agent);
        let linked = link_state == AgentLinkState::Linked;
        let mixed = link_state == AgentLinkState::Mixed;
        let toggle_id = SharedString::from(format!("deck-drawer-toggle-{}-{}", deck_id, agent.id));
        let deck_id_clone = deck_id.clone();
        let agent_id_clone = agent.id.clone();
        let row = div()
            .id(SharedString::from(format!(
                "deck-drawer-agent-{}-{}",
                deck_id, agent.id
            )))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .h(px(34.))
            .px(px(8.))
            .flex_shrink_0()
            .rounded(px(6.))
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .child(crate::chrome::agent_rail::badge(
                &agent.id,
                &agent.display_name,
                Some(linked || mixed),
                mode,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .child(agent.display_name.clone()),
            )
            .when(mixed, |this| {
                this.child(
                    div()
                        .id(SharedString::from(format!(
                            "deck-drawer-mixed-{}-{}",
                            deck_id, agent.id
                        )))
                        .text_color(Token::Warn.color(mode))
                        .bg(Token::WarnBg.color(mode))
                        .border_1()
                        .border_color(Token::WarnBorder.color(mode))
                        .rounded(px(999.))
                        .px(px(5.))
                        .py(px(1.))
                        .flex_shrink_0()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(super::deck_strings::dt(locale, "skillCards.mixedLinked"))
                        .test_support(),
                )
            })
            .child(
                crate::slide_switch::track(toggle_id, linked, mixed, mode)
                    .when(blocked, |el| el.opacity(0.45).cursor_default())
                    .when(!blocked, |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_deck_agent(&deck_id_clone, &agent_id_clone, cx);
                            cx.notify();
                        }))
                    })
                    .test_support(),
            )
            .test_support();
        agents = agents.child(row);
    }

    let button = |id: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .cursor_pointer()
            .h(px(32.))
            .min_w(px(0.))
            .flex_shrink_0()
            .rounded(px(6.))
            .px(px(10.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
    };
    let group = deck_id.clone();
    let links = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(8.))
        .rounded(px(8.))
        .bg(Token::Well.color(mode))
        .border_1()
        .border_color(Token::Border.color(mode))
        .flex_shrink_0()
        .when(!state.rail_agents.is_empty(), |s| {
            s.child(
                button("deck-drawer-link-all")
                    .child(if state.row_busy.as_deref() == Some(&deck_id) {
                        crate::icons::spin(
                            "deck-link-progress".into(),
                            "link",
                            14.,
                            Token::FgMuted.color(mode),
                            cx,
                        )
                    } else {
                        crate::icons::icon("link", 14., Token::FgMuted.color(mode))
                    })
                    .child(label("skillCards.linkAll"))
                    .when(blocked, |el| el.opacity(0.45).cursor_default())
                    .when(!blocked, |el| {
                        el.on_click(cx.listener(move |page, _, _, cx| {
                            page.run_row(&group, super::view::RowAction::LinkAll, cx);
                            cx.notify();
                        }))
                    })
                    .test_support(),
            )
        })
        .child(
            div()
                .text_size(px(11.))
                .text_color(Token::FgMuted.color(mode))
                .child(label(if state.rail_agents.is_empty() {
                    "selectionBar.noAgents"
                } else {
                    "skillCards.linkAllHint"
                })),
        )
        .child(agents);
    let scroll = members
        .px(px(16.))
        .pb(px(12.))
        .child(
            div()
                .mt(px(16.))
                .mb(px(8.))
                .text_size(px(11.))
                .text_color(Token::FgMuted.color(mode))
                .child(label("skillCards.agentLinks")),
        )
        .child(links)
        .test_support();

    let count_badge = |bg: Token, fg: Token| {
        div()
            .px(px(6.))
            .py(px(1.))
            .rounded(px(4.))
            .bg(bg.color(mode))
            .text_color(fg.color(mode))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
    };
    let head = detail::header(mode)
        .child(
            div()
                .size(px(32.))
                .flex_shrink_0()
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Edge.color(mode))
                .bg(Token::Well.color(mode))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(17.))
                .child(glyph),
        )
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .child(deck.name.clone()),
        )
        .child(
            div()
                .flex()
                .gap(px(4.))
                .flex_shrink_0()
                .child(count_badge(Token::CardHover, Token::FgMuted).child(skill_count))
                .when(missing > 0, |el| {
                    el.child(count_badge(Token::WarnBg, Token::Warn).child(dtf(
                        locale,
                        "skillCards.missingCount",
                        &[("count", &missing.to_string())],
                    )))
                }),
        )
        .child(div().flex_1())
        .child(
            detail::close(mode, "close-deck-detail-drawer")
                .aria_label(label("detailPanel.dismissDrawer"))
                .tooltip(crate::chrome::tip(label("detailPanel.dismissDrawer")))
                .when(busy, |el| el.opacity(0.55).cursor_default())
                .when(!busy, |el| {
                    el.on_click(cx.listener(|page, _, _, cx| {
                        page.state_mut().selected_deck_id = None;
                        cx.notify();
                    }))
                })
                .test_support(),
        );
    let actions = detail::footer(mode)
        .flex_row()
        .items_center()
        .child(
            button("deck-drawer-edit")
                .flex_1()
                .child(crate::icons::icon(
                    "pencil",
                    14.,
                    Token::FgMuted.color(mode),
                ))
                .child(label("skillCards.editDeckAction"))
                .when(busy, |el| el.opacity(0.45).cursor_default())
                .when(!busy, |el| {
                    el.on_click(cx.listener(|page, _, _, cx| {
                        page.edit_selected(cx);
                        cx.notify();
                    }))
                })
                .test_support(),
        )
        .child(
            button("deck-drawer-share")
                .flex_1()
                .child(crate::icons::icon("share", 14., Token::FgMuted.color(mode)))
                .child(label("skillCards.shareDeckAction"))
                .when(busy, |el| el.opacity(0.45).cursor_default())
                .when(!busy, |el| {
                    el.on_click(cx.listener(|page, _, _, cx| {
                        page.open_share_for_selected(cx);
                        cx.notify();
                    }))
                })
                .test_support(),
        )
        .child(super::deck_card::more_button(
            &deck_id, true, state, locale, mode, cx,
        ));
    detail::track()
        .min_h(px(0.))
        .child(
            detail::sheet(mode)
                .id("deck-detail-drawer")
                .child(head)
                .child(
                    div()
                        .id(format!(
                            "deck-members-host-{}-{}",
                            deck.id,
                            deck.skills.len()
                        ))
                        .flex()
                        .flex_col()
                        .min_h(px(0.))
                        .flex_1()
                        .child(scroll),
                )
                .child(actions)
                .test_support(),
        )
        .into_any_element()
}
