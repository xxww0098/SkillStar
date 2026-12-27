//! my_skills 的 detail track（Kit 的 `detail_track_view.rs`）。

use nsh_core::prelude::*;

use super::detail_drawer_actions::{pending_key, save_id};
use super::{MySkillsPage, view::PageCx};
use crate::{
    chrome,
    i18n::t,
    pages::my_skills::{
        detail_drawer_slot::{
            at_handle, drawer_actions_state, drawer_agent_linked, drawer_header_badges,
            upstream_block_copy,
        },
        filters::{SkillType, UpstreamChange},
        publish_strings,
        updates::show_skill_update_action,
    },
    slide_switch,
    theme::Token,
};

mod recovery;

/// 选中技能时工作区右侧的详情列：头（徽章 / 关闭）、正文（描述、事实、上游块、
/// 恢复卡、agent 开关）与操作脚（查看 / 更新 / 发布 / 打开目录 / 卸载）。
pub(super) fn detail_track(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let root = chrome::detail::track().test_id("my-skills-detail-track");
    let found = page.state.selected_skill.as_deref().and_then(|name| {
        page.state
            .skills
            .iter()
            .find(|skill| skill.name == name)
            .cloned()
    });
    let Some(mut skill) = found else {
        return root
            .child(view().test_id("my-skills-detail-empty"))
            .into_element();
    };
    if skill.called.is_none() {
        skill.called = page.drawer_extras.called.clone();
    }
    let badges = drawer_header_badges(page.locale, &skill);
    let close_name = skill.name.clone();
    let badge = |id: String, label: String, fg: Token, bg: Token| {
        view()
            .test_id(&id)
            .px(px(6.))
            .py(px(1.))
            .rounded(px(4.))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg.color(mode))
            .bg(bg.color(mode))
            .child(text(label))
    };
    let mut tags = view()
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .child(if badges.local {
            badge(
                format!("drawer-local-badge-{}", skill.name),
                t(page.locale, "detailPanel.localCreation").to_string(),
                Token::Ok,
                Token::OkBg,
            )
        } else {
            badge(
                format!("drawer-hub-badge-{}", skill.name),
                t(page.locale, "detailPanel.hubSkill").to_string(),
                Token::FgMuted,
                Token::Well,
            )
        });
    if badges.update_available
        && show_skill_update_action(&skill, Some(&page.state.settled_updates))
    {
        tags = tags.child(badge(
            format!("drawer-update-badge-{}", skill.name),
            t(page.locale, "detailPanel.updateAvailable").to_string(),
            Token::OnWarn,
            Token::Warn,
        ));
    }
    if let Some(called) = badges.called {
        tags = tags.child(badge(
            format!("drawer-called-badge-{}", skill.name),
            called,
            Token::Bg,
            Token::Info,
        ));
    }
    let header = chrome::detail::header(mode)
        .child(
            view()
                .test_id("skill-detail-title")
                .min_w(px(0.))
                .tooltip(chrome::tip(skill.name.clone()))
                .child(text(skill.name.clone()).truncate().text_size(px(13.))),
        )
        .child(tags)
        .child(view().flex_1())
        .child(
            chrome::detail::close(mode, "close-detail-drawer")
                .tooltip(chrome::tip(t(page.locale, "common.close")))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    if page.state.selected_skill.as_deref() == Some(close_name.as_str()) {
                        page.state.selected_skill = None;
                        page.inspect_drawer(cx);
                    }
                    cx.notify();
                })),
        );
    let field = |key| {
        view()
            .text_size(px(11.))
            .line_height(px(14.))
            .text_color(Token::FgMuted.color(mode))
            .child(text(t(page.locale, key)))
    };
    let mut drawer = chrome::detail::body().line_height(px(14.));
    let raw = super::detail_facts::description_source(&skill);
    let description_source = raw
        .clone()
        .unwrap_or_else(|| t(page.locale, "detailPanel.noDescription").to_owned());
    let description_lookup = skill
        .localized_description
        .clone()
        .or_else(|| page.drawer_lookup.get(description_source.trim()).cloned());
    let description = if page.drawer_show_translation {
        description_lookup
            .clone()
            .unwrap_or_else(|| description_source.clone())
    } else {
        description_source.clone()
    };
    let translate_name = skill.name.clone();
    let translate_text = description_source.clone();
    let mut description_header = view()
        .flex()
        .items_center()
        .justify_between()
        .child(field("detailPanel.description"));
    let description_body = view().flex().flex_col().gap(px(4.));
    let description_text = view()
        .test_id(&format!("drawer-description-{}", skill.name))
        .text_size(px(11.))
        .text_color(Token::Fg.color(mode))
        .child(text(description));
    let needs_translation = raw.is_some()
        && page.residual_actions.as_ref().map_or_else(
            || description_source.chars().any(|c| c.is_ascii_alphabetic()),
            |actions| actions.needs_translation(&description_source),
        );
    let blocked = page
        .residual_actions
        .as_ref()
        .is_some_and(|actions| actions.descriptions_blocked());
    let translate_gate = page.drawer_translate.button_gate(
        &description_source,
        page.drawer_show_translation,
        needs_translation,
        blocked,
        description_lookup.as_deref(),
    );
    if translate_gate.visible {
        description_header = description_header.child(
            view()
                .test_id("drawer-translate")
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.0))
                .rounded(px(6.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .hover(move |s| s.bg(Token::CardHover.color(mode)))
                .tooltip(chrome::tip(t(
                    page.locale,
                    if page.drawer_show_translation {
                        "detailPanel.showOriginal"
                    } else {
                        "detailPanel.translate"
                    },
                )))
                .child({
                    // 在等时图标压暗、带一道每秒扫一次的光带（`icons::translation`，和阅读器、
                    // 市场详情同一枚 14 pt 的）。扫光的框自己不带测试锚点：在等时包一层挂上。
                    let icon = crate::icons::translation(
                        &page.translation_sweep,
                        translate_gate.pending,
                        Token::FgMuted.color(mode),
                        Token::Accent.color(mode),
                    );
                    if translate_gate.pending {
                        view().test_id("drawer-translate-sweep").child(icon).into_element()
                    } else {
                        icon
                    }
                })
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_drawer_translate_toggle(&translate_name, &translate_text, cx);
                })),
        );
    }
    drawer = drawer.child(
        description_body
            .child(description_header)
            .child(description_text),
    );
    if page.drawer_show_translation
        && let Some(line) = page.drawer_translate.failure_line(
            Some(&description_source),
            blocked,
            needs_translation,
            description_lookup.as_deref(),
            page.locale,
        )
    {
        drawer = drawer.child(
            view()
                .test_id("drawer-translate-notice")
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text(line)),
        );
    }
    if page.drawer_show_translation
        && page.drawer_translate.transport_failed.as_deref() == Some(description_source.trim())
    {
        let retry_text = description_source.clone();
        drawer = drawer.child(
            view()
                .test_id("drawer-translate-retry")
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::Border.color(mode))
                .text_size(px(11.))
                .cursor_pointer()
                .child(text(t(page.locale, "common.retry")))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_drawer_translate_retry(&retry_text, cx);
                })),
        );
    }
    let source_lines = super::detail_facts::source_values(
        &skill.git_url,
        skill.source.as_deref(),
        &skill.name,
    );
    let author = super::detail_facts::shown_author(skill.author.as_deref(), &source_lines);
    let updated = super::detail_facts::format_updated(&skill.last_updated);
    if !source_lines.is_empty() || author.is_some() || updated.is_some() {
        let mut facts = view()
            .test_id(&format!("drawer-facts-{}", skill.name))
            .flex()
            .flex_col()
            .gap(px(12.0));
        if !source_lines.is_empty() {
            let mut sources = view()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(field("detailPanel.source"));
            for (index, line) in source_lines.iter().enumerate() {
                let mut row = view()
                    .test_id(&format!("skill-detail-source-{index}"))
                    .text_size(px(11.0))
                    .text_color(Token::Fg.color(mode))
                    .child(text(super::detail_facts::wrap_long_token(
                        &line.value,
                    )));
                if line.kind == super::detail_facts::SourceKind::Link {
                    let url = line.value.clone();
                    row = row
                        .text_color(Token::Accent.color(mode))
                        .cursor_pointer()
                        .underline()
                        .tooltip(chrome::tip(line.value.clone()))
                        .on_press(move |_event: &PressEvent| {
                            // Kit 不查这条回执：`Answer` 是 Future，显式丢掉即不等待打开结果。
                            std::mem::drop(open_url(&url));
                        });
                }
                sources = sources.child(row);
            }
            facts = facts.child(sources);
        }
        let row = |key| {
            view()
                .flex()
                .justify_between()
                .gap(px(12.))
                .child(field(key))
        };
        if let Some(author) = author {
            facts = facts.child(row("detailPanel.author").child(
                view()
                    .test_id(&format!("drawer-author-{}", skill.name))
                    .text_size(px(11.0))
                    .text_color(Token::Fg.color(mode))
                    .text_right()
                    .child(text(at_handle(&author))),
            ));
        }
        if let Some(updated) = updated {
            facts = facts.child(row("detailPanel.lastUpdated").child(
                view()
                    .test_id(&format!("drawer-updated-{}", skill.name))
                    .text_size(px(11.0))
                    .text_color(Token::Fg.color(mode))
                    .text_right()
                    .child(text(updated)),
            ));
        }
        drawer = drawer.child(facts);
    }
    let baseline_missing = matches!(
        &skill.upstream_change,
        Some(UpstreamChange::LocalChanges {
            baseline_missing: Some(true)
        })
    );
    if let Some(note) = super::detail_facts::upstream_note_of(&skill, baseline_missing) {
        let copy = upstream_block_copy(page.locale, &note);
        drawer = drawer.child(
            view()
                .test_id("drawer-upstream-block")
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .child(
                    view()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(copy.title)),
                )
                .child(
                    view()
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(copy.body)),
                ),
        );
    }
    drawer = recovery::extras(drawer, page, cx);
    let agent_state = super::detail_drawer_slot::agent_section_state(
        &skill,
        &page.state.profiles,
        &page.links.pending,
    );
    let mut section = view()
        .test_id(&format!("drawer-agents-{}", skill.name))
        .flex()
        .flex_col()
        .p(px(8.))
        .gap(px(6.))
        .rounded(px(8.))
        .bg(Token::Well.color(mode))
        .border_1()
        .border_color(Token::Border.color(mode))
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(11.));
    if agent_state.targetable.is_empty() {
        section = section.child(view().p(px(8.)).child(field("selectionBar.noAgents")));
    } else {
        let all_name = skill.name.clone();
        let mixed = !agent_state.all_on
            && agent_state
                .targetable
                .iter()
                .any(|agent| drawer_agent_linked(&skill, agent));
        let mut master = view()
            .test_id(&format!("drawer-agent-all-{}", skill.name))
            .flex()
            .items_center()
            .justify_between()
            .h(px(35.))
            .flex_shrink_0()
            .px(px(8.))
            .border_b_1()
            .border_color(Token::Border.color(mode))
            .cursor_pointer()
            .child(text(t(page.locale, "detailPanel.allAgents")))
            .child(slide_switch::track(
                &format!("drawer-toggle-all-{}", skill.name),
                agent_state.all_on,
                mixed,
                mode,
            ));
        if agent_state.busy_master {
            master = master.opacity(0.6).cursor(Cursor::Default);
        } else {
            master = master.hover(move |s| s.bg(Token::CardHover.color(mode)));
        }
        section = section.child(master.on_press(cx.listener(
            move |page, cx, _event: &PressEvent| {
                page.run_master_agent_toggle(&all_name, cx);
            },
        )));
        for agent in &agent_state.targetable {
            let linked = drawer_agent_linked(&skill, agent);
            let toggle_name = skill.name.clone();
            let toggle_agent_id = agent.id.clone();
            let toggle_agent = agent.display_name.clone();
            let pending = page
                .links
                .pending
                .contains(&pending_key(&skill.name, &agent.id));
            let save = save_id(&skill.name, &agent.id);
            let mut toggle = slide_switch::track(
                &format!("drawer-toggle-{}-{}", skill.name, agent.id),
                linked,
                false,
                mode,
            );
            if pending {
                toggle = toggle.opacity(0.6).cursor(Cursor::Default);
            }
            section = section.child(
                view()
                    .test_id(&format!("drawer-agent-row-{}-{}", skill.name, agent.id))
                    .flex()
                    .items_center()
                    .h(px(34.))
                    .flex_shrink_0()
                    .gap(px(6.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .hover(move |s| s.bg(Token::CardHover.color(mode)))
                    .child(chrome::agent_rail::badge(
                        &agent.id,
                        &agent.display_name,
                        Some(linked),
                        mode,
                    ))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(agent.display_name.clone()).truncate()),
                    )
                    .child(toggle.on_press(cx.listener(
                        move |page, cx, _event: &PressEvent| {
                            page.run_toggle_agent_link(
                                &toggle_name,
                                &toggle_agent_id,
                                &toggle_agent,
                                !linked,
                                cx,
                            );
                        },
                    ))),
            );
            if let Some(mark) = page.links.marks.save_mark(&save) {
                let (text_value, color) = match mark.phase {
                    crate::save_status::SavePhase::Saving => {
                        (t(page.locale, "wait.saving").to_string(), Token::FgMuted)
                    }
                    crate::save_status::SavePhase::Saved => {
                        (t(page.locale, "wait.saved").to_string(), Token::FgMuted)
                    }
                    crate::save_status::SavePhase::Failed => (
                        mark.reason
                            .clone()
                            .unwrap_or_else(|| t(page.locale, "wait.couldntSave").to_string()),
                        Token::DangerFg,
                    ),
                };
                let mut line = view()
                    .test_id(&format!("save-{save}"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .text_color(color.color(mode))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(text_value)),
                    );
                if let Some(enable) = page.links.retry_targets.get(&save).copied() {
                    let name = skill.name.clone();
                    let agent = agent.clone();
                    line = line.child(
                        view()
                            .test_id(&format!("save-retry-{save}"))
                            .text_color(Token::Accent.color(mode))
                            .cursor_pointer()
                            .child(text(t(page.locale, "common.retry")))
                            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                page.run_toggle_agent_link(
                                    &name,
                                    &agent.id,
                                    &agent.display_name,
                                    enable,
                                    cx,
                                )
                            })),
                    );
                }
                section = section.child(line);
            }
        }
    }
    drawer = drawer.child(
        view()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(field("detailPanel.agentDeployments"))
            .child(section),
    );
    let actions = drawer_actions_state(
        Some(&skill),
        page.state.busy.as_deref(),
        &page.state.updating_batch,
        Some(&page.state.settled_updates),
    );
    let view_name = skill.name.clone();
    let publish_name = skill.name.clone();
    let folder_name = skill.name.clone();
    let removing = page.state.busy.as_deref() == Some(&format!("uninstall:{}", skill.name));
    let uninstall_name = skill.name.clone();
    let update_name = skill.name.clone();
    let update_locked = actions.update_locked;
    let mut footer = chrome::detail::footer(mode)
        .test_id(&format!("drawer-actions-{}", skill.name))
        .child(
            chrome::detail::action(mode, "drawer-view-skill-md", "fileText", chrome::detail::Action::Normal)
                .child(text(t(page.locale, "detailPanel.viewSkillMd")))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_open_skill_reader(&view_name, cx);
                })),
        );
    if actions.show_update {
        let (button, color) =
            chrome::detail::action_frame(mode, "drawer-update-btn", chrome::detail::Action::Update);
        let mut update = button
            .child(super::update_icon::face("drawer", actions.updating, color))
            .child(text(t(
                page.locale,
                actions.update_label_key.unwrap_or("common.update"),
            )));
        if update_locked {
            update = update.opacity(0.7).cursor(Cursor::Default);
        }
        footer = footer.child(update.on_press(cx.listener(
            move |page, cx, _event: &PressEvent| {
                if !update_locked {
                    page.run_update_skills(vec![update_name.clone()], update_name.clone(), cx);
                }
            },
        )));
    }
    if skill.skill_type == SkillType::Local {
        footer = footer.child(
            chrome::detail::action(mode, "drawer-publish-btn", "gitBranch", chrome::detail::Action::Normal)
                .child(text(publish_strings::pt(page.locale, "publish.action")))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.run_open_publish(&publish_name, cx);
                })),
        );
    }
    let open_folder = chrome::detail::action(
        mode,
        "drawer-open-folder-btn",
        "folder",
        chrome::detail::Action::Normal,
    )
    .child(text(t(page.locale, "detailPanel.openFolder")))
    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
        page.run_open_skill_folder(&folder_name, cx);
    }));
    let mut uninstall = chrome::detail::action(
        mode,
        "drawer-uninstall-btn",
        "trash",
        chrome::detail::Action::Uninstall,
    )
    .child(text(t(
        page.locale,
        if removing {
            "common.uninstalling"
        } else {
            "common.uninstall"
        },
    )));
    if removing {
        uninstall = uninstall.opacity(0.6).cursor(Cursor::Default);
    }
    footer = footer.child(open_folder).child(uninstall.on_press(
        cx.listener(move |page, cx, _event: &PressEvent| {
            if page.state.busy.is_some() || page.links.busy(&uninstall_name) {
                return;
            }
            let name = uninstall_name.clone();
            crate::dialog::Confirm::uninstall(
                page.locale,
                crate::dialog::uninstall_title_named(page.locale, &name),
            )
            .open(cx, move |page, cx| {
                page.run_uninstall_skill(&name, cx)
            });
        }),
    ));
    root.child(
        chrome::detail::sheet(mode)
            .test_id(&format!("skill-detail-{}", skill.name))
            .child(header)
            .child(
                crate::chrome::scroller()
                    .key(format!("skill-detail-scroll-{}", skill.name))
                    .test_id("skill-detail-scroll")
                    .min_h(px(0.))
                    .flex_1()
                    .child(drawer),
            )
            .child(footer),
    )
    .into_element()
}
