//! 智能体展开后的受管技能面板：共享目录的读写状态、部署方式选择和已链技能
//! 的解链芯片。

use nsh_core::prelude::*;
use nsh_core::Checked;

use crate::i18n;
use crate::pages::settings::agent_connections_state::{AgentProfileDto, has_global_skills};
use crate::pages::settings::bridge::LinkCommand;
use crate::pages::settings::managed_skills_state::{
    PauseStatus, managed_status_text, pause_snapshot, slug,
};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::view::{PageCx, SettingsPage};
use crate::theme::Token;

use super::super::actions::agents;

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

pub(super) fn linked_panel(
    page: &SettingsPage,
    profile: &AgentProfileDto,
    last: bool,
    cx: &PageCx,
) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let agent = &profile.id;
    let slug_id = slug(agent);
    let dir = agents::key(profile);
    let pending = page.state.links_pending.contains(&dir);
    let reading = page.agent_loads.reading(&dir);
    let error = page.agent_loads.error(&dir);
    let blocked = pending || page.state.deploy_pending || reading || error.is_some();
    let state = page.state.managed_states.get(&dir);
    let snapshot = pause_snapshot(state);
    let names = page
        .state
        .linked_skills
        .get(agent)
        .unwrap_or(&snapshot.active);
    let mut panel = view()
        .test_id(&format!("linked-panel-{slug_id}"))
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(12.0))
        .w_full()
        .px(px(18.0))
        .py(px(14.0))
        .bg(Token::Well.color(m))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .text_size(px(11.0))
        .text_color(Token::Fg.color(m));
    if !last {
        panel = panel.border_b_1();
    }
    let row = || {
        view()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.0))
            .flex_shrink_0()
    };
    if let Some(error) = error.filter(|_| !reading) {
        let reason = stf(l, "settings.agentLinksReadFailed", &[("error", error)]);
        let id = agent.clone();
        let busy = pending || page.state.deploy_pending;
        let mut retry = view()
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(10.0))
            .h(px(28.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .child(crate::icons::icon("refresh", 12.0, Token::FgMuted.color(m)))
            .child(text(st(l, "common.retry")));
        if busy {
            retry = retry.opacity(0.45);
        } else {
            // 与原 Kit 同位套焦点圈（retry）。
            retry = crate::toolbar::focus_ring(
                retry
                    .test_id(&format!("agent-read-retry-{slug_id}"))
                    .hover(move |s| s.bg(Token::CardHover.color(m))),
                m,
            )
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.change_links(&id, LinkCommand::Inspect, cx)
            }));
        }
        panel = panel.child(
            view()
                .test_id(&format!("agent-read-error-{slug_id}"))
                .flex()
                .items_center()
                .gap(px(8.0))
                .role(AccessibilityRole::Alert)
                .label(reason.clone())
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_color(Token::DangerFg.color(m))
                        .tooltip(crate::chrome::tip(reason.clone()))
                        .child(text(reason)),
                )
                .child(retry),
        );
    }
    if has_global_skills(profile) {
        let disabled = blocked || snapshot.action.is_none() || !profile.enabled;
        let id = agent.clone();
        let mut toggle = crate::toolbar::focus_ring(
            crate::slide_switch::track(&format!("managed-skills-{slug_id}"), snapshot.checked, false, m),
            m,
        )
        .role(AccessibilityRole::Switch)
        .label(format!(
            "{} · {}",
            profile.display_name,
            st(l, "settings.managedSkills")
        ))
        .accessibility_state(AccessibilityState {
            checked: Some(if snapshot.checked { Checked::True } else { Checked::False }),
            disabled,
            ..AccessibilityState::default()
        });
        if disabled {
            toggle = toggle.opacity(0.45);
        } else {
            toggle = toggle.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.change_links(&id, LinkCommand::Toggle, cx)
            }));
        }
        let status = if reading || (state.is_none() && page.bridge.is_some() && !pending) {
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
        let mut controls = row()
            .child(
                view()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(i18n::t(l, "settings.managedSkills"))),
            )
            .child(toggle);
        if error.is_none() || reading {
            controls = controls.child(
                view()
                    .test_id(&format!("managed-status-{slug_id}"))
                    .role(AccessibilityRole::Alert)
                    .label(status.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color.color(m))
                    .child(text(status)),
            );
        }
        let mut line = row().w_full().justify_between().gap(px(12.0)).child(controls);
        if !names.is_empty() {
            let id = agent.clone();
            let mut unlink_all = row()
                .test_id(&format!("unlink-all-{slug_id}"))
                .px(px(10.0))
                .gap(px(5.0))
                .h(px(28.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::DangerBorder.color(m))
                .bg(Token::Well.color(m))
                .font_weight(FontWeight::MEDIUM)
                .child(crate::icons::icon(
                    "link2Off",
                    12.0,
                    if blocked { Token::FgMuted } else { Token::Danger }.color(m),
                ))
                .child(text(i18n::t(l, "settings.unlinkAllFromAgent")))
                .role(AccessibilityRole::Button)
                .label(st(l, "settings.unlinkAllFromAgent").to_owned())
                .accessibility_state(AccessibilityState {
                    disabled: blocked,
                    ..AccessibilityState::default()
                });
            if blocked {
                unlink_all = unlink_all
                    .opacity(0.45)
                    .text_color(Token::FgMuted.color(m));
            } else {
                // 与原 Kit 同位套焦点圈（unlink all）。
                unlink_all = crate::toolbar::focus_ring(
                    unlink_all
                        .text_color(Token::DangerFg.color(m))
                        .hover(move |el| el.bg(Token::DangerBg.color(m))),
                    m,
                )
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.change_links(&id, LinkCommand::UnlinkAll, cx)
                }));
            }
            line = line.child(unlink_all);
        }
        panel = panel.child(line);
    }
    if page.state.deploy_mode_available {
        let mut deploy = view().flex().flex_col().gap(px(6.0)).child(
            row()
                .w_full()
                .gap(px(10.0))
                .justify_between()
                .child(
                    view()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(st(l, "settings.agentDeployMode"))),
                )
                .child(super::deploy_choices(page, Some(profile), cx)),
        );
        if page.state.disallow_junction.contains(agent) {
            deploy = deploy.child(
                view()
                    .text_size(px(10.0))
                    .text_color(Token::FgMuted.color(m))
                    .child(text(st(l, "settings.disallowJunctionHint"))),
            );
        }
        panel = panel.child(deploy);
    }
    if names.is_empty() {
        if error.is_some() || reading {
            if reading && !has_global_skills(profile) {
                panel = panel.child(text(st(l, "common.loading")));
            }
            return panel.into_element();
        }
        panel = panel.child(
            view()
                .text_color(Token::FgMuted.color(m))
                .line_height(px(13.0))
                .child(text(i18n::t(l, "settings.noSkillsLinked"))),
        );
    } else {
        let mut skills = row().gap(px(6.0));
        for skill in names {
            let id = agent.clone();
            let name = skill.clone();
            let hint = stf(l, "settings.unlinkSkill", &[("skill", &name)]);
            let close_name = name.clone();
            let mut unlink = view()
                .test_id(&format!(
                    "unlink-{}-{}",
                    slug_id,
                    crate::pages::settings::managed_skills_state::slug(&name)
                ))
                .flex_shrink_0()
                .size(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .border_1()
                .border_color(transparent_black())
                .child(crate::icons::icon("x", 10.0, Token::FgMuted.color(m)))
                .role(AccessibilityRole::Button)
                .label(hint.clone())
                .tooltip(crate::chrome::tip(hint))
                .accessibility_state(AccessibilityState {
                    disabled: blocked,
                    ..AccessibilityState::default()
                });
            if blocked {
                unlink = unlink.opacity(0.5);
            } else {
                // 与原 Kit 同位：焦点圈、按下变红底（芯片）。
                unlink = crate::toolbar::focus_ring(
                    unlink.hover(move |el| {
                        el.bg(Token::DangerBg.color(m))
                            .border_color(Token::DangerBorder.color(m))
                    }),
                    m,
                )
                .active(move |el| el.bg(Token::DangerHover.color(m)))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.change_links(&id, LinkCommand::Unlink(close_name.clone()), cx)
                }));
            }
            skills = skills.child(
                view()
                    .flex()
                    .items_center()
                    .max_w(relative(1.0))
                    .pl(px(9.0))
                    .pr(px(5.0))
                    .gap(px(6.0))
                    .h(px(28.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Well.color(m))
                    .child(
                        view()
                            .min_w(px(0.0))
                            .font_family(crate::pages::settings::parts::MONO_FONT)
                            .label(name.clone())
                            .tooltip(crate::chrome::tip(name.clone()))
                            .child(text(name.clone()).truncate()),
                    )
                    .child(unlink),
            );
        }
        panel = panel.child(skills);
    }
    panel.into_element()
}
