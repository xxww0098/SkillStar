//! 无可展示读数时，操作入口与错误说明分别取自快照。
use super::*;
use crate::i18n::t;

pub(super) fn content(
    account: &AccountView,
    grid: bool,
    masked: bool,
    locale: Locale,
    mode: ThemeMode,
) -> Div {
    let usage = account.usage.as_ref();
    let error = usage
        .and_then(|u| u.error.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let message = match error {
        Some(_) if masked => t(locale, "accountsPage.quotaFailed").to_owned(),
        Some(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
        None => t(locale, "accountsPage.noQuota").to_owned(),
    };
    let text = div()
        .id(if error.is_some() {
            format!("acct-quota-error-{}", account.id)
        } else {
            "acct-quota-empty".to_owned()
        })
        .aria_label(message.clone())
        .min_w(px(0.))
        .w_full()
        .text_size(px(if grid && error.is_none() { 11. } else { 10. }))
        .line_height(px(if error.is_some() && grid { 15. } else { 13. }))
        .text_color(
            if error.is_some() {
                Token::DangerFg
            } else if grid {
                Token::FgMuted
            } else {
                Token::FgFaint
            }
            .color(mode),
        )
        .when(grid, |el| {
            el.text_center()
                .when(error.is_some(), |s| s.p(px(4.)))
                .when(error.is_none(), |s| s.py(px(8.)))
        })
        .when(!grid, |el| el.truncate())
        .child(message)
        .test_support();
    let mut body = div()
        .flex()
        .flex_col()
        .min_w(px(0.))
        .w_full()
        .gap(px(5.))
        .child(text);
    if grid
        && let Some(action) = usage.and_then(|u| u.action.as_ref())
        && action.url.starts_with("https://")
    {
        let url = action.url.clone();
        body = body.child(
            div()
                .id(format!("acct-quota-action-{}", account.id))
                .role(Role::Button)
                .aria_label(action.label.clone())
                .flex()
                .items_center()
                .justify_center()
                .self_center()
                .flex_shrink_0()
                .max_w_full()
                .gap(px(4.))
                .h(px(22.))
                .px(px(9.))
                .rounded(px(6.))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(mode))
                .bg(Token::AccentSoft.color(mode))
                .hover(move |s| s.bg(Token::Accent.color(mode)))
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::AccentFg.color(mode))
                .child(crate::icons::icon(
                    "externalLink",
                    11.,
                    Token::AccentFg.color(mode),
                ))
                .child(div().min_w(px(0.)).truncate().child(action.label.clone()))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    cx.open_url(&url);
                })
                .test_support(),
        );
    }
    body
}
