use super::*;

impl McpPage {
    pub(super) fn calls_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.mode;
        let disabled = self.state.calls.router_busy || self.state.calls.router_status.is_none();
        let status = self.state.calls.router_status.clone();
        let enabled = status.as_ref().is_some_and(|status| status.enabled);
        let running = status.as_ref().is_some_and(|status| status.running);
        let pill_label = match &status {
            None => "—".to_string(),
            Some(status) if !status.enabled => ms(self.locale, "callsRouterOff").to_string(),
            Some(status) if status.running => ms(self.locale, "callsRouterOn").to_string(),
            Some(_) => ms(self.locale, "callsRouterDown").to_string(),
        };
        let url = status
            .as_ref()
            .map(|status| status.url.clone())
            .unwrap_or_default();
        let port = status
            .as_ref()
            .map(|status| status.port.to_string())
            .unwrap_or_default();
        let (pill_bg, pill_border, pill_ink) = if enabled && running {
            (
                Token::OkBg.color(self.mode),
                Token::OkBorder.color(self.mode),
                Token::Ok.color(self.mode),
            )
        } else if enabled {
            (
                Token::WarnBg.color(self.mode),
                Token::WarnBorder.color(self.mode),
                Token::Warn.color(self.mode),
            )
        } else {
            (
                Token::Well.color(self.mode),
                Token::BorderSoft.color(self.mode),
                Token::FgMuted.color(self.mode),
            )
        };
        let icon_bg = if enabled {
            Token::AccentSoft.color(self.mode)
        } else {
            Token::Well.color(self.mode)
        };
        let icon_border = if enabled {
            Token::AccentSoftEdge.color(self.mode)
        } else {
            Token::BorderSoft.color(self.mode)
        };
        let icon_color = if enabled {
            Token::AccentFg.color(self.mode)
        } else {
            Token::FgMuted.color(self.mode)
        };
        let copied = self.state.calls_copied;
        let ink = if copied { Token::Ok } else { Token::FgMuted }.color(self.mode);
        let port_ink = if self.state.calls_port_open {
            Token::AccentFg
        } else {
            Token::FgMuted
        }
        .color(self.mode);
        let mono = gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone();
        let mut bar = div()
            .id("mcp-calls-status")
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(30.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(icon_border)
                            .bg(icon_bg)
                            .child(crate::icons::icon("server", 14.0, icon_color)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "callsRouterTitle")),
                    )
                    .child(
                        div()
                            .id("mcp-calls-state")
                            .role(Role::Status)
                            .aria_label(pill_label.clone())
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .h(px(22.0))
                            .px(px(8.0))
                            .rounded(px(999.0))
                            .border_1()
                            .border_color(pill_border)
                            .bg(pill_bg)
                            .child(div().size(px(6.0)).rounded(px(3.0)).bg(pill_ink))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(pill_ink)
                                    .child(pill_label),
                            )
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("mcp-calls-copy")
                            .role(Role::Button)
                            .aria_label(ms(self.locale, "callsCopyUrl"))
                            .min_w(px(0.))
                            .when(!copied, |el| {
                                el.hover(move |s| {
                                    s.bg(Token::PanelHover.color(mode))
                                        .border_color(Token::Edge.color(mode))
                                })
                            })
                            .cursor_pointer()
                            .tooltip(crate::chrome::tip(ms(self.locale, "callsCopyUrl")))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(
                                if copied {
                                    Token::OkBorder
                                } else {
                                    Token::BorderSoft
                                }
                                .color(self.mode),
                            )
                            .bg(if copied { Token::OkBg } else { Token::Well }.color(self.mode))
                            .child(
                                div()
                                    .id("mcp-calls-url")
                                    .min_w(px(0.))
                                    .truncate()
                                    .aria_label(url.clone())
                                    .text_size(px(10.0))
                                    .text_color(ink)
                                    .font_family(mono.clone())
                                    .child(url)
                                    .test_support(),
                            )
                            .child(crate::icons::icon(
                                if copied { "check" } else { "copy" },
                                11.0,
                                ink,
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::copy_calls_url(this, cx);
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("mcp-calls-port-toggle")
                            .role(Role::Button)
                            .aria_expanded(self.state.calls_port_open)
                            .flex_shrink_0()
                            .when(!self.state.calls_port_open, |el| {
                                el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
                            })
                            .cursor_pointer()
                            .text_color(port_ink)
                            .font_family(mono.clone())
                            .text_size(px(10.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .h(px(26.0))
                            .px(px(9.0))
                            .rounded(px(7.0))
                            .border_1()
                            .border_color(if self.state.calls_port_open {
                                Token::AccentSoftEdge.color(self.mode)
                            } else {
                                Token::Border.color(self.mode)
                            })
                            .bg(if self.state.calls_port_open {
                                Token::AccentSoft.color(self.mode)
                            } else {
                                Token::Well.color(self.mode)
                            })
                            .child(crate::icons::icon("sliders", 12., port_ink))
                            .child(format!("{} {port}", ms(self.locale, "callsRouterPort")))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.calls_port_open = !this.state.calls_port_open;
                                if this.state.calls_port_open
                                    && let Some(status) = &this.state.calls.router_status
                                {
                                    this.state.calls_port_text = status.port.to_string();
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        crate::slide_switch::track(
                            "mcp-calls-toggle".into(),
                            enabled,
                            false,
                            self.mode,
                        )
                        .role(Role::Switch)
                        .aria_label(ms(self.locale, "callsRouterTitle"))
                        .aria_selected(enabled)
                        .opacity(crate::slide_switch::slide_opacity(disabled))
                        .when(disabled, |s| s.cursor_default())
                        .when(!disabled, |s| {
                            s.on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::toggle_router_enabled(this, cx);
                                cx.notify();
                            }))
                        })
                        .test_support(),
                    ),
            );
        if self.state.calls_port_open {
            bar = bar.child(
                div()
                    .id("mcp-calls-port-row")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .pt(px(10.0))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(self.mode))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(ms(self.locale, "callsRouterPort")),
                    )
                    .child(
                        div()
                            .id("mcp-calls-port")
                            .w(px(80.0))
                            .px(px(8.0))
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .font_family(mono)
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(Token::Border.color(self.mode))
                            .bg(Token::Well.color(self.mode))
                            .text_size(px(11.0))
                            .child(
                                crate::chrome::field::field(
                                    cx,
                                    "router-port",
                                    &self.state.calls_port_text,
                                    port.clone(),
                                    |page, text, _| {
                                        page.state.calls_port_text =
                                            text.chars().filter(char::is_ascii_digit).collect()
                                    },
                                )
                                .compact_code()
                                .disabled(disabled)
                                .on_submit(cx, crate::pages::mcp::actions::apply_router_port),
                            )
                            .test_support(),
                    )
                    .child(
                        div()
                            .id("mcp-calls-port-apply")
                            .role(Role::Button)
                            .aria_label(ms(self.locale, "callsRouterPortApply"))
                            .font_weight(FontWeight::SEMIBOLD)
                            .border_1()
                            .border_color(Token::Accent.color(mode))
                            .when(disabled, |s| s.opacity(0.5))
                            .when(!disabled, |s| {
                                s.cursor_pointer()
                                    .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(7.0))
                            .bg(Token::Accent.color(self.mode))
                            .text_size(px(10.0))
                            .text_color(Token::OnAccent.color(self.mode))
                            .child(ms(self.locale, "callsRouterPortApply"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::apply_router_port(this, cx);
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(Token::FgFaint.color(self.mode))
                            .flex_1()
                            .min_w(px(0.))
                            .child(ms(self.locale, "callsRouterPortHint")),
                    ),
            );
        }
        if enabled && !running {
            bar = bar.child(
                div()
                    .id("mcp-calls-down-hint")
                    .text_size(px(10.0))
                    .line_height(px(13.))
                    .text_color(Token::Warn.color(self.mode))
                    .child(ms(self.locale, "callsRouterDownHint"))
                    .test_support(),
            );
        }
        bar.test_support().into_any_element()
    }
}
