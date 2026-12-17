//! 商店安装表单。头尾固定，长说明、配置项和智能体在中间滚动。
use super::*;
use crate::pages::mcp::{state_filters::visible_agents, types::McpAgentTarget};

impl McpPage {
    fn install_targets(&self) -> Vec<McpAgentTarget> {
        visible_agents(
            &self.state.agents,
            &self.state.servers,
            self.state.store_installed_only,
        )
    }

    fn select_listed_targets(&mut self, select: bool) {
        let listed = self.install_targets();
        let selected = &mut self.state.store_request.agents;
        if select {
            for agent in listed {
                if !selected.contains(&agent.id) {
                    selected.push(agent.id);
                }
            }
        } else {
            selected.retain(|id| !listed.iter().any(|agent| agent.id == *id));
        }
        self.state.store_error = None;
    }

    fn install_agents(&self, cx: &Context<Self>) -> Div {
        let (m, l) = (self.mode, self.locale);
        let scope = if self.state.store_installed_only {
            msf(
                l,
                "agentScopeAll",
                &[("n", &self.state.agents.len().to_string())],
            )
        } else {
            ms(l, "agentScopeInstalled")
        };
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.editor_label("storeAgentsLabel").flex_1());
        for (id, label, select) in [
            (
                "mcp-store-agents-select-all",
                t(l, "common.selectAll").to_owned(),
                Some(true),
            ),
            (
                "mcp-store-agents-deselect-all",
                t(l, "common.deselectAll").to_owned(),
                Some(false),
            ),
            ("mcp-store-agent-scope", scope, None),
        ] {
            row = row.child(
                div()
                    .id(id)
                    .px(px(8.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .text_size(px(10.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::FgMuted.color(m))
                    .cursor_pointer()
                    .hover(move |s| {
                        s.bg(Token::PanelHover.color(m))
                            .text_color(Token::Fg.color(m))
                    })
                    .child(label)
                    .on_click(cx.listener(move |page, _, _, cx| {
                        if let Some(value) = select {
                            page.select_listed_targets(value);
                        } else {
                            page.state.store_installed_only ^= true;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let mut agents = div().flex().flex_wrap().gap(px(6.));
        for agent in self.install_targets() {
            let id = agent.id;
            let checked = self.state.store_request.agents.contains(&id);
            agents = agents.child(
                div()
                    .id(format!("mcp-store-agent-{id}"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(9.))
                    .h(px(28.))
                    .border_1()
                    .rounded(px(8.))
                    .text_size(px(10.))
                    .cursor_pointer()
                    .border_color(
                        if checked {
                            Token::AccentSoftEdge
                        } else {
                            Token::Border
                        }
                        .color(m),
                    )
                    .bg(if checked {
                        Token::AccentSoft
                    } else {
                        Token::Bg
                    }
                    .color(m))
                    .text_color(if checked { Token::AccentFg } else { Token::Fg }.color(m))
                    .font_weight(if checked {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .when(!checked, |s| {
                        s.hover(move |s| {
                            s.bg(Token::PanelHover.color(m))
                                .border_color(Token::Edge.color(m))
                        })
                    })
                    .children(crate::agent_icons::agent_icon_image(
                        &id,
                        m.is_light(),
                        14.,
                        false,
                    ))
                    .child(agent.name)
                    .on_click(cx.listener(move |page, _, _, cx| {
                        let targets = &mut page.state.store_request.agents;
                        if targets.contains(&id) {
                            targets.retain(|a| a != &id);
                        } else {
                            targets.push(id.clone());
                        }
                        page.state.store_error = None;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_shrink_0()
            .child(row)
            .child(agents)
    }

    pub(in crate::pages::mcp) fn store_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let (l, m) = (self.locale, self.mode);
        let request = &self.state.store_request;
        let item = &request.item;
        let mut body = div()
            .id("mcp-store-install-scroll")
            .flex()
            .flex_col()
            .min_h(px(0.))
            .max_h(px(440.))
            .overflow_y_scroll()
            .p(px(18.))
            .gap(px(12.))
            .when(!item.description.is_empty(), |body| {
                body.child(
                    div()
                        .flex_shrink_0()
                        .p(px(10.))
                        .bg(Token::Well.color(m))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::BorderSoft.color(m))
                        .text_size(px(11.))
                        .line_height(px(18.))
                        .text_color(Token::FgMuted.color(m))
                        .child(item.description.clone()),
                )
            })
            .child(self.editor_input(
                "mcp-store-install-name",
                "storeNameLabel",
                field(
                    cx,
                    "install-name",
                    request.name.as_deref().unwrap_or_default(),
                    item.name.clone(),
                    |page, v, _| {
                        page.state.store_request.name = Some(v);
                        page.state.store_error = None;
                    },
                ),
                cx,
            ));
        for spec in &item.inputs {
            let key = spec.key.clone();
            let label = if spec.label.is_empty() {
                spec.key.clone()
            } else {
                spec.label.clone()
            };
            let input = field(
                cx,
                format!("store-{key}"),
                request
                    .values
                    .get(&key)
                    .map(String::as_str)
                    .unwrap_or_default(),
                spec.placeholder.clone(),
                move |page, v, _| {
                    page.state.store_request.values.insert(key.clone(), v);
                    page.state.store_error = None;
                },
            )
            .compact_code();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(5.))
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .text_color(Token::FgMuted.color(m))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label)
                            .when(spec.required, |row| {
                                row.child(
                                    div()
                                        .id(format!("mcp-store-required-{}", spec.key))
                                        .rounded(px(5.))
                                        .bg(Token::AccentSoft.color(m))
                                        .text_color(Token::AccentFg.color(m))
                                        .px(px(6.))
                                        .py(px(1.))
                                        .child(ms(l, "storeInstallRequiredTag"))
                                        .test_support(),
                                )
                            }),
                    )
                    .when(!spec.description.is_empty(), |s| {
                        s.child(spec.description.clone())
                    })
                    .child(self.form_row(
                        format!("mcp-store-input-{}", spec.key),
                        if spec.secret { input.secret() } else { input },
                    )),
            );
        }
        div()
            .flex()
            .flex_col()
            .min_h(px(0.))
            .child(self.modal_header(
                format!("{}: {}", ms(l, "storeInstallModalTitle"), item.title),
                "mcp-store-install-close",
                cx,
            ))
            .child(body.child(self.install_agents(cx)).test_support())
            .when_some(self.state.store_error.clone(), |s, error| {
                s.child(
                    div()
                        .id("mcp-store-install-error")
                        .mx(px(18.))
                        .mb(px(10.))
                        .flex_shrink_0()
                        .bg(Token::DangerBg.color(m))
                        .rounded(px(8.))
                        .p(px(8.))
                        .text_size(px(11.))
                        .text_color(Token::Danger.color(m))
                        .child(error)
                        .test_support(),
                )
            })
            .child(self.form_footer(
                "mcp-store-install-cancel",
                "mcp-store-install-confirm",
                "storeInstall",
                cx,
                Self::confirm_install,
            ))
            .into_any_element()
    }
}
