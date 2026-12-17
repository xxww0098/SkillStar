use super::*;
use crate::{
    chrome::{error_alert, warning_alert},
    pages::mcp::{actions, detail_helpers::unsupported_tools_agents, types::DiscoveredTool},
};

const TOOL_ROW_HEIGHT: f32 = 32.;
const TOOL_VIEWPORT_HEIGHT: f32 = 166.;

impl McpPage {
    pub(super) fn probe_badge(&self, name: &str, detail: bool) -> Option<Stateful<Div>> {
        let pending = self.state.probing.contains(name);
        let result = self.state.probe_results.get(name);
        let label = if pending {
            ms(self.locale, "probingShort")
        } else {
            let check = result?;
            if check.ok {
                let count = format!("{} {}", check.tools.len(), ms(self.locale, "toolsUnit"));
                if detail {
                    format!("{count} · {}ms", check.duration_ms)
                } else {
                    count
                }
            } else {
                ms(self.locale, "probeFailedLabel")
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
        let m = self.mode;
        Some(
            div()
                .id(if detail {
                    "mcp-detail-probe-status".to_owned()
                } else {
                    format!("mcp-status-{name}")
                })
                .aria_label(label.clone())
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(20.))
                .gap(px(5.))
                .px(px(7.))
                .rounded(px(if detail { 999. } else { 6. }))
                .border_1()
                .border_color(border.color(m))
                .bg(bg.color(m))
                .text_size(px(10.))
                .line_height(px(13.))
                .text_color(ink.color(m))
                .font_weight(if detail {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .when(!detail, |el| {
                    el.child(div().size(px(6.)).rounded_full().bg(dot.color(m)))
                })
                .child(label),
        )
    }

    fn probe_button(&self, name: &str, pending: bool, cx: &Context<Self>) -> AnyElement {
        let mode = self.mode;
        let name = name.to_owned();
        let ink = Token::FgMuted.color(mode);
        div()
            .id("mcp-detail-probe")
            .flex()
            .flex_shrink_0()
            .child(
                div()
                    .id("mcp-btn-probe")
                    .role(Role::Button)
                    .aria_label(ms(self.locale, "btnProbe"))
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
                    .when(pending, |el| el.opacity(0.65).cursor_default())
                    .when(!pending, |el| {
                        el.cursor_pointer()
                            .hover(move |s| {
                                s.bg(Token::PanelHover.color(mode))
                                    .border_color(Token::Edge.color(mode))
                            })
                            .on_click(cx.listener(move |page, _, _, cx| {
                                actions::probe_one(page, &name, cx);
                                cx.notify();
                            }))
                    })
                    .child(if pending {
                        crate::icons::spin("probe-spin".into(), "refresh", 12., ink, cx)
                    } else {
                        crate::icons::icon("refresh", 12., ink)
                    })
                    .child(ms(
                        self.locale,
                        if pending { "probing" } else { "btnProbe" },
                    ))
                    .test_support(),
            )
            .test_support()
            .into_any_element()
    }

    pub(super) fn tool_section(&self, server: &McpServerRecord, cx: &mut Context<Self>) -> Div {
        let mode = self.mode;
        let pending = self.state.probing.contains(&server.name);
        let result = self.state.probe_results.get(&server.name);
        let mut root = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(10.))
            .line_height(px(14.))
            .text_size(px(11.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ms(self.locale, "toolsSectionTitle"))
                    .children(
                        self.probe_badge(&server.name, true)
                            .map(|pill| pill.test_support()),
                    )
                    .child(div().flex_1().min_w(px(0.)))
                    .child(self.probe_button(&server.name, pending, cx)),
            );
        if result.is_none() && !pending {
            root = root.child(
                div()
                    .line_height(px(17.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(ms(self.locale, "detailUnprobedHint")),
            );
        }
        if !server.disabled_tools.is_empty() || result.is_some_and(|r| r.ok) {
            let unsupported = unsupported_tools_agents(server, &self.state.agents);
            if !unsupported.is_empty() {
                root = root.child(warning_alert(
                    mode,
                    "mcp-detail-tools-unsupported",
                    &format!(
                        "{}{}",
                        ms(self.locale, "detailToolsUnsupportedHint"),
                        unsupported.join(", ")
                    ),
                ));
            }
        }
        let Some(check) = result else { return root };
        if !check.ok {
            let error = check
                .error
                .clone()
                .unwrap_or_else(|| ms(self.locale, "probeFailedLabel"));
            return root.child(error_alert(mode, "mcp-detail-probe-error", &error));
        }
        let mut tools = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_color(Token::FgMuted.color(mode));
        if !check.server_name.is_empty() {
            tools = tools.child(
                div()
                    .font_family(component::Theme::global(cx).mono_font_family.clone())
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .truncate()
                    .child(
                        format!("{} {}", check.server_name, check.server_version)
                            .trim()
                            .to_owned(),
                    ),
            );
        }
        if check.tools.is_empty() {
            return root.child(tools.child(ms(self.locale, "detailToolsEmpty")));
        }
        let name = server.name.clone();
        let disabled = server.disabled_tools.clone();
        let count = check.tools.len();
        let list = uniform_list(
            format!("mcp-tools-{name}"),
            count,
            cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|index| {
                        let tool = page.state.probe_results.get(&name)?.tools.get(index)?;
                        Some(page.tool_row(&name, tool, !disabled.contains(&tool.name), cx))
                    })
                    .collect()
            }),
        )
        .size_full();
        root.child(
            tools.child(
                div()
                    .id("mcp-tools-list")
                    .w_full()
                    .h(px(
                        (count as f32 * TOOL_ROW_HEIGHT + 6.).min(TOOL_VIEWPORT_HEIGHT)
                    ))
                    .overflow_hidden()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .bg(Token::Well.color(mode))
                    .p(px(2.))
                    .child(list)
                    .test_support(),
            ),
        )
    }

    fn tool_row(
        &self,
        name: &str,
        tool: &DiscoveredTool,
        enabled: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let m = self.mode;
        let server = name.to_owned();
        let key = tool.name.clone();
        div()
            .id(format!("mcp-tool-row-{key}"))
            .role(Role::CheckBox)
            .aria_label(key.clone())
            .aria_toggled(enabled.into())
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(TOOL_ROW_HEIGHT))
            .w_full()
            .rounded(px(6.))
            .px(px(6.))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .when(!tool.description.is_empty(), |row| {
                row.tooltip(crate::chrome::tip(format!("{key}: {}", tool.description)))
            })
            .child(
                div()
                    .id(format!("mcp-tool-{key}"))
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
                        .color(m),
                    ))
                    .test_support(),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .font_family(component::Theme::global(cx).mono_font_family.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if enabled { Token::Fg } else { Token::FgFaint }.color(m))
                    .max_w_full()
                    .truncate()
                    .child(key.clone()),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(Token::FgMuted.color(m))
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .child(tool.description.clone()),
            )
            .on_click(cx.listener(move |page, _, _, cx| {
                actions::toggle_tool(page, &server, &key);
                cx.notify();
            }))
            .test_support()
    }
}
