//! 分享码、仓库命令与本地卡组文件共用的导入弹窗。
use super::{
    deck_import_state::{DeckImportPhase, ImportDone, has_bundle_extension},
    view::SkillCardsPage,
};
use crate::{
    chrome::field::field,
    i18n::{t, tf},
    icons::{icon, spin},
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

fn stack(gap: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .flex_shrink_0()
        .w_full()
}
fn muted(m: ThemeMode) -> Div {
    div()
        .text_color(Token::FgMuted.color(m))
        .text_size(px(11.))
        .line_height(px(13.))
}
fn action(
    m: ThemeMode,
    id: &'static str,
    glyph: &str,
    primary: bool,
    disabled: bool,
) -> Stateful<Div> {
    let fg = if primary { Token::OnAccent } else { Token::Fg }.color(m);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(36.))
        .w_full()
        .flex_shrink_0()
        .rounded(px(8.))
        .cursor_pointer()
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .when(disabled, |el| {
            el.bg(Token::AccentSoft.color(m)).cursor_default()
        })
        .when(primary && !disabled, |el| {
            el.bg(Token::Accent.color(m))
                .hover(move |el| el.bg(Token::AccentHover.color(m)))
        })
        .when(!primary, |el| {
            el.border_1()
                .border_color(Token::Border.color(m))
                .hover(move |el| el.bg(Token::PanelHover.color(m)))
        })
        .child(icon(glyph, 14., fg))
}

pub(crate) fn parked(
    page: &SkillCardsPage,
    ticket: u64,
    index: usize,
    cx: &Context<SkillCardsPage>,
) -> AnyElement {
    let m = page.theme_mode();
    div()
        .id(if index == 0 {
            "deck-import-job".to_owned()
        } else {
            format!("deck-import-job-{ticket}")
        })
        .aria_label(t(page.locale(), "wait.importing").to_owned())
        .w(px(320.))
        .flex()
        .items_center()
        .gap(px(10.))
        .p(px(12.))
        .bg(Token::Card.color(m))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(m))
        .shadow_lg()
        .occlude()
        .cursor_pointer()
        .child(spin(
            "deck-job-spin".into(),
            "loader",
            18.,
            Token::Accent.color(m),
            cx,
        ))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .child(t(page.locale(), "wait.importing")),
        )
        .child(icon("externalLink", 14., Token::FgMuted.color(m)))
        .on_click(cx.listener(move |p, _, _, cx| p.resume_import(ticket, cx)))
        .test_support()
        .into_any_element()
}

fn completed(
    page: &SkillCardsPage,
    done: &ImportDone,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let (l, m) = (page.locale(), page.theme_mode());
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
    let mut body = stack(16.)
        .id("deck-import-completed")
        .items_center()
        .py(px(40.))
        .px(px(24.))
        .child(
            div()
                .size(px(56.))
                .rounded(px(16.))
                .bg(Token::Ok.color(m).opacity(0.1))
                .flex()
                .items_center()
                .justify_center()
                .child(icon("checkBig", 28., Token::Ok.color(m))),
        )
        .child(
            stack(4.)
                .items_center()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(l, "skillCards.importDone")),
                )
                .child(
                    muted(m)
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .text_center()
                        .child(summary),
                ),
        );
    for (id, key, names, bg, fg) in [
        (
            "deck-existing",
            "shareCodeImport.alreadyHadTitle",
            &done.existing,
            Token::Well,
            Token::Fg,
        ),
        (
            "deck-installed",
            "shareCodeImport.installedNowTitle",
            &done.installed,
            Token::OkBg,
            Token::Ok,
        ),
    ] {
        if names.is_empty() {
            continue;
        }
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(names.iter().map(|name| {
                div()
                    .max_w(relative(1.))
                    .truncate()
                    .rounded(px(6.))
                    .px(px(6.))
                    .py(px(2.))
                    .line_height(px(13.))
                    .text_size(px(11.))
                    .bg(bg.color(m))
                    .text_color(fg.color(m))
                    .child(name.clone())
            }));
        body = body.child(
            stack(6.)
                .id(id)
                .child(muted(m).font_weight(FontWeight::MEDIUM).child(tf(
                    l,
                    key,
                    &[("count", &names.len().to_string())],
                )))
                .child(chips)
                .test_support(),
        );
    }
    if !done.skipped.is_empty() {
        body = body.child(
            stack(4.)
                .id("deck-skipped")
                .child(muted(m).child(tf(
                    l,
                    "shareCodeImport.skippedTitle",
                    &[("count", &done.skipped.len().to_string())],
                )))
                .children(done.skipped.iter().map(|s| {
                    let reason = match s.reason.as_str() {
                        "repo_missing" | "no_source" | "unsupported_source" | "embedded_failed"
                        | "cancelled" => s.reason.as_str(),
                        _ => "install_failed",
                    };
                    let message = t(l, &format!("shareCodeImport.skipReason.{reason}")).to_owned();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(Token::Warn.color(m).opacity(0.2))
                        .bg(Token::Warn.color(m).opacity(0.05))
                        .text_size(px(11.))
                        .line_height(px(13.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .flex_1()
                                .truncate()
                                .child(s.name.clone()),
                        )
                        .child(
                            div()
                                .id(format!("deck-skip-{}", s.name))
                                .text_color(Token::Warn.color(m))
                                .aria_label(message.clone())
                                .child(message)
                                .test_support(),
                        )
                }))
                .test_support(),
        );
    }
    body.when(done.name_taken, |s| {
        s.child(
            muted(m)
                .id("deck-name-taken")
                .w_full()
                .text_color(Token::Warn.color(m))
                .child(t(l, "skillCards.importNameTaken"))
                .test_support(),
        )
    })
    .child(
        action(m, "deck-import-done", "check", true, false)
            .w_auto()
            .mt(px(8.))
            .child(t(l, "common.done"))
            .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
            .test_support(),
    )
    .test_support()
    .into_any_element()
}

pub fn deck_import_dialog_interactive(
    page: &SkillCardsPage,
    cx: &mut Context<SkillCardsPage>,
) -> AnyElement {
    let Some(s) = page.import_state() else {
        return div().into_any_element();
    };
    let (l, m) = (page.locale(), page.theme_mode());
    let badge = |side: f32, radius: f32, color: Token| {
        div()
            .size(px(side))
            .rounded(px(radius))
            .bg(color.color(m).opacity(0.1))
            .flex()
            .items_center()
            .justify_center()
    };
    let header = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(24.))
        .pt(px(16.))
        .pb(px(12.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .child(badge(32., 12., Token::Accent).child(icon("download", 16., Token::Accent.color(m))))
        .child(
            div()
                .flex_1()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t(l, "skillCards.importTitle")),
        );
    let body = match s.phase {
        DeckImportPhase::Input => {
            let text = s.value.trim();
            let detection = if has_bundle_extension(text) {
                None
            } else if ss_skills::share_install::looks_like_share_code(text) {
                Some((
                    "deck-import-detected",
                    "share",
                    "skillCards.shareCodeDetected",
                ))
            } else if ss_skills::source_resolver::looks_like_remote_source(text) {
                Some((
                    "deck-import-repo-detected",
                    "gitBranch",
                    "skillCards.repoSourceDetected",
                ))
            } else {
                None
            };
            let divider = || div().flex_1().h(px(1.)).bg(Token::BorderSoft.color(m));
            stack(8.)
                .px(px(24.))
                .pt(px(16.))
                .pb(px(20.))
                .child(
                    muted(m)
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .child(t(l, "skillCards.importHint")),
                )
                .when_some(detection, |s, (id, glyph, key)| {
                    s.child(
                        div()
                            .id(id)
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .rounded(px(6.))
                            .px(px(12.))
                            .py(px(8.))
                            .border_1()
                            .border_color(Token::Accent.color(m).opacity(0.2))
                            .bg(Token::Accent.color(m).opacity(0.05))
                            .text_color(Token::Accent.color(m))
                            .text_size(px(11.))
                            .line_height(px(13.))
                            .child(icon(glyph, 14., Token::Accent.color(m)))
                            .child(t(l, key))
                            .test_support(),
                    )
                })
                .child(
                    div()
                        .id("deck-import-input")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(36.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::Border.color(m))
                        .bg(Token::Input.color(m))
                        .child(icon("clipboard", 14., Token::FgMuted.color(m)))
                        .child(
                            div().flex_1().min_w(px(0.)).child(
                                field(
                                    cx,
                                    "deck-import-editor",
                                    &s.value,
                                    t(l, "skillCards.importPlaceholder"),
                                    |p, text, _| {
                                        if let Some(s) = p.import_state_mut() {
                                            s.value = text
                                        }
                                    },
                                )
                                .code_size(13.)
                                .request_focus(page.focus_import.take())
                                .on_submit(cx, SkillCardsPage::submit_import),
                            ),
                        )
                        .test_support(),
                )
                .child(
                    action(
                        m,
                        "deck-import-submit",
                        "download",
                        true,
                        s.submit_disabled(),
                    )
                    .child(t(l, "common.import"))
                    .when(!s.submit_disabled(), |b| {
                        b.on_click(cx.listener(|p, _, _, cx| p.submit_import(cx)))
                    })
                    .test_support(),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .mt(px(8.))
                        .mb(px(4.))
                        .gap(px(16.))
                        .child(divider())
                        .child(muted(m).child(t(l, "common.or")))
                        .child(divider()),
                )
                .child(
                    div()
                        .id("deck-import-file-row")
                        .child(
                            action(m, "deck-import-pick-file", "package", false, false)
                                .child(t(l, "skillCards.importPickFile"))
                                .on_click(cx.listener(|p, _, _, cx| p.pick_bundle(cx)))
                                .test_support(),
                        )
                        .test_support(),
                )
                .into_any_element()
        }
        DeckImportPhase::Installing => stack(16.)
            .py(px(64.))
            .items_center()
            .child(badge(48., 16., Token::Accent).child(spin(
                "deck-installing".into(),
                "loader",
                24.,
                Token::Accent.color(m),
                cx,
            )))
            .child(
                muted(m)
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .id("deck-import-progress")
                    .child(s.progress.clone())
                    .test_support(),
            )
            .when(s.slow, |s| {
                s.child(
                    div()
                        .id("deck-import-background")
                        .cursor_pointer()
                        .px(px(12.))
                        .py(px(6.))
                        .text_size(px(11.))
                        .text_color(Token::Accent.color(m))
                        .child(t(l, "wait.continueInBackground"))
                        .on_click(cx.listener(|p, _, _, cx| p.dismiss_dialog(cx)))
                        .test_support(),
                )
            })
            .into_any_element(),
        DeckImportPhase::Completed => completed(page, &s.done, cx),
        DeckImportPhase::Failed => stack(16.)
            .py(px(56.))
            .px(px(24.))
            .items_center()
            .child(badge(56., 16., Token::Warn).child(icon(
                "alertTriangle",
                28.,
                Token::Warn.color(m),
            )))
            .child(
                stack(4.)
                    .items_center()
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(l, "skillCards.importFailed")),
                    )
                    .child(
                        muted(m)
                            .id("deck-import-error")
                            .max_w(px(320.))
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .text_center()
                            .child(s.error.clone())
                            .test_support(),
                    ),
            )
            .child(
                div()
                    .id("deck-import-retry")
                    .mt(px(4.))
                    .h(px(28.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |el| el.bg(Token::PanelHover.color(m)))
                    .text_size(px(11.))
                    .child(icon("rotateCcw", 14., Token::FgMuted.color(m)))
                    .child(t(l, "common.retry"))
                    .on_click(cx.listener(|p, _, _, cx| {
                        p.retry_import();
                        cx.notify();
                    }))
                    .test_support(),
            )
            .into_any_element(),
    };
    stack(0.)
        .id("deck-import-card")
        .w(px(512.))
        .max_w(relative(1.))
        .max_h(relative(1.))
        .overflow_y_scroll()
        .occlude()
        .rounded(px(12.))
        .bg(Token::Card.color(m))
        .border_1()
        .border_color(Token::Border.color(m))
        .text_color(Token::Fg.color(m))
        .child(header)
        .child(body)
        .test_support()
        .into_any_element()
}
