//! Skill import, including the parked state that remains accessible across pages.
use super::{
    import_modal_state::Phase,
    import_modal_view::{header_icon_well, header_title},
    view::MySkillsPage,
};
use crate::{
    chrome::field::field,
    i18n::{t, tf},
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

mod results;
pub use results::{
    import_completed_body, import_failed_body, import_loading_body, import_pack_body,
};
mod select;
mod share;
pub use share::import_share_preview_body;

fn row() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .flex_shrink_0()
}
fn body(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .w_full()
        .min_h(px(0.))
        .gap(px(12.))
}
fn muted(mode: ThemeMode) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(Token::FgMuted.color(mode))
}
fn button(id: &'static str, mode: ThemeMode, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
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
fn input(id: &'static str, mode: ThemeMode) -> Stateful<Div> {
    div()
        .id(id)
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
fn badge(icon: &str, tone: Token, mode: ThemeMode, dim: f32) -> Div {
    div()
        .size(px(dim))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(dim * 0.28))
        .bg(tone.color(mode).opacity(0.13))
        .child(crate::icons::icon(icon, dim * 0.5, tone.color(mode)))
}

pub fn import_input_body(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let mode = page.mode;
    let label = |key| t(page.locale, key).to_string();
    let line = || div().flex_1().h(px(1.)).bg(Token::BorderSoft.color(mode));
    let empty = page.import_url.trim().is_empty();
    let mut content = body("import-input")
        .gap(px(8.))
        .child(
            muted(mode)
                .id("import-hint")
                .text_size(px(13.))
                .child(label("shareCodeImport.smartInputHint"))
                .test_support(),
        )
        .when(page.import_share_detected, |el| {
            el.child(
                muted(mode)
                    .id("import-share-detected")
                    .child(label("shareCodeImport.detected"))
                    .test_support(),
            )
        })
        .child(
            input("import-url", mode)
                .child(
                    field(
                        cx,
                        "import_url-editor",
                        &page.import_url,
                        label("githubImportModal.placeholder"),
                        |page, text, _| page.import_changed(text),
                    )
                    .code_size(13.)
                    .request_focus(page.import_flow.focus_input.take())
                    .on_submit(cx, |page, cx| page.run_import_scan(false, cx)),
                )
                .test_support(),
        )
        .child(
            row()
                .child(
                    button("import-scan", mode, true)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .flex_1()
                        .when(empty, |el| el.opacity(0.5).cursor_default())
                        .child(label("githubImportModal.scan"))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_scan(false, cx)))
                        .test_support(),
                )
                .child(
                    button("import-deep-scan-start", mode, false)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(mode))
                        .flex_1()
                        .when(empty, |el| el.opacity(0.5).cursor_default())
                        .child(label("githubImportModal.fullDepthLabel"))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_scan(true, cx)))
                        .test_support(),
                ),
        )
        .child(
            row()
                .mt(px(8.))
                .mb(px(4.))
                .gap(px(16.))
                .child(line())
                .child(muted(mode).line_height(px(13.)).child(label("common.or")))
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
                        .child(label("importBundleModal.pickFile"))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_pick_file(cx)))
                        .test_support(),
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
                        .child(label("importModal.adoptFolder"))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_pick_folder(cx)))
                        .test_support(),
                ),
        );
    if !page.import_history.is_empty() {
        let height = if page.import_history.len() > 4 {
            144.
        } else {
            page.import_history.len() as f32 * 34. - 2.
        };
        let mut recent = div()
            .id("import-recent-scroll")
            .h(px(height))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll();
        for (index, source) in page.import_history.iter().enumerate() {
            let value = source.clone();
            recent = recent.child(
                row()
                    .id(format!("import-history-{index}"))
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
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .child(source.clone()),
                    )
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.import_url = value.clone();
                        page.run_import_scan(page.import_flow.full_depth, cx);
                    }))
                    .test_support(),
            );
        }
        content = content.child(
            body("import-recent-repos")
                .mt(px(8.))
                .gap(px(8.))
                .child(
                    muted(mode)
                        .line_height(px(13.))
                        .child(label("githubImportModal.recentRepos")),
                )
                .child(recent.test_support())
                .test_support(),
        );
    }
    content.test_support()
}

pub(crate) fn parked(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> AnyElement {
    let mode = page.mode;
    div()
        .id("import-job")
        .w(px(320.))
        .flex()
        .items_center()
        .gap(px(10.))
        .p(px(12.))
        .bg(Token::Card.color(mode))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .shadow_lg()
        .occlude()
        .child(badge("download", Token::Accent, mode, 32.))
        .child(
            div()
                .id("import-job-open")
                .cursor_pointer()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(12.))
                .child(t(page.locale, "wait.importing").to_string())
                .child(
                    muted(mode)
                        .truncate()
                        .child(page.import_progress_label.clone()),
                )
                .on_click(cx.listener(|page, _, _, cx| page.open_import(None, false, cx)))
                .test_support(),
        )
        .child(
            crate::chrome::detail::close(mode, "import-job-cancel")
                .aria_label(t(page.locale, "common.cancel").to_string())
                .on_click(cx.listener(|page, _, _, cx| page.close_import(cx)))
                .test_support(),
        )
        .test_support()
        .into_any_element()
}

pub fn import_modal_host(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> AnyElement {
    let Some(phase) = page.import_modal else {
        return div().into_any_element();
    };
    if page.import_flow.parked {
        return div()
            .absolute()
            .top(px(62.))
            .right(px(12.))
            .child(parked(page, cx))
            .into_any_element();
    }
    let mode = page.mode;
    let content = match phase {
        Phase::Input => import_input_body(page, cx).into_any_element(),
        Phase::Select => select::import_select_body(page, cx).into_any_element(),
        Phase::Scanning | Phase::Installing | Phase::ShareInstalling => {
            import_loading_body(page, cx).into_any_element()
        }
        Phase::SharePreview => import_share_preview_body(page, cx),
        Phase::Pack => import_pack_body(page, cx).into_any_element(),
        Phase::Completed => import_completed_body(page, cx).into_any_element(),
        Phase::Failed => import_failed_body(page, cx).into_any_element(),
    };
    let header = row()
        .gap(px(10.))
        .pt(px(16.))
        .pb(px(12.))
        .px(px(24.))
        .border_b_1()
        .border_color(Token::BorderSoft.color(mode))
        .when(header_icon_well(phase), |el| {
            el.child(badge("download", Token::Accent, mode, 32.))
        })
        .child(
            div()
                .id("import-modal-header")
                .flex_1()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(header_title(page.locale, phase))
                .test_support(),
        );
    div()
        .id("import-modal-host")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .child(
            div()
                .id("import-modal-veil")
                .absolute()
                .inset_0()
                .bg(mode.veil())
                .on_click(cx.listener(|page, _, _, cx| page.close_import(cx)))
                .test_support(),
        )
        .child(
            div()
                .id("import-modal-card")
                .flex()
                .flex_col()
                .occlude()
                .w(px(super::import_modal_view::IMPORT_CARD_W))
                .max_h(relative(0.94))
                .max_w_full()
                .rounded(px(12.))
                .text_size(px(12.))
                .text_color(Token::Fg.color(mode))
                .bg(Token::Card.color(mode))
                .border_1()
                .border_color(Token::Border.color(mode))
                .shadow_lg()
                .child(header)
                .child(
                    div()
                        .min_h(px(0.))
                        .flex()
                        .flex_col()
                        .px(px(24.))
                        .when(
                            matches!(phase, Phase::Input | Phase::Select | Phase::SharePreview),
                            |s| {
                                s.pt(px(16.))
                                    .pb(px(if phase == Phase::Select { 14. } else { 20. }))
                            },
                        )
                        .when(phase == Phase::Pack, |s| s.py(px(20.)))
                        .child(content),
                )
                .test_support(),
        )
        .test_support()
        .into_any_element()
}
