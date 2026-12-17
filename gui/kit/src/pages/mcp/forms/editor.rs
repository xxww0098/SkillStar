use super::*;
use crate::chrome::{error_alert, info_alert};

fn draft_field(
    cx: &Context<McpPage>,
    id: &'static str,
    value: &str,
    placeholder: &'static str,
    change: fn(&mut McpPage, String),
) -> Field {
    field(cx, id, value, placeholder, move |page, value, _| {
        change(page, value);
        page.state.editor_error = None;
    })
}

impl McpPage {
    pub(super) fn editor_label(&self, key: &str) -> Div {
        div()
            .text_size(px(10.))
            .line_height(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Token::FgMuted.color(self.mode))
            .child(ms(self.locale, key))
    }

    pub(super) fn editor_input(
        &self,
        id: &'static str,
        label: &str,
        input: Field,
        cx: &App,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .flex_shrink_0()
            .min_w(px(0.))
            .child(self.editor_label(label))
            .child(
                div()
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .text_size(px(11.))
                    .child(self.form_row(id, input.label(ms(self.locale, label)).compact_code())),
            )
    }

    fn editor_options(&self, cx: &mut Context<Self>) -> Div {
        let raw = &self.state.editor;
        let mode = self.mode;
        let expanded = raw.advanced;
        let mut summary = Vec::new();
        if crate::pages::mcp::detail_helpers::route_on(&self.state.editor_draft) {
            summary.push(ms(self.locale, "callsRouteOn"));
        }
        if !raw.timeout.trim().is_empty() {
            summary.push(format!("{}s", raw.timeout.trim()));
        }
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(10.))
            .pt(px(10.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(mode))
            .child(
                div()
                    .id("mcp-editor-advanced-toggle")
                    .role(Role::Button)
                    .aria_expanded(expanded)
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
                    .child(ms(self.locale, "modalAdvancedToggle"))
                    .child(div().flex_1())
                    .when(!expanded && !summary.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(px(10.))
                                .font_family(component::Theme::global(cx).mono_font_family.clone())
                                .text_color(Token::AccentFg.color(mode))
                                .child(summary.join(" · ")),
                        )
                    })
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.state.editor.advanced ^= true;
                        cx.notify();
                    }))
                    .test_support(),
            )
            .when(expanded, |el| {
                el.child(self.editor_routing(cx)).child(self.editor_input(
                    "mcp-editor-timeout",
                    "modalTimeoutLabel",
                    draft_field(cx, "timeout", &raw.timeout, "30", |p, v| {
                        p.state.editor.timeout = v
                    }),
                    cx,
                ))
            })
    }

    fn transport_tabs(&self, cx: &Context<Self>) -> Div {
        let mode = self.mode;
        let mut tabs = div()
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
            let active = self.state.editor_draft.transport == tr;
            tabs = tabs.child(
                div()
                    .id(format!("mcp-editor-transport-{}", tr.as_str()))
                    .role(Role::Tab)
                    .aria_selected(active)
                    .cursor_pointer()
                    .flex()
                    .h(px(26.))
                    .px(px(10.))
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .text_size(px(10.))
                    .font_family(
                        gpui_kit::component::Theme::global(cx)
                            .mono_font_family
                            .clone(),
                    )
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::FgMuted.color(mode))
                    .border_1()
                    .border_color(transparent_black())
                    .when(active, |el| {
                        el.bg(Token::AccentSoft.color(mode))
                            .border_color(Token::AccentSoftEdge.color(mode))
                            .text_color(Token::AccentFg.color(mode))
                    })
                    .when(!active, |el| {
                        el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    })
                    .child(tr.as_str().to_uppercase())
                    .on_click(cx.listener(move |page, _, _, cx| {
                        actions::set_editor_transport(page, tr);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(5.))
            .child(self.editor_label("modalTransportLabel"))
            .child(tabs)
    }

    fn add_modes(&self, cx: &Context<Self>) -> Div {
        let mode = self.mode;
        let mut tabs = div()
            .flex()
            .flex_1()
            .gap(px(3.))
            .p(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Bg.color(mode));
        for (id, key, glyph, choice) in [
            (
                "mcp-add-mode-paste",
                "addModePaste",
                "clipboard",
                EditAddMode::Paste,
            ),
            (
                "mcp-add-mode-manual",
                "addModeManual",
                "sliders",
                EditAddMode::Manual,
            ),
        ] {
            let active = self.state.add_mode == choice;
            tabs = tabs.child(
                div()
                    .id(id)
                    .role(Role::Tab)
                    .aria_selected(active)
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
                    .font_weight(FontWeight::MEDIUM)
                    .when(active, |el| {
                        el.bg(Token::Card.color(mode))
                            .border_color(Token::Border.color(mode))
                            .text_color(Token::Fg.color(mode))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |el| {
                        el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    })
                    .child(crate::icons::icon(
                        glyph,
                        13.,
                        if active {
                            Token::AccentFg
                        } else {
                            Token::FgMuted
                        }
                        .color(mode),
                    ))
                    .child(ms(self.locale, key))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.state.add_mode = choice;
                        page.state.editor_error = None;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        div()
            .flex()
            .flex_shrink_0()
            .px(px(18.))
            .pt(px(12.))
            .child(tabs)
    }

    pub(in crate::pages::mcp) fn editor_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let draft = &self.state.editor_draft;
        let raw = &self.state.editor;
        let editing = self.state.editor_original.is_some();
        let paste = !editing && self.state.add_mode == EditAddMode::Paste;
        let mut panel = div()
            .id("mcp-editor")
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(self.modal_header(
                ms(
                    locale,
                    if editing {
                        "modalEditTitle"
                    } else {
                        "modalNewTitle"
                    },
                ),
                "mcp-editor-close",
                cx,
            ));
        if !editing {
            panel = panel.child(self.add_modes(cx));
        }
        let error = || {
            self.state
                .editor_error
                .as_deref()
                .map(|msg| error_alert(self.mode, "mcp-editor-error", msg))
        };
        let mut body = div()
            .id("mcp-editor-fields")
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .overflow_y_scroll()
            .p(px(18.));
        if paste {
            body = body
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(18.))
                        .text_color(Token::FgMuted.color(self.mode))
                        .flex_shrink_0()
                        .child(ms(locale, "modalPasteHintText")),
                )
                .child(
                    div()
                        .id("mcp-paste-input")
                        .flex()
                        .flex_shrink_0()
                        .min_h(px(140.))
                        .px(px(2.))
                        .py(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::Border.color(self.mode))
                        .bg(Token::Bg.color(self.mode))
                        .font_family(component::Theme::global(cx).mono_font_family.clone())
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
                        )
                        .test_support(),
                )
                .children(error());
        } else {
            body = body.max_h(px(440.)).children(
                self.state
                    .modal_info
                    .as_deref()
                    .map(|hint| info_alert(self.mode, "mcp-modal-info", hint)),
            );
            body = body.child(
                div()
                    .flex()
                    .gap(px(12.))
                    .items_end()
                    .flex_shrink_0()
                    .child(
                        self.editor_input(
                            "mcp-editor-name",
                            "modalNameLabel",
                            draft_field(cx, "server-name", &draft.name, "", |p, v| {
                                p.state.editor_draft.name = v
                            }),
                            cx,
                        )
                        .flex_1(),
                    )
                    .child(self.transport_tabs(cx)),
            );
            let mut fields = div().flex().flex_col().gap(px(10.)).flex_shrink_0();
            if draft.transport == McpTransport::Stdio {
                fields = fields
                    .child(self.editor_input(
                        "mcp-editor-command",
                        "modalCommandLabel",
                        draft_field(cx, "command", &draft.command, "", |p, v| {
                            p.state.editor_draft.command = v
                        }),
                        cx,
                    ))
                    .child(
                        self.editor_input(
                            "mcp-editor-args",
                            "modalArgsLabel",
                            draft_field(cx, "args", &raw.args, "", |p, v| p.state.editor.args = v)
                                .multiline(52.),
                            cx,
                        ),
                    )
                    .child(
                        self.editor_input(
                            "mcp-editor-env",
                            "modalEnvLabel",
                            draft_field(cx, "env", &raw.env, "", |p, v| p.state.editor.env = v)
                                .multiline(52.),
                            cx,
                        ),
                    );
            } else {
                fields = fields
                    .child(self.editor_input(
                        "mcp-editor-url",
                        "modalUrlLabel",
                        draft_field(cx, "url", &draft.url, "", |p, v| {
                            p.state.editor_draft.url = v
                        }),
                        cx,
                    ))
                    .child(
                        self.editor_input(
                            "mcp-editor-headers",
                            "modalHeadersLabel",
                            draft_field(cx, "headers", &raw.headers, "", |p, v| {
                                p.state.editor.headers = v
                            })
                            .multiline(52.),
                            cx,
                        ),
                    );
            }
            body = body.child(fields).child(self.editor_options(cx));
        }
        panel = panel.child(body.test_support());
        if !paste && let Some(alert) = error() {
            panel = panel.child(div().flex_shrink_0().px(px(18.)).pb(px(10.)).child(alert));
        }
        let footer = if paste {
            self.form_footer(
                "mcp-editor-cancel",
                "mcp-paste-submit",
                "modalPasteParseBtn",
                cx,
                Self::parse_paste,
            )
        } else {
            self.form_footer(
                "mcp-editor-cancel",
                "mcp-editor-save",
                "modalSaveBtn",
                cx,
                actions::save_editor_draft,
            )
        };
        panel.child(footer).test_support().into_any_element()
    }
}
