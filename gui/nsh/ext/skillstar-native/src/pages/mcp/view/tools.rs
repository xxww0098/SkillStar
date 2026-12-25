//! 详情抽屉的工具区：探测徽章、探测按钮、已发现的工具列表（勾选即禁用该工具）。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    types::{DiscoveredTool, McpServerRecord},
    view::{McpPage, McpPageState, PageCx, toggled},
};
use crate::{
    chrome,
    i18n::Locale,
    pages::mcp::{actions, detail_helpers::unsupported_tools_agents},
    theme::{MONO_FONT, Token},
};

const TOOL_ROW_HEIGHT: f32 = 32.;
const TOOL_VIEWPORT_HEIGHT: f32 = 166.;

/// 探测徽章：等待中转灰点，有结果亮绿 / 红并给数量；`detail` 档再带耗时。
/// 入参是状态快照：列表的行闭包拿不到整页。
pub(super) fn probe_badge(
    state: &McpPageState,
    locale: Locale,
    name: &str,
    detail: bool,
) -> Option<View> {
    let pending = state.probing.contains(name);
    let result = state.probe_results.get(name);
    let label = if pending {
        ms(locale, "probingShort")
    } else {
        let check = result?;
        if check.ok {
            let count = format!("{} {}", check.tools.len(), ms(locale, "toolsUnit"));
            if detail {
                format!("{count} · {}ms", check.duration_ms)
            } else {
                count
            }
        } else {
            ms(locale, "probeFailedLabel")
        }
    };
    // 复测时详情保留上次结果的颜色，列表只显示当前进度。
    let verdict = result.filter(|_| detail || !pending).map(|r| r.ok);
    let (dot, ink, bg, border) = match verdict {
        Some(true) => (Token::Ok, Token::Ok, Token::OkBg, Token::OkBorder),
        Some(false) => (
            Token::Danger,
            Token::DangerFg,
            Token::DangerBg,
            Token::DangerBorder,
        ),
        None => (Token::Warn, Token::Warn, Token::WarnBg, Token::WarnBorder),
    };
    let mode = crate::theme::mode().get();
    let badge_id = if detail {
        "mcp-detail-probe-status".to_owned()
    } else {
        format!("mcp-status-{name}")
    };
    let mut badge = view()
        .test_id(&badge_id)
        .label(label.clone())
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(20.))
        .gap(px(5.))
        .px(px(7.))
        .rounded(px(if detail { 999. } else { 6. }))
        .border_1()
        .border_color(border.color(mode))
        .bg(bg.color(mode))
        .text_size(px(10.))
        .line_height(px(13.))
        .text_color(ink.color(mode))
        .font_weight(if detail {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        });
    if !detail {
        badge = badge.child(view().size(px(6.)).rounded_full().bg(dot.color(mode)));
    }
    Some(badge.child(text(label)))
}

fn probe_button(page: &McpPage, name: &str, pending: bool, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let name = name.to_owned();
    let ink = Token::FgMuted.color(mode);
    let mut button = view()
        .test_id("mcp-btn-probe")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "btnProbe"))
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(10.))
        .rounded(px(7.))
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .child(if pending {
            crate::icons::spin("probe-spin".into(), "refresh", 12., ink)
        } else {
            crate::icons::icon("refresh", 12., ink)
        })
        .child(text(ms(
            page.locale,
            if pending { "probing" } else { "btnProbe" },
        )));
    if pending {
        button = button.opacity(0.65).cursor(nsh_core::Cursor::Default);
    } else {
        button = button
            .test_id("mcp-detail-probe")
            .cursor_pointer()
            .hover(move |s| {
                s.bg(Token::PanelHover.color(mode))
                    .border_color(Token::Edge.color(mode))
            })
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                actions::probe_one(page, &name, cx);
                cx.notify();
            }));
    }
    button.flex_shrink_0().into_element()
}

/// 工具区：徽章 + 探测按钮，结果列表套在定高的小滚动窗里（Kit 的 `mcp-tools-list`）。
pub(super) fn tool_section(page: &McpPage, server: &McpServerRecord, cx: &PageCx) -> View {
    let mode = crate::theme::mode().get();
    let pending = page.state.probing.contains(&server.name);
    let result = page.state.probe_results.get(&server.name);
    let mut root = view()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .line_height(px(14.))
        .text_size(px(11.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(ms(page.locale, "toolsSectionTitle")))
                .children(
                    probe_badge(&page.state, page.locale, &server.name, true)
                        .map(|pill| pill.into_element()),
                )
                .child(view().flex_1().min_w(px(0.)))
                .child(probe_button(page, &server.name, pending, cx)),
        );
    if result.is_none() && !pending {
        root = root.child(
            view()
                .line_height(px(17.))
                .text_color(Token::FgMuted.color(mode))
                .child(text(ms(page.locale, "detailUnprobedHint"))),
        );
    }
    if !server.disabled_tools.is_empty() || result.is_some_and(|r| r.ok) {
        // 不支持关工具的提示会来去（抽屉里勾一下智能体）：占自己的区域，不参与这一列里无键
        // 兄弟的对位（[`Cx::transient`]）——直接做兄弟的话它一出现，下面的工具列表就被顶到
        // 别的节点上整块重来，滚回顶上。
        let server = server.clone();
        root = root.child(cx.transient(move |page, _cx| {
            let unsupported = unsupported_tools_agents(&server, &page.state.agents);
            (!unsupported.is_empty()).then(|| {
                chrome::warning_alert(
                    mode,
                    "mcp-detail-tools-unsupported",
                    &format!(
                        "{}{}",
                        ms(page.locale, "detailToolsUnsupportedHint"),
                        unsupported.join(", ")
                    ),
                )
            })
        }));
    }
    let Some(check) = result else {
        return root;
    };
    if !check.ok {
        let error = check
            .error
            .clone()
            .unwrap_or_else(|| ms(page.locale, "probeFailedLabel"));
        return root.child(chrome::error_alert(mode, "mcp-detail-probe-error", &error));
    }
    let mut tools = view()
        .flex()
        .flex_col()
        .gap(px(6.))
        .text_color(Token::FgMuted.color(mode));
    if !check.server_name.is_empty() {
        tools = tools.child(
            view()
                .text_size(px(10.))
                .line_height(px(13.))
                .min_w(px(0.))
                .child(text(
                    format!("{} {}", check.server_name, check.server_version)
                        .trim()
                        .to_owned(),
                )
                .truncate()
                .font_family(MONO_FONT)),
        );
    }
    if check.tools.is_empty() {
        return root.child(tools.child(text(ms(page.locale, "detailToolsEmpty"))));
    }
    let name = server.name.clone();
    let disabled = server.disabled_tools.clone();
    let count = check.tools.len();
    // 行闭包要活过这次渲染：行数据快照与句柄克隆一份再 move 进去。
    let snapshot = std::rc::Rc::new((name, disabled, page.state.probe_results.clone()));
    let row_cx = cx.clone();
    // 格子的内容只构建一次：行闭包回 `dynamic`，在里面响应式地读 `at.index()`。
    let render = move |at: Position| {
        let snapshot = snapshot.clone();
        let row_cx = row_cx.clone();
        dynamic(move || {
            let (name, disabled, results) = &*snapshot;
            let tool = results
                .get(name)
                .and_then(|result| result.tools.get(at.index()));
            match tool {
                Some(tool) => tool_row(&row_cx, name, tool, !disabled.contains(&tool.name)),
                None => view().into_element(),
            }
        })
    };
    root.child(tools.child(
        view()
            .test_id("mcp-tools-list")
            .w_full()
            .h(px((count as f32 * TOOL_ROW_HEIGHT + 6.).min(TOOL_VIEWPORT_HEIGHT)))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(Token::BorderSoft.color(mode))
            .bg(Token::Well.color(mode))
            .p(px(2.))
            .child(
                list(count, render)
                    .estimated_item_size(px(TOOL_ROW_HEIGHT))
                    .size_full(),
            ),
    ))
}

fn tool_row(cx: &PageCx, name: &str, tool: &DiscoveredTool, enabled: bool) -> AnyElement {
    let mode = crate::theme::mode().get();
    let server = name.to_owned();
    let key = tool.name.clone();
    let mut row = view()
        .test_id(&format!("mcp-tool-row-{key}"))
        .role(AccessibilityRole::Checkbox)
        .accessibility_state(toggled(enabled))
        .label(key.clone())
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(TOOL_ROW_HEIGHT))
        .w_full()
        .rounded(px(6.))
        .px(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .child(
            view()
                .test_id(&format!("mcp-tool-{key}"))
                .flex()
                .flex_shrink_0()
                .child(crate::icons::icon(
                    if enabled { "squareCheck" } else { "square" },
                    13.,
                    if enabled {
                        Token::Accent
                    } else {
                        Token::FgFaint
                    }
                    .color(mode),
                )),
        )
        .child(
            view()
                .text_size(px(10.))
                .font_family(MONO_FONT)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if enabled { Token::Fg } else { Token::FgFaint }.color(mode))
                .max_w(relative(1.))
                .child(text(key.clone()).truncate()),
        )
        .child(
            view()
                .text_size(px(10.))
                .text_color(Token::FgMuted.color(mode))
                .flex_1()
                .min_w(px(0.))
                .child(text(tool.description.clone()).truncate()),
        );
    if !tool.description.is_empty() {
        row = row.tooltip(chrome::tip(format!("{key}: {}", tool.description)));
    }
    row.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
        actions::toggle_tool(page, &server, &key, cx);
        cx.notify();
    }))
    .into_element()
}
