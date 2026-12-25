use super::*;

pub(in crate::pages::marketplace) struct SnapshotBanner {
    pub prefix: &'static str,
    pub locale: Locale,
    pub open: bool,
    pub refreshing: bool,
}

impl SnapshotBanner {
    pub(in crate::pages::marketplace) fn element<P: 'static>(
        self,
        error: &SnapshotErrorInfo,
        cx: &Cx<P>,
        toggle: impl Fn(&mut P) + 'static,
        retry: impl Fn(&mut P, &Cx<P>) + 'static,
    ) -> AnyElement {
        let theme = mode();
        let is_warn = error.kind == SnapshotStatusTag::ErrorFallback;
        let accent = if is_warn {
            Token::Warn.color(theme)
        } else {
            Token::Danger.color(theme)
        };
        let text_color = if is_warn {
            accent
        } else {
            Token::DangerFg.color(theme)
        };
        let hover = Token::PanelHover.color(theme);
        let accent_bg = if is_warn {
            Token::WarnBg.color(theme)
        } else {
            Token::DangerBg.color(theme)
        };
        let accent_border = if is_warn {
            Token::WarnBorder.color(theme)
        } else {
            Token::DangerBorder.color(theme)
        };
        let prefix = self.prefix;
        let open = self.open;
        let refreshing = self.refreshing;
        let locale = self.locale;
        let mut banner = view()
            .test_id(&format!("{prefix}-snapshot-banner"))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .mx(px(crate::layout::PAGE_PAD))
            .mt(px(crate::layout::SKILL_SCROLL_PT))
            .gap(px(8.0))
            .px(px(16.0))
            .py(px(8.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(accent_border)
            .bg(accent_bg)
            .child(
                view()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(crate::icons::icon("alertTriangle", 14.0, accent))
                            .child(
                                text(snapshot_banner_headline(locale, error))
                                    .text_size(px(11.0))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .line_height(px(14.))
                                    .text_color(text_color),
                            ),
                    )
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .when(
                                !error.detail.trim().is_empty(),
                                |this| {
                                    this.child(
                                        view()
                                            .test_id(&format!("{prefix}-banner-detail-toggle"))
                                            .role(AccessibilityRole::Button)
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(8.0))
                                            .border_1()
                                            .border_color(Token::Border.color(theme))
                                            .bg(Token::Well.color(theme))
                                            .cursor_pointer()
                                            .focusable(true)
                                            .focus_visible(move |s| {
                                                s.shadow(crate::material::focus_ring(theme))
                                            })
                                            .hover(move |el| el.bg(hover))
                                            .line_height(px(13.))
                                            .text_size(px(10.0))
                                            .text_color(Token::FgMuted.color(theme))
                                            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                                toggle(page);
                                                cx.notify();
                                            }))
                                            .child(text(if open {
                                                mt(locale, "marketplace.hideErrorDetails")
                                            } else {
                                                mt(locale, "marketplace.viewErrorDetails")
                                            })),
                                    )
                                },
                            )
                            .child(
                                view()
                                    .test_id(&format!("{prefix}-banner-retry"))
                                    .role(AccessibilityRole::Button)
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(Token::Border.color(theme))
                                    .bg(Token::Well.color(theme))
                                    .cursor_pointer()
                                    .focusable(true)
                                    .focus_visible(move |s| {
                                        s.shadow(crate::material::focus_ring(theme))
                                    })
                                    .hover(move |el| el.bg(hover))
                                    .line_height(px(14.))
                                    .text_size(px(11.0))
                                    .text_color(Token::Fg.color(theme))
                                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                        retry(page, cx);
                                        cx.notify();
                                    }))
                                    .child(if refreshing {
                                        crate::icons::spin(
                                            format!("{prefix}-retry-spin"),
                                            "refresh",
                                            11.,
                                            Token::Fg.color(theme),
                                        )
                                    } else {
                                        crate::icons::icon("refresh", 11., Token::Fg.color(theme))
                                    })
                                    .child(text(if refreshing {
                                        mt(locale, "marketplace.retrying")
                                    } else {
                                        crate::i18n::t(locale, "common.retry").to_string()
                                    })),
                            ),
                    ),
            );
        if open && !error.detail.trim().is_empty() {
            banner = banner.child(
                // Kit 的这块整块 `overflow_y_scroll`：错误长了在块里滚，上限 122 不变。
                crate::chrome::scroller()
                    .test_id(&format!("{prefix}-banner-detail"))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(Token::Well.color(theme))
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(theme))
                    .line_height(px(13.))
                    .max_h(px(122.))
                    .child(
                        text(snapshot_banner_detail(error)).test_id(&format!(
                            "{prefix}-banner-detail-text"
                        )),
                    ),
            );
        }
        view()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(banner)
            .into_element()
    }
}
