//! 台账上方的提醒件：同步失败条（单条 / 多条可展开）、发现条（纳管 / 丢弃 / 全部
//! 导入 / 展开）和批量管理胶囊（全选、清除、启用、暂停、删除、退出）。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    state_filters::filtered_found,
    view::{McpPage, PageCx, expanded_state},
};
use crate::{chrome, theme::{MONO_FONT, Token}};

pub(super) fn warnings_retry(page: &McpPage, cx: &PageCx) -> View {
    let mode = crate::theme::mode().get();
    view()
        .test_id("mcp-warnings-retry")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "warningsRetrySync"))
        .flex_shrink_0()
        .cursor_pointer()
        .font_weight(FontWeight::MEDIUM)
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(Token::WarnBorder.color(mode))
        .bg(Token::Card.color(mode))
        .text_size(px(10.))
        .text_color(Token::Warn.color(mode))
        .child(text(ms(page.locale, "warningsRetrySync")))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.sync_all(cx);
            cx.notify();
        }))
}

pub(super) fn warning_strip(page: &McpPage, cx: &PageCx) -> AnyElement {
    let warnings = &page.state.warnings;
    if warnings.is_empty() {
        return view().into_element();
    }
    let mode = crate::theme::mode().get();
    let m = mode;
    let warn = Token::Warn.color(m);
    let (bg, border) = if m.is_light() {
        (Token::WarnBg.color(m), Token::WarnBorder.color(m))
    } else {
        (warn.opacity(0.08), warn.opacity(0.28))
    };
    if warnings.len() == 1 {
        let warning = &warnings[0];
        return view()
            .test_id("mcp-warnings-banner")
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .child(crate::icons::icon("alertTriangle", 14., Token::Warn.color(mode)))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .text_color(Token::Warn.color(mode))
                    .child(text(format!(
                        "{} · [{}] {}",
                        ms(page.locale, "warningsTitle"),
                        warning.agent_id,
                        warning.message
                    ))),
            )
            .child(warnings_retry(page, cx))
            .into_element();
    }
    let mut group = view()
        .test_id("mcp-warnings-banner")
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .overflow_hidden()
        .child(
            view()
                .test_id("mcp-warnings-toggle")
                .role(AccessibilityRole::Button)
                .accessibility_state(expanded_state(page.state.warnings_expanded))
                .label(ms(page.locale, "warningsTitle"))
                .cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(36.))
                .px(px(12.))
                .child(crate::icons::icon("alertTriangle", 14., Token::Warn.color(mode)))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Warn.color(mode))
                        .child(text(ms(page.locale, "warningsTitle"))),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(Token::Warn.color(mode))
                        .font_family(MONO_FONT)
                        .child(text(warnings.len().to_string())),
                )
                .child(view().flex_1())
                .child(warnings_retry(page, cx))
                .child(crate::icons::icon(
                    if page.state.warnings_expanded {
                        "chevronUp"
                    } else {
                        "chevronDown"
                    },
                    12.,
                    Token::Warn.color(mode),
                ))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.warnings_expanded = !page.state.warnings_expanded;
                    cx.notify();
                })),
        );
    if page.state.warnings_expanded {
        let mut list = view()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .pt(px(4.))
            .pb(px(8.))
            .border_t_1()
            .border_color(border);
        for warning in warnings {
            // Kit 两行截断；nsh 用两行高度硬裁。
            list = list.child(
                view()
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(mode))
                    .line_height(px(16.))
                    .max_h(px(32.))
                    .overflow_hidden()
                    .child(text(format!("[{}] {}", warning.agent_id, warning.message))),
            );
        }
        group = group.child(list);
    }
    group.into_element()
}

pub(super) fn found_strip(page: &McpPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let items = filtered_found(&page.state.found, &page.state.search);
    let mut names: Vec<String> = Vec::new();
    for item in &items {
        if !names.contains(&item.agent_name) {
            names.push(item.agent_name.clone());
        }
    }
    let suffix = if items.is_empty() {
        ms(page.locale, "foundEmptyHint").to_string()
    } else if names.is_empty() {
        ms(page.locale, "discoveryLosslessHint").to_string()
    } else {
        let listed = names
            .iter()
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        let more = if names.len() > 2 {
            format!("{}{}", ms(page.locale, "foundMoreAgents"), names.len() - 2)
        } else {
            String::new()
        };
        format!(
            "{} {}{} · {}",
            ms(page.locale, "foundAgentsPrefix"),
            listed,
            more,
            ms(page.locale, "discoveryLosslessHint")
        )
    };
    let mut banner = view()
        .test_id("mcp-found-banner")
        .flex()
        .flex_col()
        .w_full()
        .mt(px(-6.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::AccentSoftEdge.color(mode))
        .bg(Token::Card.color(mode))
        .overflow_hidden()
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(40.))
                .pl(px(12.))
                .pr(px(10.))
                .child(crate::icons::icon("scan", 14., Token::Accent.color(mode)))
                .child(
                    view()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(mode))
                        .child(text(ms(page.locale, "foundLabel"))),
                )
                .child(
                    view()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(20.))
                        .min_w(px(20.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .bg(Token::AccentSoft.color(mode))
                        .text_size(px(10.))
                        .text_color(Token::AccentFg.color(mode))
                        .child(text(items.len().to_string())),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(suffix)),
                )
                .children((items.len() > 1).then(|| {
                    view()
                        .test_id("mcp-adopt-all")
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(26.))
                        .px(px(10.))
                        .rounded(px(7.))
                        .bg(Token::Accent.color(mode))
                        .text_size(px(10.))
                        .text_color(Token::OnAccent.color(mode))
                        .child(text(ms(page.locale, "adoptAllBtn")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.adopt_all_found(cx);
                            cx.notify();
                        }))
                        .into_element()
                }))
                .child(
                    view()
                        .test_id("mcp-found-toggle")
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_size(px(10.))
                        .text_color(Token::Fg.color(mode))
                        .child(text(if page.state.found_open {
                            ms(page.locale, "foundCollapse")
                        } else {
                            ms(page.locale, "foundExpand")
                        }))
                        .child(crate::icons::icon(
                            if page.state.found_open {
                                "chevronDown"
                            } else {
                                "chevronRight"
                            },
                            11.,
                            Token::FgMuted.color(mode),
                        ))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.state.found_open_chosen = true;
                            page.state.found_open = !page.state.found_open;
                            cx.notify();
                        })),
                ),
        );
    if page.state.found_open {
        if items.is_empty() {
            banner = banner.child(
                view()
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .px(px(12.))
                    .py(px(8.))
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(text(ms(page.locale, "foundEmptyHint"))),
            );
        } else {
            let mut rows = view()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .p(px(4.));
            for found in &items {
                let slug = format!("{}-{}", found.agent_id, found.server.name);
                let adopt_agent = found.agent_id.clone();
                let adopt_name = found.server.name.clone();
                let drop_agent = found.agent_id.clone();
                let drop_name = found.server.name.clone();
                rows = rows.child(
                    view()
                        .test_id(&format!("mcp-found-{slug}"))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(36.))
                        .pl(px(8.))
                        .pr(px(4.))
                        .rounded(px(8.))
                        .child(
                            view()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Token::Fg.color(mode))
                                .child(text(found.server.name.clone())),
                        )
                        .child(
                            view()
                                .text_size(px(10.))
                                .text_color(Token::FgMuted.color(mode))
                                .child(text(format!(
                                    "{} · {}",
                                    found.agent_name,
                                    found.server.transport.as_str().to_uppercase()
                                ))),
                        )
                        .child(view().flex_1())
                        .child(
                            view()
                                .test_id(&format!("mcp-adopt-{slug}"))
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(26.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .bg(Token::Accent.color(mode))
                                .text_size(px(10.))
                                .text_color(Token::OnAccent.color(mode))
                                .child(text(ms(page.locale, "adoptBtn")))
                                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                    page.adopt_found_server(&adopt_agent, &adopt_name, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            view()
                                .test_id(&format!("mcp-drop-found-{slug}"))
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(26.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(Token::Border.color(mode))
                                .text_size(px(10.))
                                .text_color(Token::FgMuted.color(mode))
                                .child(text(ms(page.locale, "dropFoundBtn")))
                                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                    page.drop_found_server(&drop_agent, &drop_name, cx);
                                    cx.notify();
                                })),
                        ),
                );
            }
            banner = banner.child(rows);
        }
    }
    banner.into_element()
}

pub(super) fn batch_bar(page: &McpPage, visible: &[usize], cx: &PageCx) -> AnyElement {
    let count = page.state.selected_names.len();
    let mode = crate::theme::mode().get();
    let all = !visible.is_empty()
        && visible.iter().all(|&i| {
            page.state
                .selected_names
                .contains(&page.state.servers[i].name)
        });
    let divider = view()
        .h(px(16.))
        .w(px(1.))
        .mx(px(2.))
        .bg(Token::BorderSoft.color(mode));
    let mut bar = view()
        .test_id("mcp-batch-pill")
        .bind_opacity(&page.batch_entrance.alpha)
        .bind_translate_y(&page.batch_entrance.drop)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .flex_wrap()
        .max_w(relative(1.))
        .pl(px(6.))
        .pr(px(8.))
        .py(px(6.))
        .rounded(px(999.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .text_size(px(11.))
        .line_height(px(14.))
        .child(
            view()
                .flex_shrink_0()
                .px(px(10.))
                .py(px(3.))
                .rounded(px(999.))
                .bg(Token::Accent.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::OnAccent.color(mode))
                .child(text(format!(
                    "{} {}",
                    ms(page.locale, "batchSelectedCount"),
                    count
                ))),
        );
    for (id, key) in [
        ("mcp-batch-select-all", "batchSelectAll"),
        ("mcp-batch-clear", "batchClear"),
        ("mcp-batch-enable", "batchEnable"),
        ("mcp-batch-pause", "batchPause"),
        ("mcp-batch-delete", "batchDelete"),
    ] {
        let enabled = id == "mcp-batch-select-all" || count > 0;
        let danger = id == "mcp-batch-delete";
        let mut slot = view()
            .test_id(id)
            .role(AccessibilityRole::Button)
            .label(ms(page.locale, key))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(5.))
            .h(px(26.))
            .px(px(9.))
            .rounded(px(999.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if danger { Token::DangerFg } else { Token::Fg }.color(mode))
            .children((id == "mcp-batch-select-all").then(|| {
                crate::icons::icon(
                    if all { "squareCheck" } else { "square" },
                    12.,
                    Token::FgMuted.color(mode),
                )
            }))
            .children(danger.then(|| {
                crate::icons::icon("trash", 12., Token::DangerFg.color(mode))
            }))
            .child(text(ms(page.locale, key)));
        if enabled {
            slot = slot
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(if danger {
                        Token::DangerBg
                    } else {
                        Token::PanelHover
                    }
                    .color(mode))
                })
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    batch_action(page, id, cx);
                    cx.notify();
                }));
        } else {
            slot = slot.opacity(0.45).cursor(nsh_core::Cursor::Default);
        }
        if id == "mcp-batch-enable" {
            bar = bar.child(divider.clone());
        }
        bar = bar.child(slot);
    }
    bar = bar.child(divider).child(
        view()
            .test_id("mcp-batch-done")
            .role(AccessibilityRole::Button)
            .label(ms(page.locale, "batchDoneBtn"))
            .cursor_pointer()
            .tooltip(chrome::tip(ms(page.locale, "batchDoneBtn")))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .flex()
            .items_center()
            .justify_center()
            .h(px(26.))
            .px(px(8.))
            .rounded(px(999.))
            .child(crate::icons::icon("x", 13., Token::FgMuted.color(mode)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.state.selection_mode = false;
                page.state.selected_names.clear();
                cx.notify();
            })),
    );
    view()
        .test_id("mcp-batch-bar")
        .absolute()
        .bottom(px(14.))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(bar)
        .into_element()
}

fn batch_action(page: &mut McpPage, id: &'static str, cx: &PageCx) {
    match id {
        "mcp-batch-select-all" => {
            page.state.selected_names = page
                .state
                .visible_server_indices()
                .into_iter()
                .map(|i| page.state.servers[i].name.clone())
                .collect();
        }
        "mcp-batch-clear" => page.state.selected_names.clear(),
        "mcp-batch-enable" => page.batch_set_paused(false, cx),
        "mcp-batch-pause" => page.batch_set_paused(true, cx),
        "mcp-batch-delete" => {
            let names = page.state.selected_names.clone();
            let locale = page.locale;
            crate::dialog::Confirm {
                title: ms(locale, "batchDeleteConfirmTitle"),
                body: ms(locale, "batchDeleteConfirmBody"),
                ok: ms(locale, "batchDeleteConfirmOk"),
            }
            .open(cx, move |page, cx| {
                // 确认卡开着的时候勾选可能变了：只删确认过的那一批（Kit 的守卫）。
                if names == page.state.selected_names {
                    page.batch_remove_selected(cx);
                }
            });
        }
        _ => {}
    }
}
