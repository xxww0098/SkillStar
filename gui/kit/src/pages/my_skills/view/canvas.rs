use super::*;
use crate::theme::Token;

impl MySkillsPage {
    fn skill_source_label(
        &self,
        name: &str,
        source: SkillSource,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = self.mode;
        let row = div()
            .id(format!("skill-card-source-{name}"))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(10.))
            .line_height(px(14.))
            .text_color(Token::FgMuted.color(mode))
            .when(matches!(source, SkillSource::Folder { .. }), |row| {
                row.child(crate::icons::icon(
                    "folder",
                    10.,
                    Token::FgMuted.color(mode),
                ))
            })
            .child(
                div()
                    .id(format!("skill-card-subtitle-{name}"))
                    .min_w(px(0.))
                    .truncate()
                    .child(source.label().to_string())
                    .test_support(),
            );
        let name = name.to_string();
        match source {
            SkillSource::Text { .. } => row,
            target => row
                .cursor_pointer()
                .hover(move |s| s.text_color(Token::Accent.color(mode)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    match &target {
                        SkillSource::Folder { .. } => this.run_open_skill_folder(&name, cx),
                        SkillSource::Url { url, .. } => cx.open_url(url),
                        SkillSource::Text { .. } => {}
                    }
                })),
        }
        .test_support()
    }

    pub(super) fn canvas(
        &self,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = self.mode;
        if self.state.loading {
            let list_mode = self.state.view_list;
            let mut skeleton = div()
                .id("skills-skeleton")
                .flex()
                .gap(px(if list_mode {
                    8.0
                } else {
                    crate::layout::CARD_GAP
                }))
                .px(px(crate::layout::PAGE_PAD))
                .pt(px(crate::layout::SKILL_SCROLL_PT))
                .pb(px(crate::layout::SKILL_SCROLL_PB));
            skeleton = if list_mode {
                skeleton.flex_col()
            } else {
                skeleton.flex_wrap()
            };
            for index in 0..6 {
                let mut block = div()
                    .id(format!("skill-skel-{index}"))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(crate::theme::Token::Border.color(mode))
                    .bg(crate::theme::Token::Card.color(mode))
                    .flex_shrink_0();
                block = if list_mode {
                    block.w_full()
                } else {
                    block.w(px(crate::layout::SKILL_CARD_W))
                };
                block = block.h(px(crate::layout::SKILL_CARD_H));
                block = block
                    .child(
                        div()
                            .id(format!("skills-load-{index}-title"))
                            .h(px(16.0))
                            .w(px(140.0))
                            .bg(crate::theme::Token::Well.color(mode))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("skills-load-{index}-line"))
                            .h(px(12.0))
                            .w_full()
                            .opacity(0.5)
                            .bg(crate::theme::Token::Well.color(mode))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("skills-load-{index}-meta"))
                            .h(px(12.0))
                            .w(px(200.0))
                            .opacity(0.5)
                            .bg(crate::theme::Token::Well.color(mode))
                            .test_support(),
                    );
                skeleton = skeleton.child(block.test_support());
            }
            return skeleton.test_support();
        }
        if let Some(error) = &self.state.error {
            return div()
                .id("my-skills-error")
                .child(connection_failed_text(self.locale, error))
                .test_support();
        }
        let skills = super::super::filters::filtered_indices(
            &self.state.skills,
            &self.state.profiles,
            &self.state.query_state(),
        );
        if is_empty_library(self.state.skills.len()) {
            return div()
                .id("skills-content")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .flex_1()
                .gap(px(8.0))
                .p(px(48.0))
                .child(
                    div()
                        .id("my-skills-empty-title")
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::i18n::t(self.locale, "emptyState.mySkillsTitle").to_string())
                        .test_support(),
                )
                .child(
                    div()
                        .id("my-skills-empty-desc")
                        .text_size(px(12.0))
                        .text_color(crate::theme::Token::FgMuted.color(mode))
                        .child(crate::i18n::t(self.locale, "emptyState.mySkillsDesc").to_string())
                        .test_support(),
                )
                .child(
                    div()
                        .id("my-skills-goto-marketplace")
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(bus) = &this.bus {
                                bus.update(cx, |_, cx| {
                                    cx.emit(crate::events::ShellEvent::SelectPage(
                                        crate::nav::PageId::Marketplace,
                                    ))
                                });
                            }
                        }))
                        .h(px(32.0))
                        .px(px(12.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(crate::theme::Token::Border.color(mode))
                        .child(crate::i18n::t(self.locale, "emptyState.mySkillsCta").to_string())
                        .test_support(),
                )
                .test_support();
        }
        if is_empty_search(self.state.skills.len(), skills.len()) {
            return div()
                .id("skills-content")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .flex_1()
                .gap(px(8.0))
                .p(px(48.0))
                .child(
                    div()
                        .id("my-skills-empty-title")
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            crate::i18n::t(self.locale, "emptyState.noMatchingTitle").to_string(),
                        )
                        .test_support(),
                )
                .child(
                    div()
                        .id("my-skills-empty-desc")
                        .text_size(px(12.0))
                        .text_color(crate::theme::Token::FgMuted.color(mode))
                        .child(
                            crate::i18n::t(
                                self.locale,
                                empty_search_desc_key(&self.state.search_query),
                            )
                            .to_string(),
                        )
                        .test_support(),
                )
                .child(
                    div()
                        .id("my-skills-clear-search")
                        .h(px(32.0))
                        .px(px(12.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(crate::theme::Token::Border.color(mode))
                        .child(
                            crate::i18n::t(self.locale, "settings.clearAgentFilters").to_string(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.clear_filters();
                            cx.notify();
                        }))
                        .test_support(),
                )
                .test_support();
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let targetable = self.state.targetable_profiles();
        let detail = self.state.selected_skill.is_some();
        let rows = self.board_width.rows(
            detail,
            self.state.view_list,
            skills.len(),
            cx,
            move |page, index, cx| {
                let skill = page.state.skills.get(*skills.get(index)?)?;
                Some(page.skill_card(skill, &home, &targetable, cx))
            },
        );
        let container = div().id("skills-scroll").child(self.board_width.measure(
            detail,
            crate::layout::PAGE_PAD,
            cx,
        ));
        let board = self
            .board_scroll
            .virtual_rows(container, rows, self.mode, self.locale, cx);
        div()
            .id("skills-content")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .min_w(px(0.))
            .overflow_hidden()
            .child(
                div()
                    .id("skills-body")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .child(board)
                    .test_support(),
            )
            .when(!self.state.selected_batch.is_empty(), |this| {
                this.child(self.selection_bar(viewport, cx))
            })
            .test_support()
    }

    fn skill_card(
        &self,
        skill: &super::super::filters::SkillRecord,
        home: &str,
        targetable: &[super::super::filters::AgentProfileRecord],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.mode;
        let open_name = skill.name.clone();
        let toggle_name = skill.name.clone();
        let is_selected = self.state.selected_batch.contains(&skill.name);
        let selected_card =
            is_selected || self.state.selected_skill.as_deref() == Some(skill.name.as_str());
        let list_mode = self.state.view_list;
        let avatar_owner =
            crate::repo_avatar::github_owner_for_skill(&crate::repo_avatar::GithubOwnerInput {
                skill_type: Some(skill.skill_type.as_str()),
                source: skill.source.as_deref(),
                author: skill.author.as_deref(),
                git_url: Some(skill.git_url.as_str()),
            });
        let called = skill
            .called
            .as_deref()
            .filter(|called| !called.is_empty() && *called != skill.name)
            .map(str::to_string);
        let mut header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .min_h(px(32.0))
            .w_full()
            .child(
                div()
                    .id(format!("skill-card-check-{}", skill.name))
                    .relative()
                    .size(px(32.0))
                    .rounded(px(9.))
                    .overflow_hidden()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .aria_label(skill.name.clone())
                    .when(!is_selected, |el| {
                        el.child(crate::repo_avatar::repo_avatar_element(
                            avatar_owner.as_deref(),
                            skill.skill_type == SkillType::Local,
                            false,
                            32.,
                            9.,
                            mode,
                        ))
                    })
                    .child(
                        div()
                            .id(format!("skill-check-overlay-{}", skill.name))
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(9.))
                            .when(is_selected, |el| {
                                el.bg(Token::Accent.color(mode)).child(crate::icons::icon(
                                    "check",
                                    16.,
                                    Token::OnAccent.color(mode),
                                ))
                            })
                            .when(!is_selected, |el| {
                                el.bg(Token::Scrim.color(mode).opacity(0.5))
                                    .opacity(0.)
                                    .hover(|s| s.opacity(1.))
                                    .child(
                                        div()
                                            .size(px(16.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(Token::Edge.color(mode))
                                            .bg(Token::Card.color(mode)),
                                    )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.state.toggle_batch_member(&toggle_name);
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .min_w(px(0.0))
                            .child(
                                div()
                                    .id(format!("skill-card-name-{}", skill.name))
                                    .text_size(px(13.0))
                                    .line_height(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(skill.name.clone())
                                    .line_clamp(1)
                                    .test_support(),
                            )
                            .when(called.is_some(), |this| {
                                this.child(
                                    div()
                                        .id(format!("skill-card-called-{}", skill.name))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(crate::theme::Token::InfoBorder.color(mode))
                                        .bg(crate::theme::Token::InfoBg.color(mode))
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(crate::theme::Token::Info.color(mode))
                                        .child(etf(
                                            self.locale,
                                            "mySkills.fromCalled",
                                            &[("called", called.as_deref().unwrap_or(""))],
                                        ))
                                        .test_support(),
                                )
                            }),
                    )
                    .child(self.skill_source_label(
                        &skill.name,
                        skill_source(skill, home, self.locale),
                        cx,
                    )),
            );
        if skill.skill_type == SkillType::Local {
            let local = skill.name.clone();
            let publish = skill.name.clone();
            header = header.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(format!("skill-card-publish-{}", skill.name))
                            .size(px(22.))
                            .rounded_full()
                            .flex()
                            .justify_center()
                            .items_center()
                            .bg(Token::AccentSoft.color(mode))
                            .border_1()
                            .border_color(Token::Border.color(mode))
                            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                            .cursor_pointer()
                            .aria_label(if self.locale == Locale::En {
                                "Publish"
                            } else {
                                "发布版本"
                            })
                            .child(crate::icons::icon(
                                "gitBranch",
                                11.,
                                Token::Accent.color(mode),
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.run_open_publish(&publish, cx);
                            }))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(format!("skill-card-local-{}", skill.name))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .h(px(22.))
                            .px(px(7.))
                            .rounded_full()
                            .bg(Token::OkBg.color(mode))
                            .border_1()
                            .border_color(Token::OkBorder.color(mode))
                            .hover(move |s| s.bg(Token::OkHover.color(mode)))
                            .cursor_pointer()
                            .child(crate::icons::icon("hardDrive", 10., Token::Ok.color(mode)))
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Ok.color(mode))
                            .child(crate::i18n::t(self.locale, "mySkills.scopeLocal").to_string())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.run_open_skill_folder(&local, cx);
                            }))
                            .test_support(),
                    ),
            );
        }
        match skill_status_pill(
            skill,
            Some(&self.state.settled_updates),
            self.state.busy.as_deref(),
            &self.state.updating_batch,
        ) {
            SkillStatusPill::UpstreamProblem { kind } => {
                header = header.child(
                    div()
                        .id(format!("skill-card-upstream-{}", skill.name))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(24.0))
                        .px(px(9.0))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(crate::theme::Token::DangerBorder.color(mode))
                        .bg(crate::theme::Token::DangerBg.color(mode))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(crate::theme::Token::DangerFg.color(mode))
                        .child(crate::icons::icon(
                            "alertTriangle",
                            12.0,
                            crate::theme::Token::DangerFg.color(mode),
                        ))
                        .child(
                            crate::i18n::t(self.locale, upstream_problem_label_key(kind))
                                .to_string(),
                        )
                        .test_support(),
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
                let mut indicator = div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(24.0))
                    .px(px(9.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(crate::theme::Token::WarnBorder.color(mode))
                    .bg(crate::theme::Token::WarnBg.color(mode))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(crate::theme::Token::Warn.color(mode))
                    .child(if updating {
                        update_icon::spin(
                            format!("skill-card-rotation-{}", skill.name),
                            "loader",
                            12.,
                            Token::Warn.color(mode),
                            cx,
                        )
                    } else {
                        crate::icons::icon(
                            "chevronsUp",
                            12.0,
                            crate::theme::Token::Warn.color(mode),
                        )
                    })
                    .child(crate::i18n::t(self.locale, label_key).to_string());
                let click_name = skill.name.clone();
                let locked = self.state.busy.is_some();
                indicator = indicator
                    .when(locked && !updating, |el| el.opacity(0.55))
                    .when(!locked, |el| el.cursor_pointer())
                    .on_click(cx.listener(move |page, _, _, cx| {
                        cx.stop_propagation();
                        if !locked {
                            page.run_update_skills(
                                vec![click_name.clone()],
                                click_name.clone(),
                                cx,
                            );
                        }
                    }));
                header = header.child(indicator.test_support());
            }
            SkillStatusPill::None => {}
        }
        let mut card = div()
            .id(format!("skill-card-{}", skill.name))
            .flex()
            .flex_col()
            .justify_between()
            .hover(move |s| {
                s.bg(if selected_card {
                    Token::CardActiveHover
                } else {
                    Token::CardHover
                }
                .color(mode))
            })
            .rounded(px(16.0))
            .border_1()
            .cursor_pointer()
            .border_color(Token::Border.color(mode))
            .bg(if selected_card {
                crate::theme::Token::CardActive.color(mode)
            } else {
                crate::theme::Token::Card.color(mode)
            })
            .flex_shrink_0()
            .h(px(crate::layout::SKILL_CARD_H))
            .when(!list_mode, |this| {
                this.w(self.board_width.card(self.state.selected_skill.is_some()))
            })
            .when(list_mode, |this| this.w_full())
            .overflow_hidden()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.open_detail(&open_name);
                this.inspect_drawer(cx);
                this.drawer_show_translation = this
                    .state
                    .description_choices
                    .get(&open_name)
                    .copied()
                    .unwrap_or_else(|| {
                        this.state.skills.iter().any(|skill| {
                            skill.name == open_name && skill.localized_description.is_some()
                        })
                    });
                this.drawer_translate = Default::default();
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .px(px(14.0))
                    .pt(px(12.0))
                    .pb(px(8.0))
                    .child(header)
                    .child(
                        div()
                            .id(format!("skill-card-desc-{}", skill.name))
                            .relative()
                            .top(px(0.5))
                            .when(
                                description_text(
                                    skill,
                                    self.state.description_choices.get(&skill.name).copied(),
                                    self.drawer_lookup
                                        .get(skill.description.trim())
                                        .map(String::as_str),
                                    self.locale,
                                )
                                .is_ascii(),
                                |this| this.mr(px(-2.0)),
                            )
                            .text_size(px(11.0))
                            .line_height(px(17.0))
                            .text_color(crate::theme::Token::FgMuted.color(mode))
                            .line_clamp(2)
                            .child(description_text(
                                skill,
                                self.state.description_choices.get(&skill.name).copied(),
                                self.drawer_lookup
                                    .get(skill.description.trim())
                                    .map(String::as_str),
                                self.locale,
                            ))
                            .test_support(),
                    ),
            );
        let slots = card_rail_slots(skill, targetable, &self.links.pending, self.locale);
        if !slots.is_empty() {
            let mut rail =
                crate::chrome::agent_rail::Rail::new(format!("skill-rail-{}", skill.name), mode);
            for slot in slots {
                let slot_skill = skill.name.clone();
                let slot_agent = slot.profile_id.clone();
                let slot_agent_name = slot.display_name.clone();
                let slot_enable = !slot.linked;
                let slot_initial = slot
                    .display_name
                    .chars()
                    .next()
                    .map(|ch| ch.to_uppercase().to_string())
                    .unwrap_or_default();
                let slot_icon = crate::agent_icons::agent_icon_image(
                    &slot.profile_id,
                    mode.is_light(),
                    16.0,
                    !slot.linked,
                )
                .unwrap_or_else(|| div().child(slot_initial.clone()).into_any_element());
                rail.push(
                    div()
                        .id(format!("skill-slot-{}-{}", skill.name, slot.profile_id))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(if slot.linked {
                            crate::theme::Token::AccentSoftEdge.color(mode)
                        } else {
                            crate::theme::Token::BorderSoft.color(mode)
                        })
                        .when(slot.linked, |this| {
                            this.bg(crate::theme::Token::AccentSoft.color(mode))
                        })
                        .text_size(px(10.0))
                        .text_color(if slot.linked {
                            crate::theme::Token::Accent.color(mode)
                        } else {
                            crate::theme::Token::FgMuted.color(mode)
                        })
                        .when(!slot.linked, |this| this.opacity(0.48))
                        .when(slot.pending, |el| el.opacity(0.6).cursor_default())
                        .aria_label(slot.label.clone())
                        .child(slot_icon)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.run_toggle_agent_link(
                                &slot_skill,
                                &slot_agent,
                                &slot_agent_name,
                                slot_enable,
                                cx,
                            );
                        }))
                        .test_support(),
                );
            }
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(38.0))
                    .mx(px(14.0))
                    .border_t_1()
                    .border_color(crate::theme::Token::BorderSoft.color(mode))
                    .child(rail),
            );
        }
        card.test_support().into_any_element()
    }
}
