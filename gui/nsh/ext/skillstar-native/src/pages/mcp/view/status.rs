//! 调用监控的路由器状态条：开关、状态胶囊、端点复制、端口编辑行和「未在跑」提示。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    view::{McpPage, PageCx, expanded_state, selected_state},
};
use crate::{chrome, theme::{MONO_FONT, Token}};

pub(super) fn calls_status_bar(page: &McpPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let disabled = page.state.calls.router_busy || page.state.calls.router_status.is_none();
    let status = page.state.calls.router_status.clone();
    let enabled = status.as_ref().is_some_and(|status| status.enabled);
    let running = status.as_ref().is_some_and(|status| status.running);
    let pill_label = match &status {
        None => "—".to_string(),
        Some(status) if !status.enabled => ms(page.locale, "callsRouterOff").to_string(),
        Some(status) if status.running => ms(page.locale, "callsRouterOn").to_string(),
        Some(_) => ms(page.locale, "callsRouterDown").to_string(),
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
            Token::OkBg.color(mode),
            Token::OkBorder.color(mode),
            Token::Ok.color(mode),
        )
    } else if enabled {
        (
            Token::WarnBg.color(mode),
            Token::WarnBorder.color(mode),
            Token::Warn.color(mode),
        )
    } else {
        (
            Token::Well.color(mode),
            Token::BorderSoft.color(mode),
            Token::FgMuted.color(mode),
        )
    };
    let icon_bg = if enabled {
        Token::AccentSoft.color(mode)
    } else {
        Token::Well.color(mode)
    };
    let icon_border = if enabled {
        Token::AccentSoftEdge.color(mode)
    } else {
        Token::BorderSoft.color(mode)
    };
    let icon_color = if enabled {
        Token::AccentFg.color(mode)
    } else {
        Token::FgMuted.color(mode)
    };
    let copied = page.state.calls_copied;
    let ink = if copied { Token::Ok } else { Token::FgMuted }.color(mode);
    let port_ink = if page.state.calls_port_open {
        Token::AccentFg
    } else {
        Token::FgMuted
    }
    .color(mode);
    let mut copy_pill = view()
        .test_id("mcp-calls-copy")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "callsCopyUrl"))
        .min_w(px(0.))
        .cursor_pointer()
        .tooltip(chrome::tip(ms(page.locale, "callsCopyUrl")))
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(24.))
        .px(px(8.))
        .rounded(px(7.))
        .border_1()
        .border_color(
            if copied {
                Token::OkBorder
            } else {
                Token::BorderSoft
            }
            .color(mode),
        )
        .bg(if copied { Token::OkBg } else { Token::Well }.color(mode))
        .child(
            view()
                .test_id("mcp-calls-url")
                .min_w(px(0.))
                .label(url.clone())
                .text_size(px(10.))
                .text_color(ink)
                .font_family(MONO_FONT)
                .child(text(url).truncate()),
        )
        .child(crate::icons::icon(
            if copied { "check" } else { "copy" },
            11.,
            ink,
        ));
    if !copied {
        copy_pill = copy_pill.hover(move |s| {
            s.bg(Token::PanelHover.color(mode))
                .border_color(Token::Edge.color(mode))
        });
    }
    let mut port_toggle = view()
        .test_id("mcp-calls-port-toggle")
        .role(AccessibilityRole::Button)
        .accessibility_state(expanded_state(page.state.calls_port_open))
        .label(format!("{} {port}", ms(page.locale, "callsRouterPort")))
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(port_ink)
        .font_family(MONO_FONT)
        .text_size(px(10.))
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(9.))
        .rounded(px(7.))
        .border_1()
        .border_color(if page.state.calls_port_open {
            Token::AccentSoftEdge.color(mode)
        } else {
            Token::Border.color(mode)
        })
        .bg(if page.state.calls_port_open {
            Token::AccentSoft.color(mode)
        } else {
            Token::Well.color(mode)
        })
        .child(crate::icons::icon("sliders", 12., port_ink))
        .child(text(format!(
            "{} {port}",
            ms(page.locale, "callsRouterPort")
        )));
    if !page.state.calls_port_open {
        port_toggle = port_toggle.hover(move |s| s.bg(Token::PanelHover.color(mode)));
    }
    let mut bar = view()
        .test_id("mcp-calls-status")
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(icon_border)
                        .bg(icon_bg)
                        .child(crate::icons::icon("server", 14., icon_color)),
                )
                .child(
                    view()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(text(ms(page.locale, "callsRouterTitle"))),
                )
                .child(
                    view()
                        .test_id("mcp-calls-state")
                        .role(AccessibilityRole::Status)
                        .accessibility_state(selected_state(false))
                        .label(pill_label.clone())
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .h(px(22.))
                        .px(px(8.))
                        .rounded(px(999.))
                        .border_1()
                        .border_color(pill_border)
                        .bg(pill_bg)
                        .child(view().size(px(6.)).rounded(px(3.)).bg(pill_ink))
                        .child(
                            view()
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(pill_ink)
                                .child(text(pill_label)),
                        ),
                )
                .child(
                    copy_pill.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        super::super::actions::copy_calls_url(page, cx);
                        cx.notify();
                    })),
                )
                .child(view().flex_1())
                .child(
                    port_toggle.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.state.calls_port_open = !page.state.calls_port_open;
                        if page.state.calls_port_open
                            && let Some(status) = &page.state.calls.router_status
                        {
                            page.state.calls_port_text = status.port.to_string();
                        }
                        cx.notify();
                    })),
                )
                .child(
                    crate::slide_switch::track("mcp-calls-toggle", enabled, false, mode)
                        .accessibility_state(selected_state(enabled))
                        .label(ms(page.locale, "callsRouterTitle"))
                        .opacity(crate::slide_switch::slide_opacity(disabled))
                        .when(disabled, |s| s.cursor(nsh_core::Cursor::Default))
                        .when(!disabled, |s| {
                            s.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                super::super::actions::toggle_router_enabled(page, cx);
                                cx.notify();
                            }))
                        }),
                ),
        );
    if page.state.calls_port_open {
        let disabled = page.state.calls.router_busy || page.state.calls.router_status.is_none();
        let mut apply = view()
            .test_id("mcp-calls-port-apply")
            .role(AccessibilityRole::Button)
            .label(ms(page.locale, "callsRouterPortApply"))
            .font_weight(FontWeight::SEMIBOLD)
            .border_1()
            .border_color(Token::Accent.color(mode))
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(7.))
            .bg(Token::Accent.color(mode))
            .text_size(px(10.))
            .text_color(Token::OnAccent.color(mode))
            .child(text(ms(page.locale, "callsRouterPortApply")));
        if disabled {
            apply = apply.opacity(0.5);
        } else {
            apply = apply
                .cursor_pointer()
                .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    super::super::actions::apply_router_port(page, cx);
                    cx.notify();
                }));
        }
        bar = bar.child(
            view()
                .test_id("mcp-calls-port-row")
                .flex()
                .items_center()
                .gap(px(8.))
                .pt(px(10.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    view()
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(ms(page.locale, "callsRouterPort"))),
                )
                .child(
                    view()
                        .test_id("mcp-calls-port")
                        .w(px(80.))
                        .px(px(8.))
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .font_family(MONO_FONT)
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_size(px(11.))
                        .child(
                            chrome::field::field(
                                cx,
                                "router-port",
                                &page.state.calls_port_text,
                                port.clone(),
                                |page, text, _cx| {
                                    page.state.calls_port_text = text
                                        .chars()
                                        .filter(char::is_ascii_digit)
                                        .collect();
                                },
                            )
                            .compact_code()
                            .disabled(disabled)
                            .on_submit(|page, cx| {
                                super::super::actions::apply_router_port(page, cx)
                            }),
                        ),
                )
                .child(apply)
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::FgFaint.color(mode))
                        .flex_1()
                        .min_w(px(0.))
                        .child(text(ms(page.locale, "callsRouterPortHint"))),
                ),
        );
    }
    if enabled && !running {
        bar = bar.child(
            view()
                .test_id("mcp-calls-down-hint")
                .text_size(px(10.))
                .line_height(px(13.))
                .text_color(Token::Warn.color(mode))
                .child(text(ms(page.locale, "callsRouterDownHint"))),
        );
    }
    bar.into_element()
}
