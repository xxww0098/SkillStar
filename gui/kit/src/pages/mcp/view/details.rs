use super::*;
use crate::chrome::detail;
use crate::pages::mcp::{actions, types::McpTransport};

impl McpPage {
    pub(super) fn detail_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(name) = self.state.selected.as_deref() else {
            return div().into_any_element();
        };
        let Some(server) = self.state.servers.iter().find(|s| s.name == name).cloned() else {
            return div().into_any_element();
        };
        let m = self.mode;
        let section = || {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Well.color(m))
        };
        let router_off = crate::pages::mcp::detail_helpers::route_on(&server)
            && self
                .state
                .calls
                .router_status
                .as_ref()
                .is_some_and(|s| !s.enabled);
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(12.))
            .when(server.paused, |body| {
                body.child(crate::chrome::warning_alert(
                    m,
                    "mcp-detail-paused",
                    &ms(self.locale, "detailPausedNotice"),
                ))
            })
            .child(section().child(self.agent_section(&server, cx)))
            .child(section().child(self.tool_section(&server, cx)))
            .child(
                section()
                    .child(self.endpoint_section(&server, cx))
                    .when(router_off, |el| {
                        let busy = self.state.calls.router_busy;
                        el.child(
                            div()
                                .id("mcp-detail-router-off")
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .p(px(8.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(Token::WarnBorder.color(m))
                                .bg(Token::WarnBg.color(m))
                                .text_size(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .line_height(px(15.))
                                        .text_color(Token::Warn.color(m))
                                        .child(ms(self.locale, "callsRouteRouterOff")),
                                )
                                .child(
                                    div()
                                        .id("mcp-detail-route-enable-router")
                                        .role(Role::Button)
                                        .flex()
                                        .flex_shrink_0()
                                        .items_center()
                                        .justify_center()
                                        .h(px(24.))
                                        .px(px(8.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(Token::Accent.color(m))
                                        .bg(Token::Accent.color(m))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Token::OnAccent.color(m))
                                        .child(ms(self.locale, "enableRouterNowBtn"))
                                        .when(busy, |s| s.opacity(0.5))
                                        .when(!busy, |s| {
                                            s.cursor_pointer()
                                                .hover(move |s| s.bg(Token::AccentHover.color(m)))
                                                .on_click(cx.listener(|page, _, _, cx| {
                                                    actions::enable_router(page, cx);
                                                    cx.notify();
                                                }))
                                        })
                                        .test_support(),
                                )
                                .test_support(),
                        )
                    }),
            );
        detail::sheet(m)
            .id("mcp-detail-drawer")
            .child(self.detail_header(&server, cx))
            .child(
                detail::scroll("mcp-detail-scroll")
                    .child(body)
                    .test_support(),
            )
            .child(self.detail_footer(&server, cx))
            .test_support()
            .into_any_element()
    }

    fn detail_header(&self, server: &McpServerRecord, cx: &Context<Self>) -> Div {
        let m = self.mode;
        let local = server.transport == McpTransport::Stdio;
        let name = server.name.clone();
        let tip = ms(
            self.locale,
            if server.paused {
                "pausedLabel"
            } else {
                "activeLabel"
            },
        );
        let close = crate::i18n::t(self.locale, "common.close");
        detail::header(m)
            .gap(px(crate::toolbar::DETAIL_BAR_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .border_1()
                    .border_color(
                        if local {
                            Token::BorderSoft
                        } else {
                            Token::AccentSoftEdge
                        }
                        .color(m),
                    )
                    .rounded(px(8.))
                    .bg(if local {
                        Token::Well
                    } else {
                        Token::AccentSoft
                    }
                    .color(m))
                    .child(crate::icons::icon(
                        if local { "terminal" } else { "globe" },
                        14.,
                        if local {
                            Token::FgMuted
                        } else {
                            Token::AccentFg
                        }
                        .color(m),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(14.))
                            .child(server.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(10.))
                            .line_height(px(12.))
                            .text_color(Token::FgMuted.color(m))
                            .child(header_subtitle(self.locale, server)),
                    ),
            )
            .child(
                crate::slide_switch::track(
                    "mcp-detail-pause-toggle".into(),
                    !server.paused,
                    false,
                    m,
                )
                .role(Role::Switch)
                .aria_label(name.clone())
                .aria_toggled((!server.paused).into())
                .tooltip(crate::chrome::tip(tip))
                .on_click(cx.listener(move |page, _, _, cx| {
                    actions::toggle_server_paused(page, &name);
                    cx.notify();
                }))
                .test_support(),
            )
            .child(
                detail::close(m, "mcp-detail-close")
                    .size(px(crate::toolbar::DETAIL_BAR_CLOSE))
                    .role(Role::Button)
                    .aria_label(close)
                    .tooltip(crate::chrome::tip(close))
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.state.select_server(None);
                        cx.notify();
                    }))
                    .test_support(),
            )
    }

    fn detail_footer(&self, server: &McpServerRecord, cx: &Context<Self>) -> Div {
        let m = self.mode;
        let name = server.name.clone();
        detail::footer(m)
            .flex_row()
            .items_center()
            .px(px(12.))
            .py(px(10.))
            .child(
                detail::action(
                    m,
                    "mcp-detail-edit".into(),
                    "pencil",
                    detail::Action::Normal,
                )
                .flex_1()
                .child(ms(self.locale, "detailEdit"))
                .on_click(cx.listener(|page, _, _, cx| {
                    actions::open_edit_server_editor(page);
                    cx.notify();
                }))
                .test_support(),
            )
            .child(
                detail::action(
                    m,
                    "mcp-detail-delete".into(),
                    "trash",
                    detail::Action::Uninstall,
                )
                .flex_1()
                .child(crate::i18n::t(self.locale, "common.delete"))
                .on_click(cx.listener(move |page, _, window, cx| {
                    let name = name.clone();
                    let l = page.locale;
                    crate::dialog::Confirm {
                        title: format!("{}: {name}", ms(l, "deleteConfirmTitle")),
                        body: ms(l, "deleteConfirmBody"),
                        ok: ms(l, "deleteConfirmOk"),
                    }
                    .open(l, page.mode, window, cx, move |page, _| {
                        actions::remove_server(page, &name)
                    });
                }))
                .test_support(),
            )
    }

    fn endpoint_section(&self, server: &McpServerRecord, cx: &mut Context<Self>) -> AnyElement {
        use crate::pages::mcp::detail_helpers::{
            endpoint_for_server, key_chips, route_locked, route_on,
        };
        let mode = self.mode;
        let endpoint = endpoint_for_server(server);
        let routed = route_on(server);
        let name = server.name.clone();
        let locked = route_locked(server);
        let chips = key_chips(server);
        let timeout = server.startup_timeout_sec.filter(|t| *t > 0.);
        let copied = self.state.endpoint_copied;
        let copy = ms(
            self.locale,
            if copied {
                "detailCopied"
            } else {
                "detailCopyCode"
            },
        );
        let copy_color = if copied { Token::Ok } else { Token::FgMuted }.color(mode);
        let code = endpoint.clone();
        let count = ms(
            self.locale,
            if server.transport == McpTransport::Stdio {
                "detailEnvCount"
            } else {
                "detailHeadersCount"
            },
        );
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(10.))
            .text_size(px(11.))
            .line_height(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(ms(self.locale, "detailConnectionTitle")),
                    )
                    .child(
                        div()
                            .id("mcp-detail-copy")
                            .role(Role::Button)
                            .aria_label(ms(self.locale, "copyCommand"))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .h(px(24.))
                            .px(px(8.))
                            .cursor_pointer()
                            .tooltip(crate::chrome::tip(ms(self.locale, "copyCommand")))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(
                                if copied {
                                    Token::OkBorder
                                } else {
                                    Token::Border
                                }
                                .color(mode),
                            )
                            .bg(if copied { Token::OkBg } else { Token::Well }.color(mode))
                            .when(!copied, |el| {
                                el.hover(move |s| {
                                    s.bg(Token::PanelHover.color(mode))
                                        .border_color(Token::Edge.color(mode))
                                })
                            })
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(copy_color)
                            .child(crate::icons::icon(
                                if copied { "check" } else { "copy" },
                                11.,
                                copy_color,
                            ))
                            .child(copy)
                            .on_click(cx.listener(move |page, _, _, cx| {
                                if code.is_empty() {
                                    return;
                                }
                                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                                crate::events::toast(
                                    ms(page.locale, "copiedToast"),
                                    crate::events::ToastTone::Success,
                                );
                                page.state.endpoint_copied = true;
                                page.state.endpoint_copy_epoch =
                                    page.state.endpoint_copy_epoch.wrapping_add(1);
                                let epoch = page.state.endpoint_copy_epoch;
                                cx.spawn(async move |page, cx| {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(1600))
                                        .await;
                                    // The page may have closed while the feedback was visible.
                                    page.update(cx, |page, cx| {
                                        if page.state.endpoint_copy_epoch == epoch {
                                            page.state.endpoint_copied = false;
                                            cx.notify();
                                        }
                                    })
                                    .ok();
                                })
                                .detach();
                                cx.notify();
                            }))
                            .test_support(),
                    ),
            )
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .bg(Token::Well.color(mode))
                    .text_size(px(10.))
                    .line_height(px(16.))
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .line_clamp(3)
                    .child(endpoint),
            )
            .when(!chips.is_empty() || timeout.is_some(), |root| {
                let chip = |id: String, label: String| {
                    div()
                        .id(id)
                        .aria_label(label.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .max_w_full()
                        .h(px(22.))
                        .px(px(7.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(Token::BorderSoft.color(mode))
                        .bg(Token::Well.color(mode))
                        .font_family(component::Theme::global(cx).mono_font_family.clone())
                        .child(div().truncate().child(label))
                        .test_support()
                };
                root.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(5.))
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .when(!chips.is_empty(), |row| {
                            row.child(
                                div()
                                    .id("mcp-detail-keys-label")
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(count)
                                    .test_support(),
                            )
                        })
                        .children(
                            chips
                                .into_iter()
                                .enumerate()
                                .map(|(index, key)| chip(format!("mcp-detail-key-{index}"), key)),
                        )
                        .children(timeout.map(|secs| {
                            chip("mcp-detail-timeout".into(), format!("timeout {secs}s"))
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .child(crate::icons::icon(
                        "server",
                        13.,
                        Token::FgMuted.color(mode),
                    ))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(ms(self.locale, "callsRouteToggle")),
                    )
                    .child(
                        div()
                            .id("mcp-detail-route-pill")
                            .border_1()
                            .border_color(
                                if routed {
                                    Token::AccentSoftEdge
                                } else {
                                    Token::BorderSoft
                                }
                                .color(mode),
                            )
                            .text_color(
                                if routed {
                                    Token::AccentFg
                                } else {
                                    Token::FgMuted
                                }
                                .color(mode),
                            )
                            .font_weight(FontWeight::SEMIBOLD)
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .px(px(7.))
                            .py(px(3.))
                            .text_size(px(10.))
                            .bg(if routed {
                                Token::AccentSoft
                            } else {
                                Token::Well
                            }
                            .color(mode))
                            .child(ms(
                                self.locale,
                                if routed {
                                    "callsRouteOn"
                                } else {
                                    "callsRouteOff"
                                },
                            ))
                            .test_support(),
                    )
                    .child(div().flex_1())
                    .child(
                        crate::slide_switch::track("mcp-detail-route".into(), routed, false, mode)
                            .role(Role::Switch)
                            .aria_label(ms(self.locale, "callsRouteToggle"))
                            .aria_toggled(routed.into())
                            .when(locked, |track| track.opacity(0.45).cursor_default())
                            .when(!locked, |track| {
                                track.on_click(cx.listener(move |page, _, _, cx| {
                                    crate::pages::mcp::actions::set_route(page, &name, !routed, cx);
                                    cx.notify();
                                }))
                            })
                            .test_support(),
                    ),
            )
            .when(locked, |root| {
                root.child(
                    div()
                        .text_size(px(10.))
                        .text_color(Token::FgFaint.color(mode))
                        .child(ms(self.locale, "callsRouteSseHint")),
                )
            })
            .into_any_element()
    }
}
