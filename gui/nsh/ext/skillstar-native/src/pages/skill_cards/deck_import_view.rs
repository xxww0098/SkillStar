//! 分享码、仓库命令与本地卡组文件共用的导入弹窗，和「导入中放后台」的角卡。
use nsh_core::prelude::*;

use crate::{
    chrome,
    i18n::{t, tf},
    pages::skill_cards::{
        deck_import_state::{DeckImportPhase, DeckImportState, ImportDone, has_bundle_extension},
        view::{PageCx, SkillCardsPage},
    },
    theme::{ThemeMode, Token},
};

fn stack(gap: f32) -> View {
    view()
        .flex()
        .flex_col()
        .gap(px(gap))
        .flex_shrink_0()
        .w_full()
}
fn muted(m: ThemeMode) -> View {
    view()
        .text_color(Token::FgMuted.color(m))
        .text_size(px(11.0))
        .line_height(px(13.0))
}
fn action(
    m: ThemeMode,
    id: &'static str,
    glyph: &str,
    primary: bool,
    disabled: bool,
) -> View {
    let fg = if primary { Token::OnAccent } else { Token::Fg }.color(m);
    let mut button = view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(36.0))
        .w_full()
        .flex_shrink_0()
        .rounded(px(8.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(crate::icons::icon(glyph, 14.0, fg));
    if disabled {
        button = button.bg(Token::AccentSoft.color(m));
    } else if primary {
        button = button
            .cursor_pointer()
            .bg(Token::Accent.color(m))
            .hover(move |el| el.bg(Token::AccentHover.color(m)));
    } else {
        button = button
            .cursor_pointer()
            .border_1()
            .border_color(Token::Border.color(m))
            .hover(move |el| el.bg(Token::PanelHover.color(m)));
    }
    button
}

/// 「导入中放后台」的角卡（壳的 corner_cards）：点它回到前台。
pub(in crate::pages::skill_cards) fn parked(
    locale: crate::i18n::Locale,
    m: ThemeMode,
    ticket: u64,
    index: usize,
    cx: &PageCx,
) -> AnyElement {
    let job_id = if index == 0 {
        "deck-import-job".to_owned()
    } else {
        format!("deck-import-job-{ticket}")
    };
    let card = view()
        .test_id(&job_id)
        .label(t(locale, "wait.importing"))
        .w(px(320.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(16.0))
        .cursor_pointer()
        .child(crate::icons::spin(
            "deck-job-spin".into(),
            "loader",
            18.0,
            Token::Accent.color(m),
        ))
        .child(text(t(locale, "wait.importing")).text_size(px(12.0)))
        .child(crate::icons::icon("externalLink", 14.0, Token::FgMuted.color(m)))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.resume_import(ticket, cx);
        }));
    let card = crate::material::Surface::Floating.style(card, m);
    card.into_element()
}

fn completed(
    locale: crate::i18n::Locale,
    m: ThemeMode,
    done: &ImportDone,
    cx: &PageCx,
) -> AnyElement {
    let l = locale;
    let summary = if done.flavor == "share" {
        tf(
            l,
            "shareCodeImport.resultSummary",
            &[
                ("total", &done.requested.to_string()),
                ("existing", &done.existing.len().to_string()),
                ("installed", &done.installed.len().to_string()),
                ("skipped", &done.skipped.len().to_string()),
            ],
        )
    } else {
        tf(
            l,
            "skillCards.importDoneDesc",
            &[("count", &done.installed.len().to_string())],
        )
    };
    let mut body = stack(16.0)
        .test_id("deck-import-completed")
        .items_center()
        .py(px(40.0))
        .px(px(24.0))
        .child(
            view()
                .size(px(56.0))
                .rounded(px(16.0))
                .bg(Token::Ok.color(m).opacity(0.1))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::icon("checkBig", 28.0, Token::Ok.color(m))),
        )
        .child(
            stack(4.0)
                .items_center()
                .child(
                    text(t(l, "skillCards.importDone"))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    muted(m)
                        .text_size(px(13.0))
                        .line_height(px(16.0))
                        .text_center()
                        .child(text(summary)),
                ),
        );
    for (id, key, (names, bg, fg)) in [
        (
            "deck-existing",
            "shareCodeImport.alreadyHadTitle",
            (&done.existing, Token::Well, Token::Fg),
        ),
        (
            "deck-installed",
            "shareCodeImport.installedNowTitle",
            (&done.installed, Token::OkBg, Token::Ok),
        ),
    ] {
        if names.is_empty() {
            continue;
        }
        let chips = view()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .children(names.iter().map(|name| {
                text(name.clone())
                    .max_w(relative(1.0))
                    .truncate()
                    .rounded(px(6.0))
                    .px(px(6.0))
                    .py(px(2.0))
                    .line_height(px(13.0))
                    .text_size(px(11.0))
                    .bg(bg.color(m))
                    .text_color(fg.color(m))
            }));
        body = body.child(
            stack(6.0)
                .test_id(id)
                .child(
                    muted(m)
                        .font_weight(FontWeight::MEDIUM)
                        .child(text(tf(
                            l,
                            key,
                            &[("count", &names.len().to_string())],
                        ))),
                )
                .child(chips),
        );
    }
    if !done.skipped.is_empty() {
        body = body.child(
            stack(4.0)
                .test_id("deck-skipped")
                .child(muted(m).child(text(tf(
                    l,
                    "shareCodeImport.skippedTitle",
                    &[("count", &done.skipped.len().to_string())],
                ))))
                .children(done.skipped.iter().map(|s| {
                    let reason = match s.reason.as_str() {
                        "repo_missing" | "no_source" | "unsupported_source" | "embedded_failed"
                        | "cancelled" => s.reason.as_str(),
                        _ => "install_failed",
                    };
                    let message = t(l, &format!("shareCodeImport.skipReason.{reason}")).to_owned();
                    view()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .w_full()
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(Token::Warn.color(m).opacity(0.2))
                        .bg(Token::Warn.color(m).opacity(0.05))
                        .text_size(px(11.0))
                        .line_height(px(13.0))
                        .child(
                            view().min_w(px(0.0)).flex_1().child(
                                text(s.name.clone()).truncate().text_size(px(11.0)),
                            ),
                        )
                        .child(
                            text(message.clone())
                                .test_id(&format!("deck-skip-{}", s.name))
                                .label(message)
                                .text_color(Token::Warn.color(m))
                                .text_size(px(11.0)),
                        )
                })),
        );
    }
    if done.name_taken {
        body = body.child(
            muted(m)
                .test_id("deck-name-taken")
                .w_full()
                .text_color(Token::Warn.color(m))
                .child(text(t(l, "skillCards.importNameTaken"))),
        );
    }
    // 完成按钮收窄成贴内容（Kit 的 action(..).w_auto()）。
    body.child(
        view()
            .test_id("deck-import-done")
            .mt(px(8.0))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(36.0))
            .px(px(20.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .bg(Token::Accent.color(m))
            .hover(move |el| el.bg(Token::AccentHover.color(m)))
            .text_color(Token::OnAccent.color(m))
            .child(crate::icons::icon("check", 14.0, Token::OnAccent.color(m)))
            .child(text(t(l, "common.done")))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| page.dismiss_dialog(cx))),
    )
    .into_element()
}

/// 导入弹窗的卡片（壳的整窗弹窗层里居中）。`focus_import` 是 host 取走的那一轮焦点旗。
pub(super) fn deck_import_dialog(page: &SkillCardsPage, cx: &PageCx, focus_import: bool) -> AnyElement {
    let Some(s) = page.import_state() else {
        return view().into_element();
    };
    // 借一份快照（弹窗的输入框文字、相位都来自页面）。
    let snapshot = s.clone();
    render_import_card(page, &snapshot, cx, focus_import)
}

fn render_import_card(
    page: &SkillCardsPage,
    s: &DeckImportState,
    cx: &PageCx,
    focus_import: bool,
) -> AnyElement {
    let (l, m) = (page.locale, crate::theme::mode().get());
    let badge = |side: f32, radius: f32, color: Token| {
        view()
            .size(px(side))
            .rounded(px(radius))
            .bg(color.color(m).opacity(0.1))
            .flex()
            .items_center()
            .justify_center()
    };
    let header = view()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(24.0))
        .pt(px(16.0))
        .pb(px(12.0))
        .flex_shrink_0()
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .child(badge(32.0, 12.0, Token::Accent).child(crate::icons::icon("download", 16.0, Token::Accent.color(m))))
        .child(
            text(t(l, "skillCards.importTitle"))
                .flex_1()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD),
        );
    let body: AnyElement = match s.phase {
        DeckImportPhase::Input => {
            let text_value = s.value.trim().to_string();
            let detection = if has_bundle_extension(&text_value) {
                None
            } else if ss_skills::share_install::looks_like_share_code(&text_value) {
                Some(("deck-import-detected", "share", "skillCards.shareCodeDetected"))
            } else if ss_skills::source_resolver::looks_like_remote_source(&text_value) {
                Some(("deck-import-repo-detected", "gitBranch", "skillCards.repoSourceDetected"))
            } else {
                None
            };
            let divider = || view().flex_1().h(px(1.0)).bg(Token::BorderSoft.color(m));
            // 提示和「检测到 …」横幅放在同一格里：横幅来去只动这一格的末尾，输入行在兄弟里的
            // 位置不变。nsh 的无键元素按「下一个同类旧元素」对位，横幅要是作为兄弟插在输入行
            // 前面，输入行会被顶到别的节点上，输入框跟着重建——真机上焦点和光标没了，无头
            // 夹具里排在这一帧后面的变更事件全投给旧节点（见
            // `the_detection_banner_does_not_rebuild_the_editor`）。
            let mut intro = stack(8.0).child(
                muted(m)
                    .text_size(px(13.0))
                    .line_height(px(16.0))
                    .child(text(t(l, "skillCards.importHint"))),
            );
            if let Some((id, glyph, key)) = detection {
                intro = intro.child(
                    view()
                        .test_id(id)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .rounded(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        .border_1()
                        .border_color(Token::Accent.color(m).opacity(0.2))
                        .bg(Token::Accent.color(m).opacity(0.05))
                        .text_color(Token::Accent.color(m))
                        .text_size(px(11.0))
                        .line_height(px(13.0))
                        .child(crate::icons::icon(glyph, 14.0, Token::Accent.color(m)))
                        .child(text(t(l, key))),
                );
            }
            let mut input_body = stack(8.0)
                .px(px(24.0))
                .pt(px(16.0))
                .pb(px(20.0))
                .child(intro);
            let mut submit = action(m, "deck-import-submit", "download", true, s.submit_disabled())
                .child(text(t(l, "common.import")));
            if !s.submit_disabled() {
                submit = submit.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.submit_import(cx);
                }));
            }
            input_body = input_body
                .child(
                    view()
                        .test_id("deck-import-input")
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .h(px(36.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(Token::Border.color(m))
                        .bg(Token::Input.color(m))
                        .child(crate::icons::icon("clipboard", 14.0, Token::FgMuted.color(m)))
                        .child(
                            view().flex_1().min_w(px(0.0)).child(
                                chrome::field::field(
                                    cx,
                                    "deck-import-editor",
                                    &s.value,
                                    t(l, "skillCards.importPlaceholder"),
                                    |page, text, _cx| {
                                        if let Some(s) = page.imports.visible.as_mut() {
                                            s.value = text;
                                        }
                                    },
                                )
                                .code_size(13.0)
                                .request_focus(focus_import)
                                .on_submit(|page, cx| page.submit_import(cx)),
                            ),
                        ),
                )
                .child(submit)
                .child(
                    view()
                        .flex()
                        .items_center()
                        .mt(px(8.0))
                        .mb(px(4.0))
                        .gap(px(16.0))
                        .child(divider())
                        .child(muted(m).child(text(t(l, "common.or"))))
                        .child(divider()),
                )
                .child(
                    view().test_id("deck-import-file-row").child(
                        action(m, "deck-import-pick-file", "package", false, false)
                            .child(text(t(l, "skillCards.importPickFile")))
                            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                page.pick_bundle(cx);
                            })),
                    ),
                );
            input_body.into_element()
        }
        DeckImportPhase::Installing => {
            let mut installing = stack(16.0)
                .py(px(64.0))
                .items_center()
                .child(
                    badge(48.0, 16.0, Token::Accent).child(crate::icons::spin(
                        "deck-installing".into(),
                        "loader",
                        24.0,
                        Token::Accent.color(m),
                    )),
                )
                .child(
                    muted(m)
                        .test_id("deck-import-progress")
                        .text_size(px(13.0))
                        .line_height(px(16.0))
                        .child(text(s.progress.clone())),
                );
            if s.slow {
                installing = installing.child(
                    view()
                        .test_id("deck-import-background")
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .text_size(px(11.0))
                        .text_color(Token::Accent.color(m))
                        .child(text(t(l, "wait.continueInBackground")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.dismiss_dialog(cx);
                        })),
                );
            }
            installing.into_element()
        }
        DeckImportPhase::Completed => completed(l, m, &s.done, cx),
        DeckImportPhase::Failed => stack(16.0)
            .py(px(56.0))
            .px(px(24.0))
            .items_center()
            .child(
                badge(56.0, 16.0, Token::Warn).child(crate::icons::icon(
                    "alertTriangle",
                    28.0,
                    Token::Warn.color(m),
                )),
            )
            .child(
                stack(4.0)
                    .items_center()
                    .child(
                        text(t(l, "skillCards.importFailed"))
                            .text_size(px(15.0))
                            .line_height(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        muted(m)
                            .test_id("deck-import-error")
                            .max_w(px(320.0))
                            .text_size(px(13.0))
                            .line_height(px(16.0))
                            .text_center()
                            .child(text(s.error.clone())),
                    ),
            )
            .child(
                view()
                    .test_id("deck-import-retry")
                    .mt(px(4.0))
                    .h(px(28.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(move |el| el.bg(Token::PanelHover.color(m)))
                    .text_size(px(11.0))
                    .child(crate::icons::icon("rotateCcw", 14.0, Token::FgMuted.color(m)))
                    .child(text(t(l, "common.retry")))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.retry_import();
                        cx.notify();
                    })),
            )
            .into_element()
    };
    // Kit 的卡片写 `max_w/max_h(relative(1.))`，是对着带 20 pt 内边距的遮罩算的；nsh 里照
    // chrome 的写法按窗口收（`chrome::modal_fit`）。材质只铺在外层 `chrome::modal_card` 上。
    let card = chrome::modal_fit(
        stack(0.0)
            .test_id("deck-import-card")
            .w(px(512.0))
            .text_color(Token::Fg.color(m))
            .overflow_hidden()
            .child(header)
            // Kit 的卡整卡滚动；这里照 pack-dialog 的分法：正文一节自己滚，收在卡高里。
            .child(crate::chrome::scroller().flex_shrink(1.0).min_h(px(0.0)).child(body)),
    )
    .on_press(|_event: &PressEvent| {});
    let card = chrome::modal_card(m).child(card);
    card.into_element()
}
