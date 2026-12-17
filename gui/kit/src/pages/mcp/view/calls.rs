use super::*;

impl McpPage {
    pub(super) fn calls_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.mode;
        let mut root = div()
            .id("mcp-calls-view")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(12.0));
        root = root.child(self.calls_status_bar(cx));
        let mut periods = div()
            .id("mcp-calls-periods")
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(32.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .p(px(2.))
            .bg(Token::Well.color(self.mode));
        for period in PERIODS {
            periods = periods.child(
                crate::toolbar::mode_slot(
                    format!("mcp-calls-period-{}", period.as_str()),
                    period == self.state.calls.period,
                    self.mode,
                )
                .px(px(crate::toolbar::BAR_PAD_X))
                .child(crate::pages::mcp::calls_format::period_label(
                    self.locale,
                    period,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.state.calls.period == period {
                        return;
                    }
                    this.state.calls.period = period;
                    crate::pages::mcp::actions::refresh_calls(this, cx);
                    cx.notify();
                }))
                .test_support(),
            );
        }
        let routed = crate::pages::mcp::state_filters::routed_servers_count(&self.state.servers);
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(periods.test_support())
                .when(routed > 0, |row| {
                    row.child(
                        div()
                            .id("mcp-calls-routed-count")
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(crate::pages::mcp::mcp_strings::msf(
                                self.locale,
                                "callsRoutedCount",
                                &[("n", &routed.to_string())],
                            ))
                            .test_support(),
                    )
                }),
        );
        if self.state.calls.activity_loading && self.state.calls.activity.is_none() {
            let block = |id: &'static str, width: f32, height: f32, radius: f32, opacity: f32| {
                let block = div()
                    .id(id)
                    .w(relative(width))
                    .h(px(height))
                    .rounded(px(radius))
                    .opacity(opacity)
                    .bg(Token::Well.color(mode));
                if self.page_active && !cx.reduce_motion() {
                    block
                        .with_animation(
                            format!("{id}-pulse"),
                            Animation::new(std::time::Duration::from_secs(2))
                                .repeat()
                                .with_max_fps(20.),
                            move |el, t| {
                                el.opacity(
                                    opacity * (0.75 + 0.25 * (std::f32::consts::TAU * t).cos()),
                                )
                            },
                        )
                        .into_any_element()
                } else {
                    block.test_support().into_any_element()
                }
            };
            return root
                .child(
                    div()
                        .id("mcp-calls-skeleton")
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .p(px(14.0))
                                .rounded(px(14.0))
                                .border_1()
                                .border_color(Token::Border.color(self.mode))
                                .bg(Token::Card.color(self.mode))
                                .child(block("mcp-calls-skel-head", 0.52, 14., 5., 1.))
                                .child(block("mcp-calls-skel-body", 1., 44., 8., 0.5)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .p(px(14.0))
                                .rounded(px(14.0))
                                .border_1()
                                .border_color(Token::Border.color(self.mode))
                                .bg(Token::Card.color(self.mode))
                                .child(block("mcp-calls-skel-series", 1., 60., 8., 0.5)),
                        )
                        .test_support(),
                )
                .test_support()
                .into_any_element();
        }

        if let Some(activity) = self
            .state
            .calls
            .activity
            .as_ref()
            .filter(|activity| activity.calls > 0.)
        {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as f64)
                .unwrap_or_default();
            root = root
                .child(self.stats(activity, cx))
                .child(self.series_chart(activity, cx))
                .child(self.server_activity(activity, now_ms, cx));
            if !activity.failures.is_empty() {
                root = root.child(self.failure_activity(activity, now_ms, cx));
            }
        } else if self.state.calls.activity.is_some() || self.bridge.is_none() {
            let router_on = self
                .state
                .calls
                .router_status
                .as_ref()
                .is_some_and(|status| status.enabled);
            let compatible =
                crate::pages::mcp::state_filters::compatible_route_servers(&self.state.servers);
            let mut empty = div()
                .id("mcp-calls-empty")
                .line_height(px(16.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .px(px(14.))
                .py(px(36.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(Token::Border.color(self.mode))
                .bg(Token::Card.color(self.mode));
            if !router_on {
                let disabled = self.state.calls.router_busy || self.state.calls.router_loading;
                empty = empty
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(48.0))
                            .rounded(px(999.0))
                            .border_1()
                            .border_color(Token::AccentSoftEdge.color(self.mode))
                            .bg(Token::AccentSoft.color(self.mode))
                            .child(crate::icons::icon(
                                "server",
                                20.0,
                                Token::AccentFg.color(self.mode),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "callsEmptyRouterOffTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .line_height(px(18.))
                            .text_center()
                            .max_w(px(420.))
                            .child(ms(self.locale, "callsRouterSubtitle")),
                    )
                    .child(
                        div()
                            .id("mcp-calls-enable-router")
                            .role(Role::Button)
                            .aria_label(ms(self.locale, "callsEmptyRouterOffBtn"))
                            .mt(px(4.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .border_1()
                            .border_color(Token::Accent.color(mode))
                            .when(disabled, |el| el.opacity(0.5))
                            .when(!disabled, |el| {
                                el.cursor_pointer()
                                    .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                            })
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .bg(Token::Accent.color(self.mode))
                            .text_size(px(11.0))
                            .text_color(Token::OnAccent.color(self.mode))
                            .child(crate::icons::icon("zap", 13., Token::OnAccent.color(mode)))
                            .child(ms(self.locale, "callsEmptyRouterOffBtn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::enable_router(this, cx);
                                cx.notify();
                            }))
                            .test_support(),
                    );
            } else if routed == 0 {
                empty = empty.py(px(34.)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(48.0))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(Token::AccentSoftEdge.color(self.mode))
                        .bg(Token::AccentSoft.color(self.mode))
                        .child(crate::icons::icon(
                            "server",
                            20.0,
                            Token::AccentFg.color(self.mode),
                        )),
                );
                empty = empty.child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(self.mode))
                        .child(ms(self.locale, "callsEmptyNoRoutedTitle")),
                );
                if compatible.is_empty() {
                    empty = empty.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .text_center()
                            .max_w(px(420.))
                            .line_height(px(14.))
                            .child(ms(self.locale, "callsEmptyNoCompatibleHint")),
                    );
                } else {
                    let mut chips = div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .max_w(px(520.))
                        .gap(px(6.0));
                    for server in compatible.iter().take(6) {
                        let quick_name = server.name.clone();
                        chips = chips.child(
                            div()
                                .id(format!("mcp-calls-quick-route-{}", server.name))
                                .role(Role::Button)
                                .aria_label(server.name.clone())
                                .cursor_pointer()
                                .font_family(
                                    gpui_kit::component::Theme::global(cx)
                                        .mono_font_family
                                        .clone(),
                                )
                                .font_weight(FontWeight::MEDIUM)
                                .hover(move |s| {
                                    s.bg(Token::PanelHover.color(mode))
                                        .border_color(Token::AccentSoftEdge.color(mode))
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(Token::Border.color(self.mode))
                                .bg(Token::Well.color(self.mode))
                                .text_size(px(11.0))
                                .child(crate::icons::icon(
                                    "plus",
                                    12.0,
                                    Token::AccentFg.color(self.mode),
                                ))
                                .child(server.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    crate::pages::mcp::actions::quick_route_server(
                                        this,
                                        &quick_name,
                                        cx,
                                    );
                                    cx.notify();
                                }))
                                .test_support(),
                        );
                    }
                    empty = empty.child(chips).child(
                        div()
                            .id("mcp-calls-route-all")
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(ms(self.locale, "callsEmptyRouteAllBtn"))
                            .border_1()
                            .border_color(Token::Accent.color(mode))
                            .font_weight(FontWeight::SEMIBOLD)
                            .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .bg(Token::Accent.color(self.mode))
                            .text_size(px(11.0))
                            .text_color(Token::OnAccent.color(self.mode))
                            .child(crate::icons::icon(
                                "zap",
                                13.0,
                                Token::OnAccent.color(self.mode),
                            ))
                            .child(ms(self.locale, "callsEmptyRouteAllBtn"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                crate::pages::mcp::actions::route_all_compatible(this);
                                cx.notify();
                            }))
                            .test_support(),
                    );
                }
            } else {
                empty = empty.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(48.0))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Well.color(self.mode))
                        .child(crate::icons::icon(
                            "activity",
                            20.0,
                            Token::FgMuted.color(self.mode),
                        )),
                );
                empty = empty
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "callsEmptyTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(ms(self.locale, "callsEmptyBody")),
                    );
            }
            root = root.child(empty.test_support());
        }
        root.test_support().into_any_element()
    }
}

impl McpPage {
    fn server_activity(
        &self,
        activity: &crate::pages::mcp::types::McpActivity,
        now_ms: f64,
        cx: &Context<Self>,
    ) -> AnyElement {
        div()
            .id("mcp-calls-servers")
            .flex()
            .flex_col()
            .gap(px(10.0))
            .line_height(px(14.))
            .p(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(crate::icons::icon(
                        "server",
                        14.0,
                        Token::Accent.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "callsServersTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(activity.servers.len().to_string()),
                    ),
            )
            .child(if activity.servers.is_empty() {
                div()
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(ms(self.locale, "callsServersEmpty"))
                    .into_any_element()
            } else {
                let max_calls = activity
                    .servers
                    .iter()
                    .map(|server| server.calls)
                    .fold(1.0_f64, f64::max);

                let mut list = div().flex().flex_col().gap(px(4.0));
                for server in &activity.servers {
                    let fill = ((server.calls / max_calls) * 100.0)
                        .round()
                        .clamp(4.0, 100.0);
                    let name = server.name.clone();
                    let open = self.state.expanded_servers.contains(&name);
                    let row = div()
                        .line_height(px(14.))
                        .id(format!("mcp-calls-server-{}", server.name))
                        .role(Role::Button)
                        .aria_expanded(open)
                        .hover({
                            let m = self.mode;
                            move |s| s.bg(Token::PanelHover.color(m))
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |page, _, _, cx| {
                            if !page.state.expanded_servers.remove(&name) {
                                page.state.expanded_servers.insert(name.clone());
                            }
                            cx.notify();
                        }))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .px(px(8.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(crate::icons::icon(
                                    if open { "chevronDown" } else { "chevronRight" },
                                    12.0,
                                    Token::FgMuted.color(self.mode),
                                ))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Token::Fg.color(self.mode))
                                        .font_family(
                                            gpui_kit::component::Theme::global(cx)
                                                .mono_font_family
                                                .clone(),
                                        )
                                        .child(server.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::FgMuted.color(self.mode))
                                        .child(format!(
                                            "{} {}",
                                            server.calls,
                                            ms(self.locale, "callsCallsSuffix")
                                        )),
                                )
                                .when(server.failed > 0.0, |this| {
                                    this.child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(Token::DangerFg.color(self.mode))
                                            .child(format!(
                                                "{} {}",
                                                server.failed,
                                                ms(self.locale, "callsFailedSuffix")
                                            )),
                                    )
                                })
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::FgMuted.color(self.mode))
                                        .child(format!("P95 {}ms", server.p95_ms)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::FgFaint.color(self.mode))
                                        .child(crate::pages::mcp::calls_format::relative_label(
                                            self.locale,
                                            server.last_ms,
                                            now_ms,
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .id(format!("mcp-calls-track-{}", server.name))
                                .h(px(2.0))
                                .ml(px(20.0))
                                .rounded(px(1.0))
                                .bg(Token::BorderSoft.color(self.mode))
                                .child(
                                    div()
                                        .h_full()
                                        .id(format!("mcp-calls-share-{}", server.name))
                                        .w(relative(fill as f32 / 100.))
                                        .rounded(px(1.0))
                                        .bg(if server.failed > 0.0 {
                                            Token::Warn.color(self.mode)
                                        } else {
                                            Token::Accent.color(self.mode)
                                        })
                                        .test_support(),
                                )
                                .test_support(),
                        );
                    let row = row.test_support();
                    list = list
                        .child(row)
                        .when(open, |list| list.child(self.tool_rows(server)));
                }
                list.into_any_element()
            })
            .test_support()
            .into_any_element()
    }
    fn failure_activity(
        &self,
        activity: &crate::pages::mcp::types::McpActivity,
        now_ms: f64,
        cx: &Context<Self>,
    ) -> AnyElement {
        div()
            .id("mcp-calls-failures")
            .flex()
            .flex_col()
            .gap(px(10.0))
            .line_height(px(14.))
            .p(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Card.color(self.mode))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(crate::icons::icon(
                        "alertTriangle",
                        14.0,
                        Token::Warn.color(self.mode),
                    ))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(self.mode))
                            .child(ms(self.locale, "callsFailuresTitle")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(Token::FgMuted.color(self.mode))
                            .child(activity.failures.len().to_string()),
                    ),
            )
            .child({
                let mut list = div().flex().flex_col().gap(px(2.0));
                for (index, failure) in activity.failures.iter().enumerate() {
                    let key = (
                        failure.server.clone(),
                        failure.tool.clone(),
                        failure.error.clone(),
                    );
                    let open = self.state.expanded_failure.as_ref() == Some(&key);
                    list = list
                        .child(
                            div()
                                .line_height(px(13.))
                                .id(format!("mcp-calls-failure-{index}"))
                                .role(Role::Button)
                                .aria_expanded(open)
                                .hover({
                                    let m = self.mode;
                                    move |s| s.bg(Token::PanelHover.color(m))
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |page, _, _, cx| {
                                    page.state.expanded_failure = (!open).then(|| key.clone());
                                    cx.notify();
                                }))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .h(px(32.0))
                                .px(px(8.0))
                                .rounded(px(7.0))
                                .child(crate::icons::icon(
                                    if open { "chevronDown" } else { "chevronRight" },
                                    11.0,
                                    Token::FgFaint.color(self.mode),
                                ))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Token::Fg.color(self.mode))
                                        .font_family(
                                            gpui_kit::component::Theme::global(cx)
                                                .mono_font_family
                                                .clone(),
                                        )
                                        .child(format!("{} · {}", failure.server, failure.tool)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::DangerFg.color(self.mode))
                                        .child(format!(
                                            "{} {}",
                                            failure.count,
                                            ms(self.locale, "callsFailedSuffix")
                                        )),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::FgMuted.color(self.mode))
                                        .min_w(px(0.))
                                        .truncate()
                                        .child(failure.error.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(Token::FgFaint.color(self.mode))
                                        .child(crate::pages::mcp::calls_format::relative_label(
                                            self.locale,
                                            failure.last_ms,
                                            now_ms,
                                        )),
                                )
                                .test_support(),
                        )
                        .when(open, |list| {
                            list.child(self.failure_rows(index, failure, now_ms))
                        });
                }
                list.into_any_element()
            })
            .test_support()
            .into_any_element()
    }
}
