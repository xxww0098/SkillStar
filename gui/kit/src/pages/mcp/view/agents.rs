use super::*;

impl McpPage {
    pub(super) fn agent_section(
        &self,
        server: &McpServerRecord,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filtered = self.state.matching_agents();
        let m = self.mode;
        let server_name = server.name.clone();
        let mut section = div()
            .id("mcp-agent-section")
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(22.))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "agentBlockTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .border_1()
                            .border_color(Token::BorderSoft.color(m))
                            .px(px(6.))
                            .rounded(px(6.))
                            .line_height(px(18.))
                            .bg(Token::Well.color(m))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_family(component::Theme::global(cx).mono_font_family.clone())
                            .child(server.agents.len().to_string()),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("mcp-agent-all-on")
                            .role(Role::Button)
                            .font_weight(FontWeight::MEDIUM)
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .hover(move |s| s.bg(Token::PanelHover.color(m)))
                            .px(px(6.))
                            .cursor_pointer()
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(ms(self.locale, "agentAllOn"))
                            .on_click(cx.listener({
                                let server_name = server_name.clone();
                                move |this, _, _, cx| {
                                    crate::pages::mcp::actions::set_all_agents(
                                        this,
                                        &server_name,
                                        true,
                                    );
                                    cx.notify();
                                }
                            }))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("mcp-agent-all-off")
                            .role(Role::Button)
                            .font_weight(FontWeight::MEDIUM)
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .hover(move |s| s.bg(Token::PanelHover.color(m)))
                            .px(px(6.))
                            .cursor_pointer()
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(ms(self.locale, "agentAllOff"))
                            .on_click(cx.listener({
                                let server_name = server_name.clone();
                                move |this, _, _, cx| {
                                    crate::pages::mcp::actions::set_all_agents(
                                        this,
                                        &server_name,
                                        false,
                                    );
                                    cx.notify();
                                }
                            }))
                            .test_support(),
                    ),
            );
        if !self.state.agent_scope_installed {
            section = section.child(
                div()
                    .id("mcp-agent-search")
                    .gap(px(4.))
                    .flex()
                    .items_center()
                    .h(px(30.0))
                    .px(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::Border.color(self.mode))
                    .bg(Token::Well.color(self.mode))
                    .text_size(px(10.0))
                    .text_color(if self.state.agent_query.is_empty() {
                        Token::FgMuted.color(self.mode)
                    } else {
                        Token::Fg.color(self.mode)
                    })
                    .child(crate::icons::icon("search", 12., Token::FgMuted.color(m)))
                    .child(
                        crate::chrome::field::field(
                            cx,
                            "mcp-agent-editor",
                            &self.state.agent_query,
                            ms(self.locale, "agentSearch"),
                            |page, text, _| page.state.agent_query = text,
                        )
                        .code_size(10.),
                    )
                    .test_support(),
            );
        }
        if filtered.is_empty() {
            section = section.child(
                div()
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .line_height(px(13.))
                    .py(px(4.))
                    .child(ms(self.locale, "agentNoMatch")),
            );
        } else {
            let mut tiles = div().flex().flex_wrap().gap(px(6.0));
            for agent in filtered {
                let is_enabled = server.agents.contains(&agent.id);
                let agent_id = agent.id.clone();
                let conflict = match server.transport {
                    super::super::types::McpTransport::Sse => agent.no_remote || agent.no_sse,
                    super::super::types::McpTransport::Http => agent.no_remote,
                    super::super::types::McpTransport::Stdio => false,
                };
                let label = if agent.installed {
                    agent.name.clone()
                } else {
                    format!("{} · {}", agent.name, ms(self.locale, "agentAbsentTag"))
                };
                let mut tip = if conflict {
                    ms(self.locale, "detailAgentConflict")
                } else {
                    label.clone()
                };
                if let Some(notes) = agent.notes.filter(|s| !s.is_empty()) {
                    tip.push_str(" · ");
                    tip.push_str(&notes);
                }
                tiles = tiles.child(
                    div()
                        .id(format!("mcp-agent-tile-{}", agent.id))
                        .role(Role::CheckBox)
                        .aria_toggled(is_enabled.into())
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
                        .bg(if is_enabled {
                            Token::AccentSoft
                        } else {
                            Token::Well
                        }
                        .color(m))
                        .aria_label(label)
                        .hover(move |s| {
                            if is_enabled {
                                s.border_color(Token::Accent.color(m))
                            } else {
                                s.bg(Token::PanelHover.color(m))
                                    .border_color(Token::Edge.color(m))
                            }
                        })
                        .tooltip(crate::chrome::tip(tip))
                        .child(
                            div()
                                .size(px(15.))
                                .flex_shrink_0()
                                .when(!is_enabled, |s| s.opacity(0.42))
                                .children(crate::agent_icons::agent_icon_image(
                                    &agent.id,
                                    m.is_light(),
                                    15.,
                                    !is_enabled,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .line_clamp(2)
                                .line_height(px(12.))
                                .text_size(px(10.))
                                .text_color(
                                    if is_enabled {
                                        Token::Fg
                                    } else {
                                        Token::FgMuted
                                    }
                                    .color(m),
                                )
                                .when(is_enabled, |s| s.font_weight(FontWeight::SEMIBOLD))
                                .child(agent.name),
                        )
                        .when(conflict, |tile| {
                            tile.child(
                                div()
                                    .id(format!("mcp-agent-conflict-{}", agent.id))
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(Token::Warn.color(m))
                                    .test_support(),
                            )
                        })
                        .when(is_enabled, |tile| {
                            tile.child(crate::icons::icon("check", 12., Token::AccentFg.color(m)))
                        })
                        .on_click(cx.listener({
                            let server_name = server_name.clone();

                            move |this, _, _, cx| {
                                crate::pages::mcp::actions::toggle_server_agent(
                                    this,
                                    &server_name,
                                    &agent_id,
                                );
                                cx.notify();
                            }
                        }))
                        .test_support(),
                );
            }
            section = section.child(tiles);
        }
        section = section.child(
            div()
                .flex()
                .justify_center()
                .pt(px(6.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(m))
                .child(
                    div()
                        .id(if self.state.agent_scope_installed {
                            "mcp-agent-scope-all"
                        } else {
                            "mcp-agent-scope-installed"
                        })
                        .role(Role::Button)
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(10.0))
                        .text_color(Token::FgMuted.color(self.mode))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.))
                        .px(px(8.))
                        .h(px(24.))
                        .rounded(px(6.))
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .child(if self.state.agent_scope_installed {
                            ms(self.locale, "agentShowAll")
                                .replace("{n}", &self.state.agents.len().to_string())
                        } else {
                            ms(self.locale, "agentShowInstalled").to_string()
                        })
                        .child(crate::icons::icon(
                            if self.state.agent_scope_installed {
                                "chevronDown"
                            } else {
                                "chevronUp"
                            },
                            12.,
                            Token::FgMuted.color(m),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.agent_scope_installed = !this.state.agent_scope_installed;
                            this.state.agent_query.clear();
                            cx.notify();
                        }))
                        .test_support(),
                ),
        );
        section.test_support().into_any_element()
    }
}
