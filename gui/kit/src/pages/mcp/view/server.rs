use super::*;
use crate::pages::mcp::{
    actions,
    detail_helpers::{endpoint_for_server, route_on},
    types::McpTransport,
};

impl McpPage {
    pub(super) fn server_row(
        &self,
        server: &McpServerRecord,
        quick: &[McpAgentTarget],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.mode;
        let name = server.name.clone();
        let pause_name = name.clone();
        let selecting = self.state.selection_mode;
        let checked = self.state.selected_names.contains(&name);
        let selected = self.state.selected.as_ref() == Some(&name);
        let mono = gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone();
        let is_local = server.transport == McpTransport::Stdio;
        let mut title = div().flex().items_center().gap(px(6.)).min_w(px(0.)).child(
            div()
                .truncate()
                .font_family(mono.clone())
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(
                    if server.paused {
                        Token::FgMuted
                    } else {
                        Token::Fg
                    }
                    .color(mode),
                )
                .child(name.clone()),
        );
        if route_on(server) {
            title = title.child(
                div()
                    .id(format!("mcp-route-badge-{name}"))
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .tooltip(crate::chrome::tip(ms(self.locale, "callsRouteBadgeTip")))
                    .rounded(px(6.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(6.))
                    .border_1()
                    .border_color(Token::AccentSoftEdge.color(mode))
                    .child(crate::icons::icon(
                        "server",
                        10.,
                        Token::AccentFg.color(mode),
                    ))
                    .bg(Token::AccentSoft.color(mode))
                    .text_size(px(10.))
                    .text_color(Token::AccentFg.color(mode))
                    .child(ms(self.locale, "callsRouteBadge"))
                    .test_support(),
            );
        }
        let badge = self.probe_badge(&name, false);
        let has_probe = badge.is_some();
        if let Some(badge) = badge {
            let status_name = name.clone();
            title = title.child(
                badge
                    .role(Role::Button)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        cx.stop_propagation();
                        page.state.select_server(Some(status_name.clone()));
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if server.paused {
            title = title.child(
                div()
                    .id(if has_probe {
                        format!("mcp-paused-{name}")
                    } else {
                        format!("mcp-status-{name}")
                    })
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
                    .child(ms(self.locale, "pausedLabel"))
                    .test_support(),
            );
        }
        div()
            .id(format!("mcp-card-{name}"))
            .role(Role::Button)
            .aria_label(name.clone())
            .aria_selected(selected)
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
            .bg(if selected {
                Token::CardActive
            } else {
                Token::Card
            }
            .color(mode))
            .hover(move |s| {
                s.bg(if selected {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(mode))
            })
            .when(selecting, |row| {
                row.child(
                    div()
                        .id(format!("mcp-row-check-{name}"))
                        .role(Role::CheckBox)
                        .aria_label(name.clone())
                        .aria_toggled(checked.into())
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .flex_shrink_0()
                        .child(crate::icons::icon(
                            if checked { "squareCheck" } else { "square" },
                            16.,
                            if checked {
                                Token::Accent
                            } else {
                                Token::FgMuted
                            }
                            .color(mode),
                        ))
                        .test_support(),
                )
            })
            .child(
                div()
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
                    .bg(if is_local {
                        Token::Well
                    } else {
                        Token::AccentSoft
                    }
                    .color(mode))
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
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(3.))
                    .child(title)
                    .child(
                        div()
                            .truncate()
                            .font_family(mono)
                            .line_height(px(14.))
                            .text_size(px(11.))
                            .text_color(Token::FgMuted.color(mode))
                            .child(endpoint_for_server(server)),
                    ),
            )
            .child(self.quick_slots(server, quick, cx))
            .child(
                crate::slide_switch::track(
                    format!("mcp-pause-{name}").into(),
                    !server.paused,
                    false,
                    mode,
                )
                .role(Role::Switch)
                .aria_toggled((!server.paused).into())
                .aria_label(name.clone())
                .tooltip(crate::chrome::tip(ms(
                    self.locale,
                    if server.paused {
                        "batchEnable"
                    } else {
                        "batchPause"
                    },
                )))
                .on_click(cx.listener(move |page, _, _, cx| {
                    cx.stop_propagation();
                    actions::toggle_server_paused(page, &pause_name);
                    cx.notify();
                }))
                .test_support(),
            )
            .on_click(cx.listener(move |page, _, _, cx| {
                if page.state.selection_mode {
                    if !page.state.selected_names.remove(&name) {
                        page.state.selected_names.insert(name.clone());
                    }
                } else {
                    page.state.select_server(Some(name.clone()));
                }
                cx.notify();
            }))
            .test_support()
            .into_any_element()
    }

    fn quick_slots(
        &self,
        server: &McpServerRecord,
        quick: &[McpAgentTarget],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const SLOTS: usize = 4;
        let mut agents: Vec<_> = quick.iter().collect();
        for id in &server.agents {
            if !agents.iter().any(|a| &a.id == id)
                && let Some(agent) = self.state.agents.iter().find(|a| &a.id == id)
            {
                agents.push(agent);
            }
        }
        if agents.len() > SLOTS {
            agents.sort_by_key(|a| !server.agents.contains(&a.id));
        }
        let mode = self.mode;
        if agents.is_empty() {
            return div()
                .text_size(px(10.))
                .px(px(6.))
                .text_color(Token::FgFaint.color(mode))
                .child(ms(self.locale, "rowAgentsNone"))
                .into_any_element();
        }
        let mut rail = div()
            .id(format!("mcp-row-agents-{}", server.name))
            .flex()
            .items_center()
            .gap(px(4.))
            .flex_shrink_0()
            .text_size(px(10.))
            .text_color(Token::FgMuted.color(self.mode));
        for agent in agents.iter().take(SLOTS) {
            let enabled = server.agents.contains(&agent.id);
            let name = server.name.clone();
            let id = agent.id.clone();
            let image =
                crate::agent_icons::agent_icon_image(&id, self.mode.is_light(), 16., !enabled)
                    .unwrap_or_else(|| {
                        div()
                            .child(agent.name.chars().take(1).collect::<String>())
                            .into_any_element()
                    });
            let label = ms(self.locale, "rowAgentToggleTip").replace("{name}", &agent.name);
            rail = rail.child(
                div()
                    .id(format!("mcp-row-agent-{name}-{id}"))
                    .role(Role::CheckBox)
                    .aria_label(label.clone())
                    .aria_toggled(enabled.into())
                    .cursor_pointer()
                    .tooltip(crate::chrome::tip(label))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(transparent_black())
                    .when(enabled, |el| {
                        el.border_color(Token::AccentSoftEdge.color(mode))
                            .bg(Token::AccentSoft.color(mode))
                            .hover(move |s| s.border_color(Token::Accent.color(mode)))
                    })
                    .when(!enabled, |el| {
                        el.hover(move |s| {
                            s.bg(Token::PanelHover.color(mode))
                                .border_color(Token::BorderSoft.color(mode))
                        })
                    })
                    .child(
                        div()
                            .id(format!("mcp-row-agent-icon-{name}-{id}"))
                            .flex()
                            .when(!enabled, |el| el.opacity(0.48))
                            .child(image)
                            .test_support(),
                    )
                    .on_click(cx.listener(move |page, _, _, cx| {
                        cx.stop_propagation();
                        actions::toggle_server_agent(page, &name, &id);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if agents.len() > SLOTS {
            let name = server.name.clone();
            rail = rail.child(
                div()
                    .id(format!("mcp-row-overflow-{name}"))
                    .role(Role::Button)
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .px(px(6.))
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .font_weight(FontWeight::SEMIBOLD)
                    .rounded(px(6.))
                    .border_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .bg(Token::Well.color(mode))
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .child(format!("+{}", agents.len() - SLOTS))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        cx.stop_propagation();
                        page.state.select_server(Some(name.clone()));
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        rail.test_support().into_any_element()
    }
}
