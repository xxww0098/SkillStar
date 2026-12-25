//! 商店的筛选行与卡片。卡片宽度跟着量到的看板宽度走（`card_shell::BoardWidth`）。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    store_state::StoreFilter,
    types::{McpTransport, StoreItem},
    view::{McpPage, PageCx},
};
use crate::{chrome, theme::{MONO_FONT, Token}};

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

pub(super) fn store_filters(page: &McpPage, cx: &PageCx) -> AnyElement {
    let locale = page.locale;
    let mode = crate::theme::mode().get();
    let mut filters = view()
        .test_id("mcp-store-filters")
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
        let mut slot = view()
            .test_id(&format!("mcp-store-filter-{}", filter.as_str()))
            .role(AccessibilityRole::Button)
            .label(ms(locale, key))
            .flex()
            .items_center()
            .cursor_pointer()
            .h(px(26.))
            .px(px(10.))
            .rounded(px(7.))
            .text_size(px(11.))
            .child(text(ms(locale, key)));
        if page.state.store_filter == filter {
            slot = slot
                .bg(Token::AccentSoft.color(mode))
                .text_color(Token::AccentFg.color(mode))
                .font_weight(FontWeight::SEMIBOLD);
        } else {
            slot = slot.hover(move |s| s.bg(Token::PanelHover.color(mode)));
        }
        filters = filters.child(
            slot.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.store_filter = filter;
                cx.notify();
            })),
        );
    }
    let mut row = view()
        .h(px(44.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(11.))
        .child(filters)
        .child(view().flex_1());
    if let Some(error) = page.state.store_online_error.clone() {
        row = row.child(
            view()
                .test_id("mcp-store-online-error")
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
                .child(crate::icons::icon("alertTriangle", 12., Token::Warn.color(mode)))
                .tooltip(chrome::tip(error.clone()))
                .child(view().min_w(px(0.)).child(text(error).truncate())),
        );
    }
    row = row
        .child(
            view()
                .flex_shrink_0()
                .text_color(Token::FgMuted.color(mode))
                .font_weight(FontWeight::MEDIUM)
                .child(text(ms(locale, "storeOnlineLabel"))),
        )
        .child(
            crate::slide_switch::track(
                "mcp-store-online-toggle",
                page.state.store_online,
                false,
                mode,
            )
            .label(ms(locale, "storeOnlineHint"))
            .tooltip(chrome::tip(ms(locale, "storeOnlineHint")))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.set_store_online(!page.state.store_online, cx);
                cx.notify();
            })),
        );
    row.into_element()
}

/// 卡片只用状态快照（卡宽）与文案：列表的行闭包拿不到整页。
pub(super) fn store_card(
    state: &super::super::view::McpPageState,
    locale: crate::i18n::Locale,
    item: &StoreItem,
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let id = item.id.clone();
    let card_id = format!("mcp-store-card-{id}");
    let copy_id = id.clone();
    let have = item.have.as_ref().is_some_and(|name| !name.is_empty());
    let runner = match item.runs.as_str() {
        "" | "remote" | "sse" => item.transport.as_str().to_uppercase(),
        _ => item.runs.clone(),
    };
    let badge = |key: &str| {
        let base = view()
            .flex_shrink_0()
            .text_size(px(10.))
            .line_height(px(12.))
            .rounded(px(5.))
            .font_weight(FontWeight::MEDIUM)
            .px(px(6.))
            .py(px(1.))
            .child(text(ms(locale, key)));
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
        view()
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
            .into_element()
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
    let mut install = view()
        .test_id(&format!("mcp-store-install-{id}"))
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
        .hover(move |s| {
            s.bg(if have {
                Token::PanelHover
            } else {
                Token::AccentHover
            }
            .color(mode))
        })
        .children(have.then(|| crate::icons::icon("check", 12., Token::Ok.color(mode))))
        .child(text(ms(
            locale,
            if have {
                "storeInstalled"
            } else {
                "storeInstall"
            },
        )))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.begin_install(&id, false, cx);
            cx.notify();
        }));
    if have {
        install = install
            .border_1()
            .border_color(Token::Border.color(mode))
            .tooltip(chrome::tip(format!(
                "{}: {}",
                ms(locale, "storeOpenExistingBtn"),
                item.have.as_deref().unwrap_or_default()
            )));
    }
    view()
        .test_id(&card_id)
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(state.store_width.card(false)))
        .h(px(CARD_HEIGHT))
        .rounded(px(16.))
        .overflow_hidden()
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .hover(move |s| s.bg(Token::CardHover.color(mode)))
        .child(
            view()
                .flex()
                .flex_col()
                .flex_1()
                .p(px(14.))
                .gap(px(8.))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(avatar)
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    view()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.))
                                                .line_height(px(16.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_size(px(13.))
                                                .child(text(title).truncate()),
                                        )
                                        .children(item.featured.then(|| {
                                            badge("storeFeatured").into_element()
                                        })),
                                )
                                .child(
                                    view()
                                        .text_size(px(10.))
                                        .line_height(px(12.))
                                        .text_color(Token::FgMuted.color(mode))
                                        .child(text(publisher).truncate()),
                                ),
                        ),
                )
                .child(
                    // Kit 两行截断；nsh 用两行高度硬裁。
                    view()
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(mode))
                        .line_height(px(18.))
                        .max_h(px(36.))
                        .overflow_hidden()
                        .child(text(item.description.clone())),
                ),
        )
        .child(
            view()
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
                    view()
                        .text_color(Token::FgMuted.color(mode))
                        .text_size(px(10.))
                        .min_w(px(0.))
                        .flex_1()
                        .font_family(MONO_FONT)
                        .child(text(runner).truncate()),
                )
                .children(item.sign_in.then(|| badge("storeSignInBadge").into_element()))
                .children((!item.sign_in && !item.inputs.is_empty()).then(|| {
                    badge("storeSetupBadge").into_element()
                }))
                .children(have.then(|| {
                    view()
                        .test_id(&format!("mcp-store-clone-{copy_id}"))
                        .role(AccessibilityRole::Button)
                        .label(ms(locale, "storeCloneBtn"))
                        .cursor_pointer()
                        .tooltip(chrome::tip(ms(locale, "storeCloneBtn")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .child(crate::icons::icon("copy", 12., Token::FgMuted.color(mode)))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.begin_install(&copy_id, true, cx);
                            cx.notify();
                        }))
                        .into_element()
                }))
                .child(install),
        )
        .into_element()
}
