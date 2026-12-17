//! 项目技能计划与批准结果。
//!
//! 选中项目有未过期 MCP 计划时展示：标题、提示、规范路径 / 注册状态 / owner /
//! 受影响 Agent 四行、计划操作行、批准按钮或已批准徽章。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::icons::icon;
use crate::pages::projects::model::{PendingProjectSkillPlan, PlanAction};
use crate::pages::projects::strings::pt;
use crate::pages::projects::view::ProjectsPage;
use crate::theme::{ThemeMode, Token};

pub fn pending_skill_plan_section(
    plan: &PendingProjectSkillPlan,
    state: &super::state::ProjectsState,
    locale: Locale,
    mode: ThemeMode,
    cx: &mut Context<ProjectsPage>,
) -> impl IntoElement {
    let muted = Token::FgMuted.color(mode);
    let accent = Token::AccentFg.color(mode);
    let well = || {
        div()
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
    };
    let mut operations = div().flex().flex_col().gap(px(4.)).w_full().child(
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(pt(locale, "projects.plan.operations")),
    );
    for op in &plan.operations {
        let action = if op.action == PlanAction::Already {
            pt(locale, "projects.plan.actionAlready")
        } else {
            pt(locale, "projects.plan.actionCreate")
        };
        operations = operations.child(
            well()
                .id(SharedString::from(format!("project-plan-op-{}", op.name)))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .rounded(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(op.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.))
                                .line_height(px(13.))
                                .text_color(muted)
                                .child(op.skill_path.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(10.))
                        .text_color(accent)
                        .child(action),
                )
                .test_support(),
        );
    }

    let approved_row = if plan.approved {
        div()
            .id("project-plan-approved-badge")
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(24.))
            .px(px(10.))
            .rounded_full()
            .border_1()
            .border_color(Token::Accent.color(mode))
            .bg(Token::AccentSoft.color(mode))
            .text_color(accent)
            .child(icon("check", 12., accent))
            .child(pt(locale, "projects.plan.approvedBadge").to_string())
            .test_support()
            .into_any_element()
    } else {
        div()
            .id("project-plan-approve")
            .flex()
            .justify_center()
            .items_center()
            .h(px(28.))
            .px(px(12.))
            .gap(px(6.))
            .font_weight(FontWeight::SEMIBOLD)
            .rounded(px(8.))
            .bg(Token::Accent.color(mode))
            .text_color(Token::OnAccent.color(mode))
            .when(state.busy || state.plan_approving, |s| s.opacity(0.7))
            .when(!state.busy && !state.plan_approving, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(Token::AccentHover.color(mode)))
                    .on_click(cx.listener(|page, _, _, cx| page.approve_plan(cx)))
            })
            .child(icon("check", 12., Token::OnAccent.color(mode)))
            .child(
                pt(
                    locale,
                    if state.plan_approving {
                        "projects.plan.approvingBtn"
                    } else {
                        "projects.plan.approveBtn"
                    },
                )
                .to_string(),
            )
            .test_support()
            .into_any_element()
    };

    div()
        .id("project-pending-plan")
        .flex_shrink_0()
        .bg(Token::CardActive.color(mode))
        .text_size(px(11.))
        .line_height(px(14.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(16.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("badgeCheck", 16., accent))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(pt(locale, "projects.plan.title")),
                )
                .child(approved_row),
        )
        .child(div().text_color(muted).child(pt(
            locale,
            if plan.approved {
                "projects.plan.approvedHint"
            } else {
                "projects.plan.hint"
            },
        )))
        .child(
            well()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(10.))
                .rounded(px(10.))
                .child(meta_row(
                    muted,
                    "project-plan-root",
                    pt(locale, "projects.plan.canonicalRoot"),
                    plan.canonical_root.clone(),
                ))
                .child(meta_row(
                    muted,
                    "project-plan-registered",
                    pt(locale, "projects.plan.registered"),
                    if plan.is_registered {
                        pt(locale, "projects.plan.registeredYes").to_string()
                    } else {
                        pt(locale, "projects.plan.registeredNo").to_string()
                    },
                ))
                .child(meta_row(
                    muted,
                    "project-plan-owner",
                    pt(locale, "projects.plan.owner"),
                    plan.owner.clone(),
                ))
                .child(meta_row(
                    muted,
                    "project-plan-agents",
                    pt(locale, "projects.plan.affectedAgents"),
                    plan.affected_agents.join(", "),
                )),
        )
        .child(operations)
        .when_some(state.plan_error.clone(), |s, error| {
            s.child(
                div()
                    .id("project-plan-error")
                    .text_color(Token::DangerFg.color(mode))
                    .child(error)
                    .test_support(),
            )
        })
        .test_support()
}

fn meta_row(muted: Hsla, id: &'static str, label: &str, value: String) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex_shrink_0()
                .text_color(muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_right()
                .truncate()
                .child(value),
        )
        .test_support()
}
