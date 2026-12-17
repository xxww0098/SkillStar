use super::*;

pub(in crate::pages::marketplace) struct SnapshotBanner {
    pub prefix: &'static str,
    pub mode: ThemeMode,
    pub locale: Locale,
    pub open: bool,
    pub refreshing: bool,
}

impl SnapshotBanner {
    pub(in crate::pages::marketplace) fn element<V: 'static>(
        self,
        error: &SnapshotErrorInfo,
        cx: &Context<V>,
        toggle: fn(&mut V),
        retry: fn(&mut V, &mut Context<V>),
    ) -> AnyElement {
        let is_warn =
            error.kind == crate::pages::marketplace::types::SnapshotStatusTag::ErrorFallback;
        let accent = if is_warn {
            Token::Warn.color(self.mode)
        } else {
            Token::Danger.color(self.mode)
        };
        let text_color = if is_warn {
            accent
        } else {
            Token::DangerFg.color(self.mode)
        };
        let hover = Token::PanelHover.color(self.mode);
        let accent_bg = if is_warn {
            Token::WarnBg.color(self.mode)
        } else {
            Token::DangerBg.color(self.mode)
        };
        let accent_border = if is_warn {
            Token::WarnBorder.color(self.mode)
        } else {
            Token::DangerBorder.color(self.mode)
        };
        let mut banner = div()
            .id(format!("{}-snapshot-banner", self.prefix))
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
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .child(crate::icons::icon("alertTriangle", 14.0, accent))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .min_w(px(0.))
                                    .truncate()
                                    .line_height(px(14.))
                                    .text_color(text_color)
                                    .child(snapshot_banner_headline(self.locale, error)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .when(!error.detail.trim().is_empty(), |this| {
                                this.child(
                                    div()
                                        .id(format!("{}-banner-detail-toggle", self.prefix))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(Token::Border.color(self.mode))
                                        .bg(Token::Well.color(self.mode))
                                        .cursor_pointer()
                                        .hover(move |el| el.bg(hover))
                                        .line_height(px(13.))
                                        .text_size(px(10.0))
                                        .text_color(Token::FgMuted.color(self.mode))
                                        .child(if self.open {
                                            mt(self.locale, "marketplace.hideErrorDetails")
                                        } else {
                                            mt(self.locale, "marketplace.viewErrorDetails")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            toggle(this);
                                            cx.notify();
                                        }))
                                        .test_support(),
                                )
                            })
                            .child(
                                div()
                                    .id(format!("{}-banner-retry", self.prefix))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(Token::Border.color(self.mode))
                                    .bg(Token::Well.color(self.mode))
                                    .cursor_pointer()
                                    .hover(move |el| el.bg(hover))
                                    .line_height(px(14.))
                                    .text_size(px(11.0))
                                    .text_color(Token::Fg.color(self.mode))
                                    .child(if self.refreshing {
                                        crate::icons::spin(
                                            format!("{}-retry-spin", self.prefix),
                                            "refresh",
                                            11.,
                                            Token::Fg.color(self.mode),
                                            cx,
                                        )
                                    } else {
                                        crate::icons::icon(
                                            "refresh",
                                            11.,
                                            Token::Fg.color(self.mode),
                                        )
                                    })
                                    .child(if self.refreshing {
                                        mt(self.locale, "marketplace.retrying")
                                    } else {
                                        crate::i18n::t(self.locale, "common.retry").to_string()
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        retry(this, cx);
                                        cx.notify();
                                    }))
                                    .test_support(),
                            ),
                    ),
            );
        if self.open && !error.detail.trim().is_empty() {
            banner = banner.child(
                div()
                    .id(format!("{}-banner-detail", self.prefix))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(Token::Well.color(self.mode))
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(self.mode))
                    .font_family(component::Theme::global(cx).mono_font_family.clone())
                    .line_height(px(13.))
                    .max_h(px(122.))
                    .overflow_y_scroll()
                    .child(snapshot_banner_detail(error))
                    .test_support(),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(banner.test_support())
            .into_any_element()
    }
}
