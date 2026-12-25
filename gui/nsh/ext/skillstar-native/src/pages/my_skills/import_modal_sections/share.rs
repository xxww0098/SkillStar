//! 分享码预览在安装前区分来源、权限和本机已有技能（Kit 的
//! `import_modal_sections/share.rs`）。

use nsh_core::prelude::*;

use super::super::import_modal_state::{share_existing_names, share_remote_label};
use super::{badge, body, button, muted, row};
use super::super::{MySkillsPage, view::PageCx};
use crate::{i18n::t, i18n::tf, theme::Token};

pub(super) fn import_share_preview_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let back = |id| {
        button(id, mode, false)
            .child(text(t(page.locale, "common.back")))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                page.import_share = None;
                page.import_error = None;
                page.import_flow.focus_input.set(true);
                page.import_modal = Some(crate::pages::my_skills::import_modal_state::Phase::Input);
                cx.notify();
            }))
    };
    let Some(share) = page.import_share.as_ref() else {
        return body("import-share-error")
            .child(
                view()
                    .test_id("import-share-error-message")
                    .text_color(Token::DangerFg.color(mode))
                    .child(text(page.import_error.clone().unwrap_or_default())),
            )
            .child(back("import-share-back"))
            .into_element();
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
    let mut rows = crate::chrome::scroller()
        .test_id("import-share-list")
        .max_h(px(280.))
        .min_h(px(0.))
        .flex_shrink(1.0);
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
            .child(text(name))
    };
    for (index, skill) in share.skills.iter().enumerate() {
        let installed = known.contains(&skill.n.trim().to_lowercase());
        installable += usize::from(!installed);
        let inline = skill.c.as_ref().is_some_and(|c| !c.is_empty());
        let restricted = skill.p == Some(true);
        embedded |= inline;
        private |= restricted;
        let mut item = row()
            .test_id(&format!("share-skill-{index}"))
            .min_h(px(40.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(12.))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(
                view()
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
                view()
                    .min_w(px(0.))
                    .flex_1()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(text(skill.n.clone()).truncate()),
            );
        if installed {
            item = item.child(tag(
                t(page.locale, "githubImportModal.installed").to_string(),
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
                        .child(
                            view().min_w(px(0.)).child(text(remote).truncate()),
                        ),
                ),
                None => item.child(tag(
                    t(page.locale, "shareCodeImport.unsupportedSource").to_string(),
                    Token::Danger,
                    Token::DangerBg,
                )),
            };
        }
        rows = rows.child(item);
    }
    let hint = move |id: &'static str, glyph: &'static str, tone: Token, text_value: String| {
        row()
            .test_id(id)
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(tone.color(mode).opacity(0.09))
            .child(crate::icons::icon(glyph, 14., tone.color(mode)))
            .child(
                muted(mode)
                    .flex_1()
                    .text_color(tone.color(mode))
                    .child(text(text_value)),
            )
    };
    let action = tf(
        page.locale,
        "shareCodeImport.installSkills",
        &[("count", &installable.to_string())],
    );
    let mut content = body("import-share-preview")
        .child(
            row()
                .child(badge("layers", Token::Accent, mode, 40.))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            view()
                                .test_id("import-share-name")
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text(share.name.clone()).truncate()),
                        )
                        .children((!share.description.is_empty()).then(|| {
                            muted(mode).child(text(share.description.clone()).truncate())
                        })),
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
        );
    // 三条提示会来去（「本机已有」跟着技能库：预览开着时后台刷新回来就变），各占自己的区域，
    // 不参与这一列里无键兄弟的对位（[`Cx::transient`]）。直接做兄弟的话，提示一出现就把排在
    // 后面的收尾栏认走，对位的游标越过技能列表，列表整块重来、滚回顶上。空区域不占位，版面
    // 和原来一样。
    content = content
        .child(cx.transient(move |page, _cx| {
            embedded.then(|| {
                hint(
                    "import-share-embedded",
                    "package",
                    Token::Accent,
                    t(page.locale, "importShareCodeModal.embeddedDesc").to_string(),
                )
            })
        }))
        .child(cx.transient(move |page, _cx| {
            private.then(|| {
                hint(
                    "import-share-private",
                    "alertTriangle",
                    Token::Warn,
                    t(page.locale, "importShareCodeModal.privateRepoDesc").to_string(),
                )
            })
        }))
        .child(cx.transient(move |page, _cx| {
            (!existing.is_empty()).then(|| {
                hint(
                    "import-share-existing",
                    "check",
                    Token::Ok,
                    tf(
                        page.locale,
                        "shareCodeImport.alreadyDetected",
                        &[("count", &existing.len().to_string())],
                    ),
                )
            })
        }));
    content
        .child(rows)
        .child(
            row()
                .justify_between()
                .pt(px(14.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(back("import-share-back2"))
                .child(
                    button("import-share-install", mode, true)
                        .label(action.clone())
                        .child(crate::icons::icon(
                            "download",
                            14.,
                            Token::OnAccent.color(mode),
                        ))
                        .child(text(action))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_share_install(cx)
                        })),
                ),
        )
        .into_element()
}
