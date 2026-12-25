//! Skill import, including the parked state that remains accessible across pages
//! （Kit 的 `import_modal_sections.rs`）。
//!
//! 弹窗卡片走 [`crate::chrome::modal`]（遮罩 / Esc 都走 `close_import`）；
//! 卡片 512 定宽、头钉在顶部，`modal_fit` 给窗口上限兜底——弹窗卡片不写
//! `max_w/max_h(relative(..))`（nsh 的百分比对着外面的包装算）。

use nsh_core::prelude::*;

use super::import_modal_view::{header_icon_well, header_title, IMPORT_CARD_W};
use super::{MySkillsPage, view::PageCx};
use crate::{
    chrome,
    i18n::t,
    pages::my_skills::import_modal_state::Phase,
    theme::Token,
};

mod results;
mod select;
mod share;

pub(super) fn row() -> nsh_core::element::View {
    view()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .flex_shrink_0()
}
/// 一相的正文。`flex_shrink(1)`：卡顶到窗口给的上限时正文让位，让的是里面带滚动区的那一节
/// （GPUI 默认 `flex-shrink: 1`，nsh 默认 0——不让的话窗口矮了按钮被挤出窗口）。
pub(super) fn body(id: &'static str) -> nsh_core::element::View {
    view()
        .test_id(id)
        .flex()
        .flex_col()
        .w_full()
        .min_h(px(0.))
        .flex_shrink(1.0)
        .gap(px(12.))
}
pub(super) fn muted(mode: crate::theme::ThemeMode) -> nsh_core::element::View {
    view()
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(Token::FgMuted.color(mode))
}
pub(super) fn button(
    id: &'static str,
    mode: crate::theme::ThemeMode,
    primary: bool,
) -> nsh_core::element::View {
    view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(32.))
        .px(px(10.))
        .rounded(px(8.))
        .flex_shrink_0()
        .cursor_pointer()
        .border_1()
        .border_color(
            if primary {
                Token::Accent
            } else {
                Token::Border
            }
            .color(mode),
        )
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if primary { Token::OnAccent } else { Token::Fg }.color(mode))
        .bg(if primary { Token::Accent } else { Token::Well }.color(mode))
        .hover(move |s| {
            if primary {
                s.opacity(0.9)
            } else {
                s.bg(Token::CardHover.color(mode))
            }
        })
}
fn input(id: &'static str, mode: crate::theme::ThemeMode) -> nsh_core::element::View {
    view()
        .test_id(id)
        .w_full()
        .flex_shrink_0()
        .h(px(32.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Input.color(mode))
        .flex()
        .items_center()
}
pub(super) fn badge(
    icon: &str,
    tone: Token,
    mode: crate::theme::ThemeMode,
    dim: f32,
) -> nsh_core::element::View {
    view()
        .size(px(dim))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(dim * 0.28))
        .bg(tone.color(mode).opacity(0.13))
        .child(crate::icons::icon(icon, dim * 0.5, tone.color(mode)))
}

pub(super) fn import_input_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let label = |key| t(page.locale, key);
    let line = || view().flex_1().h(px(1.)).bg(Token::BorderSoft.color(mode));
    let empty = page.import_url.trim().is_empty();
    let mut content = body("import-input")
        .gap(px(8.))
        .child(
            muted(mode)
                .test_id("import-hint")
                .text_size(px(13.))
                .child(text(label("shareCodeImport.smartInputHint"))),
        )
        .child({
            let mut hint = muted(mode).test_id("import-share-detected");
            if page.import_share_detected {
                hint = hint.child(text(label("shareCodeImport.detected")));
            }
            hint
        })
        .child(
            input("import-url", mode)
                .child(
                    chrome::field::field(
                        cx,
                        "import_url-editor",
                        &page.import_url,
                        label("githubImportModal.placeholder"),
                        |page, text, _| page.import_changed(text),
                    )
                    .code_size(13.)
                    .request_focus(page.import_flow.focus_input.take())
                    .on_submit(|page, cx| page.run_import_scan(false, cx)),
                ),
        )
        .child(
            row()
                .child({
                    let mut scan = button("import-scan", mode, true)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .flex_1();
                    if empty {
                        scan = scan.opacity(0.5).cursor(Cursor::Default);
                    }
                    scan.child(text(label("githubImportModal.scan")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_scan(false, cx)
                        }))
                })
                .child({
                    let mut deep = button("import-deep-scan-start", mode, false)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(mode))
                        .flex_1();
                    if empty {
                        deep = deep.opacity(0.5).cursor(Cursor::Default);
                    }
                    deep.child(text(label("githubImportModal.fullDepthLabel")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_scan(true, cx)
                        }))
                }),
        )
        .child(
            row()
                .mt(px(8.))
                .mb(px(4.))
                .gap(px(16.))
                .child(line())
                .child(muted(mode).line_height(px(13.)).child(text(label("common.or"))))
                .child(line()),
        )
        .child(
            row()
                .child(
                    button("import-pick-file", mode, false)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(mode))
                        .flex_1()
                        .child(crate::icons::icon(
                            "package",
                            14.,
                            Token::FgMuted.color(mode),
                        ))
                        .child(text(label("importBundleModal.pickFile")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_pick_file(cx)
                        })),
                )
                .child(
                    button("import-pick-folder", mode, false)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(mode))
                        .flex_1()
                        .child(crate::icons::icon(
                            "folder",
                            14.,
                            Token::FgMuted.color(mode),
                        ))
                        .child(text(label("importModal.adoptFolder")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_pick_folder(cx)
                        })),
                ),
        );
    if !page.import_history.is_empty() {
        let height = if page.import_history.len() > 4 {
            144.
        } else {
            page.import_history.len() as f32 * 34. - 2.
        };
        let mut recent = crate::chrome::scroller()
            .test_id("import-recent-scroll")
            .h(px(height))
            .flex_shrink(1.0)
            .flex()
            .flex_col()
            .gap(px(2.));
        for (index, source) in page.import_history.iter().enumerate() {
            let value = source.clone();
            recent = recent.child(
                row()
                    .test_id(&format!("import-history-{index}"))
                    .h(px(32.))
                    .gap(px(10.))
                    .text_size(px(13.))
                    .px(px(12.))
                    .cursor_pointer()
                    .rounded(px(7.))
                    .hover(move |s| s.bg(Token::CardHover.color(mode)))
                    .child(crate::icons::icon(
                        "rotateCcw",
                        14.,
                        Token::FgMuted.color(mode),
                    ))
                    .child(
                        view().flex_1().min_w(px(0.)).child(
                            text(source.clone()).truncate(),
                        ),
                    )
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.import_url = value.clone();
                        page.run_import_scan(page.import_flow.full_depth, cx);
                    })),
            );
        }
        content = content.child(
            body("import-recent-repos")
                .mt(px(8.))
                .gap(px(8.))
                .child(
                    muted(mode)
                        .line_height(px(13.))
                        .child(text(label("githubImportModal.recentRepos"))),
                )
                .child(recent),
        );
    }
    content.into_element()
}

/// 停在后台的导入任务卡（工作区角落；壳的 `corner_cards` 挂，批次六接线）。
pub(crate) fn parked(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    view()
        .test_id("import-job")
        .w(px(320.))
        .flex()
        .items_center()
        .gap(px(10.))
        .p(px(12.))
        .rounded(px(16.))
        .map(|el| crate::material::Surface::Floating.style(el, mode))
        .child(badge("download", Token::Accent, mode, 32.))
        .child(
            view()
                .test_id("import-job-open")
                .cursor_pointer()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(12.))
                .child(text(t(page.locale, "wait.importing")))
                .child(
                    muted(mode).child(text(page.import_progress_label.clone()).truncate()),
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.open_import(None, false, cx)
                })),
        )
        .child(
            chrome::detail::close(mode, "import-job-cancel")
                .label(t(page.locale, "common.cancel").to_string())
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.close_import(cx)
                })),
        )
        .into_element()
}

pub(crate) fn import_modal_host(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let Some(phase) = page.import_modal else {
        return view().into_element();
    };
    // 停在后台的导入不占弹窗层：工作区角落的任务卡由壳的 `corner_cards` 挂（批次六）。
    if page.import_flow.parked {
        return view().into_element();
    }
    let mode = crate::theme::mode().get();
    let content = match phase {
        Phase::Input => import_input_body(page, cx),
        Phase::Select => select::import_select_body(page, cx),
        Phase::Scanning | Phase::Installing | Phase::ShareInstalling => {
            results::import_loading_body(page, cx)
        }
        Phase::SharePreview => share::import_share_preview_body(page, cx),
        Phase::Pack => results::import_pack_body(page, cx),
        Phase::Completed => results::import_completed_body(page, cx),
        Phase::Failed => results::import_failed_body(page, cx),
    };
    let mut header = row()
        .gap(px(10.))
        .pt(px(16.))
        .pb(px(12.))
        .px(px(24.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(mode));
    if header_icon_well(phase) {
        header = header.child(badge("download", Token::Accent, mode, 32.));
    }
    let header = header.child(
        view()
            .test_id("import-modal-header")
            .flex_1()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text(header_title(page.locale, phase))),
    );
    let mut body_wrap = view()
        .min_h(px(0.))
        .flex_shrink(1.0)
        .flex()
        .flex_col()
        .px(px(24.))
        .child(content);
    if matches!(phase, Phase::Input | Phase::Select | Phase::SharePreview) {
        body_wrap = body_wrap.pt(px(16.)).pb(px(if phase == Phase::Select {
            14.
        } else {
            20.
        }));
    }
    if phase == Phase::Pack {
        body_wrap = body_wrap.py(px(20.));
    }
    let closer = cx.clone();
    crate::chrome::modal(
        crate::chrome::modal_fit(
            view()
                .test_id("import-modal-card")
                .flex()
                .flex_col()
                .w(px(IMPORT_CARD_W))
                .rounded(px(12.))
                .text_size(px(12.))
                .text_color(Token::Fg.color(mode))
                .map(|el| crate::material::Surface::Modal.style(el, mode))
                .child(header)
                .child(body_wrap),
        ),
        move || closer.with(|page, cx| page.close_import(cx)),
    )
}
