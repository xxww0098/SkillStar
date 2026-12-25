//! OAuth 页签的等待态（Kit 的 `add_dialog_view/waiting.rs`）：出错行（弹窗壳里也复用）、
//! 授权等待（user_code、复制授权链接、打开浏览器）、回调表单。登录的生命周期归
//! [`super::super::add_flow`]。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::super::add_flow::AddBusy;
use super::super::types::{LoginStart, flow_takes_paste};
use super::super::view::{AccountsPage, PageCx};
use super::{add_input, description, field_label, row, secondary, stack};
use crate::chrome::field::field;
use crate::i18n::t;
use crate::theme::Token;

/// 错误行单独拆出来，弹窗壳里复用（表单词条翻成当前语言，别的原样显示）。
pub(super) fn error_body(
    page: &AccountsPage,
    locale: crate::i18n::Locale,
    theme: crate::theme::ThemeMode,
) -> Option<AnyElement> {
    let error = page.add.error.as_deref()?;
    let shown = if super::super::add_flow::is_form_error(Some(error)) {
        t(locale, error).to_owned()
    } else {
        error.to_owned()
    };
    Some(
        row(8.0)
            .test_id("acct-add-error")
            .label(shown.clone())
            .px(px(10.0))
            .py(px(8.0))
            .line_height(px(14.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::DangerBorder.color(theme))
            .bg(Token::DangerBg.color(theme))
            .text_size(px(11.0))
            .text_color(Token::DangerFg.color(theme))
            .child(crate::icons::icon("alertTriangle", 14.0, Token::Danger.color(theme)))
            .child(view().flex_1().min_w(px(0.0)).child(text(shown)))
            .into_element(),
    )
}

/// 授权等待态（Kit 的 `waiting.rs`）：等待条、用户码、授权链接（打开 + 复制）、
/// 手动回调表单，底部右对齐一枚「取消」。浏览器和手动回调指向同一次登录。
pub(super) fn waiting_body(
    page: &AccountsPage,
    cx: &PageCx,
    theme: crate::theme::ThemeMode,
    login: &LoginStart,
) -> AnyElement {
    let locale = page.locale;
    let mut panel = stack(12.0).child(
        row(10.0)
            .test_id("acct-add-waiting")
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(Token::InfoBorder.color(theme))
            .bg(Token::InfoBg.color(theme))
            .child(crate::icons::spin(
                "acct-wait".to_owned(),
                "loader",
                16.0,
                Token::Info.color(theme),
            ))
            .child(
                stack(2.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        view()
                            .text_size(px(12.0))
                            .line_height(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text(t(locale, "accountsPage.waiting"))),
                    )
                    .child(
                        description(page, theme, t(locale, "accountsPage.waitingHint").to_owned())
                            .text_size(px(10.0))
                            .line_height(px(13.0)),
                    ),
            ),
    );
    if let Some(code) = login.user_code.as_deref().filter(|s| !s.trim().is_empty()) {
        let copied = page.add.copied && page.add.copied_code;
        panel = panel.child(
            row(10.0)
                .justify_between()
                .p(px(12.0))
                .bg(Token::Well.color(theme))
                .border_1()
                .border_color(Token::Border.color(theme))
                .rounded(px(12.0))
                .child(
                    stack(2.0)
                        .min_w(px(0.0))
                        .child(
                            description(page, theme, t(locale, "accountsPage.userCode").to_owned())
                                .text_size(px(10.0))
                                .line_height(px(13.0)),
                        )
                        .child(
                            view()
                                .test_id("acct-add-user-code")
                                .text_size(px(17.0))
                                .line_height(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .child(text(code.to_owned())),
                        ),
                )
                .child(
                    secondary(
                        theme,
                        "acct-add-copy-code",
                        Some("copy"),
                        t(locale, if copied { "accountsPage.copied" } else { "common.copy" }),
                    )
                    .on_press(cx.listener(|page, cx, _: &PressEvent| page.copy_login_text(true, cx))),
                ),
        );
    }
    if let Some(url) = login.link_for_copy() {
        panel = panel.child(authorization_link(page, cx, theme, url));
    }
    if flow_takes_paste(login.flow) {
        panel = panel.child(callback_form(page, cx, theme));
    }
    panel
        .child(
            row(0.0).justify_end().child(
                secondary(theme, "acct-add-cancel", None, t(locale, "common.cancel"))
                    .on_press(cx.listener(|page, cx, _: &PressEvent| page.close_add_dialog(cx))),
            ),
        )
        .into_element()
}

fn authorization_link(
    page: &AccountsPage,
    cx: &PageCx,
    theme: crate::theme::ThemeMode,
    url: &str,
) -> AnyElement {
    let copied = page.add.copied && !page.add.copied_code;
    stack(8.0)
        .p(px(10.0))
        .rounded(px(10.0))
        .bg(Token::Well.color(theme))
        .border_1()
        .border_color(Token::BorderSoft.color(theme))
        .child(
            description(page, theme, t(page.locale, "accountsPage.authUrlLabel").to_owned())
                .text_size(px(10.0))
                .line_height(px(13.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            view()
                .test_id("acct-add-url")
                .w_full()
                .text_size(px(10.0))
                .line_height(px(13.0))
                .text_color(Token::FgFaint.color(theme))
                .child(text(url.to_owned()).truncate()),
        )
        .child(
            row(8.0)
                .child(
                    secondary(
                        theme,
                        "acct-add-open",
                        Some("externalLink"),
                        t(page.locale, "accountsPage.openBrowser"),
                    )
                    .on_press(cx.listener(|page, _cx, _: &PressEvent| page.open_add_auth_url())),
                )
                .child(
                    secondary(
                        theme,
                        "acct-add-copy-url",
                        Some(if copied { "check" } else { "copy" }),
                        t(page.locale, if copied {
                            "accountsPage.copied"
                        } else {
                            "accountsPage.copyUrl"
                        }),
                    )
                    .on_press(cx.listener(|page, cx, _: &PressEvent| page.copy_add_auth_url(cx))),
                ),
        )
        .into_element()
}

fn callback_form(page: &AccountsPage, cx: &PageCx, theme: crate::theme::ThemeMode) -> AnyElement {
    let ready = page.add.busy == Some(AddBusy::Finish);
    stack(6.0)
        .child(field_label(page, theme, t(page.locale, "accountsPage.callbackLabel")))
        .child(
            row(8.0)
                .child(
                    add_input(theme, "acct-add-callback")
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            field(
                                cx,
                                "acct-callback-editor",
                                &page.add.callback,
                                t(page.locale, "accountsPage.callbackPlaceholder"),
                                |page, text, _| page.add.callback = text,
                            )
                            .compact_code()
                            .center_placeholder()
                            .secret()
                            .on_submit(AccountsPage::run_submit_login_callback),
                        ),
                )
                .child({
                    let mut submit = row(0.0)
                        .test_id("acct-add-callback-submit")
                        .label(t(page.locale, "accountsPage.submitCallback"))
                        .justify_center()
                        .h(px(34.0))
                        .px(px(12.0))
                        .rounded(px(10.0))
                        .bg(Token::Accent.color(theme))
                        .text_color(Token::OnAccent.color(theme))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD);
                    if ready {
                        submit = submit
                            .cursor_pointer()
                            .hover(move |s| s.bg(Token::AccentHover.color(theme)))
                            .on_press(cx.listener(|page, cx, _: &PressEvent| {
                                page.run_submit_login_callback(cx)
                            }));
                    } else {
                        submit = submit.opacity(0.55);
                    }
                    submit.child(text(t(page.locale, "accountsPage.submitCallback")))
                }),
        )
        .into_element()
}
