//! 调用监控页签的正文：路由器状态条、周期切换、读数（骨架 / 图表 / 空态三种样子）。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::{ms, msf},
    state_filters::{compatible_route_servers, routed_servers_count},
    types::McpActivity,
    view::{McpPage, PageCx},
};
use crate::{
    pages::mcp::{actions, calls_format::period_label},
    theme::{MONO_FONT, ThemeMode, Token},
    toolbar,
};

pub(super) fn calls_body(page: &McpPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut root = view()
        .test_id("mcp-calls-view")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(12.));
    root = root.child(super::status::calls_status_bar(page, cx));
    let mut periods = view()
        .test_id("mcp-calls-periods")
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(32.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .p(px(2.))
        .bg(Token::Well.color(mode));
    for period in crate::pages::mcp::calls_format::PERIODS {
        periods = periods.child(
            toolbar::mode_slot(
                &format!("mcp-calls-period-{}", period.as_str()),
                period == page.state.calls.period,
                mode,
            )
            .px(px(toolbar::BAR_PAD_X))
            .child(text(period_label(page.locale, period)))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                if page.state.calls.period == period {
                    return;
                }
                page.state.calls.period = period;
                actions::refresh_calls(page, cx);
                cx.notify();
            })),
        );
    }
    let routed = routed_servers_count(&page.state.servers);
    let mut period_row = view().flex().items_center().justify_between();
    period_row = period_row.child(periods);
    if routed > 0 {
        period_row = period_row.child(
            view()
                .test_id("mcp-calls-routed-count")
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::FgMuted.color(mode))
                .child(text(msf(
                    page.locale,
                    "callsRoutedCount",
                    &[("n", &routed.to_string())],
                ))),
        );
    }
    root = root.child(period_row);
    if page.state.calls.activity_loading && page.state.calls.activity.is_none() {
        // 骨架屏。占位块明暗脉动照 Kit（2 秒一轮、每秒 20 帧），页面激活时才播；系统开了
        // 「减少动态效果」就静止。
        let animated = page.page_active && crate::motion::motion_enabled();
        let block = |id: &'static str, width: f32, height: f32, radius: f32, opacity: f32| {
            let block = view()
                .test_id(id)
                .w(relative(width))
                .h(px(height))
                .rounded(px(radius))
                .opacity(opacity)
                .bg(Token::Well.color(mode));
            if animated {
                block.animation(crate::motion::pulse(2000.0))
            } else {
                block
            }
        };
        return root
            .child(
                view()
                    .test_id("mcp-calls-skeleton")
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .w_full()
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(Token::Border.color(mode))
                            .bg(Token::Card.color(mode))
                            .child(block("mcp-calls-skel-head", 0.52, 14., 5., 1.))
                            .child(block("mcp-calls-skel-body", 1., 44., 8., 0.5)),
                    )
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(Token::Border.color(mode))
                            .bg(Token::Card.color(mode))
                            .child(block("mcp-calls-skel-series", 1., 60., 8., 0.5)),
                    ),
            )
            .into_element();
    }

    if let Some(activity) = page
        .state
        .calls
        .activity
        .clone()
        .filter(|activity| activity.calls > 0.)
    {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or_default();
        root = root
            .child(super::monitor::stats(page, &activity))
            .child(super::monitor::series_chart(page, &activity))
            .child(server_activity(page, &activity, now_ms, cx));
        if !activity.failures.is_empty() {
            root = root.child(failure_activity(page, &activity, now_ms, cx));
        }
    } else if page.state.calls.activity.is_some() || page.bridge.is_none() {
        root = root.child(empty_state(page, cx, mode, routed));
    }
    root.into_element()
}

fn empty_state(page: &McpPage, cx: &PageCx, mode: ThemeMode, routed: usize) -> AnyElement {
    let router_on = page
        .state
        .calls
        .router_status
        .as_ref()
        .is_some_and(|status| status.enabled);
    let compatible = compatible_route_servers(&page.state.servers);
    let mut empty = view()
        .test_id("mcp-calls-empty")
        .line_height(px(16.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(36.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode));
    if !router_on {
        let disabled = page.state.calls.router_busy || page.state.calls.router_loading;
        let mut enable = view()
            .test_id("mcp-calls-enable-router")
            .role(AccessibilityRole::Button)
            .label(ms(page.locale, "callsEmptyRouterOffBtn"))
            .mt(px(4.))
            .font_weight(FontWeight::SEMIBOLD)
            .border_1()
            .border_color(Token::Accent.color(mode))
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(32.))
            .px(px(14.))
            .rounded(px(8.))
            .bg(Token::Accent.color(mode))
            .text_size(px(11.))
            .text_color(Token::OnAccent.color(mode))
            .child(crate::icons::icon("zap", 13., Token::OnAccent.color(mode)))
            .child(text(ms(page.locale, "callsEmptyRouterOffBtn")));
        if disabled {
            enable = enable.opacity(0.5);
        } else {
            enable = enable
                .cursor_pointer()
                .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    actions::enable_router(page, cx);
                    cx.notify();
                }));
        }
        empty = empty
            .gap(px(10.))
            .child(
                view()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(48.))
                    .rounded(px(999.))
                    .border_1()
                    .border_color(Token::AccentSoftEdge.color(mode))
                    .bg(Token::AccentSoft.color(mode))
                    .child(crate::icons::icon("server", 20., Token::AccentFg.color(mode))),
            )
            .child(
                view()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(mode))
                    .child(text(ms(page.locale, "callsEmptyRouterOffTitle"))),
            )
            .child(
                view()
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(mode))
                    .line_height(px(18.))
                    .justify_center()
                    .max_w(px(420.))
                    .child(text(ms(page.locale, "callsRouterSubtitle"))),
            )
            .child(enable);
    } else if routed == 0 {
        empty = empty.py(px(34.)).child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(48.))
                .rounded(px(999.))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(mode))
                .bg(Token::AccentSoft.color(mode))
                .child(crate::icons::icon("server", 20., Token::AccentFg.color(mode))),
        );
        empty = empty.child(
            view()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Fg.color(mode))
                .child(text(ms(page.locale, "callsEmptyNoRoutedTitle"))),
        );
        if compatible.is_empty() {
            empty = empty.child(
                view()
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(mode))
                    .justify_center()
                    .max_w(px(420.))
                    .line_height(px(14.))
                    .child(text(ms(page.locale, "callsEmptyNoCompatibleHint"))),
            );
        } else {
            let mut chips = view()
                .flex()
                .flex_wrap()
                .justify_center()
                .max_w(px(520.))
                .gap(px(6.));
            for server in compatible.iter().take(6) {
                let quick_name = server.name.clone();
                chips = chips.child(
                    view()
                        .test_id(&format!("mcp-calls-quick-route-{}", server.name))
                        .role(AccessibilityRole::Button)
                        .label(server.name.clone())
                        .cursor_pointer()
                        .font_family(MONO_FONT)
                        .font_weight(FontWeight::MEDIUM)
                        .hover(move |s| {
                            s.bg(Token::PanelHover.color(mode))
                                .border_color(Token::AccentSoftEdge.color(mode))
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .h(px(28.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_size(px(11.))
                        .child(crate::icons::icon("plus", 12., Token::AccentFg.color(mode)))
                        .child(text(server.name.clone()))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            actions::quick_route_server(page, &quick_name, cx);
                            cx.notify();
                        })),
                );
            }
            empty = empty.child(chips).child(
                view()
                    .test_id("mcp-calls-route-all")
                    .role(AccessibilityRole::Button)
                    .label(ms(page.locale, "callsEmptyRouteAllBtn"))
                    .cursor_pointer()
                    .border_1()
                    .border_color(Token::Accent.color(mode))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(32.))
                    .px(px(14.))
                    .rounded(px(8.))
                    .bg(Token::Accent.color(mode))
                    .text_size(px(11.))
                    .text_color(Token::OnAccent.color(mode))
                    .child(crate::icons::icon("zap", 13., Token::OnAccent.color(mode)))
                    .child(text(ms(page.locale, "callsEmptyRouteAllBtn")))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        actions::route_all_compatible(page, cx);
                        cx.notify();
                    })),
            );
        }
    } else {
        empty = empty.child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(48.))
                .rounded(px(999.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Well.color(mode))
                .child(crate::icons::icon("activity", 20., Token::FgMuted.color(mode))),
        );
        empty = empty
            .child(
                view()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(mode))
                    .child(text(ms(page.locale, "callsEmptyTitle"))),
            )
            .child(
                view()
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(text(ms(page.locale, "callsEmptyBody"))),
            );
    }
    empty.into_element()
}

fn server_activity(
    page: &McpPage,
    activity: &McpActivity,
    now_ms: f64,
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut body = view().flex().flex_col().gap(px(10.));
    if activity.servers.is_empty() {
        body = body.child(
            view()
                .text_size(px(10.))
                .text_color(Token::FgMuted.color(mode))
                .child(text(ms(page.locale, "callsServersEmpty"))),
        );
    } else {
        let max_calls = activity
            .servers
            .iter()
            .map(|server| server.calls)
            .fold(1.0_f64, f64::max);
        let mut list = view().flex().flex_col().gap(px(4.));
        for server in &activity.servers {
            let fill = ((server.calls / max_calls) * 100.0)
                .round()
                .clamp(4.0, 100.0);
            let name = server.name.clone();
            let open = page.state.expanded_servers.contains(&name);
            let mut header = view()
                .line_height(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(crate::icons::icon(
                    if open { "chevronDown" } else { "chevronRight" },
                    12.,
                    Token::FgMuted.color(mode),
                ))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .font_family(MONO_FONT)
                        .child(text(server.name.clone())),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(format!(
                            "{} {}",
                            server.calls,
                            ms(page.locale, "callsCallsSuffix")
                        ))),
                );
            if server.failed > 0. {
                header = header.child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::DangerFg.color(mode))
                        .child(text(format!(
                            "{} {}",
                            server.failed,
                            ms(page.locale, "callsFailedSuffix")
                        ))),
                );
            }
            header = header
                .child(view().flex_1())
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(format!("P95 {}ms", server.p95_ms))),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgFaint.color(mode))
                        .child(text(crate::pages::mcp::calls_format::relative_label(
                            page.locale,
                            server.last_ms,
                            now_ms,
                        ))),
                );
            let row = view()
                .test_id(&format!("mcp-calls-server-{}", server.name))
                .role(AccessibilityRole::Button)
                .accessibility_state(super::expanded_state(open))
                .label(server.name.clone())
                .hover({
                    let m = mode;
                    move |s| s.bg(Token::PanelHover.color(m))
                })
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(5.))
                .px(px(8.))
                .py(px(7.))
                .rounded(px(8.))
                .child(header)
                .child(
                    view()
                        .test_id(&format!("mcp-calls-track-{}", server.name))
                        .h(px(2.))
                        .ml(px(20.))
                        .rounded(px(1.))
                        .bg(Token::BorderSoft.color(mode))
                        .child(
                            view()
                                .test_id(&format!("mcp-calls-share-{}", server.name))
                                .h_full()
                                .w(relative(fill as f32 / 100.))
                                .rounded(px(1.))
                                .bg(if server.failed > 0. {
                                    Token::Warn.color(mode)
                                } else {
                                    Token::Accent.color(mode)
                                }),
                        ),
                )
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    if !page.state.expanded_servers.remove(&name) {
                        page.state.expanded_servers.insert(name.clone());
                    }
                    cx.notify();
                }));
            list = list.child(row);
            if open {
                list = list.child(super::monitor::tool_rows(page, server));
            }
        }
        body = body.child(list);
    }
    view()
        .test_id("mcp-calls-servers")
        .flex()
        .flex_col()
        .gap(px(10.))
        .line_height(px(14.))
        .p(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(crate::icons::icon("server", 14., Token::Accent.color(mode)))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(text(ms(page.locale, "callsServersTitle"))),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(activity.servers.len().to_string())),
                ),
        )
        .child(body)
        .into_element()
}

fn failure_activity(
    page: &McpPage,
    activity: &McpActivity,
    now_ms: f64,
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut list = view().flex().flex_col().gap(px(2.));
    for (index, failure) in activity.failures.iter().enumerate() {
        let key = (
            failure.server.clone(),
            failure.tool.clone(),
            failure.error.clone(),
        );
        let open = page.state.expanded_failure.as_ref() == Some(&key);
        let mut header = view()
            .line_height(px(13.))
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(32.))
            .px(px(8.))
            .rounded(px(7.))
            .child(crate::icons::icon(
                if open { "chevronDown" } else { "chevronRight" },
                11.,
                Token::FgFaint.color(mode),
            ))
            .child(
                view()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(mode))
                    .font_family(MONO_FONT)
                    .child(text(format!("{} · {}", failure.server, failure.tool))),
            )
            .child(
                view()
                    .text_size(px(10.))
                    .text_color(Token::DangerFg.color(mode))
                    .child(text(format!(
                        "{} {}",
                        failure.count,
                        ms(page.locale, "callsFailedSuffix")
                    ))),
            )
            .child(view().flex_1())
            .child(
                view()
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(mode))
                    .min_w(px(0.))
                    .child(text(failure.error.clone()).truncate()),
            )
            .child(
                view()
                    .text_size(px(10.))
                    .text_color(Token::FgFaint.color(mode))
                    .child(text(crate::pages::mcp::calls_format::relative_label(
                        page.locale,
                        failure.last_ms,
                        now_ms,
                    ))),
            );
        if !open {
            header = header.hover(move |s| s.bg(Token::PanelHover.color(mode)));
        } else {
            header = header.hover(move |s| s.bg(Token::PanelHover.color(mode)));
        }
        list = list
            .child(
                view()
                    .test_id(&format!("mcp-calls-failure-{index}"))
                    .role(AccessibilityRole::Button)
                    .accessibility_state(super::expanded_state(open))
                    .label(format!("{} · {}", failure.server, failure.tool))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(header)
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.state.expanded_failure = (!open).then(|| key.clone());
                        cx.notify();
                    })),
            )
            .children(open.then(|| {
                super::monitor::failure_rows(page, index, failure, now_ms)
            }));
    }
    view()
        .test_id("mcp-calls-failures")
        .flex()
        .flex_col()
        .gap(px(10.))
        .line_height(px(14.))
        .p(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(crate::icons::icon("alertTriangle", 14., Token::Warn.color(mode)))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(text(ms(page.locale, "callsFailuresTitle"))),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(activity.failures.len().to_string())),
                ),
        )
        .child(list)
        .into_element()
}
