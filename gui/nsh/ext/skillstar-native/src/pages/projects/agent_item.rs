//! 项目智能体开关、部署方式和技能分配。
use nsh_core::prelude::*;

use super::view::PageCx;
use crate::{
    chrome,
    i18n::{Locale, t, tf},
    icons,
    pages::projects::{model::AgentProfileRecord, state::ProjectsState},
    slide_switch,
    theme::{ThemeMode, Token},
};

pub(super) fn agent_item(
    state: &ProjectsState,
    profile: &AgentProfileRecord,
    locale: Locale,
    theme: ThemeMode,
    compact: bool,
    cx: &PageCx,
) -> AnyElement {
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
    let glyph = chrome::agent_rail::sized_badge(id, &profile.display_name, Some(enabled), theme, 20.0);
    let name = profile.display_name.clone();
    let mut badge = view().flex().child(glyph);
    if !enabled {
        badge = badge.opacity(0.6);
    }
    let title = view()
        .test_id(&format!("project-agent-name-{id}"))
        .label(name.clone())
        .tooltip(chrome::tip(name.clone()))
        .min_w(px(0.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if enabled { Token::Fg } else { Token::FgMuted }.color(theme));
    let mut bar = view()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .items_center()
        .gap(px(8.0))
        .child(icons::icon(
            if expanded { "chevronDown" } else { "chevronRight" },
            14.0,
            Token::FgMuted.color(theme),
        ))
        .child(badge)
        .child(title.child(text(name.clone()).truncate()));
    if enabled {
        bar = bar.child(
            view()
                .flex_shrink_0()
                .px(px(if compact { 4.0 } else { 8.0 }))
                .py(px(1.0))
                .rounded(px(12.0))
                .bg(Token::InfoBg.color(theme))
                .text_color(Token::AccentFg.color(theme))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .font_weight(FontWeight::BOLD)
                .child(text(tf(
                    locale,
                    "projects.skillsCount",
                    &[("count", &state.assigned_count(id).to_string())],
                ))),
        );
    }
    let mut header = row(0.0)
        .test_id(&format!("agent-top-{id}"))
        .label(name.clone())
        .w_full()
        .px(px(12.0))
        .py(px(8.0))
        .cursor_pointer()
        .hover(move |style| style.bg(Token::CardHover.color(theme)))
        .child(bar)
        .child(
            view()
                .flex_shrink_0()
                .max_w(relative(0.28))
                .min_w(px(0.0))
                .child(
                    view()
                        .test_id(&format!("project-agent-path-{id}"))
                        .label(rel.clone())
                        .tooltip(chrome::tip(rel.clone()))
                        .max_w(px(200.0))
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(theme))
                        .child(text(rel.clone()).truncate()),
                ),
        );
    if enabled {
        let path = rel.clone();
        header = header.child(
            row(4.0)
                .test_id(&format!("mode-toggle-{id}"))
                .ml(px(12.0))
                .line_height(px(14.0))
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(border.color(theme))
                .bg(bg.color(theme))
                .text_color(fg.color(theme))
                .text_size(px(11.0))
                .child(icons::icon(
                    if copy { "copy" } else { "link" },
                    12.0,
                    fg.color(theme),
                ))
                .child(text(t(
                    locale,
                    if copy {
                        "projects.deployCopy"
                    } else {
                        "projects.deploySymlink"
                    },
                )
                .to_string()))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    // 嵌套的可按元素不冒泡：只切部署方式，不折叠这一行。
                    page.state_mut().toggle_deploy_mode(&path);
                    cx.notify();
                })),
        );
    }
    header = header.child(
        slide_switch::track(&format!("switch-{id}"), enabled, false, theme)
            .ml(px(12.0))
            .label(name.clone())
            .on_press(cx.listener({
                let agent = id.clone();
                move |page, cx, _event: &PressEvent| {
                    page.state_mut().toggle_agent(&agent);
                    cx.notify();
                }
            })),
    );
    let header = header.on_press(cx.listener({
        let agent = id.clone();
        move |page, cx, _event: &PressEvent| {
            page.state_mut().toggle_agent_expanded(&agent);
            cx.notify();
        }
    }));
    let mut item = view()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .rounded(px(10.0))
        .overflow_hidden()
        .border_1()
        .border_color(
            if expanded {
                Token::Accent
            } else {
                Token::Border
            }
            .color(theme),
        )
        .bg(Token::Card.color(theme))
        .child(header);
    if enabled && expanded {
        item = item.child(assignments(state, id, locale, theme, cx));
    }
    item.into_element()
}

/// 展开的分配区：已分配的技能（可单个移除），下面是库里还能加的。
fn assignments(
    state: &ProjectsState,
    id: &str,
    locale: Locale,
    theme: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let assigned = state.assigned_skills(id);
    let mut chips = row(4.0).flex_wrap();
    if assigned.is_empty() {
        chips = chips.child(
            muted(theme)
                .italic()
                .child(text(t(locale, "projects.noSkillsAssigned").to_string())),
        );
    }
    for skill in assigned {
        let (agent, name) = (id.to_owned(), skill.clone());
        chips = chips.child(
            row(4.0)
                .max_w(relative(1.0))
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .bg(Token::Well.color(theme))
                .line_height(px(14.0))
                .text_color(Token::Fg.color(theme))
                .text_size(px(11.0))
                .child(
                    view()
                        .min_w(px(0.0))
                        .child(text(skill.clone()).truncate()),
                )
                .child(
                    row(0.0)
                        .test_id(&format!("rem-btn-{id}-{skill}"))
                        .cursor_pointer()
                        .p(px(1.0))
                        .rounded(px(4.0))
                        .hover(move |style| style.bg(Token::DangerBg.color(theme)))
                        .child(icons::icon("x", 11.0, Token::FgMuted.color(theme)))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.state_mut().remove_skill_from_agent(&agent, &name);
                            cx.notify();
                        })),
                ),
        );
    }
    let mut body = view()
        .test_id(&format!("agent-detail-{id}"))
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(12.0))
        .p(px(12.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(theme))
        .bg(Token::Well.color(theme))
        .child(chips);
    let available = state.available_skills(id);
    if !available.is_empty() {
        let mut items = row(4.0).flex_wrap();
        for skill in &available {
            let (agent, name) = (id.to_owned(), skill.to_string());
            items = items.child(
                row(4.0)
                    .test_id(&format!("add-chip-{id}-{skill}"))
                    .max_w(relative(1.0))
                    .px(px(8.0))
                    .py(px(2.0))
                    .cursor_pointer()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(Token::Border.color(theme))
                    .text_size(px(11.0))
                    .bg(Token::Well.color(theme))
                    .text_color(Token::FgMuted.color(theme))
                    .line_height(px(14.0))
                    .hover(move |style| style.bg(Token::CardHover.color(theme)))
                    .child(icons::icon("plus", 10.0, Token::Accent.color(theme)))
                    .child(view().min_w(px(0.0)).child(text(name.clone()).truncate()))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.state_mut().add_skill_to_agent(&agent, &name);
                        cx.notify();
                    })),
            );
        }
        let agent = id.to_owned();
        body = body.child(
            view()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .pt(px(8.0))
                .border_t_1()
                .border_color(Token::Well.color(theme))
                .child(
                    row(8.0)
                        .line_height(px(14.0))
                        .justify_between()
                        .child(
                            muted(theme)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text(t(locale, "projects.addFromHub").to_string())),
                        )
                        .child(
                            view()
                                .test_id(&format!("add-all-btn-{id}"))
                                .text_size(px(11.0))
                                .text_color(Token::AccentFg.color(theme))
                                .cursor_pointer()
                                .child(text(t(locale, "projects.addAllAvailable").to_string()))
                                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                    let names = page
                                        .state()
                                        .available_skills(&agent)
                                        .into_iter()
                                        .map(str::to_owned)
                                        .collect::<Vec<_>>();
                                    page.state_mut().add_all_skills_to_agent(&agent, &names);
                                    cx.notify();
                                })),
                        ),
                )
                .child(items),
        );
    }
    body.into_element()
}

fn row(gap: f32) -> View {
    view().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn muted(mode: ThemeMode) -> View {
    view()
        .text_size(px(11.0))
        .text_color(Token::FgMuted.color(mode))
}
