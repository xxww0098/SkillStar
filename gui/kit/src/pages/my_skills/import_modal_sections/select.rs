use super::super::import_modal_state::{
    SkillRow, filtered_skills, toggle_select_all, toggle_skill,
};
use super::*;

pub(super) fn import_select_body(
    page: &MySkillsPage,
    cx: &mut Context<MySkillsPage>,
) -> impl IntoElement {
    let mode = page.mode;
    let label = |key| t(page.locale, key).to_string();
    let empty = Default::default();
    let scan = page.import_scan.as_ref().unwrap_or(&empty);
    let filtered = filtered_skills(&scan.skills, &page.import_filter);
    let mut after = page.import_selected.clone();
    toggle_select_all(scan, &page.import_filter, &mut after);
    let all_selected = after.len() < page.import_selected.len();
    let all_installed =
        !scan.skills.is_empty() && scan.skills.iter().all(|row| row.already_installed);
    let count = page.import_selected.len();
    let mut content = body("import-select")
        .gap(px(8.))
        .child(
            row()
                .mb(px(16.))
                .child(crate::icons::icon(
                    "gitBranch",
                    14.,
                    Token::FgMuted.color(mode),
                ))
                .child(
                    muted(mode)
                        .min_w(px(0.))
                        .truncate()
                        .child(scan.short.clone()),
                )
                .child(
                    muted(mode)
                        .flex_shrink_0()
                        .rounded_full()
                        .px(px(8.))
                        .py(px(2.))
                        .bg(Token::Well.color(mode))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{} skills", scan.skills.len())),
                )
                .child(div().flex_1())
                .when(count > 0, |el| {
                    el.child(
                        div()
                            .id("import-quick-pack")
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
                            .child(crate::icons::icon("package", 14., Token::Warn.color(mode)))
                            .text_color(Token::Warn.color(mode))
                            .child(label("githubImportModal.quickPack"))
                            .on_click(
                                cx.listener(|page, _, _, cx| page.run_import_install(true, cx)),
                            )
                            .test_support(),
                    )
                })
                .child(
                    div()
                        .id("import-select-all")
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::Accent.color(mode))
                        .child(label(if all_selected {
                            "common.deselectAll"
                        } else {
                            "common.selectAll"
                        }))
                        .on_click(cx.listener(|page, _, _, cx| {
                            if let Some(scan) = &page.import_scan {
                                toggle_select_all(
                                    scan,
                                    &page.import_filter,
                                    &mut page.import_selected,
                                );
                            }
                            cx.notify();
                        }))
                        .test_support(),
                ),
        )
        .child(
            input("import-filter", mode)
                .child(
                    field(
                        cx,
                        "import_filter-editor",
                        &page.import_filter,
                        label("common.search"),
                        |page, text, _| page.import_filter = text,
                    )
                    .code_size(13.)
                    .clearable(),
                )
                .test_support(),
        );
    if let Some(time) = &scan.cached_at {
        let key = if scan.cache_hit {
            "githubImportModal.cachedSource"
        } else {
            "githubImportModal.fetchedSource"
        };
        content = content.child(
            row()
                .child(muted(mode).flex_1().min_w(px(0.)).truncate().child(tf(
                    page.locale,
                    key,
                    &[("time", time)],
                )))
                .child(
                    button("import-refresh-upstream", mode, false)
                        .h(px(24.))
                        .child(label("githubImportModal.refreshUpstream"))
                        .on_click(cx.listener(|page, _, _, cx| page.refresh_import(cx)))
                        .test_support(),
                ),
        );
    }
    if scan.plugin {
        content = content.child(
            muted(mode)
                .text_color(Token::Warn.color(mode))
                .child(label("githubImportModal.claudePluginHint")),
        );
    }
    if let Some(panel) = audit_panel(page) {
        content = content.child(panel);
    }
    if filtered.is_empty() {
        content = content.child(
            muted(mode)
                .id("import-select-empty")
                .py(px(20.))
                .text_center()
                .child(label(if scan.skills.is_empty() {
                    "githubImportModal.noSkillsFound"
                } else {
                    "createGroupModal.noSkillsFound"
                }))
                .test_support(),
        );
    } else {
        let mut list = div()
            .id("import-select-list")
            .flex()
            .flex_col()
            .gap(px(2.))
            .when(filtered.len() > 7, |el| el.h(px(380.)))
            .max_h(px(380.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .w_full();
        for skill in filtered {
            list = list.child(skill_row(page, skill, cx));
        }
        content = content.child(list.test_support());
    }
    let hint = crate::i18n::t(page.locale, "githubImportModal.deepScanHint").to_string();
    content
        .child(
            row()
                .gap(px(8.))
                .pt(px(14.))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(muted(mode).flex_1().child(tf(
                    page.locale,
                    "githubImportModal.selected",
                    &[("count", &count.to_string())],
                )))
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
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(hint.clone())
                                .build(window, cx)
                        })
                        .h(px(28.))
                        .child(label(if page.import_flow.full_depth {
                            "githubImportModal.rescanFullDepth"
                        } else {
                            "githubImportModal.fullDepthLabel"
                        }))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_deep_scan(cx)))
                        .test_support(),
                )
                .when(all_installed, |el| {
                    el.child(
                        button("import-reinstall-all", mode, false)
                            .text_size(px(11.))
                            .rounded(px(6.))
                            .child(crate::icons::icon(
                                "rotateCcw",
                                12.,
                                Token::FgMuted.color(mode),
                            ))
                            .h(px(28.))
                            .child(label("githubImportModal.reinstallAll"))
                            .on_click(
                                cx.listener(|page, _, _, cx| page.run_import_reinstall_all(cx)),
                            )
                            .test_support(),
                    )
                })
                .child(
                    button("import-install", mode, true)
                        .text_size(px(11.))
                        .px(px(20.))
                        .rounded(px(6.))
                        .child(crate::icons::icon(
                            "download",
                            14.,
                            Token::OnAccent.color(mode),
                        ))
                        .h(px(28.))
                        .when(count == 0, |el| el.opacity(0.5).cursor_default())
                        .child(label("githubImportModal.install"))
                        .on_click(cx.listener(|page, _, _, cx| page.run_import_install(false, cx)))
                        .test_support(),
                ),
        )
        .test_support()
}

fn skill_row(page: &MySkillsPage, skill: SkillRow, cx: &mut Context<MySkillsPage>) -> AnyElement {
    let mode = page.mode;
    let selected = page.import_selected.contains(&skill.id);
    let mut title = row().child(
        div()
            .text_size(px(13.))
            .line_height(px(16.))
            .when(selected, |s| s.text_color(Token::Accent.color(mode)))
            .min_w(px(0.))
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .child(skill.id.clone()),
    );
    if skill.internal {
        title = title
            .child(muted(mode).child(t(page.locale, "githubImportModal.internal").to_string()));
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
                .child(
                    t(
                        page.locale,
                        if selected {
                            "detailPanel.reinstall"
                        } else {
                            "githubImportModal.installed"
                        },
                    )
                    .to_string(),
                ),
        );
    }
    let mut copy = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(title);
    if skill.yaml_error.is_some() || !skill.frontmatter_issues.is_empty() {
        let detail = skill.yaml_error.unwrap_or_else(|| {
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
                .id(format!("import-issue-{}", skill.folder_path))
                .text_color(
                    if skill.installable {
                        Token::Warn
                    } else {
                        Token::DangerFg
                    }
                    .color(mode),
                )
                .child(detail)
                .test_support(),
        );
    }
    if !skill.description.is_empty() {
        copy = copy.child(
            muted(mode)
                .line_height(px(13.))
                .line_clamp(2)
                .child(skill.description),
        );
    }
    let checkbox = div()
        .size(px(16.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(if selected { Token::Accent } else { Token::Edge }.color(mode))
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |el| {
            el.bg(Token::Accent.color(mode)).child(crate::icons::icon(
                "check",
                12.,
                Token::OnAccent.color(mode),
            ))
        });
    row()
        .id(format!("import-skill-{}", skill.folder_path))
        .gap(px(12.))
        .py(px(8.))
        .px(px(12.))
        .rounded(px(12.))
        .when(selected, |s| s.bg(Token::Accent.color(mode).opacity(0.05)))
        .when(!skill.installable, |s| s.opacity(0.7))
        .when(skill.installable, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(Token::CardHover.color(mode)))
                .on_click(cx.listener(move |page, _, _, cx| {
                    toggle_skill(&mut page.import_selected, &skill.id);
                    cx.notify();
                }))
        })
        .child(checkbox.when(!skill.installable, |el| el.opacity(0.35)))
        .child(copy)
        .when(skill.already_installed, |s| {
            s.child(crate::icons::icon(
                "rotateCcw",
                12.,
                Token::FgMuted.color(mode),
            ))
        })
        .test_support()
        .into_any_element()
}

fn audit_panel(page: &MySkillsPage) -> Option<AnyElement> {
    let m = page.mode;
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
            (warning, &audit.skill, format!("{}  {results}", audit.skill))
        })
        .collect();
    if !pending && rows.is_empty() {
        return None;
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    let header = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .child(
            t(
                page.locale,
                if pending {
                    "githubImportModal.checkingAudits"
                } else {
                    "marketplace.detailAudits"
                },
            )
            .to_owned(),
        )
        .when(rows.len() > 4, |el| {
            el.child(
                div()
                    .id("import-audit-count")
                    .rounded_full()
                    .px(px(6.))
                    .bg(Token::BorderSoft.color(m))
                    .child(rows.len().to_string())
                    .test_support(),
            )
        });
    let details = muted(m)
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .line_height(px(13.))
        .child(header)
        .children(rows.into_iter().take(4).map(|(warning, skill, text)| {
            div()
                .id(format!("import-audit-{skill}"))
                .min_w(px(0.))
                .truncate()
                .when(warning, |el| el.text_color(Token::Danger.color(m)))
                .tooltip(crate::chrome::tip(text.clone()))
                .child(text)
                .test_support()
        }));
    Some(
        div()
            .id("import-audits")
            .flex()
            .flex_shrink_0()
            .gap(px(8.))
            .rounded(px(8.))
            .px(px(12.))
            .py(px(8.))
            .bg(Token::Well.color(m).opacity(0.6))
            .child(crate::icons::icon("info", 14., Token::FgMuted.color(m)))
            .child(details)
            .test_support()
            .into_any_element(),
    )
}
