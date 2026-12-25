//! 项目技能计划与批准结果。
//!
//! 选中项目有未过期 MCP 计划时展示：标题、提示、规范路径 / 注册状态 / owner /
//! 受影响 Agent 四行、计划操作行、批准按钮或已批准徽章。

use nsh_core::prelude::*;

use super::{ProjectsPage, view::PageCx};
use crate::{
    icons,
    pages::projects::{
        model::{PendingProjectSkillPlan, PlanAction},
        strings::pt,
    },
    theme::{ThemeMode, Token},
};

pub(super) fn pending_skill_plan_section(
    plan: &PendingProjectSkillPlan,
    page: &ProjectsPage,
    theme: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let state = &page.state;
    let locale = page.locale;
    let muted = Token::FgMuted.color(theme);
    let accent = Token::AccentFg.color(theme);
    let well = || {
        view()
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Well.color(theme))
    };
    let mut operations = view()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .w_full()
        .child(
            view()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(pt(locale, "projects.plan.operations").to_string())),
        );
    for op in &plan.operations {
        let action = if op.action == PlanAction::Already {
            pt(locale, "projects.plan.actionAlready")
        } else {
            pt(locale, "projects.plan.actionCreate")
        };
        operations = operations.child(
            well()
                .test_id(&format!("project-plan-op-{}", op.name))
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            view()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text(op.name.clone()).truncate()),
                        )
                        .child(
                            view()
                                .text_size(px(10.0))
                                .line_height(px(13.0))
                                .text_color(muted)
                                .child(text(op.skill_path.clone()).truncate()),
                        ),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .text_size(px(10.0))
                        .text_color(accent)
                        .child(text(action.to_string())),
                ),
        );
    }

    let approved_row: AnyElement = if plan.approved {
        view()
            .test_id("project-plan-approved-badge")
            .flex()
            .items_center()
            .gap(px(4.0))
            .h(px(24.0))
            .px(px(10.0))
            .rounded_full()
            .border_1()
            .border_color(Token::Accent.color(theme))
            .bg(Token::AccentSoft.color(theme))
            .text_color(accent)
            .child(icons::icon("check", 12.0, accent))
            .child(text(pt(locale, "projects.plan.approvedBadge").to_string()))
            .into_element()
    } else {
        let busy = state.busy || state.plan_approving;
        let mut approve = view()
            .test_id("project-plan-approve")
            .flex()
            .justify_center()
            .items_center()
            .h(px(28.0))
            .px(px(12.0))
            .gap(px(6.0))
            .font_weight(FontWeight::SEMIBOLD)
            .rounded(px(8.0))
            .bg(Token::Accent.color(theme))
            .text_color(Token::OnAccent.color(theme));
        if busy {
            approve = approve.opacity(0.7);
        } else {
            approve = approve
                .cursor_pointer()
                .hover(move |style| style.bg(Token::AccentHover.color(theme)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| page.approve_plan(cx)));
        }
        approve
            .child(icons::icon("check", 12.0, Token::OnAccent.color(theme)))
            .child(text(pt(
                locale,
                if state.plan_approving {
                    "projects.plan.approvingBtn"
                } else {
                    "projects.plan.approveBtn"
                },
            )
            .to_string()))
            .into_element()
    };

    let mut section = view()
        .test_id("project-pending-plan")
        .flex_shrink_0()
        .bg(Token::CardActive.color(theme))
        .text_size(px(11.0))
        .line_height(px(14.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icons::icon("badgeCheck", 16.0, accent))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(13.0))
                        .line_height(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(pt(locale, "projects.plan.title").to_string())),
                )
                .child(approved_row),
        )
        .child(
            view().text_color(muted).child(text(pt(
                locale,
                if plan.approved {
                    "projects.plan.approvedHint"
                } else {
                    "projects.plan.hint"
                },
            )
            .to_string())),
        )
        .child(
            well()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(10.0))
                .rounded(px(10.0))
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
        .child(operations);
    if let Some(error) = state.plan_error.clone() {
        section = section.child(
            view()
                .test_id("project-plan-error")
                .text_color(Token::DangerFg.color(theme))
                .child(text(error)),
        );
    }
    section.into_element()
}

fn meta_row(muted: Hsla, id: &'static str, label: &str, value: String) -> AnyElement {
    view()
        .test_id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            view()
                .flex_shrink_0()
                .text_color(muted)
                .child(text(label.to_string())),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .text_right()
                .child(text(value).truncate()),
        )
        .into_element()
}
