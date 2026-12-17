//! 添加账号。独立页面和整窗浮层共用表单，登录生命周期归 AccountsPage。
use super::{
    add_flow::{AddBusy, AddStep, supports_api_key_for, supports_oauth_for},
    types::{LoginStart, flow_takes_paste},
    view::AccountsPage,
};
use crate::{
    chrome::field::field,
    i18n::{Locale, t, tf},
    icons::{icon, spin},
    theme::Token,
};
use gpui_kit::{TestSupportExt as _, *};

use gpui_kit::prelude::FluentBuilder;

mod waiting;

fn stack(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).flex_shrink_0()
}

impl AccountsPage {
    fn label(&self, key: &'static str) -> &'static str {
        t(self.locale, key)
    }
    fn pair(&self, zh: &'static str, en: &'static str) -> &'static str {
        match self.locale {
            Locale::ZhCn => zh,
            Locale::En => en,
        }
    }
    fn agent_label(&self) -> &str {
        self.add_agent()
            .map(|a| a.display_name.as_str())
            .filter(|s| !s.is_empty())
            .or(self.add.agent.as_deref())
            .unwrap_or_default()
    }
    fn description(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(11.))
            .line_height(px(18.))
            .text_color(Token::FgMuted.color(self.mode))
            .child(text.into())
    }
    fn field_label(&self, text: &'static str) -> Div {
        // 中文标签沿用 11 pt 字框，包含拉丁字母时给升降部留出行距。
        let height = if text.bytes().any(|c| c.is_ascii_alphabetic()) {
            14.
        } else {
            11.
        };
        self.description(text)
            .line_height(px(height))
            .font_weight(FontWeight::MEDIUM)
    }
    fn field_hint(&self, text: &'static str) -> Div {
        self.description(text)
            .text_size(px(10.))
            .line_height(px(13.))
            .text_color(Token::FgFaint.color(self.mode))
    }
    fn panel(&self, title: &'static str, hint: &'static str) -> Div {
        stack(6.)
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::BorderSoft.color(self.mode))
            .bg(Token::Well.color(self.mode))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(15.))
                    .child(title),
            )
            .child(self.description(hint))
    }
    fn secondary(
        &self,
        id: &'static str,
        glyph: Option<&str>,
        text: &'static str,
    ) -> Stateful<Div> {
        let m = self.mode;
        row(6.)
            .id(id)
            .cursor_pointer()
            .justify_center()
            .h(px(30.))
            .px(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Panel.color(m))
            .hover(move |s| {
                s.bg(Token::PanelHover.color(m))
                    .border_color(Token::Edge.color(m))
            })
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .when_some(glyph, |s, glyph| {
                s.child(icon(glyph, 13., Token::FgMuted.color(m)))
            })
            .child(text)
    }
    fn primary(
        &self,
        id: &'static str,
        glyph: &str,
        text: &'static str,
        action: AddBusy,
        cx: &mut Context<AccountsPage>,
    ) -> AnyElement {
        let m = self.mode;
        let enabled = self.add.busy.is_none()
            && (action != AddBusy::Start || supports_oauth_for(self.add_agent()));
        let fg = Token::OnAccent.color(m);
        row(8.)
            .id(id)
            .justify_center()
            .h(px(36.))
            .px(px(14.))
            .rounded(px(10.))
            .bg(Token::Accent.color(m))
            .text_color(fg)
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(!enabled, |s| s.opacity(0.55))
            .when(enabled, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(Token::AccentHover.color(m)))
                    .on_click(cx.listener(move |p, _, _, cx| match action {
                        AddBusy::Start => p.run_start_login(cx),
                        AddBusy::Import => p.run_add_from_local(cx),
                        AddBusy::Token => p.run_add_from_token(cx),
                        AddBusy::Finish | AddBusy::Callback => {}
                    }))
            })
            .child(if self.add.busy == Some(action) {
                div()
                    .id("acct-add-busy")
                    .child(spin(format!("{id}-spin"), "loader", 14., fg, cx))
                    .test_support()
                    .into_any_element()
            } else {
                icon(glyph, 14., fg)
            })
            .child(text)
            .test_support()
            .into_any_element()
    }
    fn add_header(&self, cx: &mut Context<AccountsPage>) -> Div {
        let m = self.mode;
        let agent = self.add.agent.as_deref().unwrap_or_default();
        row(8.)
            .child(
                div()
                    .id("acct-add-title")
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.label("accountsPage.addAccount"))
                    .test_support(),
            )
            .child(
                row(5.)
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(px(999.))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Well.color(m))
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::FgMuted.color(m))
                    .child(
                        div()
                            .id("acct-add-agent-icon")
                            .child(
                                crate::agent_icons::agent_icon_image(
                                    agent,
                                    m.is_light(),
                                    14.,
                                    false,
                                )
                                .unwrap_or_else(|| icon("sparkles", 14., Token::AccentFg.color(m))),
                            )
                            .test_support(),
                    )
                    .child(self.agent_label().to_owned()),
            )
            .child(div().flex_1())
            .child(
                row(0.)
                    .id("acct-add-close")
                    .aria_label(self.label("common.close"))
                    .justify_center()
                    .size(px(28.))
                    .rounded_full()
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .child(icon("x", 14., Token::FgMuted.color(m)))
                    .on_click(cx.listener(|p, _, _, cx| p.close_add_dialog(cx)))
                    .test_support(),
            )
    }
    fn segment_bar(&self) -> Div {
        row(4.)
            .p(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Well.color(self.mode))
    }
    fn segment(&self, selected: bool) -> Div {
        let m = self.mode;
        row(6.)
            .flex_1()
            .min_w(px(0.))
            .h(px(30.))
            .justify_center()
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .when(selected, |s| {
                s.font_weight(FontWeight::SEMIBOLD)
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Card.color(m))
            })
            .when(!selected, |s| {
                s.text_color(Token::FgMuted.color(m))
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
            })
    }
    fn token_tab_label(&self) -> &'static str {
        if supports_api_key_for(self.add_agent()) {
            "API key / JSON"
        } else {
            self.label("accountsPage.tabToken")
        }
    }
    fn add_tabs(&self, cx: &mut Context<AccountsPage>) -> Div {
        let mut bar = self.segment_bar();
        for (step, id, glyph, label) in [
            (
                AddStep::OAuth,
                "acct-tab-oauth",
                "globe",
                self.label("accountsPage.tabOauth"),
            ),
            (
                AddStep::Token,
                "acct-add-token",
                "fileText",
                self.token_tab_label(),
            ),
            (
                AddStep::Local,
                "acct-tab-local",
                "laptop",
                self.label("accountsPage.tabLocal"),
            ),
        ] {
            let active = self.add.step == step;
            bar = bar.child(
                self.segment(active)
                    .id(id)
                    .child(icon(
                        glyph,
                        13.,
                        if active {
                            Token::Accent
                        } else {
                            Token::FgMuted
                        }
                        .color(self.mode),
                    ))
                    .child(label)
                    .on_click(cx.listener(move |p, _, _, cx| p.select_add_step(step, cx)))
                    .test_support(),
            );
        }
        bar
    }
    fn add_input(&self, id: &'static str) -> Stateful<Div> {
        row(0.)
            .id(id)
            .w_full()
            .h(px(34.))
            .px(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(self.mode))
            .bg(Token::Input.color(self.mode))
            .text_size(px(11.))
    }
    fn token_body(&self, cx: &mut Context<AccountsPage>) -> Div {
        let (heading, description, label, placeholder, hint) = if supports_api_key_for(
            self.add_agent(),
        ) {
            (self.pair("导入 API key","Import an API key"),
             self.pair("粘贴在 OpenCode Console（opencode.ai/console）创建的 API key，或官方客户端凭据的 JSON","Paste an API key from the OpenCode Console (opencode.ai/console) or the official client's credential JSON."),
             "API key",self.pair("API key / 凭据 JSON","API key / JSON"),
             self.pair("密钥核验后保存在本机账号库。","After verification, the key is stored in the local account vault."))
        } else {
            (
                self.label("accountsPage.tokenEntry"),
                self.label("accountsPage.tokenEntryHint"),
                self.label("accountsPage.tokenLabel"),
                self.label("accountsPage.tokenPlaceholder"),
                self.label("accountsPage.tokenHint"),
            )
        };
        stack(12.)
            .child(self.panel(heading, description).gap(px(4.)))
            .child(
                stack(6.)
                    .child(self.field_label(label))
                    .child(
                        self.add_input("acct-add-token-input")
                            .h(px(36.))
                            .child(
                                field(
                                    cx,
                                    "token-editor",
                                    &self.add.token,
                                    placeholder,
                                    |p, text, _| p.add.token = text,
                                )
                                .compact_code()
                                .center_placeholder()
                                .secret()
                                .on_submit(cx, AccountsPage::run_add_from_token),
                            )
                            .test_support(),
                    )
                    .child(self.field_hint(hint)),
            )
            .child(self.primary(
                "acct-add-token-submit",
                "fileText",
                self.label("common.import"),
                AddBusy::Token,
                cx,
            ))
    }
    fn local_body(&self, cx: &mut Context<AccountsPage>) -> Div {
        let source = self
            .add_agent()
            .and_then(|a| a.local_source.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let title = self.label("accountsPage.localEntry");
        stack(12.)
            .child(
                self.panel(title, self.label("accountsPage.localEntryHint"))
                    .when_some(source, |s, path| {
                        s.child(
                            self.description(tf(
                                self.locale,
                                "accountsPage.localSourcePath",
                                &[("source", path)],
                            ))
                            .text_size(px(10.))
                            .line_height(px(16.))
                            .text_color(Token::FgFaint.color(self.mode))
                            .id("acct-local-source")
                            .test_support(),
                        )
                    }),
            )
            .child(self.primary("acct-add-local", "laptop", title, AddBusy::Import, cx))
    }
    fn oauth_body(&self, cx: &mut Context<AccountsPage>) -> Div {
        if let Some(login) = &self.add.login {
            return self.waiting_body(login, cx);
        }
        let mut content = stack(12.).child(self.panel(
            self.label("accountsPage.oauthEntry"),
            self.label("accountsPage.oauthEntryHint"),
        ));
        if !supports_oauth_for(self.add_agent()) {
            content =
                content.child(
                    stack(8.)
                        .id("acct-no-oauth")
                        .p(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::WarnBorder.color(self.mode))
                        .bg(Token::WarnBg.color(self.mode))
                        .text_size(px(11.))
                        .line_height(px(17.))
                        .child(tf(
                            self.locale,
                            "accountsPage.noOauthHint",
                            &[("agent", self.agent_label())],
                        ))
                        .child(
                            row(8.)
                                .child(
                                    self.secondary(
                                        "acct-use-local",
                                        None,
                                        self.label("accountsPage.tabLocal"),
                                    )
                                    .on_click(cx.listener(|p, _, _, cx| {
                                        p.select_add_step(AddStep::Local, cx)
                                    }))
                                    .test_support(),
                                )
                                .child(
                                    self.secondary(
                                        "acct-use-token",
                                        None,
                                        self.label("accountsPage.tabToken"),
                                    )
                                    .on_click(cx.listener(|p, _, _, cx| {
                                        p.select_add_step(AddStep::Token, cx)
                                    }))
                                    .test_support(),
                                ),
                        )
                        .test_support(),
                );
        } else if let Some(modes) = self.add_agent().and_then(|a| a.oauth_modes.as_deref())
            && let Some(active) = modes
                .iter()
                .find(|m| m.id == self.add.oauth_mode)
                .or_else(|| modes.first())
        {
            let editable = self.add.busy.is_none();
            let mut controls = stack(10.);
            let mut bar = self.segment_bar().id("acct-oauth-modes");
            for option in modes {
                let id = option.id.clone();
                bar = bar.child(
                    self.segment(active.id == id)
                        .h(px(28.))
                        .rounded(px(7.))
                        .when(active.id == id, |el| {
                            el.bg(Token::Panel.color(self.mode))
                                .border_color(Token::Edge.color(self.mode))
                        })
                        .when(!editable, |el| el.opacity(0.65).cursor_default())
                        .id(format!("acct-oauth-mode-{id}"))
                        .child(option.label.clone())
                        .on_click(cx.listener(move |p, _, _, cx| {
                            if p.add.busy.is_none() {
                                p.add.oauth_mode = id.clone();
                                p.add.error = None;
                                cx.notify();
                            }
                        }))
                        .test_support(),
                );
            }
            controls = controls.child(
                stack(6.)
                    .child(self.field_label(self.pair("登录方式", "Login Method")))
                    .child(bar.test_support()),
            );
            let has = |name: &str| {
                active
                    .fields
                    .as_deref()
                    .is_some_and(|fields| fields.iter().any(|f| f == name))
            };
            if has("idcRegion") {
                controls = controls.child(
                    stack(5.).child(self.field_label("AWS Region")).child(
                        self.add_input("acct-idc-region")
                            .child(
                                field(
                                    cx,
                                    "idc_region-editor",
                                    &self.add.idc_region,
                                    "us-east-1",
                                    |p, text, _| p.add.idc_region = text,
                                )
                                .compact_code()
                                .center_placeholder(),
                            )
                            .test_support(),
                    ),
                );
            }
            if has("idcStartUrl") {
                controls = controls.child(
                    stack(5.)
                        .child(
                            self.field_label(
                                self.pair("Start URL（可选）", "Start URL (Optional)"),
                            ),
                        )
                        .child(
                            self.add_input("acct-idc-start-url")
                                .child(
                                    field(
                                        cx,
                                        "idc_start_url-editor",
                                        &self.add.idc_start_url,
                                        self.pair(
                                            "留空使用 AWS Builder ID 默认地址",
                                            "Leave blank for AWS Builder ID default",
                                        ),
                                        |p, text, _| p.add.idc_start_url = text,
                                    )
                                    .compact_code()
                                    .center_placeholder(),
                                )
                                .test_support(),
                        )
                        .child(self.field_hint(self.pair(
                            "企业 IAM Identity Center 填写 https://*.awsapps.com/start",
                            "For enterprise IAM Identity Center, enter https://*.awsapps.com/start",
                        ))),
                );
            }
            content = content.child(controls);
        }
        content.child(self.primary(
            "acct-add-oauth",
            "globe",
            self.label("accountsPage.startOauthBtn"),
            AddBusy::Start,
            cx,
        ))
    }
}

pub fn add_dialog(page: &AccountsPage, cx: &mut Context<AccountsPage>) -> impl IntoElement {
    let m = page.mode;
    let veil = div()
        .id("acct-add-veil")
        .absolute()
        .inset_0()
        .occlude()
        .on_click(cx.listener(|p, _, _, cx| p.close_add_dialog(cx)))
        .test_support();
    let card = stack(14.)
        .id("acct-add-card")
        .occlude()
        .w(px(488.))
        .max_w(relative(1.))
        .max_h(relative(1.))
        .overflow_y_scroll()
        .p(px(18.))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_color(Token::Fg.color(m))
        .child(page.add_header(cx))
        .child(page.add_tabs(cx))
        .when_some(page.add.error.clone(), |el, error| {
            let error = if super::add_flow::is_form_error(Some(&error)) {
                t(page.locale, &error).to_owned()
            } else {
                error
            };
            el.child(
                row(8.)
                    .id("acct-add-error")
                    .aria_label(error.clone())
                    .px(px(10.))
                    .py(px(8.))
                    .line_height(px(14.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::DangerBorder.color(m))
                    .bg(Token::DangerBg.color(m))
                    .text_size(px(11.))
                    .text_color(Token::DangerFg.color(m))
                    .child(icon("alertTriangle", 14., Token::Danger.color(m)))
                    .child(div().flex_1().min_w(px(0.)).child(error))
                    .test_support(),
            )
        })
        .child(match page.add.step {
            AddStep::OAuth => page.oauth_body(cx),
            AddStep::Token => page.token_body(cx),
            AddStep::Local => page.local_body(cx),
        })
        .test_support();
    div()
        .id("acct-add-root")
        .absolute()
        .inset_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(20.))
        .bg(m.veil())
        .child(veil)
        .child(card)
        .test_support()
}
