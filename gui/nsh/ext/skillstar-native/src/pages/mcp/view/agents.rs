//! 详情抽屉的智能体区：标题、全部开 / 关、检索（未装时）、智能体瓷砖和范围切换。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    types::{McpServerRecord, McpTransport},
    view::{McpPage, PageCx, toggled},
};
use crate::{chrome, theme::{MONO_FONT, Token}};

pub(super) fn agent_section(page: &McpPage, server: &McpServerRecord, cx: &PageCx) -> AnyElement {
    let filtered = page.state.matching_agents();
    let mode = crate::theme::mode().get();
    let m = mode;
    let server_name = server.name.clone();
    let mut section = view()
        .test_id("mcp-agent-section")
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(22.))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(text(ms(page.locale, "agentBlockTitle"))),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .border_1()
                        .border_color(Token::BorderSoft.color(m))
                        .px(px(6.))
                        .rounded(px(6.))
                        .line_height(px(18.))
                        .bg(Token::Well.color(m))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_family(MONO_FONT)
                        .child(text(server.agents.len().to_string())),
                )
                .child(view().flex_1())
                .child(
                    view()
                        .test_id("mcp-agent-all-on")
                        .role(AccessibilityRole::Button)
                        .label(ms(page.locale, "agentAllOn"))
                        .font_weight(FontWeight::MEDIUM)
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .px(px(6.))
                        .cursor_pointer()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(ms(page.locale, "agentAllOn")))
                        .on_press(cx.listener({
                            let server_name = server_name.clone();
                            move |page, cx, _event: &PressEvent| {
                                page.set_all_agents(&server_name, true, cx);
                                cx.notify();
                            }
                        })),
                )
                .child(
                    view()
                        .test_id("mcp-agent-all-off")
                        .role(AccessibilityRole::Button)
                        .label(ms(page.locale, "agentAllOff"))
                        .font_weight(FontWeight::MEDIUM)
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .px(px(6.))
                        .cursor_pointer()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(ms(page.locale, "agentAllOff")))
                        .on_press(cx.listener({
                            let server_name = server_name.clone();
                            move |page, cx, _event: &PressEvent| {
                                page.set_all_agents(&server_name, false, cx);
                                cx.notify();
                            }
                        })),
                ),
        );
    if !page.state.agent_scope_installed {
        section = section.child(
            view()
                .test_id("mcp-agent-search")
                .gap(px(4.))
                .flex()
                .items_center()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Well.color(mode))
                .text_size(px(10.))
                .text_color(if page.state.agent_query.is_empty() {
                    Token::FgMuted.color(mode)
                } else {
                    Token::Fg.color(mode)
                })
                .child(crate::icons::icon("search", 12., Token::FgMuted.color(m)))
                .child(
                    chrome::field::field(
                        cx,
                        "mcp-agent-editor",
                        &page.state.agent_query,
                        ms(page.locale, "agentSearch"),
                        |page, text, _cx| page.state.agent_query = text,
                    )
                    .code_size(10.),
                ),
        );
    }
    if filtered.is_empty() {
        section = section.child(
            view()
                .text_size(px(10.))
                .text_color(Token::FgMuted.color(mode))
                .line_height(px(13.))
                .py(px(4.))
                .child(text(ms(page.locale, "agentNoMatch"))),
        );
    } else {
        let mut tiles = view().flex().flex_wrap().gap(px(6.));
        for agent in filtered {
            let is_enabled = server.agents.contains(&agent.id);
            let agent_id = agent.id.clone();
            let conflict = match server.transport {
                McpTransport::Sse => agent.no_remote || agent.no_sse,
                McpTransport::Http => agent.no_remote,
                McpTransport::Stdio => false,
            };
            let label = if agent.installed {
                agent.name.clone()
            } else {
                format!("{} · {}", agent.name, ms(page.locale, "agentAbsentTag"))
            };
            let mut tip = if conflict {
                ms(page.locale, "detailAgentConflict")
            } else {
                label.clone()
            };
            if let Some(notes) = agent.notes.clone().filter(|s| !s.is_empty()) {
                tip.push_str(" · ");
                tip.push_str(&notes);
            }
            let mut tile = view()
                .test_id(&format!("mcp-agent-tile-{}", agent.id))
                .role(AccessibilityRole::Checkbox)
                .accessibility_state(toggled(is_enabled))
                .label(label)
                .flex()
                .items_center()
                .w(px(135.))
                .h(px(34.))
                .gap(px(6.))
                .cursor_pointer()
                .px(px(8.))
                .rounded(px(8.))
                .border_1()
                .flex_shrink_0()
                .border_color(
                    if is_enabled {
                        Token::AccentSoftEdge
                    } else {
                        Token::BorderSoft
                    }
                    .color(m),
                )
                .bg(if is_enabled { Token::AccentSoft } else { Token::Well }.color(m))
                .child(
                    view()
                        .size(px(15.))
                        .flex_shrink_0()
                        .when(!is_enabled, |s| s.opacity(0.42))
                        .child(crate::agent_icons::agent_icon_image(
                            &agent.id,
                            m.is_light(),
                            15.,
                            !is_enabled,
                        )),
                );
            // Kit 两行截断；nsh 没有行数钳制，用两行的高度硬裁。
            let mut name_text = view()
                .flex_1()
                .min_w(px(0.))
                .line_height(px(12.))
                .max_h(px(24.))
                .overflow_hidden()
                .text_size(px(10.))
                .text_color(if is_enabled { Token::Fg } else { Token::FgMuted }.color(m))
                .child(text(agent.name.clone()));
            if is_enabled {
                name_text = name_text.font_weight(FontWeight::SEMIBOLD);
            }
            tile = tile.child(name_text);
            if conflict {
                tile = tile.child(
                    view()
                        .test_id(&format!("mcp-agent-conflict-{}", agent.id))
                        .size(px(6.))
                        .rounded_full()
                        .bg(Token::Warn.color(m)),
                );
            }
            if is_enabled {
                tile = tile.child(crate::icons::icon("check", 12., Token::AccentFg.color(m)));
            }
            if is_enabled {
                tile = tile.hover(move |s| s.border_color(Token::Accent.color(m)));
            } else {
                tile = tile.hover(move |s| {
                    s.bg(Token::PanelHover.color(m))
                        .border_color(Token::Edge.color(m))
                });
            }
            tiles = tiles.child(
                tile.tooltip(chrome::tip(tip))
                    .on_press(cx.listener({
                        let server_name = server_name.clone();
                        move |page, cx, _event: &PressEvent| {
                            page.toggle_server_agent(&server_name, &agent_id, cx);
                            cx.notify();
                        }
                    })),
            );
        }
        section = section.child(tiles);
    }
    section = section.child(
        view()
            .flex()
            .justify_center()
            .pt(px(6.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .child(
                view()
                    .test_id(if page.state.agent_scope_installed {
                        "mcp-agent-scope-all"
                    } else {
                        "mcp-agent-scope-installed"
                    })
                    .role(AccessibilityRole::Button)
                    .label(ms(
                        page.locale,
                        if page.state.agent_scope_installed {
                            "agentShowAll"
                        } else {
                            "agentShowInstalled"
                        },
                    ))
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(mode))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .child(text(if page.state.agent_scope_installed {
                        ms(page.locale, "agentShowAll")
                            .replace("{n}", &page.state.agents.len().to_string())
                    } else {
                        ms(page.locale, "agentShowInstalled").to_string()
                    }))
                    .child(crate::icons::icon(
                        if page.state.agent_scope_installed {
                            "chevronDown"
                        } else {
                            "chevronUp"
                        },
                        12.,
                        Token::FgMuted.color(m),
                    ))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.state.agent_scope_installed = !page.state.agent_scope_installed;
                        page.state.agent_query.clear();
                        cx.notify();
                    })),
            ),
    );
    section.into_element()
}
