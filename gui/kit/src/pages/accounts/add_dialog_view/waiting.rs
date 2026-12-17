//! 授权等待期间，浏览器和手动回调指向同一次登录。
use super::*;

impl AccountsPage {
    pub(super) fn waiting_body(&self, login: &LoginStart, cx: &mut Context<Self>) -> Div {
        let m = self.mode;
        let mut panel = stack(12.).child(
            row(10.)
                .id("acct-add-waiting")
                .px(px(12.))
                .py(px(10.))
                .rounded(px(12.))
                .border_1()
                .border_color(Token::InfoBorder.color(m))
                .bg(Token::InfoBg.color(m))
                .child(spin(
                    "acct-wait".into(),
                    "loader",
                    16.,
                    Token::Info.color(m),
                    cx,
                ))
                .child(
                    stack(2.)
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.label("accountsPage.waiting")),
                        )
                        .child(
                            self.description(self.label("accountsPage.waitingHint"))
                                .text_size(px(10.))
                                .line_height(px(13.)),
                        ),
                )
                .test_support(),
        );
        if let Some(code) = login.user_code.as_deref().filter(|s| !s.trim().is_empty()) {
            let copied = self.add.copied && self.add.copied_code;
            panel = panel.child(
                row(10.)
                    .justify_between()
                    .p(px(12.))
                    .bg(Token::Well.color(m))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .rounded(px(12.))
                    .child(
                        stack(2.)
                            .min_w(px(0.))
                            .child(
                                self.description(self.label("accountsPage.userCode"))
                                    .text_size(px(10.))
                                    .line_height(px(13.)),
                            )
                            .child(
                                div()
                                    .id("acct-add-user-code")
                                    .text_size(px(17.))
                                    .line_height(px(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(code.to_owned())
                                    .test_support(),
                            ),
                    )
                    .child(
                        self.secondary(
                            "acct-add-copy-code",
                            Some("copy"),
                            self.label(if copied {
                                "accountsPage.copied"
                            } else {
                                "common.copy"
                            }),
                        )
                        .on_click(cx.listener(|p, _, _, cx| p.copy_login_text(true, cx)))
                        .test_support(),
                    ),
            );
        }
        if let Some(url) = login.link_for_copy() {
            panel = panel.child(self.authorization_link(url, cx));
        }
        if flow_takes_paste(login.flow) {
            panel = panel.child(self.callback_form(cx));
        }
        panel.child(
            row(0.).justify_end().child(
                self.secondary("acct-add-cancel", None, self.label("common.cancel"))
                    .on_click(cx.listener(|p, _, _, cx| p.close_add_dialog(cx)))
                    .test_support(),
            ),
        )
    }

    fn authorization_link(&self, url: &str, cx: &mut Context<Self>) -> Div {
        let m = self.mode;
        let copied = self.add.copied && !self.add.copied_code;
        stack(8.)
            .p(px(10.))
            .rounded(px(10.))
            .bg(Token::Well.color(m))
            .border_1()
            .border_color(Token::BorderSoft.color(m))
            .child(
                self.description(self.label("accountsPage.authUrlLabel"))
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                div()
                    .id("acct-add-url")
                    .w_full()
                    .truncate()
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .text_color(Token::FgFaint.color(m))
                    .child(url.to_owned())
                    .test_support(),
            )
            .child(
                row(8.)
                    .child(
                        self.secondary(
                            "acct-add-open",
                            Some("externalLink"),
                            self.label("accountsPage.openBrowser"),
                        )
                        .on_click(cx.listener(|p, _, _, cx| p.open_add_auth_url(cx)))
                        .test_support(),
                    )
                    .child(
                        self.secondary(
                            "acct-add-copy-url",
                            Some(if copied { "check" } else { "copy" }),
                            self.label(if copied {
                                "accountsPage.copied"
                            } else {
                                "accountsPage.copyUrl"
                            }),
                        )
                        .on_click(cx.listener(|p, _, _, cx| p.copy_add_auth_url(cx)))
                        .test_support(),
                    ),
            )
    }

    fn callback_form(&self, cx: &mut Context<Self>) -> Div {
        let m = self.mode;
        let ready = self.add.busy == Some(AddBusy::Finish);
        stack(6.)
            .child(self.field_label(self.label("accountsPage.callbackLabel")))
            .child(
                row(8.)
                    .child(
                        self.add_input("acct-add-callback")
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                field(
                                    cx,
                                    "acct-callback-editor",
                                    &self.add.callback,
                                    self.label("accountsPage.callbackPlaceholder"),
                                    |p, text, _| p.add.callback = text,
                                )
                                .compact_code()
                                .center_placeholder()
                                .secret()
                                .on_submit(cx, AccountsPage::run_submit_login_callback),
                            )
                            .test_support(),
                    )
                    .child(
                        row(0.)
                            .id("acct-add-callback-submit")
                            .justify_center()
                            .h(px(34.))
                            .px(px(12.))
                            .rounded(px(10.))
                            .bg(Token::Accent.color(m))
                            .text_color(Token::OnAccent.color(m))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(!ready, |s| s.opacity(0.55))
                            .when(ready, |s| {
                                s.cursor_pointer()
                                    .hover(move |s| s.bg(Token::AccentHover.color(m)))
                                    .on_click(
                                        cx.listener(|p, _, _, cx| p.run_submit_login_callback(cx)),
                                    )
                            })
                            .child(self.label("accountsPage.submitCallback"))
                            .test_support(),
                    ),
            )
    }
}
