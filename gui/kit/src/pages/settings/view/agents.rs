use super::*;
mod links;
use crate::pages::settings::{
    agent_connections_state::has_global_skills, bridge::ModeChange,
    managed_skills_state::pause_snapshot, parts::StatusTone,
};

impl SettingsPage {
    fn deploy_choices(&self, profile: Option<&AgentProfileDto>, cx: &Context<Self>) -> AnyElement {
        let (mode, locale) = (self.mode, self.locale);
        let (prefix, current) = match profile {
            Some(agent) => (
                format!("agent-deploy-{}", slug(&agent.id)),
                self.state.agent_overrides.get(&agent.id).copied(),
            ),
            None => (
                "default-deploy-mode".to_owned(),
                Some(self.state.default_deploy_mode),
            ),
        };
        let blocked = self.state.deploy_pending || !self.state.links_pending.is_empty();
        let mut choices = div()
            .id(format!("{prefix}-choices"))
            .flex_shrink_0()
            .when(blocked, |el| el.opacity(0.65))
            .flex()
            .flex_row()
            .gap(px(4.0))
            .p(px(3.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(Token::BorderSoft.color(mode))
            .bg(Token::Well.color(mode));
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
            choices = choices.child(
                div()
                    .id(format!("{prefix}-{tag}"))
                    .role(Role::RadioButton)
                    .aria_label(st(locale, label_key))
                    .aria_selected(selected)
                    .aria_toggled(selected.into())
                    .when(!blocked, |s| {
                        s.focusable()
                            .tab_stop(true)
                            .focus_visible(move |s| s.border_color(Token::Accent.color(mode)))
                    })
                    .h(px(30.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(if selected {
                        Token::AccentSoftEdge.color(mode)
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .when(selected, |this| this.bg(Token::CardActive.color(mode)))
                    .text_size(px(11.0))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if selected {
                        Token::AccentFg.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    })
                    .child(st(locale, label_key))
                    .when(!blocked && !selected, |el| {
                        el.cursor_pointer()
                            .hover(move |el| el.bg(Token::PanelHover.color(mode)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_mode(change.clone(), cx);
                            }))
                    })
                    .test_support()
                    .a11y_disabled(blocked),
            );
        }
        choices.test_support().into_any_element()
    }
    fn empty_agents(&self, filtered: bool, cx: &Context<Self>) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        let (icon, message) = if filtered {
            ("search", "settings.noAgentsMatchFilter")
        } else {
            ("bot", "settings.noAgentsRegistered")
        };
        div()
            .id("agent-empty-state")
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(24.))
            .py(px(40.))
            .gap(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .text_size(px(12.))
            .text_color(Token::FgMuted.color(m))
            .child(
                div()
                    .size(px(44.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Well.color(m))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::icons::icon(icon, 20., Token::FgMuted.color(m))),
            )
            .child(i18n::t(l, message).to_owned())
            .when(filtered, |el| {
                el.child(
                    div()
                        .id("agent-clear-filters")
                        .role(Role::Button)
                        .aria_label(st(l, "settings.clearAgentFilters"))
                        .map(|el| crate::toolbar::focus_ring(el, m))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .h(px(28.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::AccentSoftEdge.color(m))
                        .bg(Token::AccentSoft.color(m))
                        .text_color(Token::AccentFg.color(m))
                        .text_size(px(11.))
                        .cursor_pointer()
                        .child(crate::icons::icon(
                            "rotateCcw",
                            12.,
                            Token::AccentFg.color(m),
                        ))
                        .child(i18n::t(l, "settings.clearAgentFilters").to_owned())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.agent_query.clear();
                            this.state.agent_filter = AgentFilter::All;
                            this.focus_agent_search.set(true);
                            cx.notify();
                        }))
                        .test_support(),
                )
            })
            .test_support()
            .into_any_element()
    }

    pub(super) fn agents_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let locale = self.locale;
        let mut root = div()
            .id("settings-agents-section")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full();
        if self.state.agent_profiles.is_empty() {
            if self.agent_loads.loading {
                return root
                    .child(
                        div()
                            .id("agents-loading")
                            .p(px(16.))
                            .text_size(px(12.))
                            .text_color(Token::FgMuted.color(mode))
                            .child(i18n::t(locale, "common.loading").to_owned())
                            .test_support(),
                    )
                    .test_support();
            }
            return root.child(self.empty_agents(false, cx)).test_support();
        }
        if self.state.deploy_mode_available {
            root = root.child(
                self.reveal_group(
                    div()
                        .id("default-deploy-mode-bar")
                        .children(self.setting_anchor("settings.defaultDeployMode"))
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
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Card.color(mode))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .flex_1()
                                .min_w(px(220.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .line_height(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Token::Fg.color(mode))
                                        .child(st(locale, "settings.defaultDeployMode")),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(14.))
                                        .text_color(Token::FgMuted.color(mode))
                                        .child(st(locale, "settings.defaultDeployModeHint")),
                                ),
                        )
                        .child(self.deploy_choices(None, cx)),
                ),
            );
        }
        let counts = status_counts(&self.state.agent_profiles, &self.state.agent_query);
        let mut bar = div()
            .id("agent-filter-bar")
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
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode));
        bar = bar.child(
            div()
                .id("agent-search")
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
                    if self.state.agent_query.is_empty() {
                        Token::Border
                    } else {
                        Token::Edge
                    }
                    .color(mode),
                )
                .bg(Token::Input.color(mode))
                .child(crate::icons::icon(
                    "search",
                    14.0,
                    if self.state.agent_query.is_empty() {
                        Token::FgMuted
                    } else {
                        Token::Accent
                    }
                    .color(mode),
                ))
                .child(
                    crate::chrome::field::field(
                        cx,
                        "agent-search-editor",
                        &self.state.agent_query,
                        i18n::t(locale, "settings.searchAgentsPlaceholder"),
                        |page, text, _| page.state.agent_query = text,
                    )
                    .request_focus(self.focus_agent_search.take()),
                )
                .when(!self.state.agent_query.is_empty(), |el| {
                    el.child(
                        div()
                            .id("agent-search-clear")
                            .role(Role::Button)
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(move |s| s.bg(Token::AccentSoft.color(mode)))
                            .size(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .aria_label(i18n::t(locale, "common.clear").to_owned())
                            .hover(move |el| el.bg(Token::PanelHover.color(mode)))
                            .child(crate::icons::icon("x", 12., Token::FgMuted.color(mode)))
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.state.agent_query.clear();
                                page.focus_agent_search.set(true);
                                cx.notify();
                            }))
                            .test_support(),
                    )
                })
                .test_support(),
        );
        let mut pills = div()
            .id("agent-filter-pills")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(3.0))
            .h(px(36.0))
            .p(px(3.0))
            .rounded(px(999.0))
            .border_1()
            .border_color(Token::BorderSoft.color(mode))
            .bg(Token::Well.color(mode));
        for filter in [
            AgentFilter::All,
            AgentFilter::Enabled,
            AgentFilter::Disabled,
        ] {
            let selected = self.state.agent_filter == filter;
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
            pills = pills.child(
                div()
                    .id(format!("agent-filter-{}", filter.as_str()))
                    .role(Role::Tab)
                    .aria_label(format!("{} · {count}", st(locale, filter_key)))
                    .aria_selected(selected)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |s| s.border_color(Token::Accent.color(mode)))
                    .cursor_pointer()
                    .h_full()
                    .px(px(10.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(if selected {
                        Token::AccentSoftEdge.color(mode)
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .when(selected, |this| this.bg(Token::CardActive.color(mode)))
                    .text_size(px(11.0))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if selected {
                        Token::Fg.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    })
                    .child(i18n::t(locale, filter_key).to_string())
                    .child(
                        div()
                            .min_w(px(18.0))
                            .h(px(18.0))
                            .px(px(5.0))
                            .rounded(px(999.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if selected {
                                Token::AccentSoft.color(mode)
                            } else {
                                Token::Panel.color(mode)
                            })
                            .text_size(px(10.0))
                            .font_weight(if selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if selected {
                                Token::AccentFg.color(mode)
                            } else {
                                Token::FgMuted.color(mode)
                            })
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.agent_filter = filter;
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        bar = bar.child(pills.test_support());
        root = root.child(self.reveal_group(bar));
        let (rows, hidden) = visible_agent_rows(
            &self.state.agent_profiles,
            &self.state.agent_query,
            self.state.agent_filter,
            self.state.show_all_agents,
        );
        if rows.is_empty() {
            root = root.child(self.empty_agents(true, cx));
        } else {
            let shared_by_dir = shared_names_by_dir(&self.state.agent_profiles);
            let home = ss_core::infra::paths::home_dir()
                .to_string_lossy()
                .to_string();
            let mut list = div()
                .id("agent-list-card")
                .flex_shrink_0()
                .flex()
                .flex_col()
                .w_full()
                .rounded(px(16.0))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Card.color(mode))
                .overflow_hidden();
            for (index, profile) in rows.iter().enumerate() {
                let id_slug = slug(&profile.id);
                let enabled = profile.enabled;
                let key = crate::pages::settings::actions::agents::key(profile);
                let managed = self.state.managed_states.get(&key);
                let linked_count = self
                    .state
                    .linked_skills
                    .get(&profile.id)
                    .or_else(|| managed.map(|s| &s.active_skill_names))
                    .map(Vec::len)
                    .unwrap_or(profile.synced_count.round() as usize);
                let paused = pause_snapshot(managed).suspended.len();
                let expanded = self.state.expanded_agent.as_deref() == Some(profile.id.as_str());
                let paths = display_paths(profile, &home);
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
                let name = div()
                    .id(format!("agent-name-{id_slug}"))
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if enabled { Token::Fg } else { Token::FgMuted }.color(mode))
                    .child(profile.display_name.clone())
                    .test_support();
                let heading = div().flex().items_center().gap(px(8.)).child(name).when(
                    enabled && paused > 0,
                    |row| {
                        let label = i18n::tf(
                            locale,
                            "settings.managedSkillsPausedCount",
                            &[("count", &paused.to_string())],
                        );
                        row.child(
                            self.status_pill(StatusTone::Warn, label.clone(), None, false, cx)
                                .id(format!("agent-paused-{id_slug}"))
                                .aria_label(label)
                                .test_support(),
                        )
                    },
                );
                let mut identity = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(3.))
                    .child(heading);
                let detail = |kind: &str, text: String| {
                    div()
                        .id(format!("agent-{kind}-{id_slug}"))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(mode))
                        .aria_label(text.clone())
                        .tooltip(crate::chrome::tip(text.clone()))
                        .child(text)
                };
                if !paths.is_empty() {
                    identity = identity.child(
                        detail("paths", paths.join(" · "))
                            .line_height(px(13.))
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .test_support(),
                    );
                }
                if !shared.is_empty() {
                    identity = identity.child(
                        detail(
                            "shared",
                            stf(
                                locale,
                                "settings.sharedSkillsTarget",
                                &[("names", &shared.join(", "))],
                            ),
                        )
                        .line_height(px(14.))
                        .test_support(),
                    );
                }
                let icon = crate::agent_icons::agent_icon_image(
                    &profile.id,
                    mode.is_light(),
                    18.,
                    !enabled,
                )
                .unwrap_or_else(|| {
                    crate::icons::icon("bot", 18., Token::FgMuted.color(mode)).into_any_element()
                });
                let glyph = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(36.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if enabled {
                        Token::AccentSoftEdge.color(mode)
                    } else {
                        Token::Border.color(mode)
                    })
                    .bg(if enabled {
                        Token::AccentSoft.color(mode)
                    } else {
                        Token::Well.color(mode)
                    })
                    .flex_shrink_0()
                    .child(div().opacity(if enabled { 1. } else { 0.6 }).child(icon));
                let mut row = div()
                    .id(format!("agent-row-{id_slug}"))
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .w_full()
                    .px(px(18.0))
                    .py(px(13.0))
                    .flex_shrink_0()
                    .when(!last && !expanded, |this| {
                        this.border_b_1()
                            .border_color(Token::BorderSoft.color(mode))
                    })
                    .child(glyph)
                    .child(identity);
                let failed = self.agent_loads.error(&key).is_some();
                let mode_entry = self.state.deploy_mode_available && has_global_skills(profile);
                if linked_count > 0 || paused > 0 || expanded || failed || mode_entry {
                    let label = if failed && !expanded {
                        st(locale, "common.retry")
                    } else if linked_count == 0 && paused == 0 && mode_entry {
                        st(locale, "settings.agentDeployMode")
                    } else {
                        format!("{} {}", linked_count, i18n::t(locale, "settings.linked"))
                    };
                    let chip_id = profile.id.clone();
                    let chip = crate::toolbar::focus_ring(
                        div().id(format!("agent-links-{id_slug}")),
                        mode,
                    )
                    .role(Role::Button)
                    .aria_label(format!("{} · {label}", profile.display_name))
                    .aria_expanded(expanded)
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .hover(move |el| el.bg(Token::PanelHover.color(mode)))
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(if expanded {
                        Token::AccentSoftEdge.color(mode)
                    } else {
                        Token::Border.color(mode)
                    })
                    .bg(if expanded {
                        Token::AccentSoft.color(mode)
                    } else {
                        Token::Well.color(mode)
                    })
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if expanded {
                        Token::AccentFg.color(mode)
                    } else {
                        Token::Tag.color(mode)
                    })
                    .child(label)
                    .child(crate::icons::icon(
                        if expanded {
                            "chevronDown"
                        } else {
                            "chevronRight"
                        },
                        16.0,
                        if expanded {
                            Token::AccentFg
                        } else {
                            Token::FgMuted
                        }
                        .color(mode),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.expand_agent(&chip_id, cx);
                    }))
                    .test_support();
                    row = row.child(chip);
                }
                let toggle_id = profile.id.clone();
                let disabled = self.state.deploy_pending || self.state.links_pending.contains(&key);
                let track = crate::toolbar::focus_ring(
                    crate::slide_switch::track(
                        format!("agent-toggle-{id_slug}").into(),
                        enabled,
                        false,
                        mode,
                    ),
                    mode,
                )
                .tab_stop(!disabled)
                .role(Role::Switch)
                .aria_label(profile.display_name.clone())
                .aria_toggled(enabled.into())
                .when(disabled, |el| el.opacity(0.45).cursor_default())
                .when(!disabled, |el| {
                    el.on_click(cx.listener(move |this, event, _, cx| {
                        this.toggle_agent_enabled(
                            &toggle_id,
                            matches!(event, ClickEvent::Keyboard(_)),
                            cx,
                        )
                    }))
                })
                .test_support()
                .a11y_disabled(disabled);
                row = row.child(track);
                list = list.child(self.reveal_group(row));
                if expanded {
                    list = list.child(self.linked_panel(profile, last, cx));
                }
            }
            if hidden > 0 {
                let label = if self.state.show_all_agents {
                    i18n::t(locale, "settings.collapseAgentList").to_string()
                } else {
                    i18n::tf(
                        locale,
                        "settings.showRemainingAgents",
                        &[("count", &hidden.to_string())],
                    )
                };
                list = list.child(super::controls::Reveal {
                    scroll: self.scroll.clone(),
                    tab_stop: true,
                    row: div()
                        .id("agent-show-more")
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .aria_expanded(self.state.show_all_agents)
                        .focus_visible(move |s| s.bg(Token::AccentSoft.color(mode)))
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
                        .border_color(Token::BorderSoft.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::AccentFg.color(mode))
                        .child(label)
                        .child(crate::icons::icon(
                            if self.state.show_all_agents {
                                "chevronUp"
                            } else {
                                "chevronDown"
                            },
                            14.0,
                            Token::AccentFg.color(mode),
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.show_all_agents = !this.state.show_all_agents;
                            cx.notify();
                        })),
                });
            }
            root = root.child(list.test_support());
        }
        root.test_support()
    }
}
