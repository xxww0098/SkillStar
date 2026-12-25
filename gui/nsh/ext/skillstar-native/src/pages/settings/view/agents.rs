//! 智能体分区：默认部署方式、过滤条、智能体行（图标、路径、链接芯片、开关）
//! 和展开后的受管技能面板（`agents/links`）。

use nsh_core::prelude::*;
use nsh_core::Checked;

use crate::i18n;
use crate::pages::settings::agent_connections_state::{
    AgentFilter, AgentProfileDto, DeployMode, has_global_skills, managed_target_key_of,
    shared_names_by_dir, status_counts, visible_agent_rows,
};
use crate::pages::settings::bridge::ModeChange;
use crate::pages::settings::managed_skills_state::{pause_snapshot, slug};
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::actions::agents;

mod links;

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

fn deploy_choices(
    page: &SettingsPage,
    profile: Option<&AgentProfileDto>,
    cx: &PageCx,
) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let (prefix, current) = match profile {
        Some(agent) => (
            format!("agent-deploy-{}", slug(&agent.id)),
            page.state.agent_overrides.get(&agent.id).copied(),
        ),
        None => (
            "default-deploy-mode".to_owned(),
            Some(page.state.default_deploy_mode),
        ),
    };
    let blocked = page.state.deploy_pending || !page.state.links_pending.is_empty();
    let mut choices = view()
        .test_id(&format!("{prefix}-choices"))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .gap(px(4.0))
        .p(px(3.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m));
    if blocked {
        choices = choices.opacity(0.65);
    }
    for (option, label_key) in [
        (None, "settings.deployModeInherit"),
        (Some(DeployMode::Symlink), "settings.deployModeSymlink"),
        (Some(DeployMode::Copy), "settings.deployModeCopy"),
    ] {
        let change = match (profile, option) {
            (Some(agent), _) => ModeChange::Override(agent.id.clone(), option),
            (None, Some(value)) => ModeChange::Default(value),
            (None, None) => continue,
        };
        let selected = current == option;
        let tag = option.map_or("inherit", |o| o.as_str());
        let mut item = view()
            .test_id(&format!("{prefix}-{tag}"))
            .role(AccessibilityRole::Radio)
            .label(st(l, label_key).to_owned())
            .accessibility_state(AccessibilityState {
                selected,
                disabled: blocked,
                ..AccessibilityState::default()
            })
            .h(px(30.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .border_1()
            .text_size(px(11.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if selected {
                Token::AccentFg.color(m)
            } else {
                Token::FgMuted.color(m)
            })
            .child(text(st(l, label_key)));
        if selected {
            item = item
                .border_color(Token::AccentSoftEdge.color(m))
                .bg(Token::CardActive.color(m));
        } else {
            item = item.border_color(transparent_black());
        }
        if !blocked && !selected {
            item = item
                .cursor_pointer()
                .hover(move |el| el.bg(Token::PanelHover.color(m)))
                .on_press(cx.listener(move |this, cx, _event: &PressEvent| {
                    this.change_mode(change.clone(), cx);
                }));
        }
        choices = choices.child(item);
    }
    choices.into_element()
}

fn empty_agents(page: &SettingsPage, filtered: bool, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let (icon, message) = if filtered {
        ("search", "settings.noAgentsMatchFilter")
    } else {
        ("bot", "settings.noAgentsRegistered")
    };
    let mut root = view()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(24.0))
        .py(px(40.0))
        .gap(px(12.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_size(px(12.0))
        .text_color(Token::FgMuted.color(m))
        .child(
            view()
                .size(px(44.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Well.color(m))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::icon(icon, 20.0, Token::FgMuted.color(m))),
        )
        .child(text(i18n::t(l, message)));
    if filtered {
        root = root.child(
            crate::toolbar::keyboard_target(view().test_id("agent-clear-filters"), m)
                .role(AccessibilityRole::Button)
                .label(st(l, "settings.clearAgentFilters").to_owned())
                .flex()
                .items_center()
                .gap(px(5.0))
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(m))
                .bg(Token::AccentSoft.color(m))
                .text_color(Token::AccentFg.color(m))
                .text_size(px(11.0))
                .cursor_pointer()
                .child(crate::icons::icon("rotateCcw", 12.0, Token::AccentFg.color(m)))
                .child(text(i18n::t(l, "settings.clearAgentFilters")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.agent_query.clear();
                    page.state.agent_filter = AgentFilter::All;
                    page.focus_agent_search = true;
                    cx.notify();
                })),
        );
    }
    root.test_id("agent-empty-state").into_element()
}

pub(super) fn agents_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let mut root = view()
        .test_id("settings-agents-section")
        .flex()
        .flex_col()
        .gap(px(16.0))
        .w_full();
    if page.state.agent_profiles.is_empty() {
        if page.agent_loads.loading {
            return root
                .child(
                    view()
                        .test_id("agents-loading")
                        .p(px(16.0))
                        .text_size(px(12.0))
                        .text_color(Token::FgMuted.color(m))
                        .child(text(i18n::t(l, "common.loading"))),
                )
                .into_element();
        }
        return root.child(empty_agents(page, false, cx)).into_element();
    }
    if page.state.deploy_mode_available {
        let anchor = page.anchor_for("settings.defaultDeployMode");
        root = root.child(
            view()
                .children(anchor.into_iter().collect::<Vec<_>>())
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .w_full()
                .px(px(18.0))
                .py(px(14.0))
                .rounded(px(16.0))
                .flex_shrink_0()
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Card.color(m))
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .flex_1()
                        .min_w(px(220.0))
                        .child(
                            view()
                                .text_size(px(12.0))
                                .line_height(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Token::Fg.color(m))
                                .child(text(st(l, "settings.defaultDeployMode"))),
                        )
                        .child(
                            view()
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .text_color(Token::FgMuted.color(m))
                                .child(text(st(l, "settings.defaultDeployModeHint"))),
                        ),
                )
                .child(deploy_choices(page, None, cx))
                .test_id("default-deploy-mode-bar"),
        );
    }
    let counts = status_counts(&page.state.agent_profiles, &page.state.agent_query);
    let query = page.state.agent_query.clone();
    let placeholder = i18n::t(l, "settings.searchAgentsPlaceholder");
    let mut bar = view()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .px(px(14.0))
        .py(px(14.0))
        .rounded(px(16.0))
        .flex_shrink_0()
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .child(
            view()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .h(px(36.0))
                .flex_1()
                .min_w(px(160.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(
                    if page.state.agent_query.is_empty() {
                        Token::Border
                    } else {
                        Token::Edge
                    }
                    .color(m),
                )
                .bg(Token::Input.color(m))
                .child(crate::icons::icon(
                    "search",
                    14.0,
                    if page.state.agent_query.is_empty() {
                        Token::FgMuted
                    } else {
                        Token::Accent
                    }
                    .color(m),
                ))
                .child(
                    controls::editor(page, cx, "agent-search-editor", &query, placeholder, |page, text, _cx| {
                        page.state.agent_query = text;
                    })
                    .request_focus(std::mem::take(&mut page.focus_agent_search)),
                ),
        );
    if !page.state.agent_query.is_empty() {
        bar = bar.child(
            crate::toolbar::keyboard_target(view().test_id("agent-search-clear"), m)
                .role(AccessibilityRole::Button)
                .label(i18n::t(l, "common.clear").to_owned())
                .size(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(move |el| el.bg(Token::PanelHover.color(m)))
                .child(crate::icons::icon("x", 12.0, Token::FgMuted.color(m)))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.agent_query.clear();
                    page.focus_agent_search = true;
                    cx.notify();
                })),
        );
    }
    let mut pills = view()
        .test_id("agent-filter-pills")
        .flex()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .h(px(36.0))
        .p(px(3.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m));
    for filter in [AgentFilter::All, AgentFilter::Enabled, AgentFilter::Disabled] {
        let selected = page.state.agent_filter == filter;
        let filter_key = match filter.as_str() {
            "enabled" => "settings.filterAgentsEnabled",
            "disabled" => "settings.filterAgentsDisabled",
            _ => "settings.filterAgentsAll",
        };
        let count = counts[match filter {
            AgentFilter::All => 0,
            AgentFilter::Enabled => 1,
            AgentFilter::Disabled => 2,
        }];
        let mut pill = view()
            .test_id(&format!("agent-filter-{}", filter.as_str()))
            .role(AccessibilityRole::Tab)
            .label(format!("{} · {count}", st(l, filter_key)))
            .accessibility_state(AccessibilityState {
                selected,
                ..AccessibilityState::default()
            })
            .cursor_pointer()
            .h_full()
            .px(px(10.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .rounded(px(999.0))
            .border_1()
            .text_size(px(11.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if selected {
                Token::Fg.color(m)
            } else {
                Token::FgMuted.color(m)
            })
            .child(text(i18n::t(l, filter_key)))
            .child(
                view()
                    .min_w(px(18.0))
                    .h(px(18.0))
                    .px(px(5.0))
                    .rounded(px(999.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if selected {
                        Token::AccentSoft.color(m)
                    } else {
                        Token::Panel.color(m)
                    })
                    .text_size(px(10.0))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if selected {
                        Token::AccentFg.color(m)
                    } else {
                        Token::FgMuted.color(m)
                    })
                    .child(text(count.to_string())),
            )
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.agent_filter = filter;
                cx.notify();
            }));
        if selected {
            pill = pill
                .border_color(Token::AccentSoftEdge.color(m))
                .bg(Token::CardActive.color(m));
        } else {
            pill = pill
                .border_color(transparent_black())
                .hover(move |s| s.bg(Token::PanelHover.color(m)));
        }
        pills = pills.child(pill);
    }
    bar = bar.child(pills);
    root = root.child(bar.test_id("agent-filter-bar"));
    let (rows, hidden) = visible_agent_rows(
        &page.state.agent_profiles,
        &page.state.agent_query,
        page.state.agent_filter,
        page.state.show_all_agents,
    );
    if rows.is_empty() {
        root = root.child(empty_agents(page, true, cx));
    } else {
        let shared_by_dir = shared_names_by_dir(&page.state.agent_profiles);
        let home = ss_core::infra::paths::home_dir().to_string_lossy().to_string();
        let mut list = view()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .overflow_hidden();
        for (index, profile) in rows.iter().enumerate() {
            let id_slug = slug(&profile.id);
            let enabled = profile.enabled;
            let key = agents::key(profile);
            let managed = page.state.managed_states.get(&key);
            let linked_count = page
                .state
                .linked_skills
                .get(&profile.id)
                .or_else(|| managed.map(|s| &s.active_skill_names))
                .map(Vec::len)
                .unwrap_or(profile.synced_count.round() as usize);
            let paused = pause_snapshot(managed).suspended.len();
            let expanded = page.state.expanded_agent.as_deref() == Some(profile.id.as_str());
            let paths = crate::pages::settings::agent_connections_state::display_paths(profile, &home);
            let shared = shared_by_dir
                .get(&managed_target_key_of(&profile.global_skills_dir))
                .map(|names| {
                    names
                        .iter()
                        .filter(|name| *name != &profile.display_name)
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let last = index + 1 == rows.len();
            let name = view()
                .test_id(&format!("agent-name-{id_slug}"))
                .label(profile.display_name.clone())
                .min_w(px(0.0))
                .text_size(px(13.0))
                .line_height(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if enabled { Token::Fg } else { Token::FgMuted }.color(m))
                .child(text(profile.display_name.clone()).truncate());
            let mut heading = view().flex().items_center().gap(px(8.0)).child(name);
            if enabled && paused > 0 {
                let label = i18n::tf(
                    l,
                    "settings.managedSkillsPausedCount",
                    &[("count", &paused.to_string())],
                );
                heading = heading.child(
                    controls::status_pill(m, StatusTone::Warn, label.clone(), None, false)
                        .test_id(&format!("agent-paused-{id_slug}"))
                        .label(label),
                );
            }
            let mut identity = view()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(heading);
            let detail = |kind: &str, value: String| {
                view()
                    .test_id(&format!("agent-{kind}-{id_slug}"))
                    .label(value.clone())
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(m))
                    .tooltip(crate::chrome::tip(value.clone()))
                    .child(text(value).truncate())
            };
            if !paths.is_empty() {
                identity = identity.child(
                    detail("paths", paths.join(" · "))
                        .line_height(px(13.0))
                        .font_family(MONO_FONT),
                );
            }
            if !shared.is_empty() {
                identity = identity.child(
                    detail(
                        "shared",
                        stf(l, "settings.sharedSkillsTarget", &[("names", &shared.join(", "))]),
                    )
                    .line_height(px(14.0)),
                );
            }
            let icon = crate::agent_icons::agent_icon_image(&profile.id, m.is_light(), 18.0, !enabled);
            let glyph = view()
                .flex()
                .items_center()
                .justify_center()
                .size(px(36.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(if enabled {
                    Token::AccentSoftEdge.color(m)
                } else {
                    Token::Border.color(m)
                })
                .bg(if enabled {
                    Token::AccentSoft.color(m)
                } else {
                    Token::Well.color(m)
                })
                .flex_shrink_0()
                .child(if enabled {
                    icon
                } else {
                    view().opacity(0.6).child(icon).into_element()
                });
            let mut row = view()
                .test_id(&format!("agent-row-{id_slug}"))
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .w_full()
                .px(px(18.0))
                .py(px(13.0))
                .flex_shrink_0()
                .child(glyph)
                .child(identity);
            if !last && !expanded {
                row = row
                    .border_b_1()
                    .border_color(Token::BorderSoft.color(m));
            }
            let failed = page.agent_loads.error(&key).is_some();
            let mode_entry = page.state.deploy_mode_available && has_global_skills(profile);
            if linked_count > 0 || paused > 0 || expanded || failed || mode_entry {
                let label = if failed && !expanded {
                    st(l, "common.retry")
                } else if linked_count == 0 && paused == 0 && mode_entry {
                    st(l, "settings.agentDeployMode")
                } else {
                    format!("{} {}", linked_count, i18n::t(l, "settings.linked"))
                };
                let chip_id = profile.id.clone();
                let mut chip = crate::toolbar::keyboard_target(
                    view().test_id(&format!("agent-links-{id_slug}")),
                    m,
                )
                .role(AccessibilityRole::Button)
                .label(format!("{} · {label}", profile.display_name))
                .accessibility_state(AccessibilityState {
                    expanded: Some(expanded),
                    ..AccessibilityState::default()
                })
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .hover(move |el| el.bg(Token::PanelHover.color(m)))
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(999.0))
                .border_1()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .child(text(label))
                .child(crate::icons::icon(
                    if expanded { "chevronDown" } else { "chevronRight" },
                    16.0,
                    if expanded { Token::AccentFg } else { Token::FgMuted }.color(m),
                ))
                .on_press(cx.listener(move |this, cx, _event: &PressEvent| {
                    this.expand_agent(&chip_id, cx);
                }));
                if expanded {
                    chip = chip
                        .border_color(Token::AccentSoftEdge.color(m))
                        .bg(Token::AccentSoft.color(m))
                        .text_color(Token::AccentFg.color(m));
                } else {
                    chip = chip
                        .border_color(Token::Border.color(m))
                        .bg(Token::Well.color(m))
                        .text_color(Token::Tag.color(m));
                }
                row = row.child(chip);
            }
            let toggle_id = profile.id.clone();
            let disabled = page.state.deploy_pending || page.state.links_pending.contains(&key);
            let mut track = crate::toolbar::focus_ring(
                crate::slide_switch::track(&format!("agent-toggle-{id_slug}"), enabled, false, m),
                m,
            )
            .role(AccessibilityRole::Switch)
            .label(profile.display_name.clone())
            .accessibility_state(AccessibilityState {
                checked: Some(if enabled { Checked::True } else { Checked::False }),
                disabled,
                ..AccessibilityState::default()
            });
            if disabled {
                track = track.opacity(0.45);
            } else {
                track = track.on_press(cx.listener(move |this, cx, event: &PressEvent| {
                    this.toggle_agent_enabled(
                        &toggle_id,
                        event.clicks == 0,
                        cx,
                    );
                }));
            }
            row = row.child(track);
            list = list.child(row);
            if expanded {
                list = list.child(links::linked_panel(page, profile, last, cx));
            }
        }
        if hidden > 0 {
            let label = if page.state.show_all_agents {
                i18n::t(l, "settings.collapseAgentList").to_string()
            } else {
                i18n::tf(l, "settings.showRemainingAgents", &[("count", &hidden.to_string())])
            };
            list = list.child(
                crate::toolbar::keyboard_target(view().test_id("agent-show-more"), m)
                    .role(AccessibilityRole::Button)
                    .label(label.clone())
                    .accessibility_state(AccessibilityState {
                        expanded: Some(page.state.show_all_agents),
                        ..AccessibilityState::default()
                    })
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .w_full()
                    .px(px(18.0))
                    .py(px(11.0))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(m))
                    .bg(Token::Well.color(m))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Token::AccentFg.color(m))
                    .child(text(label))
                    .child(crate::icons::icon(
                        if page.state.show_all_agents {
                            "chevronUp"
                        } else {
                            "chevronDown"
                        },
                        14.0,
                        Token::AccentFg.color(m),
                    ))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.state.show_all_agents = !page.state.show_all_agents;
                        cx.notify();
                    })),
            );
        }
        root = root.child(list.test_id("agent-list-card"));
    }
    root.into_element()
}
