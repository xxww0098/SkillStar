//! 台账里的一行服务：图标、名字、路由徽章、探测徽章、端点、快捷智能体槽和暂停开关。
//! 行本身可按（选中或批量勾选），行上的开关不冒泡。
//!
//! 列表的行闭包拿不到整页（行按快照搭），入参是状态快照。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    types::{McpAgentTarget, McpServerRecord, McpTransport},
    view::{McpPageState, PageCx, selected_state, toggled},
};
use crate::{
    chrome,
    i18n::Locale,
    pages::mcp::{
        detail_helpers::{endpoint_for_server, route_on},
    },
    theme::{MONO_FONT, Token},
};

pub(super) fn server_row(
    state: &McpPageState,
    locale: Locale,
    server: &McpServerRecord,
    quick: &[McpAgentTarget],
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let name = server.name.clone();
    let pause_name = name.clone();
    let selecting = state.selection_mode;
    let checked = state.selected_names.contains(&name);
    let selected = state.selected.as_ref() == Some(&name);
    let is_local = server.transport == McpTransport::Stdio;
    let mut title = view()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_w(px(0.))
        .child(
            text(name.clone())
                .truncate()
                .font_family(MONO_FONT)
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if server.paused { Token::FgMuted } else { Token::Fg }.color(mode)),
        );
    if route_on(server) {
        title = title.child(
            view()
                .test_id(&format!("mcp-route-badge-{name}"))
                .label(ms(locale, "callsRouteBadge"))
                .tooltip(chrome::tip(ms(locale, "callsRouteBadgeTip")))
                .flex_shrink_0()
                .font_weight(FontWeight::SEMIBOLD)
                .rounded(px(6.))
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(6.))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(mode))
                .child(crate::icons::icon("server", 10., Token::AccentFg.color(mode)))
                .bg(Token::AccentSoft.color(mode))
                .text_size(px(10.))
                .text_color(Token::AccentFg.color(mode))
                .child(text(ms(locale, "callsRouteBadge"))),
        );
    }
    let has_probe = state.probe_results.contains_key(&name) || state.probing.contains(&name);
    if let Some(badge) = super::tools::probe_badge(state, locale, &name, false) {
        let status_name = name.clone();
        title = title.child(
            badge
                .role(AccessibilityRole::Button)
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.select_server(Some(status_name.clone()));
                    cx.notify();
                })),
        );
    }
    let badge_id = if has_probe {
        format!("mcp-paused-{name}")
    } else {
        format!("mcp-status-{name}")
    };
    if server.paused {
        title = title.child(
            view()
                .test_id(&badge_id)
                .label(ms(locale, "pausedLabel"))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(20.))
                .px(px(6.))
                .rounded(px(6.))
                .border_1()
                .border_color(Token::WarnBorder.color(mode))
                .bg(Token::WarnBg.color(mode))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::Warn.color(mode))
                .child(text(ms(locale, "pausedLabel"))),
        );
    }
    let mut row = view()
        .test_id(&format!("mcp-card-{name}"))
        .role(AccessibilityRole::Button)
        .accessibility_state(selected_state(selected))
        .label(name.clone())
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(68.))
        .px(px(14.))
        .flex_shrink_0()
        .rounded(px(14.))
        .border_1()
        .cursor_pointer()
        .border_color(Token::Border.color(mode))
        .bg(if selected { Token::CardActive } else { Token::Card }.color(mode))
        .hover(move |s| {
            s.bg(if selected {
                Token::CardActiveHover
            } else {
                Token::CardHover
            }
            .color(mode))
        });
    if selecting {
        row = row.child(
            view()
                .test_id(&format!("mcp-row-check-{name}"))
                .role(AccessibilityRole::Checkbox)
                .accessibility_state(toggled(checked))
                .label(name.clone())
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.))
                .flex_shrink_0()
                .child(crate::icons::icon(
                    if checked { "squareCheck" } else { "square" },
                    16.,
                    if checked { Token::Accent } else { Token::FgMuted }.color(mode),
                )),
        );
    }
    row = row
        .child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(36.))
                .flex_shrink_0()
                .when(server.paused, |el| el.opacity(0.5))
                .rounded(px(10.))
                .border_1()
                .border_color(
                    if is_local {
                        Token::BorderSoft
                    } else {
                        Token::AccentSoftEdge
                    }
                    .color(mode),
                )
                .bg(if is_local { Token::Well } else { Token::AccentSoft }.color(mode))
                .child(crate::icons::icon(
                    if is_local { "terminal" } else { "globe" },
                    15.,
                    if is_local {
                        Token::FgMuted
                    } else {
                        Token::AccentFg
                    }
                    .color(mode),
                )),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(3.))
                .child(title)
                .child(
                    view()
                        .line_height(px(14.))
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(mode))
                        .min_w(px(0.))
                        .child(text(endpoint_for_server(server)).truncate().font_family(MONO_FONT)),
                ),
        )
        .child(quick_slots(state, locale, server, quick, cx))
        .child(
            crate::slide_switch::track(&format!("mcp-pause-{name}"), !server.paused, false, mode)
                .accessibility_state(toggled(!server.paused))
                .label(name.clone())
                .tooltip(chrome::tip(ms(
                    locale,
                    if server.paused {
                        "batchEnable"
                    } else {
                        "batchPause"
                    },
                )))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.toggle_server_paused(&pause_name, cx);
                    cx.notify();
                })),
        )
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            if page.state.selection_mode {
                if !page.state.selected_names.remove(&name) {
                    page.state.selected_names.insert(name.clone());
                }
            } else {
                page.state.select_server(Some(name.clone()));
            }
            cx.notify();
        }));
    row.into_element()
}

fn quick_slots(
    state: &McpPageState,
    locale: Locale,
    server: &McpServerRecord,
    quick: &[McpAgentTarget],
    cx: &PageCx,
) -> AnyElement {
    const SLOTS: usize = 4;
    let mode = crate::theme::mode().get();
    let mut agents: Vec<_> = quick.iter().collect();
    for id in &server.agents {
        if !agents.iter().any(|a| &a.id == id)
            && let Some(agent) = state.agents.iter().find(|a| &a.id == id)
        {
            agents.push(agent);
        }
    }
    if agents.len() > SLOTS {
        agents.sort_by_key(|a| !server.agents.contains(&a.id));
    }
    if agents.is_empty() {
        return view()
            .text_size(px(10.))
            .px(px(6.))
            .text_color(Token::FgFaint.color(mode))
            .child(text(ms(locale, "rowAgentsNone")))
            .into_element();
    }
    let mut rail = view()
        .test_id(&format!("mcp-row-agents-{}", server.name))
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .text_size(px(10.))
        .text_color(Token::FgMuted.color(mode));
    for agent in agents.iter().take(SLOTS) {
        let enabled = server.agents.contains(&agent.id);
        let name = server.name.clone();
        let id = agent.id.clone();
        let image = crate::agent_icons::agent_icon_image(&id, mode.is_light(), 16., !enabled);
        let label = ms(locale, "rowAgentToggleTip").replace("{name}", &agent.name);
        let mut slot = view()
            .test_id(&format!("mcp-row-agent-{name}-{id}"))
            .role(AccessibilityRole::Checkbox)
            .accessibility_state(toggled(enabled))
            .label(label.clone())
            .cursor_pointer()
            .tooltip(chrome::tip(label))
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded(px(8.))
            .border_1()
            .border_color(transparent_black());
        if enabled {
            slot = slot
                .border_color(Token::AccentSoftEdge.color(mode))
                .bg(Token::AccentSoft.color(mode))
                .hover(move |s| s.border_color(Token::Accent.color(mode)));
        } else {
            slot = slot.hover(move |s| {
                s.bg(Token::PanelHover.color(mode))
                    .border_color(Token::BorderSoft.color(mode))
            });
        }
        rail = rail.child(
            slot.child(
                view()
                    .test_id(&format!("mcp-row-agent-icon-{name}-{id}"))
                    .flex()
                    .when(!enabled, |el| el.opacity(0.48))
                    .child(image),
            )
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.toggle_server_agent(&name, &id, cx);
                cx.notify();
            })),
        );
    }
    if agents.len() > SLOTS {
        let name = server.name.clone();
        rail = rail.child(
            view()
                .test_id(&format!("mcp-row-overflow-{name}"))
                .role(AccessibilityRole::Button)
                .flex()
                .items_center()
                .h(px(24.))
                .px(px(6.))
                .font_family(MONO_FONT)
                .font_weight(FontWeight::SEMIBOLD)
                .rounded(px(6.))
                .border_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(text(format!("+{}", agents.len() - SLOTS)))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.select_server(Some(name.clone()));
                    cx.notify();
                })),
        );
    }
    rail.into_element()
}
