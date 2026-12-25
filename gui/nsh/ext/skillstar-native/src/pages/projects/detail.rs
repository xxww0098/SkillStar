//! 项目标题和保存操作固定，中间区域滚动。
use nsh_core::prelude::*;

use super::{ProjectsPage, view::PageCx};
use crate::{
    chrome,
    i18n::{self, Locale},
    icons,
    pages::projects::{
        dialogs::open_forget_copy_confirm,
        model::{CopyRecord, CopyStateTag, copy_state_key, record_slug},
        state::ProjectsState,
    },
    theme::{ThemeMode, Token},
};

pub(super) fn detail(page: &ProjectsPage, theme: ThemeMode, compact: bool, cx: &PageCx) -> AnyElement {
    let state = &page.state;
    let locale = page.locale;
    let probe_visible = page.probe_visible;
    let name = state
        .selected
        .as_ref()
        .map(|entry| entry.name.clone())
        .unwrap_or_default();
    let path = state
        .selected
        .as_ref()
        .map(|entry| entry.path.clone())
        .unwrap_or_default();

    let records = state.copy_records.len();
    let pending = state.pending_copy_count();
    let copy_count = i18n::tf(
        locale,
        "projects.copyStatusCount",
        &[
            ("count", &records.to_string()),
            ("pending", &pending.to_string()),
        ],
    );

    let mut agents = column(8.0).w_full();
    for profile in state.visible_agents() {
        agents = agents.child(super::agent_item::agent_item(state, profile, locale, theme, compact, cx));
    }

    let visible_count = state.visible_agents().len();
    let enabled_total = i18n::tf(
        locale,
        "projects.agentsEnabledTotal",
        &[
            ("enabled", &state.enabled_agent_count().to_string()),
            ("total", &visible_count.to_string()),
        ],
    );
    let mode_row = |glyph: &'static str, color: Token, name: &'static str, hint: &'static str| {
        row(8.0)
            .w_full()
            .child(icons::icon(glyph, 13.0, color.color(theme)))
            .child(
                view()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(text(i18n::t(locale, name).to_string())),
            )
            .child(muted(theme).min_w(px(0.0)).child(text(i18n::t(locale, hint).to_string())))
    };
    let deploy_card = card("projects-deploy-mode-card", theme)
        .gap(px(4.0))
        .py(px(10.0))
        .text_size(px(11.0))
        .line_height(px(14.0))
        .child(text(i18n::t(locale, "projects.deployMode").to_string()))
        .child(mode_row(
            "link",
            Token::AccentFg,
            "projects.deploySymlink",
            "projects.deployModeSymlinkHint",
        ))
        .child(mode_row(
            "copy",
            Token::Warn,
            "projects.deployCopy",
            "projects.deployModeCopyHint",
        ));

    let mut rules_card = card("projects-rules-card", theme)
        .text_size(px(11.0))
        .line_height(px(14.0))
        .child(
            row(4.0)
                .justify_between()
                .w_full()
                .child(
                    row(4.0)
                        .child(icons::icon("scan", 14.0, Token::AccentFg.color(theme)))
                        .child(text(i18n::t(locale, "projects.rulesTitle").to_string())),
                )
                .child(muted(theme).child(text(i18n::tf(
                    locale,
                    "projects.rulesFound",
                    &[("count", &state.detected_rules.len().to_string())],
                )))),
        );
    if state.detected_rules.is_empty() {
        rules_card = rules_card.child(
            muted(theme)
                .italic()
                .child(text(i18n::t(locale, "projects.noRules").to_string())),
        );
    } else {
        rules_card = rules_card.child(
            row(4.0).flex_wrap().children(state.detected_rules.iter().enumerate().map(
                |(index, rule)| {
                    view()
                        .test_id(&format!("project-rule-{index}"))
                        .label(rule.clone())
                        .tooltip(chrome::tip(rule.clone()))
                        .max_w(relative(1.0))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(Token::Edge.color(theme))
                        .bg(Token::Well.color(theme))
                        .child(icons::icon("fileText", 12.0, Token::AccentFg.color(theme)))
                        .child(
                            view()
                                .min_w(px(0.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(text(rule.clone()).truncate()),
                        )
                        .into_element()
                },
            )),
        );
    }

    let summary = i18n::tf(
        locale,
        "projects.footerSummary",
        &[
            ("skills", &state.total_skill_count().to_string()),
            ("agents", &state.enabled_agent_count().to_string()),
        ],
    );

    let blocked = state.mutation_blocked();
    let change_path = action_button("proj-change-path", theme, "projects.changePath", locale, blocked);
    let change_path = if blocked {
        change_path
    } else {
        change_path.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_change_path_dialog_for_selected();
            cx.notify();
        }))
    };
    let remove = action_button("proj-remove", theme, "projects.removeProject", locale, blocked);
    let remove = if blocked {
        remove
    } else {
        remove.on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_remove_dialog_for_selected();
            cx.notify();
        }))
    };
    let header = chrome::detail::header(theme)
        .gap(px(12.0))
        .child(
            row(0.0)
                .size(px(crate::toolbar::DETAIL_BAR_TILE))
                .justify_center()
                .bg(Token::AccentSoft.color(theme))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Accent.color(theme))
                .child(icons::icon("folderOpen", 18.0, Token::AccentFg.color(theme))),
        )
        .child(
            view()
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    view()
                        .test_id("projects-detail-name")
                        .label(name.clone())
                        .tooltip(chrome::tip(name.clone()))
                        .min_w(px(0.0))
                        .max_w(relative(0.65))
                        .flex_shrink_0()
                        .text_size(px(13.0))
                        .child(text(name.clone()).truncate()),
                )
                .child(
                    view()
                        .test_id("projects-detail-path")
                        .label(path.clone())
                        .tooltip(chrome::tip(path.clone()))
                        // 占名字剩下的宽度：省略号要有限宽才出手，不限的话长路径照原样伸出去，
                        // 压到右边的按钮上。
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .text_color(Token::FgMuted.color(theme))
                        .child(text(path.clone()).truncate()),
                ),
        )
        .child(
            row(8.0)
                .test_id("projects-detail-actions")
                .child(change_path.into_element())
                .child(remove.into_element()),
        );

    let checking = state.copy_loading && probe_visible;
    let mut copies = card("project-copy-status", theme)
        .child(
            row(8.0)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.0))
                        .child(text(i18n::t(locale, "projects.copyStatusTitle").to_string())),
                )
                .child(
                    action_button(
                        "project-copy-check",
                        theme,
                        "projects.checkCopies",
                        locale,
                        state.busy || state.copy_loading,
                    )
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| page.check_copies(cx)))
                    .into_element(),
                )
                .child(
                    action_button(
                        "project-copy-retry",
                        theme,
                        "projects.retryCopies",
                        locale,
                        blocked || state.copy_loading || records == 0,
                    )
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| page.retry_copies(cx)))
                    .into_element(),
                ),
        )
        .child(muted(theme).child(text(i18n::t(locale, "projects.copyStatusHint").to_string())));
    if state.copy_error.is_none() {
        copies = copies.child(
            row(8.0)
                .child(if checking {
                    icons::spin("copy-probe".into(), "loader", 14.0, Token::FgMuted.color(theme))
                } else {
                    view().size(px(14.0)).into_element()
                })
                .child(muted(theme).child(text(if checking {
                    i18n::t(locale, "projects.checkingCopies").to_owned()
                } else {
                    copy_count
                }))),
        );
    }
    if let Some(error) = state.copy_error.clone() {
        copies = copies.child(alert(theme).child(text(error)));
    }
    if state.dirty {
        copies = copies.child(
            muted(theme)
                .test_id("project-save-first")
                .child(text(i18n::t(locale, "projects.copySaveFirst").to_string())),
        );
    }
    if state
        .copy_records
        .iter()
        .any(|record| record.state == CopyStateTag::ProjectMissing)
    {
        copies = copies.child(
            alert(theme)
                .test_id("project-path-missing")
                .child(text(i18n::tf(
                    locale,
                    "projects.copyProjectMissing",
                    &[("name", &name), ("path", &path)],
                ))),
        );
    }
    for record in &state.copy_records {
        copies = copies.child(copy_row(state, record, theme, locale, cx));
    }

    let mut agents_header = row(8.0).test_id("agents-card").justify_between().child(
        view()
            .text_size(px(11.0))
            .line_height(px(13.0))
            .child(text(i18n::t(locale, "projects.perAgentTitle").to_string())),
    );
    if visible_count > 0 {
        agents_header = agents_header.child(muted(theme).child(text(enabled_total)));
    }
    let mut agents_card = card("projects-agents-card", theme).child(agents_header);
    if visible_count == 0 {
        agents_card = agents_card
            .child(muted(theme).child(text(i18n::t(locale, "projects.noAgentsEnabled").to_string())));
    }
    agents_card = agents_card.child(agents);

    let can_apply = state.can_apply();
    let save_color = if can_apply {
        Token::OnAccent
    } else {
        Token::FgMuted
    }
    .color(theme);
    let mut summary_line = row(8.0).text_size(px(11.0)).flex_wrap().child(text(summary));
    if state.dirty {
        summary_line = summary_line.child(
            view()
                .test_id("projects-unsaved-badge")
                .px(px(4.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(Token::WarnBorder.color(theme))
                .bg(Token::WarnBg.color(theme))
                .text_color(Token::Warn.color(theme))
                .child(text(i18n::t(locale, "projects.unsavedBadge").to_string())),
        );
    }
    let mut summary_column = column(2.0).flex_1().min_w(px(0.0)).child(summary_line);
    if let Some(message) = state.status_message.clone() {
        summary_column = summary_column.child(
            view()
                .test_id("projects-status")
                .number_of_lines(3)
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(
                    if state.status_is_error {
                        Token::DangerFg
                    } else {
                        Token::AccentFg
                    }
                    .color(theme),
                )
                .child(text(message)),
        );
    }
    let mut save = row(8.0)
        .test_id("proj-save-sync")
        .h(px(32.0))
        .px(px(14.0))
        .rounded(px(10.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .border_color(Token::Border.color(theme))
        .text_color(save_color);
    if !can_apply {
        save = save.opacity(0.6);
    } else {
        save = save.bg(Token::Accent.color(theme));
    }
    if can_apply && !state.busy {
        save = save
            .cursor_pointer()
            .hover(move |style| style.bg(Token::AccentHover.color(theme)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| page.save_project(cx)));
    }
    let save = save
        .child(if state.busy {
            icons::spin("project-saving".into(), "check", 14.0, save_color)
        } else {
            icons::icon("check", 14.0, save_color)
        })
        .child(text(i18n::t(locale, "projects.saveAndSync").to_string()));
    let footer = row(12.0)
        .test_id("projects-detail-footer")
        .p(px(16.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(theme))
        .child(summary_column)
        .child(save);

    let mut body = view().flex().flex_col().gap(px(16.0)).p(px(16.0));
    if let Some(plan) = &state.pending_plan {
        body = body.child(super::pending_plan::pending_skill_plan_section(plan, page, theme, cx));
    }
    body = body
        .child(copies)
        .child(agents_card)
        .child(deploy_card)
        .child(rules_card);

    view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .text_color(Token::Fg.color(theme))
        .child(header)
        .child(
            crate::chrome::scroller()
                .test_id("projects-detail-scroll")
                .flex_1()
                .min_h(px(0.0))
                .min_w(px(0.0))
                .child(body),
        )
        .child(footer)
        .into_element()
}

/// 一条副本记录；不是最新状态的带「忘记」。
fn copy_row(
    state: &ProjectsState,
    record: &CopyRecord,
    theme: ThemeMode,
    locale: Locale,
    cx: &PageCx,
) -> AnyElement {
    let slug = record_slug(record);
    let current = record.state == CopyStateTag::Current;
    let copy_disabled = state.mutation_blocked() || state.copy_loading;
    let mut column = column(4.0)
        .flex_1()
        .min_w(px(0.0))
        .child(
            view()
                .text_size(px(13.0))
                .line_height(px(16.0))
                .child(text(record.skill_name.clone()).truncate()),
        )
        .child(
            muted(theme).child(
                text(format!("{}/{}", record.relative_path, record.skill_name)).truncate(),
            ),
        )
        .child(muted(theme).child(text(i18n::t(locale, copy_state_key(record.state)).to_string())));
    if let Some(detail) = record.detail.clone() {
        column = column.child(muted(theme).child(text(detail)));
    }
    let mut row = row(12.0)
        .test_id(&format!("project-copy-row-{slug}"))
        .py(px(8.0))
        .items_start()
        .child(column);
    if !current {
        let forget = action_button(
            &format!("project-copy-forget-{slug}"),
            theme,
            "projects.forgetCopy",
            locale,
            copy_disabled,
        );
        let forget = if copy_disabled {
            forget
        } else {
            forget.on_press(cx.listener({
                let copy = record.clone();
                move |page, cx, _event: &PressEvent| {
                    if !page.state().mutation_blocked()
                        && !page.state().copy_loading
                        && page.state().copy_records.contains(&copy)
                    {
                        page.forget_confirm = Some(open_forget_copy_confirm(&copy));
                        cx.notify();
                    }
                }
            }))
        };
        row = row.child(forget.into_element());
    }
    row.into_element()
}

fn row(gap: f32) -> View {
    view().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn column(gap: f32) -> View {
    view().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn muted(mode: ThemeMode) -> View {
    view()
        .text_size(px(11.0))
        .line_height(px(14.0))
        .text_color(Token::FgMuted.color(mode))
}
fn alert(mode: ThemeMode) -> View {
    muted(mode)
        .text_color(Token::DangerFg.color(mode))
        .rounded(px(8.0))
        .p(px(8.0))
        .bg(Token::DangerBg.color(mode))
}
fn card(id: &'static str, mode: ThemeMode) -> View {
    column(8.0)
        .test_id(id)
        .w_full()
        .p(px(14.0))
        .border_1()
        .rounded(px(16.0))
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
}

/// 详情里的小按钮。「移除项目」是警告色；禁用时变淡、不接点击。
fn action_button(id: &str, mode: ThemeMode, key: &'static str, locale: Locale, disabled: bool) -> View {
    let danger = key == "projects.removeProject";
    let glyph = match key {
        "projects.removeProject" => Some("trash"),
        "projects.changePath" => Some("folder"),
        _ => None,
    };
    let ink = if disabled {
        Token::FgMuted
    } else if danger {
        Token::DangerFg
    } else {
        Token::Fg
    }
    .color(mode);
    let mut button = row(6.0)
        .test_id(id)
        .label(i18n::t(locale, key).to_string())
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .text_size(px(11.0))
        .text_color(ink);
    if let Some(name) = glyph {
        button = button.child(icons::icon(name, 13.0, ink));
    }
    if danger && !disabled {
        button = button.border_color(Token::DangerBorder.color(mode));
    }
    if disabled {
        button = button.opacity(0.6);
    } else {
        button = button
            .cursor_pointer()
            .hover(move |style| style.bg(Token::PanelHover.color(mode)));
    }
    button.child(text(i18n::t(locale, key).to_string()))
}
