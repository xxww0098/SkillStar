//! 详情抽屉：页眉（图标、名字、副标题、暂停开关、关闭）、可滚的正文（智能体、工具、
//! 端点三段）和页脚（编辑 / 删除，删除走确认卡）。

use nsh_core::prelude::*;

use super::super::{
    detail_helpers::header_subtitle,
    mcp_strings::ms,
    types::{McpServerRecord, McpTransport},
    view::{McpPage, PageCx, toggled},
};
use crate::{
    chrome,
    i18n::t,
    pages::mcp::{actions, detail_helpers},
    toolbar,
    theme::{MONO_FONT, Token},
};

pub(super) fn detail_drawer(page: &McpPage, cx: &PageCx, mode: crate::theme::ThemeMode) -> AnyElement {
    let Some(name) = page.state.selected.clone() else {
        return view().into_element();
    };
    let Some(server) = page.state.servers.iter().find(|s| s.name == name).cloned() else {
        return view().into_element();
    };
    let m = mode;
    let section = || {
        view()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Well.color(m))
    };
    let router_off = detail_helpers::route_on(&server)
        && page
            .state
            .calls
            .router_status
            .as_ref()
            .is_some_and(|s| !s.enabled);
    let mut body = view().flex().flex_col().gap(px(12.)).p(px(12.));
    // 暂停提示会来去（回包改了 `paused`）：占自己的区域，不参与正文这一列里无键兄弟的对位
    // （[`Cx::transient`]）。直接做兄弟的话它一出现，后面的智能体区（检索框）和工具区
    // （工具列表）就被顶到别的节点上整块重来。
    let paused_of = name.clone();
    body = body.child(cx.transient(move |page, _cx| {
        page.state
            .servers
            .iter()
            .any(|record| record.name == paused_of && record.paused)
            .then(|| {
                chrome::warning_alert(m, "mcp-detail-paused", &ms(page.locale, "detailPausedNotice"))
            })
    }));
    body = body
        .child(section().child(super::agents::agent_section(page, &server, cx)))
        .child(section().child(super::tools::tool_section(page, &server, cx)));
    let mut endpoint = section().child(endpoint_section(page, &server, cx, m));
    if router_off {
        let busy = page.state.calls.router_busy;
        let mut enable = view()
            .test_id("mcp-detail-route-enable-router")
            .role(AccessibilityRole::Button)
            .label(ms(page.locale, "enableRouterNowBtn"))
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
            .child(text(ms(page.locale, "enableRouterNowBtn")));
        if busy {
            enable = enable.opacity(0.5);
        } else {
            enable = enable
                .cursor_pointer()
                .hover(move |s| s.bg(Token::AccentHover.color(m)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    actions::enable_router(page, cx);
                    cx.notify();
                }));
        }
        endpoint = endpoint.child(
            view()
                .test_id("mcp-detail-router-off")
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
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .line_height(px(15.))
                        .text_color(Token::Warn.color(m))
                        .child(text(ms(page.locale, "callsRouteRouterOff"))),
                )
                .child(enable),
        );
    }
    body = body.child(endpoint);
    chrome::detail::track()
        .min_h(px(0.))
        .child(
            chrome::detail::sheet(m)
                .test_id("mcp-detail-drawer")
                .child(detail_header(page, &server, cx, m))
                .child(
                    crate::chrome::scroller()
                        .test_id("mcp-detail-scroll")
                        .min_h(px(0.))
                        .child(body),
                )
                .child(detail_footer(page, &server, cx, m)),
        )
        .into_element()
}

fn detail_header(
    page: &McpPage,
    server: &McpServerRecord,
    cx: &PageCx,
    m: crate::theme::ThemeMode,
) -> AnyElement {
    let local = server.transport == McpTransport::Stdio;
    let name = server.name.clone();
    let tip = ms(
        page.locale,
        if server.paused {
            "pausedLabel"
        } else {
            "activeLabel"
        },
    );
    let close_label = t(page.locale, "common.close").to_string();
    chrome::detail::header(m)
        .gap(px(toolbar::DETAIL_BAR_GAP))
        .child(
            view()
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
                .bg(if local { Token::Well } else { Token::AccentSoft }.color(m))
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
            view()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(
                    view()
                        .font_family(MONO_FONT)
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(14.))
                        .child(text(server.name.clone()).truncate()),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .text_color(Token::FgMuted.color(m))
                        .child(text(header_subtitle(page.locale, server)).truncate()),
                ),
        )
        .child(
            crate::slide_switch::track("mcp-detail-pause-toggle", !server.paused, false, m)
                .accessibility_state(toggled(!server.paused))
                .label(name.clone())
                .tooltip(chrome::tip(tip))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.toggle_server_paused(&name, cx);
                    cx.notify();
                })),
        )
        .child(
            chrome::detail::close(m, "mcp-detail-close")
                .size(px(toolbar::DETAIL_BAR_CLOSE))
                .label(close_label.clone())
                .tooltip(chrome::tip(close_label))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.select_server(None);
                    cx.notify();
                })),
        )
        .into_element()
}

fn detail_footer(
    page: &McpPage,
    server: &McpServerRecord,
    cx: &PageCx,
    m: crate::theme::ThemeMode,
) -> AnyElement {
    let name = server.name.clone();
    chrome::detail::footer(m)
        .flex_row()
        .items_center()
        .px(px(12.))
        .py(px(10.))
        .child(
            chrome::detail::action(m, "mcp-detail-edit", "pencil", chrome::detail::Action::Normal)
                .flex_1()
                .child(text(ms(page.locale, "detailEdit")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.open_edit_server_editor();
                    cx.notify();
                })),
        )
        .child(
            chrome::detail::action(m, "mcp-detail-delete", "trash", chrome::detail::Action::Uninstall)
                .flex_1()
                .child(text(t(page.locale, "common.delete").to_string()))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    let name = name.clone();
                    let locale = page.locale;
                    crate::dialog::Confirm {
                        title: format!("{}: {name}", ms(locale, "deleteConfirmTitle")),
                        body: ms(locale, "deleteConfirmBody"),
                        ok: ms(locale, "deleteConfirmOk"),
                    }
                    .open(cx, move |page, cx| {
                        page.remove_server(&name, cx);
                    });
                })),
        )
        .into_element()
}

fn endpoint_section(
    page: &McpPage,
    server: &McpServerRecord,
    cx: &PageCx,
    mode: crate::theme::ThemeMode,
) -> AnyElement {
    let endpoint = detail_helpers::endpoint_for_server(server);
    let routed = detail_helpers::route_on(server);
    let name = server.name.clone();
    let locked = detail_helpers::route_locked(server);
    let chips = detail_helpers::key_chips(server);
    let timeout = server.startup_timeout_sec.filter(|t| *t > 0.);
    let copied = page.state.endpoint_copied;
    let copy_label = ms(
        page.locale,
        if copied {
            "detailCopied"
        } else {
            "detailCopyCode"
        },
    );
    let copy_color = if copied { Token::Ok } else { Token::FgMuted }.color(mode);
    let code = endpoint.clone();
    let count_label = ms(
        page.locale,
        if server.transport == McpTransport::Stdio {
            "detailEnvCount"
        } else {
            "detailHeadersCount"
        },
    );
    let mut copy_button = view()
        .test_id("mcp-detail-copy")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "copyCommand"))
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .px(px(8.))
        .cursor_pointer()
        .tooltip(chrome::tip(ms(page.locale, "copyCommand")))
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
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(copy_color)
        .child(crate::icons::icon(
            if copied { "check" } else { "copy" },
            11.,
            copy_color,
        ))
        .child(text(copy_label));
    if !copied {
        copy_button = copy_button.hover(move |s| {
            s.bg(Token::PanelHover.color(mode))
                .border_color(Token::Edge.color(mode))
        });
    }
    let root = view()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .text_size(px(11.))
        .line_height(px(14.))
        .child(
            view()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    view()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(ms(page.locale, "detailConnectionTitle"))),
                )
                .child(
                    copy_button.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        if code.is_empty() {
                            return;
                        }
                        // 回话只有被平台拒了才说明没写进去；等它是为了让 must_use 的回话落地。
                        let answer = set_clipboard_text(code.clone());
                        cx.spawn_with(|_cx| async move {
                            answer.await;
                        });
                        crate::events::toast(
                            ms(page.locale, "copiedToast"),
                            crate::events::ToastTone::Success,
                        );
                        page.state.endpoint_copied = true;
                        page.state.endpoint_copy_epoch =
                            page.state.endpoint_copy_epoch.wrapping_add(1);
                        let epoch = page.state.endpoint_copy_epoch;
                        cx.spawn_with(move |cx| async move {
                            timer(std::time::Duration::from_millis(1600)).await;
                            cx.update(|page| {
                                if page.state.endpoint_copy_epoch == epoch {
                                    page.state.endpoint_copied = false;
                                    cx.notify();
                                }
                            });
                        });
                        cx.notify();
                    })),
                ),
        )
        .child(
            view()
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .text_size(px(10.))
                .line_height(px(16.))
                .font_family(MONO_FONT)
                // Kit 三行截断；nsh 没有行数钳制，用三行的高度硬裁。
                .max_h(px(48.))
                .overflow_hidden()
                .child(text(endpoint)),
        );
    let mut root = root;
    if !chips.is_empty() || timeout.is_some() {
        let chip = |id: String, label: String| {
            view()
                .test_id(&id)
                .label(label.clone())
                .flex()
                .items_center()
                .justify_center()
                .max_w(relative(1.))
                .h(px(22.))
                .px(px(7.))
                .rounded(px(6.))
                .border_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .font_family(MONO_FONT)
                .child(text(label).truncate())
        };
        root = root.child(
            view()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(5.))
                .text_size(px(10.))
                .text_color(Token::FgMuted.color(mode))
                .children((!chips.is_empty()).then(|| {
                    view()
                        .test_id("mcp-detail-keys-label")
                        .font_weight(FontWeight::MEDIUM)
                        .child(text(count_label))
                        .into_element()
                }))
                .children(
                    chips
                        .into_iter()
                        .enumerate()
                        .map(|(index, key)| chip(format!("mcp-detail-key-{index}"), key))
                        .map(|chip| chip.into_element()),
                )
                .children(timeout.map(|secs| {
                    chip("mcp-detail-timeout".into(), format!("timeout {secs}s")).into_element()
                })),
        );
    }
    let mut track = crate::slide_switch::track("mcp-detail-route", routed, false, mode)
        .accessibility_state(toggled(routed))
        .label(ms(page.locale, "callsRouteToggle"));
    if locked {
        track = track.opacity(0.45).cursor(nsh_core::Cursor::Default);
    } else {
        track = track.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            actions::set_route(page, &name, !routed, cx);
            cx.notify();
        }));
    }
    root = root.child(
        view()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(mode))
            .child(crate::icons::icon("server", 13., Token::FgMuted.color(mode)))
            .child(
                view()
                    .font_weight(FontWeight::MEDIUM)
                    .child(text(ms(page.locale, "callsRouteToggle"))),
            )
            .child(
                view()
                    .test_id("mcp-detail-route-pill")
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
                    .bg(if routed { Token::AccentSoft } else { Token::Well }.color(mode))
                    .child(text(ms(
                        page.locale,
                        if routed {
                            "callsRouteOn"
                        } else {
                            "callsRouteOff"
                        },
                    ))),
            )
            .child(view().flex_1())
            .child(track),
    );
    if locked {
        root = root.child(
            view()
                .text_size(px(10.))
                .text_color(Token::FgFaint.color(mode))
                .child(text(ms(page.locale, "callsRouteSseHint"))),
        );
    }
    root.into_element()
}
