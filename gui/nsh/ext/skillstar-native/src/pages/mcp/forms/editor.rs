//! 服务编辑器弹窗：粘贴导入 / 手工表单两种进入方式，stdio 与 http 各一套字段，
//! 高级区（路由开关 + 启动超时）折叠。头尾固定，字段区超长时滚动。

use nsh_core::prelude::*;

use super::super::{
    forms,
    view::{EditAddMode, McpPage, PageCx},
};
use crate::{
    chrome,
    chrome::field::{Field, field},
    i18n::Locale,
    pages::mcp::{detail_helpers, mcp_strings::ms, types::McpTransport},
    theme::{ThemeMode, Token},
};

fn draft_field(
    cx: &PageCx,
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    change: impl Fn(&mut McpPage, String) + 'static,
) -> Field<McpPage> {
    field(cx, id, value, placeholder, move |page, value, _| {
        change(page, value);
        page.state.editor_error = None;
    })
}

pub(super) fn editor_label(page: &McpPage, key: &str, mode: ThemeMode) -> View {
    view()
        .text_size(px(10.))
        .line_height(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::FgMuted.color(mode))
        .child(text(ms(page.locale, key)))
}

pub(super) fn editor_input(
    page: &McpPage,
    id: &'static str,
    label: &str,
    input: Field<McpPage>,
    mode: ThemeMode,
) -> View {
    view()
        .flex()
        .flex_col()
        .gap(px(5.))
        .flex_shrink_0()
        .min_w(px(0.))
        .child(editor_label(page, label, mode))
        .child(
            view()
                .font_family(crate::theme::MONO_FONT)
                .text_size(px(11.))
                .child(forms::form_row(
                    id,
                    input.label(ms(page.locale, label)).compact_code(),
                    false,
                    mode,
                )),
        )
}

fn editor_routing(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let draft = &page.state.editor_draft;
    let locked = detail_helpers::route_locked(draft);
    let on = detail_helpers::route_on(draft);
    let locale = page.locale;
    let hint = if locked {
        ms(locale, "callsRouteSseHint")
    } else if let Some(status) = &page.state.calls.router_status {
        crate::pages::mcp::mcp_strings::msf(
            locale,
            "callsRouteHint",
            &[("port", &status.port.to_string())],
        )
    } else {
        ms(locale, "callsRouteHintNoPort")
    };
    view()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Well.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(11.))
                .child(crate::icons::icon(
                    "server",
                    13.,
                    if on { Token::AccentFg } else { Token::FgMuted }.color(mode),
                ))
                .child(
                    view()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(ms(locale, "callsRouteToggle"))),
                )
                .children(locked.then(|| {
                    view()
                        .flex_shrink_0()
                        .text_size(px(10.))
                        .text_color(Token::FgFaint.color(mode))
                        .child(text(ms(locale, "callsRouteOff")))
                        .into_element()
                }))
                .child(
                    crate::slide_switch::track("mcp-editor-route", on, false, mode)
                        .label(ms(locale, "callsRouteToggle"))
                        .accessibility_state(AccessibilityState {
                            checked: Some(if on {
                                nsh_core::Checked::True
                            } else {
                                nsh_core::Checked::False
                            }),
                            ..AccessibilityState::default()
                        })
                        .when(locked, |s| s.opacity(0.45).cursor(nsh_core::Cursor::Default))
                        .when(!locked, |s| {
                            s.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                page.state.editor_draft.route ^= true;
                                page.state.editor_error = None;
                                cx.notify();
                            }))
                        }),
                ),
        )
        .child(
            view()
                .text_size(px(10.))
                .line_height(px(16.))
                .text_color(Token::FgMuted.color(mode))
                .child(text(hint)),
        )
}

fn editor_options(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let raw = &page.state.editor;
    let expanded = raw.advanced;
    let locale: Locale = page.locale;
    let mut summary = Vec::new();
    if detail_helpers::route_on(&page.state.editor_draft) {
        summary.push(ms(locale, "callsRouteOn"));
    }
    if !raw.timeout.trim().is_empty() {
        summary.push(format!("{}s", raw.timeout.trim()));
    }
    let summary_text = summary.join(" · ");
    let mut options = view()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(10.))
        .pt(px(10.))
        .border_t_1()
        .border_color(Token::BorderSoft.color(mode))
        .child(
            view()
                .test_id("mcp-editor-advanced-toggle")
                .role(AccessibilityRole::Button)
                .accessibility_state(AccessibilityState {
                    expanded: Some(expanded),
                    ..AccessibilityState::default()
                })
                .label(ms(locale, "modalAdvancedToggle"))
                .flex()
                .items_center()
                .h(px(26.))
                .px(px(6.))
                .rounded(px(7.))
                .gap(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .text_color(Token::FgMuted.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(11.))
                .child(crate::icons::icon(
                    if expanded {
                        "chevronDown"
                    } else {
                        "chevronRight"
                    },
                    12.,
                    Token::FgMuted.color(mode),
                ))
                .child(text(ms(locale, "modalAdvancedToggle")))
                .child(view().flex_1())
                .children((!expanded && !summary_text.is_empty()).then(|| {
                    view()
                        .text_size(px(10.))
                        .font_family(crate::theme::MONO_FONT)
                        .text_color(Token::AccentFg.color(mode))
                        .child(text(summary_text.clone()))
                        .into_element()
                }))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.editor.advanced ^= true;
                    cx.notify();
                })),
        );
    if expanded {
        options = options
            .child(editor_routing(page, cx, mode))
            .child(editor_input(
                page,
                "mcp-editor-timeout",
                "modalTimeoutLabel",
                draft_field(cx, "timeout", &raw.timeout, "30", |p, v| {
                    p.state.editor.timeout = v
                }),
                mode,
            ));
    }
    options
}

fn transport_tabs(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let mut tabs = view()
        .flex()
        .items_center()
        .gap(px(3.))
        .p(px(2.))
        .h(px(32.))
        .rounded(px(9.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Bg.color(mode));
    for tr in [McpTransport::Stdio, McpTransport::Http, McpTransport::Sse] {
        let active = page.state.editor_draft.transport == tr;
        let mut slot = view()
            .test_id(&format!("mcp-editor-transport-{}", tr.as_str()))
            .role(AccessibilityRole::Tab)
            .accessibility_state(AccessibilityState {
                selected: active,
                ..AccessibilityState::default()
            })
            .cursor_pointer()
            .flex()
            .h(px(26.))
            .px(px(10.))
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .text_size(px(10.))
            .font_family(crate::theme::MONO_FONT)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(Token::FgMuted.color(mode))
            .border_1()
            .border_color(transparent_black());
        if active {
            slot = slot
                .bg(Token::AccentSoft.color(mode))
                .border_color(Token::AccentSoftEdge.color(mode))
                .text_color(Token::AccentFg.color(mode));
        } else {
            slot = slot.hover(move |s| s.bg(Token::PanelHover.color(mode)));
        }
        tabs = tabs.child(
            slot.child(text(tr.as_str().to_uppercase()))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.set_editor_transport(tr);
                    cx.notify();
                })),
        );
    }
    view()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(5.))
        .child(editor_label(page, "modalTransportLabel", mode))
        .child(tabs)
}

fn add_modes(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let mut tabs = view()
        .flex()
        .flex_1()
        .gap(px(3.))
        .p(px(3.))
        .rounded(px(10.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Bg.color(mode));
    for (id, key, glyph, choice) in [
        ("mcp-add-mode-paste", "addModePaste", "clipboard", EditAddMode::Paste),
        ("mcp-add-mode-manual", "addModeManual", "sliders", EditAddMode::Manual),
    ] {
        let active = page.state.add_mode == choice;
        let mut slot = view()
            .test_id(id)
            .role(AccessibilityRole::Tab)
            .accessibility_state(AccessibilityState {
                selected: active,
                ..AccessibilityState::default()
            })
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(28.))
            .rounded(px(7.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .text_size(px(11.))
            .text_color(Token::FgMuted.color(mode))
            .font_weight(FontWeight::MEDIUM);
        if active {
            slot = slot
                .bg(Token::Card.color(mode))
                .border_color(Token::Border.color(mode))
                .text_color(Token::Fg.color(mode))
                .font_weight(FontWeight::SEMIBOLD);
        } else {
            slot = slot.hover(move |s| s.bg(Token::PanelHover.color(mode)));
        }
        tabs = tabs.child(
            slot.child(crate::icons::icon(
                glyph,
                13.,
                if active {
                    Token::AccentFg
                } else {
                    Token::FgMuted
                }
                .color(mode),
            ))
            .child(text(ms(page.locale, key)))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.add_mode = choice;
                page.state.editor_error = None;
                cx.notify();
            })),
        );
    }
    view().flex().flex_shrink_0().px(px(18.)).pt(px(12.)).child(tabs)
}

/// 编辑器弹窗的卡片。未接桥时保存只报错、不动台账。
pub(in crate::pages::mcp) fn editor_form(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let locale: Locale = page.locale;
    let draft = &page.state.editor_draft;
    let raw = &page.state.editor;
    let editing = page.state.editor_original.is_some();
    let paste = !editing && page.state.add_mode == EditAddMode::Paste;
    let mut panel = view()
        .test_id("mcp-editor")
        .min_h(px(0.))
        .flex_shrink(1.0)
        .flex()
        .flex_col()
        .child(forms::modal_header(
            page,
            cx,
            mode,
            ms(
                locale,
                if editing {
                    "modalEditTitle"
                } else {
                    "modalNewTitle"
                },
            ),
            "mcp-editor-close",
        ));
    if !editing {
        panel = panel.child(add_modes(page, cx, mode));
    }
    let error = || {
        page.state
            .editor_error
            .as_deref()
            .map(|msg| chrome::error_alert(mode, "mcp-editor-error", msg))
    };
    let mut col = view().flex().flex_col().gap(px(12.));
    if paste {
        col = col
            .gap(px(10.))
            .child(
                view()
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .text_color(Token::FgMuted.color(mode))
                    .flex_shrink_0()
                    .child(text(ms(locale, "modalPasteHintText"))),
            )
            .child(
                view()
                    .test_id("mcp-paste-input")
                    .flex()
                    .flex_shrink_0()
                    .min_h(px(140.))
                    .px(px(2.))
                    .py(px(10.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Bg.color(mode))
                    .font_family(crate::theme::MONO_FONT)
                    .child(
                        field(
                            cx,
                            "paste",
                            &raw.paste,
                            ms(locale, "modalPastePlaceholder"),
                            |p, v, _| {
                                p.state.editor.paste = v;
                                p.state.editor_error = None;
                                p.state.modal_info = None;
                            },
                        )
                        .compact_code()
                        .multiline(118.),
                    ),
            )
            .children(error());
    } else {
        col = col.children(
            page.state
                .modal_info
                .as_deref()
                .map(|hint| chrome::info_alert(mode, "mcp-modal-info", hint)),
        );
        col = col.child(
            view()
                .flex()
                .gap(px(12.))
                .items_end()
                .flex_shrink_0()
                .child(
                    editor_input(
                        page,
                        "mcp-editor-name",
                        "modalNameLabel",
                        draft_field(cx, "server-name", &draft.name, "", |p, v| {
                            p.state.editor_draft.name = v
                        }),
                        mode,
                    )
                    .flex_1(),
                )
                .child(transport_tabs(page, cx, mode)),
        );
        let mut fields = view().flex().flex_col().gap(px(10.)).flex_shrink_0();
        if draft.transport == McpTransport::Stdio {
            fields = fields
                .child(editor_input(
                    page,
                    "mcp-editor-command",
                    "modalCommandLabel",
                    draft_field(cx, "command", &draft.command, "", |p, v| {
                        p.state.editor_draft.command = v
                    }),
                    mode,
                ))
                .child(editor_input(
                    page,
                    "mcp-editor-args",
                    "modalArgsLabel",
                    draft_field(cx, "args", &raw.args, "", |p, v| p.state.editor.args = v)
                        .multiline(52.),
                    mode,
                ))
                .child(editor_input(
                    page,
                    "mcp-editor-env",
                    "modalEnvLabel",
                    draft_field(cx, "env", &raw.env, "", |p, v| p.state.editor.env = v)
                        .multiline(52.),
                    mode,
                ));
        } else {
            fields = fields
                .child(editor_input(
                    page,
                    "mcp-editor-url",
                    "modalUrlLabel",
                    draft_field(cx, "url", &draft.url, "", |p, v| {
                        p.state.editor_draft.url = v
                    }),
                    mode,
                ))
                .child(editor_input(
                    page,
                    "mcp-editor-headers",
                    "modalHeadersLabel",
                    draft_field(cx, "headers", &raw.headers, "", |p, v| {
                        p.state.editor.headers = v
                    })
                    .multiline(52.),
                    mode,
                ));
        }
        col = col.child(fields).child(editor_options(page, cx, mode));
    }
    // 字段区超长时自己滚（Kit 的 `mcp-editor-fields` 是滚动容器）。`flex_shrink(1)`：卡顶到
    // 窗口给的上限时它让位（GPUI 默认 `flex-shrink: 1`，nsh 默认 0）。
    panel = panel.child(
        crate::chrome::scroller()
            .test_id("mcp-editor-fields")
            .min_h(px(0.))
            .max_h(px(440.))
            .flex_shrink(1.0)
            .p(px(18.))
            .child(col.into_element()),
    );
    if !paste && let Some(alert) = error() {
        panel = panel.child(view().flex_shrink_0().px(px(18.)).pb(px(10.)).child(alert));
    }
    let footer = if paste {
        forms::form_footer(
            page,
            cx,
            mode,
            "mcp-editor-cancel",
            "mcp-paste-submit",
            "modalPasteParseBtn",
            |page, cx| page.parse_paste(cx),
        )
    } else {
        forms::form_footer(
            page,
            cx,
            mode,
            "mcp-editor-cancel",
            "mcp-editor-save",
            "modalSaveBtn",
            |page, cx| page.save_editor_draft(cx),
        )
    };
    panel.child(footer).into_element()
}
