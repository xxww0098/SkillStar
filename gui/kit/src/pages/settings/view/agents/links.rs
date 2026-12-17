use super::*;
use crate::pages::settings::{
    actions::agents::key,
    bridge::LinkCommand,
    managed_skills_state::{PauseStatus, managed_status_text, pause_snapshot},
};

impl SettingsPage {
    pub(super) fn linked_panel(
        &self,
        profile: &AgentProfileDto,
        last: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        let agent = &profile.id;
        let slug_id = slug(agent);
        let key = key(profile);
        let pending = self.state.links_pending.contains(&key);
        let reading = self.agent_loads.reading(&key);
        let error = self.agent_loads.error(&key);
        let blocked = pending || self.state.deploy_pending || reading || error.is_some();
        let state = self.state.managed_states.get(&key);
        let snapshot = pause_snapshot(state);
        let names = self
            .state
            .linked_skills
            .get(agent)
            .unwrap_or(&snapshot.active);
        let mut panel = div()
            .id(format!("linked-panel-{slug_id}"))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(12.))
            .w_full()
            .px(px(18.))
            .py(px(14.))
            .bg(Token::Well.color(m))
            .border_t_1()
            .when(!last, |el| el.border_b_1())
            .border_color(Token::BorderSoft.color(m))
            .text_size(px(11.))
            .text_color(Token::Fg.color(m));
        let row = || {
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(8.))
                .flex_shrink_0()
        };
        if let Some(error) = error.filter(|_| !reading) {
            let reason = stf(l, "settings.agentLinksReadFailed", &[("error", error)]);
            let id = agent.clone();
            let busy = pending || self.state.deploy_pending;
            panel = panel.child(
                self.reveal_group(
                    div()
                        .id(format!("agent-read-error-{slug_id}"))
                        .role(Role::Alert)
                        .aria_label(reason.clone())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(format!("agent-read-detail-{slug_id}"))
                                .flex_1()
                                .min_w(px(0.))
                                .text_color(Token::DangerFg.color(m))
                                .line_clamp(3)
                                .tooltip(crate::chrome::tip(reason.clone()))
                                .child(reason),
                        )
                        .child(
                            div()
                                .id(format!("agent-read-retry-{slug_id}"))
                                .role(Role::Button)
                                .aria_label(st(l, "common.retry"))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(Token::Border.color(m))
                                .bg(Token::Card.color(m))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .px(px(10.))
                                .h(px(28.))
                                .child(crate::icons::icon("refresh", 12., Token::FgMuted.color(m)))
                                .child(st(l, "common.retry"))
                                .when(busy, |s| s.opacity(0.45))
                                .when(!busy, |s| {
                                    crate::toolbar::focus_ring(s, m)
                                        .hover(move |s| s.bg(Token::CardHover.color(m)))
                                        .on_click(cx.listener(move |page, _, _, cx| {
                                            page.change_links(&id, LinkCommand::Inspect, cx)
                                        }))
                                })
                                .test_support()
                                .a11y_disabled(busy),
                        ),
                ),
            );
        }
        if has_global_skills(profile) {
            let disabled = blocked || snapshot.action.is_none() || !profile.enabled;
            let id = agent.clone();
            let toggle = crate::toolbar::focus_ring(
                crate::slide_switch::track(
                    format!("managed-skills-{slug_id}").into(),
                    snapshot.checked,
                    false,
                    m,
                ),
                m,
            )
            .tab_stop(!disabled)
            .role(Role::Switch)
            .aria_label(format!(
                "{} · {}",
                profile.display_name,
                st(l, "settings.managedSkills")
            ))
            .aria_toggled(snapshot.checked.into())
            .when(disabled, |el| el.opacity(0.45).cursor_default())
            .when(!disabled, |el| {
                el.on_click(cx.listener(move |page, _, _, cx| {
                    page.change_links(&id, LinkCommand::Toggle, cx)
                }))
            })
            .test_support()
            .a11y_disabled(disabled);
            let status = if reading || (state.is_none() && self.bridge.is_some() && !pending) {
                st(l, "settings.managedSkillsChecking")
            } else if state.is_none() && !pending {
                st(l, "settings.noManagedSkills")
            } else {
                managed_status_text(l, pending, &snapshot)
            };
            let color = if pending {
                Token::AccentFg
            } else {
                match snapshot.status {
                    PauseStatus::Paused | PauseStatus::Partial => Token::Warn,
                    PauseStatus::Active => Token::Ok,
                    PauseStatus::Loading | PauseStatus::Empty => Token::FgMuted,
                }
            };
            let controls = row()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(i18n::t(l, "settings.managedSkills").to_owned()),
                )
                .when(error.is_none() || reading, |el| {
                    el.child(
                        div()
                            .id(format!("managed-status-{slug_id}"))
                            .role(Role::Status)
                            .aria_label(status.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color.color(m))
                            .child(status)
                            .test_support(),
                    )
                })
                .child(toggle);
            let mut line = row()
                .w_full()
                .justify_between()
                .gap(px(12.))
                .child(controls);
            if !names.is_empty() {
                let id = agent.clone();
                line = line.child(
                    row()
                        .id(format!("unlink-all-{slug_id}"))
                        .role(Role::Button)
                        .aria_label(st(l, "settings.unlinkAllFromAgent"))
                        .px(px(10.))
                        .gap(px(5.))
                        .h(px(28.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::DangerBorder.color(m))
                        .bg(Token::Well.color(m))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(
                            if blocked {
                                Token::FgMuted
                            } else {
                                Token::DangerFg
                            }
                            .color(m),
                        )
                        .child(crate::icons::icon(
                            "link2Off",
                            12.,
                            if blocked {
                                Token::FgMuted
                            } else {
                                Token::Danger
                            }
                            .color(m),
                        ))
                        .child(i18n::t(l, "settings.unlinkAllFromAgent").to_owned())
                        .when(blocked, |el| el.opacity(0.45))
                        .when(!blocked, |el| {
                            crate::toolbar::focus_ring(el, m)
                                .hover(move |el| el.bg(Token::DangerBg.color(m)))
                                .on_click(cx.listener(move |page, _, _, cx| {
                                    page.change_links(&id, LinkCommand::UnlinkAll, cx)
                                }))
                        })
                        .test_support()
                        .a11y_disabled(blocked),
                );
            }
            panel = panel.child(self.reveal_group(line.id(format!("agent-managed-row-{slug_id}"))));
        }
        if self.state.deploy_mode_available {
            let mut deploy = div().flex().flex_col().gap(px(6.)).child(
                row()
                    .w_full()
                    .gap(px(10.))
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(st(l, "settings.agentDeployMode")),
                    )
                    .child(self.deploy_choices(Some(profile), cx)),
            );
            if self.state.disallow_junction.contains(agent) {
                deploy = deploy.child(
                    div()
                        .id(format!("disallow-junction-{slug_id}"))
                        .text_size(px(10.))
                        .text_color(Token::FgMuted.color(m))
                        .child(st(l, "settings.disallowJunctionHint"))
                        .test_support(),
                );
            }
            panel =
                panel.child(self.reveal_group(deploy.id(format!("agent-deploy-row-{slug_id}"))));
        }
        if names.is_empty() {
            if error.is_some() || reading {
                if reading && !has_global_skills(profile) {
                    panel = panel.child(st(l, "common.loading"));
                }
                return panel.test_support().into_any_element();
            }
            panel = panel.child(
                div()
                    .id(format!("linked-empty-{slug_id}"))
                    .text_color(Token::FgMuted.color(m))
                    .line_height(px(13.))
                    .child(i18n::t(l, "settings.noSkillsLinked").to_owned())
                    .test_support(),
            );
        } else {
            let mut skills = row().gap(px(6.));
            for skill in names {
                let id = agent.clone();
                let name = skill.clone();
                let hint = stf(l, "settings.unlinkSkill", &[("skill", &name)]);
                skills = skills.child(
                    self.reveal_group(
                        div()
                            .id(format!("linked-chip-{slug_id}-{skill}"))
                            .flex()
                            .items_center()
                            .max_w_full()
                            .pl(px(9.))
                            .pr(px(5.))
                            .gap(px(6.))
                            .h(px(28.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(Token::Border.color(m))
                            .bg(Token::Well.color(m))
                            .child(
                                div()
                                    .id(format!("linked-name-{slug_id}-{}", slug(skill)))
                                    .min_w(px(0.))
                                    .truncate()
                                    .font_family(
                                        gpui_kit::component::Theme::global(cx)
                                            .mono_font_family
                                            .clone(),
                                    )
                                    .aria_label(name.clone())
                                    .tooltip(crate::chrome::tip(name.clone()))
                                    .child(name.clone())
                                    .test_support(),
                            )
                            .child(
                                div()
                                    .id(format!("unlink-{slug_id}-{}", slug(skill)))
                                    .role(Role::Button)
                                    .aria_label(hint.clone())
                                    .tooltip(crate::chrome::tip(hint))
                                    .border_1()
                                    .border_color(gpui_kit::transparent_black())
                                    .when(blocked, |s| s.opacity(0.5).cursor_default())
                                    .flex_shrink_0()
                                    .size(px(18.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .child(crate::icons::icon("x", 10., Token::FgMuted.color(m)))
                                    .when(!blocked, |el| {
                                        el.focusable()
                                            .tab_stop(true)
                                            .cursor_pointer()
                                            .focus_visible(move |s| {
                                                s.border_color(Token::Accent.color(m))
                                            })
                                            .hover(move |el| {
                                                el.bg(Token::DangerBg.color(m))
                                                    .border_color(Token::DangerBorder.color(m))
                                            })
                                            .active(move |el| el.bg(Token::DangerHover.color(m)))
                                            .on_click(cx.listener(move |page, _, _, cx| {
                                                page.change_links(
                                                    &id,
                                                    LinkCommand::Unlink(name.clone()),
                                                    cx,
                                                )
                                            }))
                                    })
                                    .test_support()
                                    .a11y_disabled(blocked),
                            ),
                    ),
                );
            }
            panel = panel.child(skills);
        }
        panel.test_support().into_any_element()
    }
}
