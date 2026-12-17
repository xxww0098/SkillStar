use super::*;
use crate::pages::mcp::types::McpTransport;

pub(super) const CARD_HEIGHT: f32 = 156.;

fn store_owner(item: &StoreItem) -> Option<String> {
    let icon = item.icon.trim().split(['?', '#']).next()?;
    let owner = icon.strip_suffix(".png").and_then(|url| {
        url.strip_prefix("https://github.com/")
            .or_else(|| url.strip_prefix("http://github.com/"))
    });
    crate::repo_avatar::sanitize_github_owner(owner)
        .or_else(|| crate::repo_avatar::owner_from_git_url(Some(&item.homepage)))
}

impl McpPage {
    pub(super) fn store_filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.mode;
        let mut filters = div()
            .id("mcp-store-filters")
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(32.))
            .p(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode));
        for (filter, key) in [
            (StoreFilter::All, "storeFilterAll"),
            (StoreFilter::Featured, "storeFilterFeatured"),
            (StoreFilter::Stdio, "storeFilterStdio"),
            (StoreFilter::Remote, "storeFilterRemote"),
        ] {
            filters = filters.child(
                div()
                    .id(format!("mcp-store-filter-{}", filter.as_str()))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .text_size(px(11.))
                    .when(self.state.store_filter == filter, |slot| {
                        slot.bg(Token::AccentSoft.color(mode))
                            .text_color(Token::AccentFg.color(mode))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(ms(self.locale, key))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.state.store_filter = filter;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        div()
            .h(px(44.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(11.))
            .child(filters.test_support())
            .child(div().flex_1())
            .when_some(self.state.store_online_error.clone(), |row, error| {
                row.child(
                    div()
                        .id("mcp-store-online-error")
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .max_w(px(260.))
                        .min_w(px(0.))
                        .px(px(8.))
                        .h(px(24.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(Token::WarnBorder.color(mode))
                        .bg(Token::WarnBg.color(mode))
                        .text_color(Token::Warn.color(mode))
                        .text_size(px(10.))
                        .child(crate::icons::icon(
                            "alertTriangle",
                            12.,
                            Token::Warn.color(mode),
                        ))
                        .tooltip(crate::chrome::tip(error.clone()))
                        .child(div().min_w(px(0.)).truncate().child(error))
                        .test_support(),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(Token::FgMuted.color(mode))
                    .font_weight(FontWeight::MEDIUM)
                    .child(ms(self.locale, "storeOnlineLabel")),
            )
            .child(
                crate::slide_switch::track(
                    "mcp-store-online-toggle".into(),
                    self.state.store_online,
                    false,
                    mode,
                )
                .tooltip(crate::chrome::tip(ms(self.locale, "storeOnlineHint")))
                .on_click(cx.listener(|page, _, _, cx| {
                    crate::pages::mcp::actions::set_store_online(
                        page,
                        !page.state.store_online,
                        cx,
                    );
                    cx.notify();
                }))
                .test_support(),
            )
            .into_any_element()
    }

    pub(super) fn store_card(&self, item: &StoreItem, cx: &mut Context<Self>) -> AnyElement {
        let mode = self.mode;
        let id = item.id.clone();
        let copy_id = id.clone();
        let have = item.have.as_ref().is_some_and(|name| !name.is_empty());
        let runner = match item.runs.as_str() {
            "" | "remote" | "sse" => item.transport.as_str().to_uppercase(),
            _ => item.runs.clone(),
        };
        let badge = |key: &str| {
            let base = div()
                .flex_shrink_0()
                .text_size(px(10.))
                .line_height(px(12.))
                .rounded(px(5.))
                .font_weight(FontWeight::MEDIUM)
                .px(px(6.))
                .py(px(1.))
                .child(ms(self.locale, key));
            match key {
                "storeFeatured" => base
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .bg(Token::AccentSoft.color(mode))
                    .text_color(Token::AccentFg.color(mode)),
                "storeSignInBadge" => base
                    .border_1()
                    .border_color(Token::WarnBorder.color(mode))
                    .bg(Token::WarnBg.color(mode))
                    .text_color(Token::Warn.color(mode)),
                _ => base
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .text_color(Token::FgMuted.color(mode)),
            }
        };
        let avatar = if let Some(owner) = store_owner(item) {
            crate::repo_avatar::repo_avatar_element(Some(&owner), false, false, 34., 9., mode)
        } else {
            div()
                .size(px(34.))
                .flex_shrink_0()
                .border_1()
                .border_color(Token::Border.color(mode))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .bg(Token::Well.color(mode))
                .child(crate::icons::icon(
                    if item.transport == McpTransport::Stdio {
                        "terminal"
                    } else {
                        "globe"
                    },
                    15.,
                    Token::FgMuted.color(mode),
                ))
                .into_any_element()
        };
        let title = if item.title.is_empty() {
            id.clone()
        } else {
            item.title.clone()
        };
        let publisher = if item.publisher.is_empty() {
            id.clone()
        } else {
            item.publisher.clone()
        };
        div()
            .id(format!("mcp-store-card-{id}"))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(self.state.store_width.card(false))
            .h(px(CARD_HEIGHT))
            .rounded(px(16.))
            .overflow_hidden()
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode))
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .p(px(14.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(avatar)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .truncate()
                                                    .line_height(px(16.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_size(px(13.))
                                                    .child(title),
                                            )
                                            .when(item.featured, |row| {
                                                row.child(badge("storeFeatured"))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(10.))
                                            .line_height(px(12.))
                                            .text_color(Token::FgMuted.color(mode))
                                            .child(publisher),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(Token::FgMuted.color(mode))
                            .line_height(px(18.))
                            .line_clamp(2)
                            .overflow_hidden()
                            .child(item.description.clone()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .h(px(38.))
                    .px(px(14.))
                    .gap(px(6.))
                    .rounded_bl(px(15.))
                    .rounded_br(px(15.))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(mode))
                    .bg(Token::Well.color(mode))
                    .child(
                        div()
                            .text_color(Token::FgMuted.color(mode))
                            .text_size(px(10.))
                            .truncate()
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .child(runner),
                    )
                    .when(item.sign_in, |row| row.child(badge("storeSignInBadge")))
                    .when(!item.sign_in && !item.inputs.is_empty(), |row| {
                        row.child(badge("storeSetupBadge"))
                    })
                    .child(div().flex_1())
                    .when(have, |row| {
                        row.child(
                            div()
                                .id(format!("mcp-store-clone-{copy_id}"))
                                .cursor_pointer()
                                .tooltip(crate::chrome::tip(ms(self.locale, "storeCloneBtn")))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(26.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(Token::Border.color(mode))
                                .child(crate::icons::icon("copy", 12., Token::FgMuted.color(mode)))
                                .on_click(cx.listener(move |page, _, _, cx| {
                                    page.begin_install(&copy_id, true);
                                    cx.notify();
                                }))
                                .test_support(),
                        )
                    })
                    .child(
                        div()
                            .id(format!("mcp-store-install-{id}"))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .bg(if have { Token::Card } else { Token::Accent }.color(mode))
                            .text_color(if have { Token::Fg } else { Token::OnAccent }.color(mode))
                            .when(have, |el| {
                                el.border_1()
                                    .border_color(Token::Border.color(mode))
                                    .tooltip(crate::chrome::tip(format!(
                                        "{}: {}",
                                        ms(self.locale, "storeOpenExistingBtn"),
                                        item.have.as_deref().unwrap_or_default()
                                    )))
                                    .child(crate::icons::icon("check", 12., Token::Ok.color(mode)))
                            })
                            .hover(move |s| {
                                s.bg(if have {
                                    Token::PanelHover
                                } else {
                                    Token::AccentHover
                                }
                                .color(mode))
                            })
                            .child(ms(
                                self.locale,
                                if have {
                                    "storeInstalled"
                                } else {
                                    "storeInstall"
                                },
                            ))
                            .on_click(cx.listener(move |page, _, _, cx| {
                                page.begin_install(&id, false);
                                cx.notify();
                            }))
                            .test_support(),
                    ),
            )
            .test_support()
            .into_any_element()
    }
}
