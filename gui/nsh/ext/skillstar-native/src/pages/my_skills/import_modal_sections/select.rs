//! 选择相：来源摘要、筛选、技能行、审计面板与安装条（Kit 的
//! `import_modal_sections/select.rs`）。

use nsh_core::prelude::*;

use super::super::import_modal_state::{filtered_skills, toggle_select_all, toggle_skill};
use super::{body, button, input, muted, row};
use super::super::{MySkillsPage, view::PageCx};
use crate::{
    chrome,
    i18n::{t, tf},
    theme::Token,
};

pub(super) fn import_select_body(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let label = |key| t(page.locale, key);
    let empty_scan = Default::default();
    let scan = page.import_scan.as_ref().unwrap_or(&empty_scan);
    let filtered = filtered_skills(&scan.skills, &page.import_filter);
    let mut after = page.import_selected.clone();
    toggle_select_all(scan, &page.import_filter, &mut after);
    let all_selected = after.len() < page.import_selected.len();
    let all_installed =
        !scan.skills.is_empty() && scan.skills.iter().all(|row| row.already_installed);
    let count = page.import_selected.len();
    let mut top = row()
        .mb(px(16.))
        .child(crate::icons::icon(
            "gitBranch",
            14.,
            Token::FgMuted.color(mode),
        ))
        .child(
            muted(mode)
                .min_w(px(0.))
                .child(text(scan.short.clone()).truncate()),
        )
        .child(
            muted(mode)
                .flex_shrink_0()
                .rounded_full()
                .px(px(8.))
                .py(px(2.))
                .bg(Token::Well.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(format!("{} skills", scan.skills.len()))),
        )
        .child(view().flex_1());
    if count > 0 {
        top = top.child(
            view()
                .test_id("import-quick-pack")
                .flex()
                .items_center()
                .h(px(22.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .gap(px(4.))
                .mr(px(4.))
                .bg(Token::Warn.color(mode).opacity(0.10))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::Warn.color(mode))
                .child(crate::icons::icon("package", 14., Token::Warn.color(mode)))
                .child(text(label("githubImportModal.quickPack")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.run_import_install(true, cx)
                })),
        );
    }
    top = top.child(
        view()
            .test_id("import-select-all")
            .h(px(22.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(Token::Accent.color(mode))
            .child(text(label(if all_selected {
                "common.deselectAll"
            } else {
                "common.selectAll"
            })))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                if let Some(scan) = &page.import_scan {
                    toggle_select_all(scan, &page.import_filter, &mut page.import_selected);
                }
                cx.notify();
            })),
    );
    let mut content = body("import-select")
        .gap(px(8.))
        .child(top)
        .child(
            input("import-filter", mode).child(
                chrome::field::field(
                    cx,
                    "import_filter-editor",
                    &page.import_filter,
                    label("common.search"),
                    |page, text, _| page.import_filter = text,
                )
                .code_size(13.)
                .clearable(),
            ),
        );
    // 来源时间行、插件提示、审计面板都会来去：扫描回来才带上、刷新上游换掉，勾了带审计结果的
    // 技能才出面板。各占自己的区域，不参与这一列里无键兄弟的对位（[`Cx::transient`]）：直接
    // 做兄弟的话，它们一出现就把后面的普通视图认走（底栏），对位的游标越过技能列表，列表整块
    // 重来、滚回顶上。空区域不占位，版面和原来一样。
    content = content
        .child(cx.transient(move |page, cx| {
            let empty = Default::default();
            let scan = page.import_scan.as_ref().unwrap_or(&empty);
            scan.cached_at.as_ref().map(|time| {
                let key = if scan.cache_hit {
                    "githubImportModal.cachedSource"
                } else {
                    "githubImportModal.fetchedSource"
                };
                row()
                    .child(
                        muted(mode)
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(tf(page.locale, key, &[("time", time)])).truncate()),
                    )
                    .child(
                        button("import-refresh-upstream", mode, false)
                            .h(px(24.))
                            .child(text(t(page.locale, "githubImportModal.refreshUpstream")))
                            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                                page.refresh_import(cx)
                            })),
                    )
            })
        }))
        .child(cx.transient(move |page, _cx| {
            let empty = Default::default();
            let scan = page.import_scan.as_ref().unwrap_or(&empty);
            scan.plugin.then(|| {
                muted(mode)
                    .text_color(Token::Warn.color(mode))
                    .child(text(t(page.locale, "githubImportModal.claudePluginHint")))
            })
        }))
        .child(cx.transient(move |page, _cx| audit_panel(page, mode)));
    if filtered.is_empty() {
        content = content.child(
            muted(mode)
                .test_id("import-select-empty")
                .py(px(20.))
                .text_center()
                .child(text(label(if scan.skills.is_empty() {
                    "githubImportModal.noSkillsFound"
                } else {
                    "createGroupModal.noSkillsFound"
                }))),
        );
    } else {
        let mut list = crate::chrome::scroller()
            .test_id("import-select-list")
            .flex()
            .flex_col()
            .gap(px(2.))
            .max_h(px(380.))
            .min_h(px(0.))
            .flex_shrink(1.0)
            .w_full();
        if filtered.len() > 7 {
            list = list.h(px(380.));
        }
        for skill in filtered {
            list = list.child(skill_row(page, skill, cx));
        }
        content = content.child(list);
    }
    content
        .child(
            row()
                .gap(px(8.))
                .pt(px(14.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    muted(mode)
                        .flex_1()
                        .child(text(tf(
                            page.locale,
                            "githubImportModal.selected",
                            &[("count", &count.to_string())],
                        ))),
                )
                .child(
                    button("import-deep-scan", mode, false)
                        .text_size(px(11.))
                        .px(px(12.))
                        .rounded(px(6.))
                        .bg(Token::Card.color(mode))
                        .child(crate::icons::icon(
                            "layers",
                            14.,
                            Token::FgMuted.color(mode),
                        ))
                        .tooltip(chrome::tip(t(page.locale, "githubImportModal.deepScanHint")))
                        .h(px(28.))
                        .child(text(label(if page.import_flow.full_depth {
                            "githubImportModal.rescanFullDepth"
                        } else {
                            "githubImportModal.fullDepthLabel"
                        })))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_deep_scan(cx)
                        })),
                )
                .children((all_installed).then(|| {
                    button("import-reinstall-all", mode, false)
                        .text_size(px(11.))
                        .rounded(px(6.))
                        .child(crate::icons::icon(
                            "rotateCcw",
                            12.,
                            Token::FgMuted.color(mode),
                        ))
                        .h(px(28.))
                        .child(text(label("githubImportModal.reinstallAll")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_reinstall_all(cx)
                        }))
                }))
                .child({
                    let mut install = button("import-install", mode, true)
                        .text_size(px(11.))
                        .px(px(20.))
                        .rounded(px(6.))
                        .child(crate::icons::icon(
                            "download",
                            14.,
                            Token::OnAccent.color(mode),
                        ))
                        .h(px(28.));
                    if count == 0 {
                        install = install.opacity(0.5).cursor(Cursor::Default);
                    }
                    install.child(text(label("githubImportModal.install"))).on_press(
                        cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_import_install(false, cx)
                        }),
                    )
                }),
        )
        .into_element()
}

fn skill_row(page: &MySkillsPage, skill: crate::pages::my_skills::import_modal_state::SkillRow, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let selected = page.import_selected.contains(&skill.id);
    let mut title = row().child(
        view()
            .text_size(px(13.))
            .line_height(px(16.))
            .min_w(px(0.))
            .font_weight(FontWeight::MEDIUM)
            .child(text(skill.id.clone()).truncate()),
    );
    if selected {
        title = title.text_color(Token::Accent.color(mode));
    }
    if skill.internal {
        title = title.child(
            muted(mode).child(text(t(page.locale, "githubImportModal.internal"))),
        );
    }
    if skill.already_installed {
        title = title.child(
            muted(mode)
                .flex_shrink_0()
                .line_height(px(13.))
                .rounded_full()
                .px(px(6.))
                .py(px(2.))
                .bg(Token::OkBg.color(mode))
                .text_color(Token::Ok.color(mode))
                .child(text(t(
                    page.locale,
                    if selected {
                        "detailPanel.reinstall"
                    } else {
                        "githubImportModal.installed"
                    },
                ))),
        );
    }
    let mut copy = view()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(title);
    if skill.yaml_error.is_some() || !skill.frontmatter_issues.is_empty() {
        let detail = skill.yaml_error.clone().unwrap_or_else(|| {
            skill
                .frontmatter_issues
                .iter()
                .map(|code| {
                    let key = format!("githubImportModal.frontmatterIssues.{code}");
                    if crate::i18n::has(&key) {
                        t(page.locale, &key).to_string()
                    } else {
                        code.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join("  ")
        });
        copy = copy.child(
            muted(mode)
                .test_id(&format!("import-issue-{}", skill.folder_path))
                .text_color(
                    if skill.installable {
                        Token::Warn
                    } else {
                        Token::DangerFg
                    }
                    .color(mode),
                )
                .child(text(detail)),
        );
    }
    if !skill.description.is_empty() {
        copy = copy.child(
            muted(mode)
                .line_height(px(13.))
                .child(text(skill.description.clone()).number_of_lines(2)),
        );
    }
    let mut checkbox = view()
        .size(px(16.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(if selected { Token::Accent } else { Token::Edge }.color(mode))
        .flex()
        .items_center()
        .justify_center();
    if selected {
        checkbox = checkbox
            .bg(Token::Accent.color(mode))
            .child(crate::icons::icon("check", 12., Token::OnAccent.color(mode)));
    }
    let mut row = row()
        .test_id(&format!("import-skill-{}", skill.folder_path))
        .gap(px(12.))
        .py(px(8.))
        .px(px(12.))
        .rounded(px(12.))
        .child(checkbox)
        .child(copy);
    if selected {
        row = row.bg(Token::Accent.color(mode).opacity(0.05));
    }
    if !skill.installable {
        row = row.opacity(0.7);
    } else {
        row = row
            .cursor_pointer()
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                toggle_skill(&mut page.import_selected, &skill.id);
                cx.notify();
            }));
    }
    if skill.already_installed {
        row = row.child(crate::icons::icon(
            "rotateCcw",
            12.,
            Token::FgMuted.color(mode),
        ));
    }
    row.into_element()
}

fn audit_panel(
    page: &MySkillsPage,
    m: crate::theme::ThemeMode,
) -> Option<AnyElement> {
    let pending = page.import_flow.audit_pending && page.import_audits.is_empty();
    let mut rows: Vec<_> = page
        .import_audits
        .iter()
        .filter(|audit| page.import_selected.contains(&audit.skill))
        .map(|audit| {
            let warning = audit.audits.iter().any(|item| {
                let value = item.result.to_lowercase();
                ["critical", "high", "medium", "fail"]
                    .iter()
                    .any(|word| value.contains(word))
            });
            let results = audit
                .audits
                .iter()
                .map(|entry| format!("{} {}", entry.name, entry.result))
                .collect::<Vec<_>>()
                .join(" · ");
            (warning, audit.skill.clone(), format!("{}  {results}", audit.skill))
        })
        .collect();
    if !pending && rows.is_empty() {
        return None;
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    let mut header = view()
        .flex()
        .items_center()
        .gap(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .child(text(t(
            page.locale,
            if pending {
                "githubImportModal.checkingAudits"
            } else {
                "marketplace.detailAudits"
            },
        )));
    if rows.len() > 4 {
        header = header.child(
            view()
                .test_id("import-audit-count")
                .rounded_full()
                .px(px(6.))
                .bg(Token::BorderSoft.color(m))
                .child(text(rows.len().to_string())),
        );
    }
    let mut details = muted(m)
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .line_height(px(13.))
        .child(header);
    for (warning, skill, text_value) in rows.into_iter().take(4) {
        details = details.child(
            view()
                .test_id(&format!("import-audit-{skill}"))
                .min_w(px(0.))
                .tooltip(chrome::tip(text_value.clone()))
                .child(if warning {
                    view().child(text(text_value).truncate()).text_color(Token::Danger.color(m))
                } else {
                    view().child(text(text_value).truncate())
                }),
        );
    }
    Some(
        view()
            .test_id("import-audits")
            .flex()
            .flex_shrink_0()
            .gap(px(8.))
            .rounded(px(8.))
            .px(px(12.))
            .py(px(8.))
            .bg(Token::Well.color(m).opacity(0.6))
            .child(crate::icons::icon("info", 14., Token::FgMuted.color(m)))
            .child(details)
            .into_element(),
    )
}
