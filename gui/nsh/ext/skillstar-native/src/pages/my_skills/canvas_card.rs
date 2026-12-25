//! 技能卡本体与勾选框（`canvas.rs` 的看板行按职责拆出的卡片部分）。
//! 入参 [`super::canvas::RowCtx`] 是行闭包的 owned 快照；卡上的每个分区
//! （名字、来源、agent 槽、更新态）都只读它。

use nsh_core::prelude::*;

use super::canvas::RowCtx;
use crate::{
    i18n::t,
    layout::SKILL_CARD_H,
    pages::my_skills::{
        extras_strings::etf,
        filters::{AgentProfileRecord, SkillRecord, SkillType},
        skill_card_logic::{
            SkillSource, SkillStatusPill, card_rail_slots, description_text, skill_source,
            skill_status_pill, upstream_problem_label_key,
        },
    },
    theme::Token,
};

pub(super) fn skill_card(
    ctx: &RowCtx,
    skill: &SkillRecord,
    home: &str,
    targetable: &[AgentProfileRecord],
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let cx = &ctx.cx;
    let locale = ctx.locale;
    let is_selected = ctx.batch.contains(&skill.name);
    let selected_card =
        is_selected || ctx.selected_skill.as_deref() == Some(skill.name.as_str());
    let list_mode = ctx.list_mode;
    let called = skill
        .called
        .as_deref()
        .filter(|called| !called.is_empty() && *called != skill.name)
        .map(str::to_string);
    let mut name_row = view()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .min_w(px(0.0))
        .child(
            text(skill.name.clone())
                .test_id(&format!("skill-card-name-{}", skill.name))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .font_weight(FontWeight::SEMIBOLD)
                .number_of_lines(1),
        );
    if let Some(called) = &called {
        name_row = name_row.child(
            view()
                .test_id(&format!("skill-card-called-{}", skill.name))
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::InfoBorder.color(theme))
                .bg(Token::InfoBg.color(theme))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Info.color(theme))
                .child(text(etf(
                    locale,
                    "mySkills.fromCalled",
                    &[("called", called.as_str())],
                ))),
        );
    }
    let mut header = view()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .min_h(px(32.0))
        .w_full()
        .child(check_box(ctx, skill, is_selected, theme))
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w(px(0.0))
                .child(name_row)
                .child(skill_source_label(
                    ctx,
                    &skill.name,
                    skill_source(skill, home, locale),
                    theme,
                )),
        );
    if skill.skill_type == SkillType::Local {
        let publish = skill.name.clone();
        let local = skill.name.clone();
        header = header.child(
            view()
                .flex()
                .items_center()
                .gap(px(6.))
                .flex_shrink_0()
                .child(
                    view()
                        .test_id(&format!("skill-card-publish-{}", skill.name))
                        .size(px(22.))
                        .rounded_full()
                        .flex()
                        .justify_center()
                        .items_center()
                        .bg(Token::AccentSoft.color(theme))
                        .border_1()
                        .border_color(Token::Border.color(theme))
                        .hover(move |s| s.bg(Token::PanelHover.color(theme)))
                        .cursor_pointer()
                        .label(if locale == crate::i18n::Locale::En {
                            "Publish"
                        } else {
                            "发布版本"
                        })
                        .child(crate::icons::icon("gitBranch", 11., Token::Accent.color(theme)))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.run_open_publish(&publish, cx);
                        })),
                )
                .child(
                    view()
                        .test_id(&format!("skill-card-local-{}", skill.name))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(22.))
                        .px(px(7.))
                        .rounded_full()
                        .bg(Token::OkBg.color(theme))
                        .border_1()
                        .border_color(Token::OkBorder.color(theme))
                        .hover(move |s| s.bg(Token::OkHover.color(theme)))
                        .cursor_pointer()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Ok.color(theme))
                        .child(crate::icons::icon("hardDrive", 10., Token::Ok.color(theme)))
                        .child(text(t(locale, "mySkills.scopeLocal").to_string()))
                        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            page.run_open_skill_folder(&local, cx);
                        })),
                ),
        );
    }
    match skill_status_pill(
        skill,
        Some(&ctx.settled),
        ctx.busy.as_deref(),
        &ctx.updating_batch,
    ) {
        SkillStatusPill::UpstreamProblem { kind } => {
            header = header.child(
                view()
                    .test_id(&format!("skill-card-upstream-{}", skill.name))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(24.0))
                    .px(px(9.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(Token::DangerBorder.color(theme))
                    .bg(Token::DangerBg.color(theme))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::DangerFg.color(theme))
                    .child(crate::icons::icon("alertTriangle", 12.0, Token::DangerFg.color(theme)))
                    .child(text(t(locale, upstream_problem_label_key(kind)).to_string())),
            );
        }
        SkillStatusPill::Update {
            updating,
            label_key,
        } => {
            let id = if updating {
                format!("skill-card-update-spin-{}", skill.name)
            } else {
                format!("skill-card-update-{}", skill.name)
            };
            let locked = ctx.busy.is_some();
            let click_name = skill.name.clone();
            let mut indicator = view()
                .test_id(&id)
                .flex()
                .items_center()
                .gap(px(4.0))
                .h(px(24.0))
                .px(px(9.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(Token::WarnBorder.color(theme))
                .bg(Token::WarnBg.color(theme))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Warn.color(theme))
                .child(if updating {
                    crate::icons::spin(
                        format!("skill-card-rotation-{}", skill.name),
                        "loader",
                        12.,
                        Token::Warn.color(theme),
                    )
                } else {
                    crate::icons::icon("chevronsUp", 12.0, Token::Warn.color(theme))
                })
                .child(text(t(locale, label_key).to_string()));
            if locked && !updating {
                indicator = indicator.opacity(0.55);
            } else {
                indicator = indicator.cursor_pointer().on_press(cx.listener(
                    move |page, cx, _event: &PressEvent| {
                        if page.state.busy.is_none() {
                            page.run_update_skills(
                                vec![click_name.clone()],
                                click_name.clone(),
                                cx,
                            );
                        }
                    },
                ));
            }
            header = header.child(indicator);
        }
        SkillStatusPill::None => {}
    }
    let description = description_text(
        skill,
        ctx.choices.get(&skill.name).copied(),
        ctx.drawer_lookup.get(skill.description.trim()).map(String::as_str),
        locale,
    );
    let mut card = view()
        .test_id(&format!("skill-card-{}", skill.name))
        .flex()
        .flex_col()
        .justify_between()
        .hover(move |s| {
            s.bg(if selected_card {
                Token::CardActiveHover
            } else {
                Token::CardHover
            }
            .color(theme))
        })
        .rounded(px(16.0))
        .border_1()
        .cursor_pointer()
        .border_color(Token::Border.color(theme))
        .bg(if selected_card {
            Token::CardActive.color(theme)
        } else {
            Token::Card.color(theme)
        })
        .flex_shrink_0()
        .h(px(SKILL_CARD_H));
    if list_mode {
        card = card.w_full();
    } else {
        card = card.w(px(ctx.width));
    }
    let open_name = skill.name.clone();
    let card = card
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state.open_detail(&open_name);
            page.inspect_drawer(cx);
            page.drawer_show_translation = page
                .state
                .description_choices
                .get(&open_name)
                .copied()
                .unwrap_or_else(|| {
                    page.state
                        .skills
                        .iter()
                        .any(|skill| {
                            skill.name == open_name && skill.localized_description.is_some()
                        })
                });
            page.drawer_translate = Default::default();
            cx.notify();
        }))
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .px(px(14.0))
                .overflow_hidden()
                .pt(px(12.0))
                .pb(px(8.0))
                .child(header)
                .child(
                    view()
                        .test_id(&format!("skill-card-desc-{}", skill.name))
                        .relative()
                        .top(px(0.5))
                        .text_size(px(11.0))
                        .line_height(px(17.0))
                        .text_color(Token::FgMuted.color(theme))
                        .child(text(description).number_of_lines(2)),
                ),
        );
    let slots = card_rail_slots(skill, targetable, &ctx.pending, locale);
    if slots.is_empty() {
        return card.into_element();
    }
    let mut rail = crate::chrome::agent_rail::Rail::new(format!("skill-rail-{}", skill.name), theme);
    for slot in slots {
        let slot_skill = skill.name.clone();
        let slot_agent = slot.profile_id.clone();
        let slot_agent_name = slot.display_name.clone();
        let slot_enable = !slot.linked;
        let dim = if slot.pending || slot.linked { 1.0 } else { 0.48 };
        let slot_icon = crate::agent_icons::agent_icon_with_opacity(
            &slot.profile_id,
            theme.is_light(),
            16.0,
            !slot.linked,
            dim,
        );
        let mut slot_view = view()
            .test_id(&format!("skill-slot-{}-{}", skill.name, slot.profile_id))
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .border_1()
            .text_size(px(10.0))
            .label(slot.label.clone());
        slot_view = if slot.linked {
            slot_view
                .bg(Token::AccentSoft.color(theme))
                .border_color(Token::AccentSoftEdge.color(theme))
                .text_color(Token::Accent.color(theme))
                .cursor_pointer()
        } else {
            slot_view
                .border_color(Token::BorderSoft.color(theme).opacity(dim))
                .text_color(Token::FgMuted.color(theme))
                .cursor_pointer()
        };
        if slot.pending {
            slot_view = slot_view.opacity(0.6);
        }
        rail.push(
            slot_view
                .child(slot_icon)
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_toggle_agent_link(
                        &slot_skill,
                        &slot_agent,
                        &slot_agent_name,
                        slot_enable,
                        cx,
                    );
                })),
        );
    }
    card.child(
        view()
            .flex()
            .items_center()
            .h(px(38.0))
            .mx(px(14.0))
            .border_t_1()
            .border_color(Token::BorderSoft.color(theme))
            .child(rail),
    )
    .into_element()
}

/// 卡头的多选框：repo 头像，选中盖对勾，悬停出现空框（`skill-card-check-{name}`）。
fn check_box(
    ctx: &RowCtx,
    skill: &SkillRecord,
    is_selected: bool,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let cx = &ctx.cx;
    let toggle_name = skill.name.clone();
    let avatar_owner = crate::repo_avatar::github_owner_for_skill(&crate::repo_avatar::GithubOwnerInput {
        skill_type: Some(skill.skill_type.as_str()),
        source: skill.source.as_deref(),
        author: skill.author.as_deref(),
        git_url: Some(skill.git_url.as_str()),
    });
    let mut overlay = view()
        .test_id(&format!("skill-check-overlay-{}", skill.name))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.));
    overlay = if is_selected {
        overlay
            .bg(Token::Accent.color(theme))
            .child(crate::icons::icon("check", 16., Token::OnAccent.color(theme)))
    } else {
        overlay
            .bg(Token::Scrim.color(theme).opacity(0.5))
            .opacity(0.)
            .hover(|s| s.opacity(1.))
            .child(
                view()
                    .size(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(Token::Edge.color(theme))
                    .bg(Token::Card.color(theme)),
            )
    };
    let mut box_view = view()
        .test_id(&format!("skill-card-check-{}", skill.name))
        .relative()
        .size(px(32.0))
        .rounded(px(9.))
        .overflow_hidden()
        .flex_shrink_0()
        .cursor_pointer()
        .label(skill.name.clone())
        .child(overlay);
    if !is_selected {
        box_view = box_view.child(crate::repo_avatar::repo_avatar_element(
            avatar_owner.as_deref(),
            skill.skill_type == SkillType::Local,
            false,
            32.,
            9.,
            theme,
        ));
    }
    box_view
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.state.toggle_batch_member(&toggle_name);
            cx.notify();
        }))
        .into_element()
}

/// 卡头里的来源行：可点（开文件夹 / 打开仓库链接）的来源标签。
pub(super) fn skill_source_label(
    ctx: &RowCtx,
    name: &str,
    source: SkillSource,
    theme: crate::theme::ThemeMode,
) -> AnyElement {
    let row = view()
        .test_id(&format!("skill-card-source-{name}"))
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(theme))
        .child(
            view()
                .test_id(&format!("skill-card-subtitle-{name}"))
                .flex_1()
                .min_w(px(0.))
                .child(text(source.label().to_string()).truncate()),
        );
    let name = name.to_string();
    match source {
        SkillSource::Text { .. } => row.into_element(),
        SkillSource::Folder { .. } => {
            let cx = &ctx.cx;
            row.cursor_pointer()
                .child(crate::icons::icon("folder", 10., Token::FgMuted.color(theme)))
                .hover(move |s| s.text_color(Token::Accent.color(theme)))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_open_skill_folder(&name, cx);
                }))
                .into_element()
        }
        SkillSource::Url { url, .. } => {
            let cx = &ctx.cx;
            row.cursor_pointer()
                .hover(move |s| s.text_color(Token::Accent.color(theme)))
                .on_press(cx.listener(move |_page, _cx, _event: &PressEvent| {
                    // Kit 不查这条回执：`Answer` 是 Future，显式丢掉即不等待打开结果。
                    std::mem::drop(open_url(&url));
                }))
                .into_element()
        }
    }
}
