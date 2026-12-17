//! MCP 表单保留用户尚未输入完整的引号、换行和键值，提交时才解析。
use super::{
    actions,
    editor_validation::{format_shell_args, parse_env_lines, parse_header_lines, parse_shell_args},
    mcp_strings::{ms, msf},
    state_filters::{McpTab, default_install_agents},
    types::{ConflictStrategy, McpServerRecord, McpTransport, StoreInstallRequest},
    view::{EditAddMode, McpModalKind, McpPage},
};
use crate::{
    chrome::field::{Field, field},
    events::{ToastTone, toast},
    i18n::{Locale, t},
    theme::Token,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

mod editor;
mod store;

#[derive(Default)]
pub struct EditorText {
    pub args: String,
    pub env: String,
    pub headers: String,
    pub timeout: String,
    pub advanced: bool,
    pub(super) route_before_sse: bool,
    pub paste: String,
}

impl From<&McpServerRecord> for EditorText {
    fn from(server: &McpServerRecord) -> Self {
        Self {
            args: format_shell_args(&server.args),
            env: server
                .env
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
            headers: server
                .headers
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect::<Vec<_>>()
                .join("\n"),
            timeout: server
                .startup_timeout_sec
                .map(|n| n.to_string())
                .unwrap_or_default(),
            advanced: server.startup_timeout_sec.is_some()
                || super::detail_helpers::route_on(server),
            ..Default::default()
        }
    }
}

impl EditorText {
    pub(super) fn read(
        &mut self,
        locale: Locale,
        server: &McpServerRecord,
    ) -> Result<McpServerRecord, String> {
        if let Some(error) = super::editor_validation::validate_server_draft(locale, server) {
            return Err(error);
        }
        let mut draft = server.clone();
        draft.route = super::detail_helpers::route_on(server);
        draft.name = draft.name.trim().to_owned();
        if draft.transport == McpTransport::Stdio {
            let args = parse_shell_args(locale, &self.args);
            let env = parse_env_lines(locale, &self.env);
            if let Some(error) = args.error.or(env.error) {
                return Err(error);
            }
            draft.args = args.args;
            draft.env = env.env;
            draft.command = draft.command.trim().to_owned();
            draft.url.clear();
            draft.headers.clear();
        } else {
            let headers = parse_header_lines(locale, &self.headers);
            if let Some(error) = headers.error {
                return Err(error);
            }
            draft.headers = headers.headers;
            draft.url = draft.url.trim().to_owned();
            draft.command.clear();
            draft.env.clear();
            draft.args.clear();
        }
        let timeout = super::editor_validation::parse_timeout_sec(locale, &self.timeout);
        if let Some(error) = timeout.error {
            self.advanced = true;
            return Err(error);
        }
        draft.startup_timeout_sec = timeout.timeout;
        Ok(draft)
    }
}

impl McpPage {
    pub(super) fn select_tab(&mut self, tab: McpTab, cx: &mut Context<Self>) {
        self.state.tab = tab;
        self.sync_calls_timer(cx);
        self.state.more_open = false;
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        match tab {
            McpTab::Store => {
                if self.state.store_items.is_empty()
                    && !self.state.store_loading
                    && self.store_delay.is_none()
                {
                    actions::search_store(self, cx);
                }
            }
            McpTab::Project => match bridge.project_snippets(&[], None) {
                Ok(rows) => self.state.project_snippets = rows,
                Err(error) => toast(error, ToastTone::Error),
            },
            McpTab::Calls => self.ensure_monitor(cx),
            McpTab::Managed => {}
        }
    }

    pub(crate) fn dismiss_modal(&mut self) {
        self.state.modal = None;
        self.state.modal_info = None;
        self.state.modal_error = None;
        self.state.conflict_name.clear();
        self.state.conflict_agent.clear();
        self.state.editor = Default::default();
        self.state.editor_error = None;
        self.state.store_request = Default::default();
        self.state.store_error = None;
    }

    fn parse_paste(&mut self) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.state.modal_info = None;
        let mut parsed = match bridge.parse_paste(&self.state.editor.paste) {
            Ok(result) => result,
            Err(error) => {
                self.state.editor_error = Some(error);
                return;
            }
        };
        let defaults = default_install_agents(&self.state.agents);
        for server in &mut parsed.servers {
            server.agents.clone_from(&defaults);
        }
        match parsed.servers.as_slice() {
            [] => self.state.editor_error = Some(ms(self.locale, "modalPasteHintText")),
            [server] => {
                let paste = std::mem::take(&mut self.state.editor.paste);
                self.state.editor = EditorText {
                    paste,
                    advanced: self.state.editor.advanced,
                    ..EditorText::from(server)
                };
                self.state.editor_draft = server.clone();
                self.state.editor_original = None;
                self.state.add_mode = EditAddMode::Manual;
                self.state.editor_error = None;
                let hint = format!(
                    "{} {}",
                    ms(self.locale, "modalPasteDetected"),
                    parsed.detected_kind
                );
                toast(hint.clone(), ToastTone::Info);
                self.state.modal_info = Some(hint);
            }
            servers => match bridge.save_servers(servers, ConflictStrategy::Rename) {
                Ok(delta) => {
                    actions::apply_delta(self, delta);
                    self.dismiss_modal();
                    if self.state.tab != McpTab::Project {
                        self.state.tab = McpTab::Managed;
                    }
                    toast(ms(self.locale, "savedToast"), ToastTone::Success);
                }
                Err(error) => self.state.editor_error = Some(error),
            },
        }
    }

    fn form_footer(
        &self,
        cancel: &'static str,
        submit: &'static str,
        label: &str,
        cx: &Context<Self>,
        action: fn(&mut Self),
    ) -> Div {
        let m = self.mode;
        let button = |id: &'static str, text: String, primary: bool, click: fn(&mut Self)| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .h(px(32.))
                .px(px(14.))
                .rounded(px(8.))
                .border_1()
                .border_color(
                    if primary {
                        Token::Accent
                    } else {
                        Token::Border
                    }
                    .color(m),
                )
                .bg(if primary { Token::Accent } else { Token::Card }.color(m))
                .hover(move |s| {
                    s.bg(if primary {
                        Token::AccentHover
                    } else {
                        Token::PanelHover
                    }
                    .color(m))
                })
                .text_size(px(11.))
                .font_weight(if primary {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if primary { Token::OnAccent } else { Token::Fg }.color(m))
                .child(text)
                .on_click(cx.listener(move |page, _, _, cx| {
                    click(page);
                    cx.notify();
                }))
                .test_support()
        };
        div()
            .flex()
            .justify_end()
            .items_center()
            .gap(px(8.))
            .flex_shrink_0()
            .px(px(18.))
            .py(px(12.))
            .rounded_bl(px(15.))
            .rounded_br(px(15.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .child(button(
                cancel,
                t(self.locale, "common.cancel").into(),
                false,
                Self::dismiss_modal,
            ))
            .child(button(submit, ms(self.locale, label), true, action))
    }

    fn form_row(&self, id: impl Into<SharedString>, input: Field) -> AnyElement {
        // Kit 的多行框已经包含横向内边距，单行框需要在外层补齐。
        let multiline = input.is_multiline();
        div()
            .id(id.into())
            .flex()
            .w_full()
            .items_center()
            .min_h(px(32.))
            .when(multiline, |s| s.py(px(5.)))
            .when(!multiline, |s| s.px(px(8.)))
            .rounded(px(8.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Bg.color(self.mode))
            .child(input)
            .test_support()
            .into_any_element()
    }

    fn editor_routing(&self, cx: &Context<Self>) -> Div {
        let draft = &self.state.editor_draft;
        let locked = super::detail_helpers::route_locked(draft);
        let on = super::detail_helpers::route_on(draft);
        let (m, l) = (self.mode, self.locale);
        let hint = if locked {
            ms(l, "callsRouteSseHint")
        } else if let Some(status) = &self.state.calls.router_status {
            msf(l, "callsRouteHint", &[("port", &status.port.to_string())])
        } else {
            ms(l, "callsRouteHintNoPort")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(10.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(11.))
                    .child(crate::icons::icon(
                        "server",
                        13.,
                        if on { Token::AccentFg } else { Token::FgMuted }.color(m),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(ms(l, "callsRouteToggle")),
                    )
                    .when(locked, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.))
                                .text_color(Token::FgFaint.color(m))
                                .child(ms(l, "callsRouteOff")),
                        )
                    })
                    .child(
                        crate::slide_switch::track("mcp-editor-route".into(), on, false, m)
                            .role(Role::Switch)
                            .aria_label(ms(l, "callsRouteToggle"))
                            .aria_selected(on)
                            .when(locked, |s| s.opacity(0.45).cursor_default())
                            .when(!locked, |s| {
                                s.on_click(cx.listener(|page, _, _, cx| {
                                    page.state.editor_draft.route ^= true;
                                    page.state.editor_error = None;
                                    cx.notify();
                                }))
                            })
                            .test_support(),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .line_height(px(16.))
                    .text_color(Token::FgMuted.color(m))
                    .child(hint),
            )
    }

    pub(super) fn begin_install(&mut self, id: &str, copy: bool) {
        let Some(item) = self
            .state
            .store_items
            .iter()
            .find(|item| item.id == id)
            .cloned()
        else {
            return;
        };
        if !copy
            && item.inputs.is_empty()
            && let Some(name) = item.have.clone()
        {
            let servers = &self.state.servers;
            if let Some(existing) = servers
                .iter()
                .find(|s| s.name == name)
                .or_else(|| {
                    servers
                        .iter()
                        .find(|s| s.market_id.as_deref() == Some(&item.id))
                })
                .cloned()
            {
                actions::edit_server(self, existing);
            } else {
                self.state.select_server(Some(name));
                self.state.tab = McpTab::Managed;
            }
            toast(
                ms(self.locale, "storeAlreadyInstalledHint"),
                ToastTone::Info,
            );
            return;
        }
        let agents = default_install_agents(&self.state.agents);
        let request = StoreInstallRequest {
            name: Some(if copy {
                format!("{}-copy", item.name)
            } else {
                item.name.clone()
            }),
            item,
            agents,
            values: Default::default(),
        };
        if !copy && request.item.inputs.is_empty() && !request.agents.is_empty() {
            actions::install_store_item(self, request);
            return;
        }
        self.state.store_installed_only = true;
        self.state.store_error = request
            .agents
            .is_empty()
            .then(|| ms(self.locale, "storeNoAgentsNotice"));
        self.state.store_request = request;
        self.state.modal = Some(McpModalKind::StoreInstall);
    }

    fn confirm_install(&mut self) {
        let request = &self.state.store_request;
        for spec in &request.item.inputs {
            if spec.required
                && request
                    .values
                    .get(&spec.key)
                    .is_none_or(|v| v.trim().is_empty())
            {
                let label = if spec.label.is_empty() {
                    &spec.key
                } else {
                    &spec.label
                };
                self.state.store_error = Some(format!(
                    "{}{label}",
                    ms(self.locale, "storeRequiredFieldError")
                ));
                return;
            }
        }
        if request.agents.is_empty() {
            self.state.store_error = Some(ms(self.locale, "storeNoAgentsBlocked"));
            return;
        }
        actions::install_store_item(self, request.clone());
    }
}
