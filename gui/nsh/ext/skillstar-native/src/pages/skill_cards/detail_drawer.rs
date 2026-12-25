//! 卡组详情抽屉：标题、操作、成员及智能体链接。
use nsh_core::prelude::*;

use crate::{
    chrome,
    i18n::{Locale, t},
    pages::skill_cards::{
        deck_query::{AgentLinkState, deck_agent_link_state},
        deck_strings::{dt, dtf},
        detail_drawer_actions::{deck_glyph, missing_count},
        state::SkillCardsState,
        view::{PageCx, jobs::RowAction},
    },
    slide_switch,
    theme::{ThemeMode, Token},
};

pub(in crate::pages::skill_cards) fn detail_drawer(
    state: &SkillCardsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let Some(deck) = state.selected_deck() else {
        return view().into_element();
    };
    let deck_id = deck.id.clone();
    let glyph = deck_glyph(deck);
    let skill_count = dtf(
        locale,
        "skillCards.skillsCount",
        &[("count", &deck.skills.len().to_string())],
    );
    let missing = missing_count(deck, &state.installed_skills);

    let busy = state.row_busy.is_some() || !state.link_pending.is_empty();
    let blocked = busy || deck.skills.is_empty();
    let description = deck.description.trim();

    let mut members = crate::chrome::scroller().test_id("deck-detail-scroll");
    members = members
        .min_w(px(0.0))
        .line_height(px(14.0))
        .flex()
        .flex_col()
        .pt(px(12.0))
        .child(if description.is_empty() {
            text(t(locale, "skillCards.noDescription"))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .pb(px(8.0))
                .italic()
                .opacity(0.6)
        } else {
            text(description.to_string())
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .pb(px(8.0))
        })
        .child(
            text(t(locale, "skillCards.deckSkills"))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .pb(px(4.0)),
        );
    if deck.skills.is_empty() {
        members = members.child(
            view()
                .test_id("deck-members-empty")
                .px(px(8.0))
                .py(px(6.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text(t(locale, "skillCards.deckEmpty"))),
        );
    }
    for skill in &deck.skills {
        let installed = state.installed_skills.contains(skill);
        let (mark, tone) = if installed {
            ("checkCircle", Token::Ok)
        } else {
            ("alertTriangle", Token::Warn)
        };
        members = members.child(
            view()
                .test_id(&format!("deck-member-{skill}"))
                .h(px(36.0))
                .flex_shrink_0()
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(11.0))
                .text_color(if installed { Token::Fg } else { Token::FgMuted }.color(mode))
                .child(
                    view()
                        .test_id(&format!("deck-member-{mark}-{skill}"))
                        .child(crate::icons::icon(mark, 13.0, tone.color(mode))),
                )
                .child(
                    view()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(text(skill.clone()).truncate().text_size(px(11.0))),
                ),
        );
    }
    let mut agents = view().flex().flex_col().gap(px(6.0));
    for agent in &state.rail_agents {
        let link_state = deck_agent_link_state(deck, agent);
        let linked = link_state == AgentLinkState::Linked;
        let mixed = link_state == AgentLinkState::Mixed;
        let toggle_id = format!("deck-drawer-toggle-{}-{}", deck_id, agent.id);
        let deck_id_clone = deck_id.clone();
        let agent_id_clone = agent.id.clone();
        let mut row = view()
            .test_id(&format!("deck-drawer-agent-{}-{}", deck_id, agent.id))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .h(px(34.0))
            .px(px(8.0))
            .flex_shrink_0()
            .rounded(px(6.0))
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .child(chrome::agent_rail::badge(
                &agent.id,
                &agent.display_name,
                Some(linked || mixed),
                mode,
            ))
            .child(
                view().flex_1().min_w(px(0.0)).child(
                    text(agent.display_name.clone())
                        .truncate()
                        .text_size(px(11.0)),
                ),
            );
        if mixed {
            row = row.child(
                text(dt(locale, "skillCards.mixedLinked"))
                    .test_id(&format!("deck-drawer-mixed-{}-{}", deck_id, agent.id))
                    .text_color(Token::Warn.color(mode))
                    .bg(Token::WarnBg.color(mode))
                    .border_1()
                    .border_color(Token::WarnBorder.color(mode))
                    .rounded(px(999.0))
                    .px(px(5.0))
                    .py(px(1.0))
                    .flex_shrink_0()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        }
        let mut toggle = slide_switch::track(&toggle_id, linked, mixed, mode);
        if blocked {
            toggle = toggle.opacity(slide_switch::slide_opacity(true));
        } else {
            toggle = toggle.cursor_pointer().on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.toggle_deck_agent(&deck_id_clone, &agent_id_clone, cx);
                cx.notify();
            }));
        }
        row = row.child(toggle);
        agents = agents.child(row);
    }

    let group = deck_id.clone();
    let mut links = view()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .bg(Token::Well.color(mode))
        .border_1()
        .border_color(Token::Border.color(mode))
        .flex_shrink_0();
    if !state.rail_agents.is_empty() {
        let mut link_all = view()
            .test_id("deck-drawer-link-all")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(32.0))
            .min_w(px(0.0))
            .flex_shrink_0()
            .rounded(px(6.0))
            .px(px(10.0))
            .border_1()
            .border_color(Token::Border.color(mode))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .child(if state.row_busy.as_deref() == Some(&deck_id) {
                crate::icons::spin("deck-link-progress".into(), "link", 14.0, Token::FgMuted.color(mode))
            } else {
                crate::icons::icon("link", 14.0, Token::FgMuted.color(mode))
            })
            .child(text(t(locale, "skillCards.linkAll")));
        if blocked {
            link_all = link_all.opacity(0.45);
        } else {
            link_all = link_all.cursor_pointer().on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.run_row(&group, RowAction::LinkAll, cx);
                cx.notify();
            }));
        }
        links = links.child(link_all);
    }
    links = links
        .child(
            text(t(
                locale,
                if state.rail_agents.is_empty() {
                    "selectionBar.noAgents"
                } else {
                    "skillCards.linkAllHint"
                },
            ))
            .text_size(px(11.0))
            .text_color(Token::FgMuted.color(mode)),
        )
        .child(agents);
    let scroll = members
        .px(px(16.0))
        .pb(px(12.0))
        .child(
            text(t(locale, "skillCards.agentLinks"))
                .mt(px(16.0))
                .mb(px(8.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode)),
        )
        .child(links);

    let count_badge = |text_value: String, bg: Token, fg: Token| {
        text(text_value)
            .px(px(6.0))
            .py(px(1.0))
            .rounded(px(4.0))
            .bg(bg.color(mode))
            .text_color(fg.color(mode))
            .text_size(px(11.0))
            .line_height(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
    };
    let mut close = chrome::detail::close(mode, "close-deck-detail-drawer")
        .label(t(locale, "detailPanel.dismissDrawer").to_string())
        .tooltip(chrome::tip(t(locale, "detailPanel.dismissDrawer")));
    if busy {
        close = close.opacity(0.55);
    } else {
        close = close.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.state_mut().selected_deck_id = None;
            cx.notify();
        }));
    }
    let head = chrome::detail::header(mode)
        .child(
            view()
                .size(px(32.0))
                .flex_shrink_0()
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::Edge.color(mode))
                .bg(Token::Well.color(mode))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(17.0))
                .child(text(glyph)),
        )
        .child(
            view()
                .min_w(px(0.0))
                .flex_1()
                .child(text(deck.name.clone()).truncate().text_size(px(13.0))),
        )
        .child(
            view()
                .flex()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(count_badge(skill_count, Token::CardHover, Token::FgMuted))
                .children((missing > 0).then(|| {
                    count_badge(
                        dtf(locale, "skillCards.missingCount", &[("count", &missing.to_string())]),
                        Token::WarnBg,
                        Token::Warn,
                    )
                })),
        )
        .child(view().flex_1())
        .child(close);
    let mut edit = action_button("deck-drawer-edit", mode, "pencil", t(locale, "skillCards.editDeckAction"));
    let mut share = action_button("deck-drawer-share", mode, "share", t(locale, "skillCards.shareDeckAction"));
    if busy {
        edit = edit.opacity(0.45);
        share = share.opacity(0.45);
    } else {
        edit = edit.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.edit_selected(cx);
            cx.notify();
        }));
        share = share.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_share_for_selected(cx);
            cx.notify();
        }));
    }
    let actions = chrome::detail::footer(mode)
        .flex_row()
        .items_center()
        .child(edit.flex_1())
        .child(share.flex_1())
        .child(super::deck_card::more_button(
            &deck_id,
            true,
            state,
            locale,
            mode,
            cx,
        ));
    chrome::detail::track()
        .min_h(px(0.0))
        .child(
            chrome::detail::sheet(mode)
                .test_id("deck-detail-drawer")
                .child(head)
                .child(
                    view()
                        .test_id(&format!(
                            "deck-members-host-{}-{}",
                            deck.id,
                            deck.skills.len()
                        ))
                        .flex()
                        .flex_col()
                        .min_h(px(0.0))
                        .flex_1()
                        .child(scroll),
                )
                .child(actions),
        )
        .into_element()
}

/// 抽屉底部的小按钮：图标 + 文案，调用方接按压。
fn action_button(
    id: &'static str,
    mode: ThemeMode,
    glyph: &str,
    label: &str,
) -> View {
    view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .cursor_pointer()
        .h(px(32.0))
        .min_w(px(0.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .px(px(10.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .hover(move |s| s.bg(Token::CardHover.color(mode)))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .child(crate::icons::icon(glyph, 14.0, Token::FgMuted.color(mode)))
        .child(text(label.to_string()))
}
