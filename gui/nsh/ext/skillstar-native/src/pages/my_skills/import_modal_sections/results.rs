//! 装载、完成与失败相，和 Quick Pack 的建组卡（Kit 的
//! `import_modal_sections/results.rs`）。

use nsh_core::prelude::*;

use super::super::import_modal_state::ShareOutcome;
use super::{badge, body, button, input, muted, row};
use super::super::{MySkillsPage, view::PageCx};
use crate::{
    chrome,
    i18n::{t, tf},
    theme::Token,
};

fn chips(names: &[String], mode: crate::theme::ThemeMode, installed: bool) -> nsh_core::element::View {
    let mut group = view().flex().flex_wrap().gap(px(6.));
    for name in names {
        group = group.child(
            view()
                .min_w(px(0.))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(11.))
                .line_height(px(13.))
                .bg(if installed { Token::OkBg } else { Token::Well }.color(mode))
                .text_color(if installed { Token::Ok } else { Token::Fg }.color(mode))
                .child(text(name.clone()).truncate()),
        );
    }
    group
}

pub(super) fn import_pack_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let m = crate::theme::mode().get();
    let busy = page.import_flow.pack_busy;
    let label = |key| t(page.locale, key);
    let mut create = button("import-pack-create", m, true)
        .h(px(28.))
        .px(px(20.))
        .text_size(px(11.));
    if busy {
        create = create.opacity(0.6);
    }
    let mut content = body("import-pack")
        .gap(px(16.))
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_shrink_0()
                .child(
                    muted(m)
                        .line_height(px(13.))
                        .child(text(label("createGroupModal.groupName"))),
                )
                .child(
                    input("import-pack-name", m)
                        .child(
                            chrome::field::field(
                                cx,
                                "import_pack_name-editor",
                                &page.import_pack_name,
                                label("createGroupModal.groupName"),
                                |page, text, _| {
                                    if !page.import_flow.pack_busy {
                                        page.import_pack_name = text;
                                        page.import_error = None;
                                    }
                                },
                            )
                            .code_size(13.)
                            .request_focus(page.import_flow.focus_input.take())
                            .on_submit(|page, cx| page.run_import_pack_create(cx)),
                        ),
                ),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(6.))
                .min_h(px(0.))
                .child(
                    muted(m)
                        .line_height(px(13.))
                        .child(text(label("githubImportModal.quickPack"))),
                )
                .child(
                    crate::chrome::scroller()
                        .test_id("import-pack-chips")
                        .min_h(px(0.))
                        .max_h(px(210.))
                        .flex_shrink(1.0)
                        .child(chips(&page.import_pack_members, m, false)),
                ),
        );
    if let Some(error) = &page.import_error {
        content = content.child(
            view()
                .test_id("import-pack-error")
                .text_color(Token::DangerFg.color(m))
                .child(text(error.clone())),
        );
    }
    content
        .child(row().child(create.child(text(label(if busy {
            "createGroupModal.saving"
        } else {
            "createGroupModal.create"
        })))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.run_import_pack_create(cx)
        }))))
        .into_element()
}

pub(super) fn import_loading_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let m = crate::theme::mode().get();
    let ghost = |id: &'static str, key: &'static str| {
        button(id, m, false)
            .h(px(28.))
            .px(px(16.))
            .text_size(px(11.))
            .rounded(px(6.))
            .bg(Token::Card.color(m))
            .child(text(t(page.locale, key)))
    };
    let mut content = body("import-loading")
        .items_center()
        .py(px(64.))
        .gap(px(16.))
        .child(
            view()
                .size(px(48.))
                .rounded(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .bg(Token::Accent.color(m).opacity(0.10))
                // icons::spin 不带 id：包一层把测试锚点挂上。
                .child(
                    view().child(crate::icons::spin(
                        "import-spinner".into(),
                        "loader",
                        24.,
                        Token::Accent.color(m),
                    )),
                ),
        )
        .child(
            muted(m)
                .test_id("import-progress-label")
                .text_size(px(13.))
                .child(text(page.import_progress_label.clone())),
        );
    if matches!(
        page.import_modal,
        Some(crate::pages::my_skills::import_modal_state::Phase::Scanning)
            | Some(crate::pages::my_skills::import_modal_state::Phase::Installing)
    ) {
        content = content.child(
            ghost("import-cancel", "common.cancel")
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.close_import(cx))),
        );
    }
    if page.import_flow.slow {
        content = content.child(
            ghost("import-park", "wait.continueInBackground").on_press(cx.listener(
                |page, cx, _event: &PressEvent| {
                    page.import_flow.parked = true;
                    cx.notify();
                },
            )),
        );
    }
    content.into_element()
}

fn summary_groups(page: &MySkillsPage, outcome: &ShareOutcome) -> AnyElement {
    let m = crate::theme::mode().get();
    let heading = |key: &str, count: usize| {
        muted(m)
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(14.))
            .child(text(tf(
                page.locale,
                key,
                &[("count", &count.to_string())],
            )))
    };
    let total = outcome.existing.len() + outcome.installed.len() + outcome.skipped.len();
    let mut groups = crate::chrome::scroller()
        .test_id("import-summary-scroll")
        .w_full()
        .min_h(px(0.))
        .max_h(px(220.))
        .flex_shrink(1.0)
        .flex()
        .flex_col()
        .gap(px(13.));
    if total > 12 {
        groups = groups.h(px(220.));
    }
    for (key, names, installed) in [
        ("shareCodeImport.alreadyHadTitle", &outcome.existing, false),
        (
            "shareCodeImport.installedNowTitle",
            &outcome.installed,
            true,
        ),
    ] {
        if !names.is_empty() {
            groups = groups.child(
                view()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(4.))
                    .child(heading(key, names.len()))
                    .child(chips(names, m, installed)),
            );
        }
    }
    if !outcome.skipped.is_empty() {
        let mut skipped = view().flex().flex_col().flex_shrink_0().gap(px(4.));
        for (index, entry) in outcome.skipped.iter().enumerate() {
            let key = format!("shareCodeImport.skipReason.{}", entry.reason);
            let reason = if crate::i18n::has(&key) {
                t(page.locale, &key).to_string()
            } else {
                entry.reason.clone()
            };
            skipped = skipped.child(
                row()
                    .test_id(&format!("import-skipped-{index}"))
                    .rounded(px(6.))
                    .px(px(8.))
                    .py(px(6.))
                    .border_1()
                    .border_color(Token::WarnBorder.color(m))
                    .bg(Token::Warn.color(m).opacity(0.05))
                    .text_size(px(11.))
                    .line_height(px(13.))
                    .child(
                        view().flex_1().min_w(px(0.)).child(
                            text(entry.name.clone()).truncate(),
                        ),
                    )
                    .child(
                        view()
                            .text_color(Token::Warn.color(m))
                            .child(text(reason)),
                    ),
            );
        }
        groups = groups.child(
            skipped.child(heading(
                "shareCodeImport.skippedTitle",
                outcome.skipped.len(),
            )),
        );
    }
    view()
        .test_id("import-summary")
        .min_h(px(0.))
        .w_full()
        .child(groups)
        .into_element()
}

pub(super) fn import_completed_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let m = crate::theme::mode().get();
    let mut content = body("import-completed")
        .items_center()
        .py(px(40.))
        .gap(px(16.))
        .child(badge("checkBig", Token::Ok, m, 56.))
        .child(
            view()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .items_center()
                .gap(px(4.))
                .child(
                    view()
                        .text_size(px(15.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(t(page.locale, "githubImportModal.titleComplete"))),
                )
                .child(
                    muted(m)
                        .test_id("import-result")
                        .text_size(px(13.))
                        .text_center()
                        .child(text(page.import_result_label())),
                ),
        );
    if let Some(outcome) = page.import_flow.summary.as_ref() {
        content = content.child(summary_groups(page, outcome));
    }
    if let Some(error) = &page.import_error {
        content = content.child(muted(m).text_color(Token::Warn.color(m)).child(text(error.clone())));
    }
    content
        .child(
            button("import-done", m, true)
                .mt(px(8.))
                .h(px(28.))
                .px(px(20.))
                .text_size(px(11.))
                .child(text(t(page.locale, "githubImportModal.done")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.close_import(cx))),
        )
        .into_element()
}

pub(super) fn import_failed_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let m = crate::theme::mode().get();
    body("import-failed")
        .items_center()
        .py(px(56.))
        .gap(px(16.))
        .child(badge("alertTriangle", Token::Warn, m, 56.))
        .child(
            view()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .min_h(px(0.))
                .child(
                    view()
                        .test_id("import-failed-title")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .line_height(px(18.))
                        .child(text(t(page.locale, "githubImportModal.somethingWrong"))),
                )
                .child(
                    crate::chrome::scroller()
                        .test_id("import-failed-message")
                        .max_w(px(320.))
                        .max_h(px(210.))
                        .min_h(px(0.))
                        .flex_shrink(1.0)
                        .text_center()
                        .text_size(px(13.))
                        .child(text(page.import_error.clone().unwrap_or_default())),
                ),
        )
        .child(
            view()
                .test_id("import-retry")
                .flex()
                .items_center()
                .h(px(28.))
                .px(px(12.))
                .mt(px(4.))
                .gap(px(6.))
                .cursor_pointer()
                .rounded(px(6.))
                .text_size(px(11.))
                .hover(move |s| s.bg(Token::PanelHover.color(m)))
                .child(crate::icons::icon(
                    "rotateCcw",
                    14.,
                    Token::FgMuted.color(m),
                ))
                .child(text(t(page.locale, "githubImportModal.tryAgain")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.open_import(None, false, cx)
                })),
        )
        .into_element()
}
