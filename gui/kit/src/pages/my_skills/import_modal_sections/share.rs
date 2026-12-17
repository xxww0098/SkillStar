//! 分享码预览在安装前区分来源、权限和本机已有技能。
use super::super::import_modal_state::{share_existing_names, share_remote_label};
use super::*;
pub fn import_share_preview_body(
    page: &MySkillsPage,
    cx: &mut Context<MySkillsPage>,
) -> AnyElement {
    let mode = page.mode;
    let back = |id| {
        button(id, mode, false)
            .child(t(page.locale, "common.back").to_string())
            .on_click(cx.listener(|page, _, _, cx| {
                page.import_share = None;
                page.import_error = None;
                page.import_flow.focus_input.set(true);
                page.import_modal = Some(Phase::Input);
                cx.notify();
            }))
            .test_support()
    };
    let Some(share) = page.import_share.as_ref() else {
        return body("import-share-error")
            .child(
                div()
                    .id("import-share-error-message")
                    .text_color(Token::DangerFg.color(mode))
                    .child(page.import_error.clone().unwrap_or_default())
                    .test_support(),
            )
            .child(back("import-share-back"))
            .test_support()
            .into_any_element();
    };
    let existing = share_existing_names(
        &share.skills.iter().map(|s| s.n.clone()).collect::<Vec<_>>(),
        &page
            .state
            .skills
            .iter()
            .map(|s| s.name.clone())
            .collect::<Vec<_>>(),
    );
    let known = existing
        .iter()
        .map(|name| name.to_lowercase())
        .collect::<std::collections::BTreeSet<_>>();
    let mut rows = div()
        .id("import-share-list")
        .max_h(px(280.))
        .min_h(px(0.))
        .overflow_y_scroll();
    let mut installable = 0;
    let mut embedded = false;
    let mut private = false;
    let tag = |name: String, fg: Token, bg: Token| {
        muted(mode)
            .flex_shrink_0()
            .px(px(6.))
            .py(px(2.))
            .rounded_full()
            .bg(bg.color(mode))
            .text_color(fg.color(mode))
            .child(name)
    };
    for (index, skill) in share.skills.iter().enumerate() {
        let installed = known.contains(&skill.n.trim().to_lowercase());
        installable += usize::from(!installed);
        let inline = skill.c.as_ref().is_some_and(|c| !c.is_empty());
        let restricted = skill.p == Some(true);
        embedded |= inline;
        private |= restricted;
        let mut item = row()
            .id(format!("share-skill-{index}"))
            .min_h(px(40.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(12.))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(16.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if installed {
                        Token::OkBg
                    } else {
                        Token::Accent
                    }
                    .color(mode))
                    .child(crate::icons::icon(
                        "check",
                        10.,
                        if installed {
                            Token::Ok
                        } else {
                            Token::OnAccent
                        }
                        .color(mode),
                    )),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(skill.n.clone()),
            );
        if installed {
            item = item.child(tag(
                t(page.locale, "githubImportModal.installed").into(),
                Token::Ok,
                Token::OkBg,
            ));
        }
        if inline {
            item = item.child(tag("embedded".into(), Token::Info, Token::InfoBg));
        }
        if restricted {
            item = item.child(tag("private".into(), Token::Warn, Token::WarnBg));
        }
        if !skill.u.is_empty() {
            item = match share_remote_label(&skill.u) {
                Some(remote) => item.child(
                    muted(mode)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .min_w(px(0.))
                        .max_w(px(220.))
                        .child(crate::icons::icon(
                            "gitBranch",
                            12.,
                            Token::FgMuted.color(mode),
                        ))
                        .child(div().min_w(px(0.)).truncate().child(remote)),
                ),
                None => item.child(tag(
                    t(page.locale, "shareCodeImport.unsupportedSource").into(),
                    Token::Danger,
                    Token::DangerBg,
                )),
            };
        }
        rows = rows.child(item.test_support());
    }
    let hint = |id: &'static str, glyph: &'static str, tone: Token, text: String| {
        row()
            .id(id)
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(tone.color(mode).opacity(0.09))
            .child(crate::icons::icon(glyph, 14., tone.color(mode)))
            .child(
                muted(mode)
                    .flex_1()
                    .text_color(tone.color(mode))
                    .child(text),
            )
            .test_support()
    };
    let action = tf(
        page.locale,
        "shareCodeImport.installSkills",
        &[("count", &installable.to_string())],
    );
    body("import-share-preview")
        .child(
            row()
                .child(badge("layers", Token::Accent, mode, 40.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .id("import-share-name")
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(share.name.clone())
                                .test_support(),
                        )
                        .when(!share.description.is_empty(), |el| {
                            el.child(muted(mode).truncate().child(share.description.clone()))
                        }),
                )
                .child(tag(
                    tf(
                        page.locale,
                        "skillCards.shareCodeCount",
                        &[("count", &share.skills.len().to_string())],
                    ),
                    Token::FgMuted,
                    Token::Well,
                )),
        )
        .when(embedded, |el| {
            el.child(hint(
                "import-share-embedded",
                "package",
                Token::Accent,
                t(page.locale, "importShareCodeModal.embeddedDesc").into(),
            ))
        })
        .when(private, |el| {
            el.child(hint(
                "import-share-private",
                "alertTriangle",
                Token::Warn,
                t(page.locale, "importShareCodeModal.privateRepoDesc").into(),
            ))
        })
        .when(!existing.is_empty(), |el| {
            el.child(hint(
                "import-share-existing",
                "check",
                Token::Ok,
                tf(
                    page.locale,
                    "shareCodeImport.alreadyDetected",
                    &[("count", &existing.len().to_string())],
                ),
            ))
        })
        .child(rows.test_support())
        .child(
            row()
                .justify_between()
                .pt(px(14.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(back("import-share-back2"))
                .child(
                    button("import-share-install", mode, true)
                        .aria_label(action.clone())
                        .child(crate::icons::icon(
                            "download",
                            14.,
                            Token::OnAccent.color(mode),
                        ))
                        .child(action)
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_share_install(cx)))
                        .test_support(),
                ),
        )
        .test_support()
        .into_any_element()
}
