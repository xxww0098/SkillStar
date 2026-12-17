//! my_skills 的 detail track（从 view.rs 拆出）。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::detail_drawer_actions::{pending_key, save_id};

use crate::chrome::detail::{self, Action};
use crate::pages::my_skills::detail_drawer_slot::drawer_header_badges;
use crate::pages::my_skills::filters::{SkillType, UpstreamChange};
use crate::pages::my_skills::view::MySkillsPage;
use crate::save_status::SavePhase;
use crate::theme::Token;

mod recovery;

pub fn detail_track(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let root = detail::track().id("my-skills-detail-track");
    let found = page.state.selected_skill.as_deref().and_then(|name| {
        page.state
            .skills
            .iter()
            .find(|skill| skill.name == name)
            .cloned()
    });
    let Some(mut skill) = found else {
        return root
            .child(div().id("my-skills-detail-empty").test_support())
            .test_support();
    };
    if skill.called.is_none() {
        skill.called = page.drawer_extras.called.clone();
    }
    let badges = drawer_header_badges(page.locale, &skill);
    let mode = page.mode;
    let close_name = skill.name.clone();
    let badge = |id: String, label: String, fg: Token, bg: Token| {
        div()
            .id(id)
            .px(px(6.))
            .py(px(1.))
            .rounded(px(4.))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg.color(mode))
            .bg(bg.color(mode))
            .child(label)
            .test_support()
    };
    let mut tags = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .child(if badges.local {
            badge(
                format!("drawer-local-badge-{}", skill.name),
                crate::i18n::t(page.locale, "detailPanel.localCreation").to_string(),
                Token::Ok,
                Token::OkBg,
            )
        } else {
            badge(
                format!("drawer-hub-badge-{}", skill.name),
                crate::i18n::t(page.locale, "detailPanel.hubSkill").to_string(),
                Token::FgMuted,
                Token::Well,
            )
        });
    if badges.update_available
        && super::updates::show_skill_update_action(&skill, Some(&page.state.settled_updates))
    {
        tags = tags.child(badge(
            format!("drawer-update-badge-{}", skill.name),
            crate::i18n::t(page.locale, "detailPanel.updateAvailable").to_string(),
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
    let header = detail::header(mode)
        .child(
            div()
                .id("skill-detail-title")
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .tooltip(crate::chrome::tip(skill.name.clone()))
                .child(skill.name.clone())
                .test_support(),
        )
        .child(tags)
        .child(div().flex_1())
        .child(
            detail::close(mode, "close-detail-drawer")
                .tooltip(crate::chrome::tip(crate::i18n::t(
                    page.locale,
                    "common.close",
                )))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.state.selected_skill.as_deref() == Some(close_name.as_str()) {
                        this.state.selected_skill = None;
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    let field = |key| {
        div()
            .text_size(px(11.))
            .line_height(px(14.))
            .text_color(Token::FgMuted.color(mode))
            .child(crate::i18n::t(page.locale, key).to_string())
    };
    let mut drawer = detail::body().line_height(px(14.));
    let raw = super::detail_facts::description_source(&skill);
    let description_source = raw
        .clone()
        .unwrap_or_else(|| crate::i18n::t(page.locale, "detailPanel.noDescription").to_owned());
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
    let mut description_header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(field("detailPanel.description"));
    let description_body = div().flex().flex_col().gap(px(4.));
    let description_text = div()
        .id(format!("drawer-description-{}", skill.name))
        .text_size(px(11.))
        .text_color(Token::Fg.color(mode))
        .child(description)
        .test_support();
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
            div()
                .id("drawer-translate")
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.0))
                .rounded(px(6.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .hover(move |s| s.bg(Token::CardHover.color(mode)))
                .tooltip(crate::chrome::tip(crate::i18n::t(
                    page.locale,
                    if page.drawer_show_translation {
                        "detailPanel.showOriginal"
                    } else {
                        "detailPanel.translate"
                    },
                )))
                .child(crate::icons::translation(
                    "drawer-translate-sweep",
                    translate_gate.pending,
                    Token::FgMuted.color(mode),
                    Token::Accent.color(mode),
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.run_drawer_translate_toggle(&translate_name, &translate_text, cx);
                }))
                .test_support(),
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
            div()
                .id("drawer-translate-notice")
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(mode))
                .child(line)
                .test_support(),
        );
    }
    if page.drawer_show_translation
        && page.drawer_translate.transport_failed.as_deref() == Some(description_source.trim())
    {
        let retry_text = description_source.clone();
        drawer = drawer.child(
            div()
                .id("drawer-translate-retry")
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::Border.color(mode))
                .text_size(px(11.0))
                .child(crate::i18n::t(page.locale, "common.retry").to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.run_drawer_translate_retry(&retry_text, cx);
                }))
                .test_support(),
        );
    }
    let source_lines = crate::pages::my_skills::detail_facts::source_values(
        &skill.git_url,
        skill.source.as_deref(),
        &skill.name,
    );
    let author = super::detail_facts::shown_author(skill.author.as_deref(), &source_lines);
    let updated = super::detail_facts::format_updated(&skill.last_updated);
    if !source_lines.is_empty() || author.is_some() || updated.is_some() {
        let mut facts = div()
            .id(format!("drawer-facts-{}", skill.name))
            .flex()
            .flex_col()
            .gap(px(12.0));
        if !source_lines.is_empty() {
            let mut sources = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(field("detailPanel.source"));
            for (index, line) in source_lines.iter().enumerate() {
                let url = line.value.clone();
                sources = sources.child(
                    div()
                        .id(format!("skill-detail-source-{index}"))
                        .text_size(px(11.0))
                        .text_color(Token::Fg.color(mode))
                        .when(line.kind == super::detail_facts::SourceKind::Link, |el| {
                            el.text_color(Token::Accent.color(mode))
                                .cursor_pointer()
                                .underline()
                                .tooltip(crate::chrome::tip(line.value.clone()))
                                .on_click(move |_, _, cx| cx.open_url(&url))
                        })
                        .child(crate::pages::my_skills::detail_facts::wrap_long_token(
                            &line.value,
                        ))
                        .test_support(),
                );
            }
            facts = facts.child(sources);
        }
        let row = |key| {
            div()
                .flex()
                .justify_between()
                .gap(px(12.))
                .child(field(key))
        };
        if let Some(author) = author {
            facts = facts.child(
                row("detailPanel.author").child(
                    div()
                        .id(format!("drawer-author-{}", skill.name))
                        .text_size(px(11.0))
                        .text_color(Token::Fg.color(mode))
                        .child(crate::pages::my_skills::detail_drawer_slot::at_handle(
                            &author,
                        ))
                        .text_right()
                        .test_support(),
                ),
            );
        }
        if let Some(updated) = updated {
            facts = facts.child(
                row("detailPanel.lastUpdated").child(
                    div()
                        .id(format!("drawer-updated-{}", skill.name))
                        .text_size(px(11.0))
                        .text_color(Token::Fg.color(mode))
                        .child(updated)
                        .text_right()
                        .test_support(),
                ),
            );
        }
        drawer = drawer.child(facts.test_support());
    }
    let baseline_missing = matches!(
        &skill.upstream_change,
        Some(UpstreamChange::LocalChanges {
            baseline_missing: Some(true)
        })
    );
    if let Some(note) =
        crate::pages::my_skills::detail_facts::upstream_note_of(&skill, baseline_missing)
    {
        let copy =
            crate::pages::my_skills::detail_drawer_slot::upstream_block_copy(page.locale, &note);
        drawer = drawer.child(
            div()
                .id("drawer-upstream-block")
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(copy.title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(Token::FgMuted.color(mode))
                        .child(copy.body),
                )
                .test_support(),
        );
    }
    drawer = recovery::extras(drawer, page, cx);
    let agent_state = crate::pages::my_skills::detail_drawer_slot::agent_section_state(
        &skill,
        &page.state.profiles,
        &page.links.pending,
    );
    let mut section = div()
        .id(format!("drawer-agents-{}", skill.name))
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
        section = section.child(div().p(px(8.)).child(field("selectionBar.noAgents")));
    } else {
        let all_name = skill.name.clone();
        let mixed = !agent_state.all_on
            && agent_state
                .targetable
                .iter()
                .any(|agent| super::detail_drawer_slot::drawer_agent_linked(&skill, agent));
        section = section.child(
            div()
                .id(format!("drawer-agent-all-{}", skill.name))
                .flex()
                .items_center()
                .justify_between()
                .h(px(35.))
                .flex_shrink_0()
                .px(px(8.))
                .border_b_1()
                .border_color(Token::Border.color(mode))
                .cursor_pointer()
                .when(agent_state.busy_master, |el| {
                    el.opacity(0.6).cursor_default()
                })
                .child(crate::i18n::t(page.locale, "detailPanel.allAgents").to_string())
                .child(
                    crate::slide_switch::track(
                        format!("drawer-toggle-all-{}", skill.name).into(),
                        agent_state.all_on,
                        mixed,
                        mode,
                    )
                    .test_support(),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.run_master_agent_toggle(&all_name, cx);
                }))
                .test_support(),
        );
        for agent in &agent_state.targetable {
            let linked =
                crate::pages::my_skills::detail_drawer_slot::drawer_agent_linked(&skill, agent);
            let toggle_name = skill.name.clone();
            let toggle_agent_id = agent.id.clone();
            let toggle_agent = agent.display_name.clone();
            let pending = page
                .links
                .pending
                .contains(&pending_key(&skill.name, &agent.id));
            let save = save_id(&skill.name, &agent.id);
            section = section.child(
                div()
                    .id(format!("drawer-agent-row-{}-{}", skill.name, agent.id))
                    .flex()
                    .items_center()
                    .h(px(34.))
                    .flex_shrink_0()
                    .gap(px(6.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .hover(move |s| s.bg(Token::CardHover.color(mode)))
                    .child(crate::chrome::agent_rail::badge(
                        &agent.id,
                        &agent.display_name,
                        Some(linked),
                        mode,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .child(agent.display_name.clone()),
                    )
                    .child(
                        crate::slide_switch::track(
                            format!("drawer-toggle-{}-{}", skill.name, agent.id).into(),
                            linked,
                            false,
                            mode,
                        )
                        .when(pending, |el| el.opacity(0.6).cursor_default())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.run_toggle_agent_link(
                                &toggle_name,
                                &toggle_agent_id,
                                &toggle_agent,
                                !linked,
                                cx,
                            );
                        }))
                        .test_support(),
                    )
                    .test_support(),
            );
            if let Some(mark) = page.links.marks.save_mark(&save) {
                let (text, color) = match mark.phase {
                    SavePhase::Saving => {
                        (crate::i18n::t(page.locale, "wait.saving"), Token::FgMuted)
                    }
                    SavePhase::Saved => (crate::i18n::t(page.locale, "wait.saved"), Token::FgMuted),
                    SavePhase::Failed => (
                        mark.reason
                            .as_deref()
                            .unwrap_or_else(|| crate::i18n::t(page.locale, "wait.couldntSave")),
                        Token::DangerFg,
                    ),
                };
                let mut line = div()
                    .id(format!("save-{save}"))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .text_color(color.color(mode))
                    .child(div().flex_1().min_w(px(0.)).child(text.to_owned()));
                if let Some(enable) = page.links.retry_targets.get(&save).copied() {
                    let name = skill.name.clone();
                    let agent = agent.clone();
                    line = line.child(
                        div()
                            .id(format!("save-retry-{save}"))
                            .text_color(Token::Accent.color(mode))
                            .cursor_pointer()
                            .child(crate::i18n::t(page.locale, "common.retry").to_owned())
                            .on_click(cx.listener(move |page, _, _, cx| {
                                page.run_toggle_agent_link(
                                    &name,
                                    &agent.id,
                                    &agent.display_name,
                                    enable,
                                    cx,
                                )
                            }))
                            .test_support(),
                    );
                }
                section = section.child(line.test_support());
            }
        }
    }
    drawer = drawer.child(
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(field("detailPanel.agentDeployments"))
            .child(section.test_support()),
    );
    let actions = crate::pages::my_skills::detail_drawer_slot::drawer_actions_state(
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
    let mut footer = detail::footer(mode)
        .id(format!("drawer-actions-{}", skill.name))
        .child(
            detail::action(
                mode,
                "drawer-view-skill-md".into(),
                "fileText",
                Action::Normal,
            )
            .child(crate::i18n::t(page.locale, "detailPanel.viewSkillMd").to_string())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.run_open_skill_reader(&view_name, cx);
            }))
            .test_support(),
        );
    if actions.show_update {
        let (button, color) =
            detail::action_frame(mode, "drawer-update-btn".into(), Action::Update);
        footer = footer.child(
            button
                .child(super::update_icon::face(
                    "drawer",
                    actions.updating,
                    color,
                    cx,
                ))
                .when(update_locked, |el| el.opacity(0.7).cursor_default())
                .child(
                    crate::i18n::t(
                        page.locale,
                        actions.update_label_key.unwrap_or("common.update"),
                    )
                    .to_string(),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !update_locked {
                        this.run_update_skills(vec![update_name.clone()], update_name.clone(), cx);
                    }
                }))
                .test_support(),
        );
    }
    if skill.skill_type == SkillType::Local {
        footer = footer.child(
            detail::action(
                mode,
                "drawer-publish-btn".into(),
                "gitBranch",
                Action::Normal,
            )
            .child(super::publish_strings::pt(page.locale, "publish.action"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.run_open_publish(&publish_name, cx);
            }))
            .test_support(),
        );
    }
    footer = footer
        .child(
            detail::action(
                mode,
                "drawer-open-folder-btn".into(),
                "folder",
                Action::Normal,
            )
            .child(crate::i18n::t(page.locale, "detailPanel.openFolder").to_string())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.run_open_skill_folder(&folder_name, cx);
            }))
            .test_support(),
        )
        .child(
            detail::action(
                mode,
                "drawer-uninstall-btn".into(),
                "trash",
                Action::Uninstall,
            )
            .when(removing, |el| el.opacity(0.6).cursor_default())
            .child(
                crate::i18n::t(
                    page.locale,
                    if removing {
                        "common.uninstalling"
                    } else {
                        "common.uninstall"
                    },
                )
                .to_string(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.state.busy.is_some() || this.links.busy(&uninstall_name) {
                    return;
                }
                let name = uninstall_name.clone();
                crate::dialog::Confirm::uninstall(
                    this.locale,
                    crate::dialog::uninstall_title_named(this.locale, &name),
                )
                .open(this.locale, this.mode, window, cx, move |page, cx| {
                    page.run_uninstall_skill(&name, cx)
                });
            }))
            .test_support(),
        );
    root.child(
        detail::sheet(mode)
            .id(format!("skill-detail-{}", skill.name))
            .child(header)
            .child(
                detail::scroll("skill-detail-scroll")
                    .child(drawer)
                    .test_support(),
            )
            .child(footer.test_support())
            .test_support(),
    )
    .test_support()
}
