//! MCP 表单保留用户尚未输入完整的引号、换行和键值，提交时才解析（[`EditorText`]）。
//! 编辑器、商店安装两张弹窗共用的页眉 / 表单行 / 底部按钮也在这里。
//!
//! 弹窗里的命令、环境变量、端口用等宽字体（[`crate::theme::MONO_FONT`]）。

use nsh_core::prelude::*;

use super::{
    mcp_strings::ms,
    types::McpServerRecord,
    view::{McpPage, PageCx},
};
use crate::{
    chrome::field::Field,
    i18n::{Locale, t},
    theme::{ThemeMode, Token},
};

pub(super) mod editor;
pub(super) mod store;


#[derive(Clone, Default)]
pub(crate) struct EditorText {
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
            args: super::editor_validation::format_shell_args(&server.args),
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
        if draft.transport == super::types::McpTransport::Stdio {
            let args = super::editor_validation::parse_shell_args(locale, &self.args);
            let env = super::editor_validation::parse_env_lines(locale, &self.env);
            if let Some(error) = args.error.or(env.error) {
                return Err(error);
            }
            draft.args = args.args;
            draft.env = env.env;
            draft.command = draft.command.trim().to_owned();
            draft.url.clear();
            draft.headers.clear();
        } else {
            let headers = super::editor_validation::parse_header_lines(locale, &self.headers);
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

/// 弹窗页眉：标题 + 关闭钮（关闭走 [`super::actions::McpPage::dismiss_modal`]）。
pub(super) fn modal_header(
    page: &McpPage,
    cx: &PageCx,
    mode: ThemeMode,
    title: impl Into<SharedString>,
    close_id: &'static str,
) -> View {
    view()
        .flex()
        .items_center()
        .gap(px(12.))
        .flex_shrink_0()
        .px(px(18.))
        .pt(px(16.))
        .pb(px(12.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(mode))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(title.into()).truncate()),
        )
        .child(
            view()
                .test_id(close_id)
                .role(AccessibilityRole::Button)
                .label(t(page.locale, "common.close").to_string())
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .size(px(26.))
                .rounded(px(7.))
                .cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(crate::icons::icon("x", 15., Token::FgMuted.color(mode)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.dismiss_modal();
                    cx.notify();
                })),
        )
}

/// 表单行：一行输入框的框（Kit 的 `form_row`）。多行框自带纵向内边距，单行框在外层补齐。
pub(super) fn form_row(
    id: impl Into<SharedString>,
    input: Field<McpPage>,
    multiline: bool,
    mode: ThemeMode,
) -> AnyElement {
    let mut row = view()
        .test_id(&id.into())
        .flex()
        .w_full()
        .items_center()
        .min_h(px(32.))
        .rounded(px(8.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Bg.color(mode));
    row = if multiline {
        row.py(px(5.))
    } else {
        row.px(px(8.))
    };
    row.child(input).into_element()
}

/// 弹窗底部：取消（收弹窗）+ 主按钮（`submit` 键的文案，按下走 `submit`）。
pub(super) fn form_footer(
    page: &McpPage,
    cx: &PageCx,
    mode: ThemeMode,
    cancel_id: &'static str,
    submit_id: &'static str,
    submit_key: &str,
    submit: impl Fn(&mut McpPage, &PageCx) + 'static,
) -> View {
    let button = |id: &'static str, label: String, primary: bool| {
        let ink = if primary {
            Token::OnAccent
        } else {
            Token::Fg
        }
        .color(mode);
        view()
            .test_id(id)
            .role(AccessibilityRole::Button)
            .label(label.clone())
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
                .color(mode),
            )
            .bg(if primary { Token::Accent } else { Token::Card }.color(mode))
            .hover(move |s| {
                s.bg(if primary {
                    Token::AccentHover
                } else {
                    Token::PanelHover
                }
                .color(mode))
            })
            .text_size(px(11.))
            .font_weight(if primary {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(ink)
            .child(text(label))
    };
    let submit = std::rc::Rc::new(submit);
    view()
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
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Well.color(mode))
        .child(
            button(cancel_id, t(page.locale, "common.cancel").to_string(), false).on_press(
                cx.listener(|page, cx, _event: &PressEvent| {
                    page.dismiss_modal();
                    cx.notify();
                }),
            ),
        )
        .child(
            button(submit_id, ms(page.locale, submit_key), true).on_press(
                cx.listener(move |page, cx, _event: &PressEvent| {
                    (submit.clone())(page, cx);
                    cx.notify();
                }),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::mcp::types::McpTransport;

    fn stdio_server() -> McpServerRecord {
        McpServerRecord {
            name: "demo".into(),
            transport: McpTransport::Stdio,
            command: " node ".into(),
            args: vec!["-x".into(), "a b".into()],
            env: [("A".to_string(), "1".to_string())].into(),
            startup_timeout_sec: Some(45.),
            ..Default::default()
        }
    }

    #[test]
    fn editor_text_round_trips_a_stdio_server() {
        let mut text = EditorText::from(&stdio_server());
        assert_eq!(text.args, "-x \"a b\"");
        assert_eq!(text.env, "A=1");
        assert_eq!(text.timeout, "45");
        assert!(text.advanced, "启动超时把高级区摊开");
        let draft = text
            .read(crate::i18n::Locale::En, &stdio_server())
            .expect("valid draft");
        assert_eq!(draft.command, "node");
        assert_eq!(draft.args, vec!["-x".to_string(), "a b".to_string()]);
        assert_eq!(draft.startup_timeout_sec, Some(45.));
    }

    #[test]
    fn http_editor_clears_stdio_fields_and_keeps_headers() {
        let mut server = stdio_server();
        server.transport = McpTransport::Http;
        server.url = " http://x ".into();
        server.headers = [("X-Region".to_string(), "eu".to_string())].into();
        let mut text = EditorText::from(&server);
        let draft = text.read(crate::i18n::Locale::En, &server).expect("valid");
        assert_eq!(draft.url, "http://x");
        assert_eq!(draft.headers["X-Region"], "eu");
        assert!(draft.command.is_empty() && draft.args.is_empty() && draft.env.is_empty());
    }

    #[test]
    fn an_invalid_timeout_flips_to_advanced_and_reports() {
        let server = stdio_server();
        let mut text = EditorText::from(&server);
        text.timeout = "0".into();
        let error = text.read(crate::i18n::Locale::En, &server).unwrap_err();
        assert!(!error.is_empty());
        assert!(text.advanced);
    }
}
