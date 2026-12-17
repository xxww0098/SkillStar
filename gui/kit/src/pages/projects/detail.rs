//! 项目标题和保存操作固定，中间区域滚动。
use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::model::{CopyStateTag, copy_state_key, record_slug};
use crate::i18n::{self, Locale};
use crate::icons::icon;
use crate::pages::projects::dialogs::open_forget_copy_confirm;
use crate::pages::projects::state::ProjectsState;
use crate::pages::projects::view::ProjectsPage;
use crate::theme::{ThemeMode, Token};

pub fn detail(
    state: &ProjectsState,
    locale: Locale,
    mode: ThemeMode,
    probe_visible: bool,
    compact: bool,
    cx: &mut Context<ProjectsPage>,
) -> impl IntoElement {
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

    let mut agents = column(8.).w_full();
    for profile in state.visible_agents() {
        agents = agents.child(super::agent_item::agent_item(
            state, profile, locale, mode, compact, cx,
        ));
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
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(crate::icons::icon(glyph, 13., color.color(mode)))
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(i18n::t(locale, name)),
            )
            .child(muted(mode).min_w(px(0.)).child(i18n::t(locale, hint)))
    };
    let deploy_card = card("projects-deploy-mode-card", mode)
        .gap(px(4.))
        .py(px(10.))
        .text_size(px(11.))
        .line_height(px(14.))
        .child(i18n::t(locale, "projects.deployMode"))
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
        ))
        .test_support();

    let rules_card = card("projects-rules-card", mode)
        .text_size(px(11.))
        .line_height(px(14.))
        .child(
            row(4.)
                .justify_between()
                .w_full()
                .child(
                    row(4.)
                        .child(crate::icons::icon("scan", 14., Token::AccentFg.color(mode)))
                        .child(i18n::t(locale, "projects.rulesTitle")),
                )
                .child(muted(mode).child(i18n::tf(
                    locale,
                    "projects.rulesFound",
                    &[("count", &state.detected_rules.len().to_string())],
                ))),
        )
        .when(state.detected_rules.is_empty(), |el| {
            el.child(
                muted(mode)
                    .italic()
                    .child(i18n::t(locale, "projects.noRules")),
            )
        })
        .when(!state.detected_rules.is_empty(), |el| {
            el.child(
                row(4.)
                    .flex_wrap()
                    .children(
                        state
                            .detected_rules
                            .iter()
                            .enumerate()
                            .map(|(index, rule)| {
                                row(4.)
                                    .id(("project-rule", index))
                                    .max_w(relative(1.))
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(Token::Edge.color(mode))
                                    .bg(Token::Well.color(mode))
                                    .aria_label(rule.clone())
                                    .tooltip(crate::chrome::tip(rule.clone()))
                                    .child(crate::icons::icon(
                                        "fileText",
                                        12.,
                                        Token::AccentFg.color(mode),
                                    ))
                                    .child(
                                        div()
                                            .min_w(px(0.))
                                            .truncate()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(rule.clone()),
                                    )
                                    .test_support()
                            }),
                    ),
            )
        })
        .test_support();

    let summary = i18n::tf(
        locale,
        "projects.footerSummary",
        &[
            ("skills", &state.total_skill_count().to_string()),
            ("agents", &state.enabled_agent_count().to_string()),
        ],
    );

    let blocked = state.mutation_blocked();
    let header = crate::chrome::detail::header(mode)
        .gap(px(12.))
        .child(
            row(0.)
                .size(px(crate::toolbar::DETAIL_BAR_TILE))
                .justify_center()
                .bg(Token::AccentSoft.color(mode))
                .rounded(px(10.))
                .border_1()
                .border_color(Token::Accent.color(mode))
                .child(icon("folderOpen", 18., Token::AccentFg.color(mode))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .id("projects-detail-name")
                        .min_w(px(0.))
                        .max_w(relative(0.65))
                        .flex_shrink_0()
                        .text_size(px(13.))
                        .truncate()
                        .aria_label(name.clone())
                        .tooltip(crate::chrome::tip(name.clone()))
                        .child(name.clone())
                        .test_support(),
                )
                .child(
                    muted(mode)
                        .id("projects-detail-path")
                        .min_w(px(0.))
                        .truncate()
                        .aria_label(path.clone())
                        .tooltip(crate::chrome::tip(path.clone()))
                        .child(path.clone())
                        .test_support(),
                ),
        )
        .child(
            row(8.)
                .id("projects-detail-actions")
                .child(
                    button(
                        "proj-change-path",
                        mode,
                        "projects.changePath",
                        locale,
                        blocked,
                    )
                    .when(!blocked, |s| {
                        s.on_click(cx.listener(|p, _, _, cx| {
                            p.open_change_path_dialog_for_selected();
                            cx.notify();
                        }))
                    })
                    .test_support(),
                )
                .child(
                    button(
                        "proj-remove",
                        mode,
                        "projects.removeProject",
                        locale,
                        blocked,
                    )
                    .when(!blocked, |s| {
                        s.on_click(cx.listener(|p, _, _, cx| {
                            p.open_remove_dialog_for_selected();
                            cx.notify();
                        }))
                    })
                    .test_support(),
                )
                .test_support(),
        );
    let mut copies = card("project-copy-status", mode)
        .child(
            row(8.)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(13.))
                        .child(i18n::t(locale, "projects.copyStatusTitle")),
                )
                .child(
                    button(
                        "project-copy-check",
                        mode,
                        "projects.checkCopies",
                        locale,
                        state.busy || state.copy_loading,
                    )
                    .on_click(cx.listener(|p, _, _, cx| p.check_copies(cx)))
                    .test_support(),
                )
                .child(
                    button(
                        "project-copy-retry",
                        mode,
                        "projects.retryCopies",
                        locale,
                        blocked || state.copy_loading || records == 0,
                    )
                    .on_click(cx.listener(|p, _, _, cx| p.retry_copies(cx)))
                    .test_support(),
                ),
        )
        .child(muted(mode).child(i18n::t(locale, "projects.copyStatusHint")))
        .when(state.copy_error.is_none(), |s| {
            let checking = state.copy_loading && probe_visible;
            s.child(
                row(8.)
                    .child(if checking {
                        crate::icons::spin(
                            "copy-probe".into(),
                            "loader",
                            14.,
                            Token::FgMuted.color(mode),
                            cx,
                        )
                    } else {
                        div().size(px(14.)).into_any_element()
                    })
                    .child(muted(mode).child(if checking {
                        i18n::t(locale, "projects.checkingCopies").to_owned()
                    } else {
                        copy_count
                    })),
            )
        })
        .when_some(state.copy_error.clone(), |s, error| {
            s.child(alert(mode).child(error))
        })
        .when(state.dirty, |s| {
            s.child(
                muted(mode)
                    .id("project-save-first")
                    .child(i18n::t(locale, "projects.copySaveFirst"))
                    .test_support(),
            )
        })
        .when(
            state
                .copy_records
                .iter()
                .any(|r| r.state == CopyStateTag::ProjectMissing),
            |s| {
                s.child(
                    alert(mode)
                        .id("project-path-missing")
                        .child(i18n::tf(
                            locale,
                            "projects.copyProjectMissing",
                            &[("name", &name), ("path", &path)],
                        ))
                        .test_support(),
                )
            },
        );
    for record in &state.copy_records {
        let slug = record_slug(record);
        let current = record.state == CopyStateTag::Current;
        let copy_disabled = blocked || state.copy_loading;
        copies = copies.child(
            row(12.)
                .id(format!("project-copy-row-{slug}"))
                .py(px(8.))
                .items_start()
                .child(
                    column(4.)
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(16.))
                                .truncate()
                                .child(record.skill_name.clone()),
                        )
                        .child(
                            muted(mode)
                                .truncate()
                                .child(format!("{}/{}", record.relative_path, record.skill_name)),
                        )
                        .child(muted(mode).child(i18n::t(locale, copy_state_key(record.state))))
                        .when_some(record.detail.clone(), |c, d| c.child(muted(mode).child(d))),
                )
                .when(!current, |r| {
                    r.child(
                        button(
                            format!("project-copy-forget-{slug}"),
                            mode,
                            "projects.forgetCopy",
                            locale,
                            copy_disabled,
                        )
                        .when(!copy_disabled, |s| {
                            s.on_click(cx.listener({
                                let copy = record.clone();
                                move |p, _, _, cx| {
                                    if !p.state().mutation_blocked()
                                        && !p.state().copy_loading
                                        && p.state().copy_records.contains(&copy)
                                    {
                                        p.forget_confirm = Some(open_forget_copy_confirm(&copy));
                                        cx.notify();
                                    }
                                }
                            }))
                        })
                        .test_support(),
                    )
                })
                .test_support(),
        );
    }
    let agents_card = card("projects-agents-card", mode)
        .child(
            row(8.)
                .id("agents-card")
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(13.))
                        .child(i18n::t(locale, "projects.perAgentTitle")),
                )
                .when(visible_count > 0, |s| {
                    s.child(muted(mode).child(enabled_total))
                })
                .test_support(),
        )
        .when(visible_count == 0, |s| {
            s.child(muted(mode).child(i18n::t(locale, "projects.noAgentsEnabled")))
        })
        .child(agents);
    let can_apply = state.can_apply();
    let save_color = if can_apply {
        Token::OnAccent
    } else {
        Token::FgMuted
    }
    .color(mode);
    let footer = row(12.)
        .id("projects-detail-footer")
        .p(px(16.))
        .border_t_1()
        .border_color(Token::BorderSoft.color(mode))
        .child(
            column(2.)
                .flex_1()
                .min_w(px(0.))
                .child(row(8.).text_size(px(11.)).flex_wrap().child(summary).when(
                    state.dirty,
                    |s| {
                        s.child(
                            div()
                                .id("projects-unsaved-badge")
                                .px(px(4.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(Token::WarnBorder.color(mode))
                                .bg(Token::WarnBg.color(mode))
                                .text_color(Token::Warn.color(mode))
                                .child(i18n::t(locale, "projects.unsavedBadge"))
                                .test_support(),
                        )
                    },
                ))
                .when_some(state.status_message.clone(), |s, message| {
                    s.child(
                        muted(mode)
                            .id("projects-status")
                            .line_clamp(3)
                            .text_color(
                                if state.status_is_error {
                                    Token::DangerFg
                                } else {
                                    Token::AccentFg
                                }
                                .color(mode),
                            )
                            .child(message)
                            .test_support(),
                    )
                }),
        )
        .child(
            row(8.)
                .id("proj-save-sync")
                .h(px(32.))
                .px(px(14.))
                .rounded(px(10.))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .border_1()
                .border_color(Token::Border.color(mode))
                .text_color(save_color)
                .when(!can_apply, |s| s.opacity(0.6))
                .when(can_apply, |s| s.bg(Token::Accent.color(mode)))
                .when(can_apply && !state.busy, |s| {
                    s.cursor_pointer()
                        .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                        .on_click(cx.listener(|p, _, _, cx| p.save_project(cx)))
                })
                .child(if state.busy {
                    crate::icons::spin("project-saving".into(), "check", 14., save_color, cx)
                } else {
                    icon("check", 14., save_color)
                })
                .child(i18n::t(locale, "projects.saveAndSync"))
                .test_support(),
        )
        .test_support();
    div()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .flex()
        .flex_col()
        .text_color(Token::Fg.color(mode))
        .child(header)
        .child(
            div()
                .id("projects-detail-scroll")
                .min_h(px(0.))
                .overflow_y_scroll()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .p(px(16.))
                .when_some(state.pending_plan.as_ref(), |s, plan| {
                    s.child(super::pending_plan::pending_skill_plan_section(
                        plan, state, locale, mode, cx,
                    ))
                })
                .child(copies.test_support())
                .child(agents_card.test_support())
                .child(deploy_card)
                .child(rules_card)
                .test_support(),
        )
        .child(footer)
}
fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn column(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).flex_shrink_0()
}
fn muted(m: ThemeMode) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(m))
}
fn alert(m: ThemeMode) -> Div {
    muted(m)
        .text_color(Token::DangerFg.color(m))
        .rounded(px(8.))
        .p(px(8.))
        .bg(Token::DangerBg.color(m))
}
fn card(id: &'static str, m: ThemeMode) -> Stateful<Div> {
    column(8.)
        .id(id)
        .w_full()
        .p(px(14.))
        .border_1()
        .rounded(px(16.))
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
}
fn button(
    id: impl Into<SharedString>,
    m: ThemeMode,
    key: &'static str,
    l: Locale,
    disabled: bool,
) -> Stateful<Div> {
    let danger = key == "projects.removeProject";
    let glyph = match key {
        "projects.removeProject" => Some("trash"),
        "projects.changePath" => Some("folder"),
        _ => None,
    };
    let fg = if disabled {
        Token::FgMuted
    } else if danger {
        Token::DangerFg
    } else {
        Token::Fg
    }
    .color(m);
    row(6.)
        .id(id.into())
        .h(px(28.))
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(Token::Border.color(m))
        .text_size(px(11.))
        .text_color(fg)
        .when_some(glyph, |s, name| s.child(icon(name, 13., fg)))
        .when(danger && !disabled, |s| {
            s.border_color(Token::DangerBorder.color(m))
        })
        .when(disabled, |s| s.opacity(0.6))
        .when(!disabled, |s| {
            s.cursor_pointer()
                .hover(move |s| s.bg(Token::PanelHover.color(m)))
        })
        .child(i18n::t(l, key))
}
