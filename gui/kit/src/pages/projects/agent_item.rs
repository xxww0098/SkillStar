//! 项目智能体开关、部署方式和技能分配。
use super::{model::AgentProfileRecord, state::ProjectsState, view::ProjectsPage};
use crate::{
    i18n::{Locale, t, tf},
    icons::icon,
    theme::{ThemeMode, Token},
};
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn muted(mode: ThemeMode) -> Div {
    div()
        .text_size(px(11.))
        .text_color(Token::FgMuted.color(mode))
}
pub fn agent_item(
    state: &ProjectsState,
    profile: &AgentProfileRecord,
    l: Locale,
    m: ThemeMode,
    compact: bool,
    cx: &mut Context<ProjectsPage>,
) -> impl IntoElement {
    let id = &profile.id;
    let enabled = state.is_agent_enabled(id);
    let expanded = state.is_agent_expanded(id);
    let rel = &profile.project_skills_rel;
    let copy = state.is_copy_mode(rel);
    let (fg, bg, border) = if copy {
        (Token::Warn, Token::WarnBg, Token::WarnBorder)
    } else {
        (Token::Info, Token::InfoBg, Token::InfoBorder)
    };
    let glyph =
        crate::chrome::agent_rail::sized_badge(id, &profile.display_name, Some(enabled), m, 20.);
    let header = row(0.)
        .id(format!("agent-top-{id}"))
        .w_full()
        .px(px(12.))
        .py(px(8.))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::CardHover.color(m)))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .gap(px(8.))
                .child(icon(
                    if expanded {
                        "chevronDown"
                    } else {
                        "chevronRight"
                    },
                    14.,
                    Token::FgMuted.color(m),
                ))
                .child(div().when(!enabled, |el| el.opacity(0.6)).child(glyph))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if enabled { Token::Fg } else { Token::FgMuted }.color(m))
                        .id(format!("project-agent-name-{id}"))
                        .aria_label(profile.display_name.clone())
                        .tooltip(crate::chrome::tip(profile.display_name.clone()))
                        .child(profile.display_name.clone())
                        .test_support(),
                )
                .when(enabled, |bar| {
                    bar.child(
                        div()
                            .flex_shrink_0()
                            .px(px(if compact { 4. } else { 8. }))
                            .py(px(1.))
                            .rounded(px(12.))
                            .bg(Token::InfoBg.color(m))
                            .text_color(Token::AccentFg.color(m))
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .child(tf(
                                l,
                                "projects.skillsCount",
                                &[("count", &state.assigned_count(id).to_string())],
                            )),
                    )
                }),
        )
        .child(
            div()
                .flex_shrink_0()
                .max_w(relative(0.28))
                .min_w(px(0.))
                .child(
                    muted(m)
                        .id(format!("project-agent-path-{id}"))
                        .max_w(px(200.))
                        .truncate()
                        .aria_label(rel.clone())
                        .tooltip(crate::chrome::tip(rel.clone()))
                        .child(rel.clone())
                        .test_support(),
                ),
        )
        .when(enabled, |bar| {
            bar.child(
                row(4.)
                    .ml(px(12.))
                    .id(format!("mode-toggle-{id}"))
                    .line_height(px(14.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border.color(m))
                    .bg(bg.color(m))
                    .text_color(fg.color(m))
                    .text_size(px(11.))
                    .child(icon(if copy { "copy" } else { "link" }, 12., fg.color(m)))
                    .child(t(
                        l,
                        if copy {
                            "projects.deployCopy"
                        } else {
                            "projects.deploySymlink"
                        },
                    ))
                    .on_click(cx.listener({
                        let path = rel.clone();
                        move |page, _, _, cx| {
                            cx.stop_propagation();
                            page.state_mut().toggle_deploy_mode(&path);
                            cx.notify();
                        }
                    }))
                    .test_support(),
            )
        })
        .child(
            crate::slide_switch::track(format!("switch-{id}").into(), enabled, false, m)
                .ml(px(12.))
                .aria_label(profile.display_name.clone())
                .on_click(cx.listener({
                    let agent = id.clone();
                    move |page, _, _, cx| {
                        cx.stop_propagation();
                        page.state_mut().toggle_agent(&agent);
                        cx.notify();
                    }
                }))
                .test_support(),
        )
        .on_click(cx.listener({
            let agent = id.clone();
            move |page, _, _, cx| {
                page.state_mut().toggle_agent_expanded(&agent);
                cx.notify();
            }
        }))
        .test_support();
    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .rounded(px(10.))
        .overflow_hidden()
        .border_1()
        .border_color(
            if expanded {
                Token::Accent
            } else {
                Token::Border
            }
            .color(m),
        )
        .bg(Token::Card.color(m))
        .child(header)
        .when(enabled && expanded, |s| {
            s.child(assignments(state, id, l, m, cx))
        })
}
fn assignments(
    state: &ProjectsState,
    id: &str,
    l: Locale,
    m: ThemeMode,
    cx: &mut Context<ProjectsPage>,
) -> AnyElement {
    let assigned = state.assigned_skills(id);
    let mut chips = row(4.).flex_wrap();
    if assigned.is_empty() {
        chips = chips.child(muted(m).italic().child(t(l, "projects.noSkillsAssigned")));
    }
    for skill in assigned {
        let (agent, name) = (id.to_owned(), skill.clone());
        chips = chips.child(
            row(4.)
                .max_w(relative(1.))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(6.))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Well.color(m))
                .line_height(px(14.))
                .text_color(Token::Fg.color(m))
                .text_size(px(11.))
                .child(div().min_w(px(0.)).truncate().child(skill.clone()))
                .child(
                    row(0.)
                        .id(format!("rem-btn-{id}-{skill}"))
                        .cursor_pointer()
                        .p(px(1.))
                        .rounded(px(4.))
                        .hover(move |style| style.bg(Token::DangerBg.color(m)))
                        .child(icon("x", 11., Token::FgMuted.color(m)))
                        .on_click(cx.listener(move |p, _, _, cx| {
                            p.state_mut().remove_skill_from_agent(&agent, &name);
                            cx.notify();
                        }))
                        .test_support(),
                ),
        );
    }
    let mut body = div()
        .id(format!("agent-detail-{id}"))
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(12.))
        .p(px(12.))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .child(chips);
    let available = state.available_skills(id);
    if !available.is_empty() {
        let mut items = row(4.).flex_wrap();
        for skill in &available {
            let (agent, name) = (id.to_owned(), skill.to_string());
            items = items.child(
                row(4.)
                    .id(format!("add-chip-{id}-{skill}"))
                    .max_w(relative(1.))
                    .px(px(8.))
                    .py(px(2.))
                    .cursor_pointer()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .text_size(px(11.))
                    .bg(Token::Well.color(m))
                    .text_color(Token::FgMuted.color(m))
                    .line_height(px(14.))
                    .hover(move |s| s.bg(Token::CardHover.color(m)))
                    .child(icon("plus", 10., Token::Accent.color(m)))
                    .child(div().min_w(px(0.)).truncate().child(name.clone()))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        p.state_mut().add_skill_to_agent(&agent, &name);
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let agent = id.to_owned();
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .pt(px(8.))
                .border_t_1()
                .border_color(Token::Well.color(m))
                .child(
                    row(8.)
                        .line_height(px(14.))
                        .justify_between()
                        .child(
                            muted(m)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t(l, "projects.addFromHub")),
                        )
                        .child(
                            div()
                                .id(format!("add-all-btn-{id}"))
                                .text_size(px(11.))
                                .text_color(Token::AccentFg.color(m))
                                .cursor_pointer()
                                .child(t(l, "projects.addAllAvailable"))
                                .on_click(cx.listener(move |p, _, _, cx| {
                                    let names = p
                                        .state()
                                        .available_skills(&agent)
                                        .into_iter()
                                        .map(str::to_owned)
                                        .collect::<Vec<_>>();
                                    p.state_mut().add_all_skills_to_agent(&agent, &names);
                                    cx.notify();
                                }))
                                .test_support(),
                        ),
                )
                .child(items),
        );
    }
    body.test_support().into_any_element()
}
