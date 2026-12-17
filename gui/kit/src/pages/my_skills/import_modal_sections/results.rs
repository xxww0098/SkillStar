use super::*;
use crate::pages::my_skills::import_modal_state::ShareOutcome;

fn chips(names: &[String], mode: ThemeMode, installed: bool) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(names.iter().map(|name| {
            div()
                .min_w(px(0.))
                .max_w_full()
                .truncate()
                .rounded(px(6.))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(11.))
                .line_height(px(13.))
                .bg(if installed { Token::OkBg } else { Token::Well }.color(mode))
                .text_color(if installed { Token::Ok } else { Token::Fg }.color(mode))
                .child(name.clone())
        }))
}

pub fn import_pack_body(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let (m, l) = (page.mode, page.locale);
    let busy = page.import_flow.pack_busy;
    let label = |key| t(l, key).to_string();
    body("import-pack")
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_shrink_0()
                .child(
                    muted(m)
                        .line_height(px(13.))
                        .child(label("createGroupModal.groupName")),
                )
                .child(
                    input("import-pack-name", m)
                        .child(
                            field(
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
                            .on_submit(cx, |page, cx| page.run_import_pack_create(cx)),
                        )
                        .test_support(),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .min_h(px(0.))
                .child(
                    muted(m)
                        .line_height(px(13.))
                        .child(label("githubImportModal.quickPack")),
                )
                .child(
                    div()
                        .id("import-pack-chips")
                        .min_h(px(0.))
                        .max_h(px(210.))
                        .overflow_y_scroll()
                        .child(chips(&page.import_pack_members, m, false))
                        .test_support(),
                ),
        )
        .when_some(page.import_error.clone(), |el, error| {
            el.child(
                div()
                    .id("import-pack-error")
                    .text_color(Token::DangerFg.color(m))
                    .child(error)
                    .test_support(),
            )
        })
        .child(
            row().child(
                button("import-pack-create", m, true)
                    .h(px(28.))
                    .px(px(20.))
                    .text_size(px(11.))
                    .when(busy, |s| s.opacity(0.6))
                    .child(label(if busy {
                        "createGroupModal.saving"
                    } else {
                        "createGroupModal.create"
                    }))
                    .on_click(cx.listener(|page, _, _, cx| page.run_import_pack_create(cx)))
                    .test_support(),
            ),
        )
        .test_support()
}

pub fn import_loading_body(
    page: &MySkillsPage,
    cx: &mut Context<MySkillsPage>,
) -> impl IntoElement {
    let (m, l) = (page.mode, page.locale);
    let ghost = |id: &'static str, key: &str| {
        button(id, m, false)
            .h(px(28.))
            .px(px(16.))
            .text_size(px(11.))
            .rounded(px(6.))
            .bg(Token::Card.color(m))
            .child(t(l, key).to_owned())
    };
    body("import-loading")
        .items_center()
        .py(px(64.))
        .gap(px(16.))
        .child(
            div()
                .size(px(48.))
                .rounded(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .bg(Token::Accent.color(m).opacity(0.10))
                .child(crate::icons::spin(
                    "import-spinner".into(),
                    "loader",
                    24.,
                    Token::Accent.color(m),
                    cx,
                )),
        )
        .child(
            muted(m)
                .id("import-progress-label")
                .text_size(px(13.))
                .child(page.import_progress_label.clone())
                .test_support(),
        )
        .when(
            matches!(page.import_modal, Some(Phase::Scanning | Phase::Installing)),
            |s| {
                s.child(
                    ghost("import-cancel", "common.cancel")
                        .on_click(cx.listener(|page, _, _, cx| page.close_import(cx)))
                        .test_support(),
                )
            },
        )
        .when(page.import_flow.slow, |s| {
            s.child(
                ghost("import-park", "wait.continueInBackground")
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.import_flow.parked = true;
                        cx.notify();
                    }))
                    .test_support(),
            )
        })
        .test_support()
}

fn summary_groups(page: &MySkillsPage, outcome: &ShareOutcome) -> AnyElement {
    let (m, l) = (page.mode, page.locale);
    let heading = |key: &str, count: usize| {
        muted(m)
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(14.))
            .child(tf(l, key, &[("count", &count.to_string())]))
    };
    let total = outcome.existing.len() + outcome.installed.len() + outcome.skipped.len();
    let mut groups = div()
        .id("import-summary-scroll")
        .w_full()
        .min_h(px(0.))
        .max_h(px(220.))
        .when(total > 12, |el| el.h(px(220.)))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(13.));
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
                div()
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
        let rows = outcome.skipped.iter().enumerate().map(|(index, entry)| {
            let key = format!("shareCodeImport.skipReason.{}", entry.reason);
            let reason = if crate::i18n::has(&key) {
                t(l, &key)
            } else {
                &entry.reason
            };
            row()
                .id(format!("import-skipped-{index}"))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(6.))
                .border_1()
                .border_color(Token::WarnBorder.color(m))
                .bg(Token::Warn.color(m).opacity(0.05))
                .text_size(px(11.))
                .line_height(px(13.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .child(entry.name.clone()),
                )
                .child(
                    div()
                        .text_color(Token::Warn.color(m))
                        .child(reason.to_owned()),
                )
                .test_support()
        });
        groups = groups.child(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(4.))
                .child(heading(
                    "shareCodeImport.skippedTitle",
                    outcome.skipped.len(),
                ))
                .children(rows),
        );
    }
    div()
        .id("import-summary")
        .min_h(px(0.))
        .w_full()
        .child(groups.test_support())
        .test_support()
        .into_any_element()
}

pub fn import_completed_body(
    page: &MySkillsPage,
    cx: &mut Context<MySkillsPage>,
) -> impl IntoElement {
    let (m, l) = (page.mode, page.locale);
    body("import-completed")
        .items_center()
        .py(px(40.))
        .gap(px(16.))
        .child(badge("checkBig", Token::Ok, m, 56.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(l, "githubImportModal.titleComplete").to_owned()),
                )
                .child(
                    muted(m)
                        .id("import-result")
                        .text_size(px(13.))
                        .text_center()
                        .child(page.import_result_label())
                        .test_support(),
                ),
        )
        .when_some(page.import_flow.summary.as_ref(), |el, outcome| {
            el.child(summary_groups(page, outcome))
        })
        .when_some(page.import_error.clone(), |el, error| {
            el.child(muted(m).text_color(Token::Warn.color(m)).child(error))
        })
        .child(
            button("import-done", m, true)
                .mt(px(8.))
                .h(px(28.))
                .px(px(20.))
                .text_size(px(11.))
                .child(t(l, "githubImportModal.done").to_owned())
                .on_click(cx.listener(|page, _, _, cx| page.close_import(cx)))
                .test_support(),
        )
        .test_support()
}

pub fn import_failed_body(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let (m, l) = (page.mode, page.locale);
    body("import-failed")
        .items_center()
        .py(px(56.))
        .gap(px(16.))
        .child(badge("alertTriangle", Token::Warn, m, 56.))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .min_h(px(0.))
                .child(
                    div()
                        .id("import-failed-title")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .line_height(px(18.))
                        .child(t(l, "githubImportModal.somethingWrong").to_owned())
                        .test_support(),
                )
                .child(
                    muted(m)
                        .id("import-failed-message")
                        .max_w(px(320.))
                        .max_h(px(210.))
                        .min_h(px(0.))
                        .text_center()
                        .text_size(px(13.))
                        .overflow_y_scroll()
                        .child(page.import_error.clone().unwrap_or_default())
                        .test_support(),
                ),
        )
        .child(
            div()
                .id("import-retry")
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
                .child(t(l, "githubImportModal.tryAgain").to_owned())
                .on_click(cx.listener(|page, _, _, cx| page.open_import(None, false, cx)))
                .test_support(),
        )
        .test_support()
}
