//! 分享码只含可追溯的远程成员。本地成员用 .agd 完整导出。
use super::view::SkillCardsPage;
use crate::{
    chrome::detail,
    events::{ToastTone, toast},
    i18n::{t, tf},
    icons::{icon, spin},
    theme::Token,
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

fn stack(gap: f32) -> Div {
    div().flex().flex_col().flex_shrink_0().gap(px(gap))
}
pub fn share_sheet_dialog_interactive(
    page: &SkillCardsPage,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let state = page.share_state();
    let Some(deck) = &state.open else {
        return div().into_any_element();
    };
    let (l, m) = (page.locale(), page.theme_mode());
    let hint = || {
        div()
            .text_size(px(11.))
            .line_height(px(13.))
            .text_color(Token::FgMuted.color(m))
    };
    let section = |glyph: &str, key: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .line_height(px(16.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon(glyph, 16., Token::Accent.color(m)))
            .child(t(l, key))
    };
    let header = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .px(px(24.))
        .pt(px(16.))
        .pb(px(12.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .child(icon("share", 16., Token::Accent.color(m)))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t(l, "skillCards.shareDeck")),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .text_color(Token::FgMuted.color(m))
                .child(deck.name.clone()),
        )
        .child(
            detail::close(m, "share-close")
                .size(px(26.))
                .rounded(px(7.))
                .tooltip(crate::chrome::tip(t(l, "common.close").to_owned()))
                .aria_label(t(l, "common.close").to_owned())
                .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                .test_support(),
        );
    let code = div()
        .id("share-code")
        .aria_label(t(l, "common.copy").to_owned())
        .flex_shrink_0()
        .h(px(96.))
        .p(px(8.))
        .rounded(px(8.))
        .overflow_y_scroll()
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Well.color(m))
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(Token::FgMuted.color(m))
        .when(state.code.is_some(), |el| {
            el.cursor_pointer()
                .hover(move |s| s.border_color(Token::Accent.color(m)))
        })
        .when(state.error.is_some(), |el| {
            el.text_color(Token::DangerFg.color(m))
        })
        .child(
            state
                .error
                .as_deref()
                .or_else(|| state.code_text())
                .unwrap_or_else(|| t(l, "skillCards.shareCodeGenerating"))
                .to_owned(),
        )
        .on_click(cx.listener(|p, _, _, cx| {
            if let Some(code) = p.share_state().code_text().filter(|s| !s.is_empty()) {
                cx.write_to_clipboard(ClipboardItem::new_string(code.to_owned()));
                p.copy_share_code();
                toast(
                    t(p.locale(), "shareResultCard.copied").to_owned(),
                    ToastTone::Success,
                );
                cx.notify();
            }
        }))
        .test_support();
    let link = stack(8.)
        .child(section("qrCode", "skillCards.shareCodeSection"))
        .child(hint().child(format!(
            "{} · {}",
            t(l, "shareResultCard.pasteToImportHint"),
            tf(
                l,
                "skillCards.shareCodeCount",
                &[("count", &state.code_remote.to_string())]
            )
        )))
        .child(code)
        .when(state.code_local > 0, |s| {
            s.child(
                hint()
                    .id("share-code-excluded")
                    .text_color(Token::Warn.color(m))
                    .child(tf(
                        l,
                        "skillCards.shareCodeExcluded",
                        &[("count", &state.code_local.to_string())],
                    ))
                    .test_support(),
            )
        });
    let export = div()
        .id("share-export")
        .h(px(28.))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(20.))
        .rounded(px(6.))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .bg(Token::Accent.color(m))
        .text_color(Token::OnAccent.color(m))
        .when(!state.exporting, |el| {
            el.cursor_pointer()
                .hover(move |el| el.bg(Token::AccentHover.color(m)))
                .on_click(cx.listener(|p, _, _, cx| p.export_share(cx)))
        })
        .child(div().size(px(16.)).when(state.exporting, |el| {
            el.child(spin(
                "deck-exporting".into(),
                "loader",
                16.,
                Token::OnAccent.color(m),
                cx,
            ))
        }))
        .child(t(l, "skillCards.shareBundleExport"))
        .test_support();
    let bundle = stack(8.)
        .child(section("packageOpen", "skillCards.shareBundleSection"))
        .child(
            hint()
                .line_height(px(18.))
                .child(t(l, "skillCards.shareBundleHint")),
        )
        .child(export)
        .when_some(state.export_path.clone(), |s, path| {
            let has_parent = std::path::Path::new(&path)
                .parent()
                .is_some_and(|p| !p.as_os_str().is_empty());
            s.child(
                div()
                    .flex()
                    .min_w(px(0.))
                    .items_center()
                    .gap(px(8.))
                    .child(
                        hint()
                            .id("share-export-path")
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .aria_label(path.clone())
                            .tooltip(crate::chrome::tip(path.clone()))
                            .child(path)
                            .test_support(),
                    )
                    .when(has_parent, |row| {
                        row.child(
                            div()
                                .id("share-open-folder")
                                .h(px(28.))
                                .flex()
                                .items_center()
                                .px(px(12.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(move |el| el.bg(Token::PanelHover.color(m)))
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(t(l, "skillCards.shareBundleOpenFolder"))
                                .on_click(cx.listener(|p, _, _, _| p.reveal_share_export()))
                                .test_support(),
                        )
                    }),
            )
        });
    stack(0.)
        .id("share-card")
        .occlude()
        .w(px(460.))
        .max_w(relative(1.))
        .max_h(relative(1.))
        .overflow_y_scroll()
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_color(Token::Fg.color(m))
        .child(header)
        .child(
            stack(16.)
                .px(px(24.))
                .py(px(16.))
                .child(link)
                .child(div().h(px(1.)).bg(Token::BorderSoft.color(m)))
                .child(bundle),
        )
        .test_support()
        .into_any_element()
}
