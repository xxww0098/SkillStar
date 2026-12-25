//! 分享码弹窗：分享码只含可追溯的远程成员，本地成员用 .agd 完整导出。
use nsh_core::prelude::*;

use crate::{
    chrome,
    events::{ToastTone, toast},
    i18n::{t, tf},
    pages::skill_cards::view::{PageCx, SkillCardsPage},
    theme::Token,
};

fn stack(gap: f32) -> View {
    view().flex().flex_col().flex_shrink_0().gap(px(gap))
}

/// 分享卡（壳的 pane 弹窗层里居中）。
pub(super) fn share_sheet_dialog(page: &SkillCardsPage, cx: &PageCx) -> AnyElement {
    let state = page.share_state();
    let Some(deck) = &state.open else {
        return view().into_element();
    };
    let (l, m) = (page.locale, crate::theme::mode().get());
    let hint = || {
        view()
            .text_size(px(11.0))
            .line_height(px(13.0))
            .text_color(Token::FgMuted.color(m))
    };
    let section = |glyph: &str, key: &'static str| {
        view()
            .flex()
            .items_center()
            .gap(px(8.0))
            .line_height(px(16.0))
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(crate::icons::icon(glyph, 16.0, Token::Accent.color(m)))
            .child(text(t(l, key)))
    };
    let header = view()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.0))
        .px(px(24.0))
        .pt(px(16.0))
        .pb(px(12.0))
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .child(crate::icons::icon("share", 16.0, Token::Accent.color(m)))
        .child(
            text(t(l, "skillCards.shareDeck"))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            view().flex_1().min_w(px(0.0)).child(
                text(deck.name.clone())
                    .truncate()
                    .text_size(px(13.0))
                    .text_color(Token::FgMuted.color(m)),
            ),
        )
        .child(
            chrome::detail::close(m, "share-close")
                .size(px(26.0))
                .rounded(px(7.0))
                .tooltip(chrome::tip(t(l, "common.close")))
                .label(t(l, "common.close"))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.dismiss_dialog(cx))),
        );
    let code_text = state
        .error
        .as_deref()
        .map(str::to_owned)
        .or_else(|| state.code_text().map(str::to_owned))
        .unwrap_or_else(|| t(l, "skillCards.shareCodeGenerating").to_owned());
    let mut code = view()
        .test_id("share-code")
        .label(t(l, "common.copy"))
        .flex_shrink_0()
        .h(px(96.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Well.color(m))
        .text_size(px(11.0))
        .line_height(px(16.0))
        .text_color(if state.error.is_some() {
            Token::DangerFg.color(m)
        } else {
            Token::FgMuted.color(m)
        })
        .child(text(code_text));
    if state.code.is_some() {
        code = code
            .cursor_pointer()
            .hover(move |s| s.border_color(Token::Accent.color(m)));
    }
    let code = code.on_press(cx.listener(|page, cx, _event: &PressEvent| {
        if let Some(code) = page
            .share_state()
            .code_text()
            .filter(|s| !s.is_empty())
        {
            // 回话只有被平台拒了（`Failed`）才说明没写进去；Kit 在这一步从不提示失败，
            // 交出去没回话（`Requested`）的也不回报，等它是为了让 must_use 的回话落地。
            let answer = set_clipboard_text(code.to_owned());
            cx.spawn_with(|_cx| async move {
                answer.await;
            });
            page.copy_share_code();
            toast(
                t(page.locale, "shareResultCard.copied").to_owned(),
                ToastTone::Success,
            );
            cx.notify();
        }
    }));
    let mut link = stack(8.0)
        .child(section("qrCode", "skillCards.shareCodeSection"))
        .child(
            hint().child(text(format!(
                "{} · {}",
                t(l, "shareResultCard.pasteToImportHint"),
                tf(
                    l,
                    "skillCards.shareCodeCount",
                    &[("count", &state.code_remote.to_string())]
                )
            ))),
        )
        .child(code);
    if state.code_local > 0 {
        link = link.child(
            hint()
                .test_id("share-code-excluded")
                .text_color(Token::Warn.color(m))
                .child(text(tf(
                    l,
                    "skillCards.shareCodeExcluded",
                    &[("count", &state.code_local.to_string())],
                ))),
        );
    }
    let mut export = view()
        .test_id("share-export")
        .h(px(28.0))
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .px(px(20.0))
        .rounded(px(6.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .bg(Token::Accent.color(m))
        .text_color(Token::OnAccent.color(m))
        .child(if state.exporting {
            view().size(px(16.0)).child(crate::icons::spin(
                "deck-exporting".into(),
                "loader",
                16.0,
                Token::OnAccent.color(m),
            ))
        } else {
            view().size(px(16.0))
        })
        .child(text(t(l, "skillCards.shareBundleExport")));
    if !state.exporting {
        export = export
            .cursor_pointer()
            .hover(move |el| el.bg(Token::AccentHover.color(m)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| page.export_share(cx)));
    }
    let mut bundle = stack(8.0)
        .child(section("packageOpen", "skillCards.shareBundleSection"))
        .child(hint().line_height(px(18.0)).child(text(t(l, "skillCards.shareBundleHint"))))
        .child(export);
    if let Some(path) = state.export_path.clone() {
        let has_parent = std::path::Path::new(&path)
            .parent()
            .is_some_and(|p| !p.as_os_str().is_empty());
        let mut path_row = view()
            .flex()
            .min_w(px(0.0))
            .items_center()
            .gap(px(8.0))
            .child(
                hint()
                    .test_id("share-export-path")
                    .flex_1()
                    .min_w(px(0.0))
                    .label(path.clone())
                    .tooltip(chrome::tip(path.clone()))
                    .child(text(path.clone()).truncate()),
            );
        if has_parent {
            path_row = path_row.child(
                view()
                    .test_id("share-open-folder")
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(move |el| el.bg(Token::PanelHover.color(m)))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .child(text(t(l, "skillCards.shareBundleOpenFolder")))
                    .on_press(cx.listener(|page, _cx, _event: &PressEvent| {
                        page.reveal_share_export()
                    })),
            );
        }
        bundle = bundle.child(path_row);
    }
    // 标题不动，正文一节自己滚，整张卡收在面板里（Kit：`max_w/max_h(relative(1.))` 是对着
    // 面板算的；nsh 里照 chrome 的写法按遮罩量到的大小收）。
    let card = chrome::pane_fit(
        stack(0.0)
            .test_id("share-card")
            .w(px(460.0))
            .text_color(Token::Fg.color(m))
            .child(header)
            .child(crate::chrome::scroller().flex_shrink(1.0).min_h(px(0.0)).child(
                stack(16.0)
                    .px(px(24.0))
                    .py(px(16.0))
                    .child(link)
                    .child(view().h(px(1.0)).bg(Token::BorderSoft.color(m)))
                    .child(bundle),
            )),
        1.0,
    )
    .on_press(|_event: &PressEvent| {});
    let card = chrome::modal_card(m).child(card);
    card.into_element()
}
