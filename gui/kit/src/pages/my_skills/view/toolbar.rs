use super::*;

impl MySkillsPage {
    pub(super) fn toolbar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let refresh_hint = i18n::t(
            self.locale,
            if self.state.manual_checking {
                "toolbar.checkingUpdates"
            } else {
                "toolbar.refreshAndCheck"
            },
        )
        .to_owned();
        let scoped_count = super::super::filters::scoped_entries(
            &self.state.skills,
            &self.state.profiles,
            &self.state.query_state(),
        )
        .count();
        let mut root = div()
            .id("my-skills-toolbar")
            .min_h(px(crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT))
            .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
            .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
            .w_full()
            .flex_shrink_0()
            .ml(px(-7.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("my-skills-toolbar-drag")
                    .w(px(2.0))
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .test_support(),
            );

        let mut scope_track = div()
            .id("my-skills-scope-switch")
            .relative()
            .left(px(-4.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .h(px(32.0))
            .p(px(2.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(crate::theme::Token::Border.color(mode))
            .bg(crate::theme::Token::Well.color(mode));
        for (id, target) in [
            ("my-skills-scope-local", MySkillsScope::Local),
            ("my-skills-scope-channels", MySkillsScope::Channels),
        ] {
            let selected = self.state.scope == target;
            let scope_label = i18n::t(
                self.locale,
                if target == MySkillsScope::Local {
                    "mySkills.scopeLocal"
                } else {
                    "mySkills.scopeChannels"
                },
            );
            scope_track = scope_track.child(
                crate::toolbar::keyboard_target(div().id(id), mode)
                    .role(Role::Tab)
                    .bg(crate::theme::Token::Well.color(mode))
                    .aria_selected(selected)
                    .w(px(74.0))
                    .h(px(26.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .text_size(px(11.0))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if selected {
                        crate::theme::Token::Fg.color(mode)
                    } else {
                        crate::theme::Token::FgMuted.color(mode)
                    })
                    .border_1()
                    .border_color(if selected {
                        crate::theme::Token::Border.color(mode)
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .when(selected, |this| {
                        this.bg(crate::theme::Token::SegmentSelected.color(mode))
                    })
                    .child(crate::icons::icon(
                        if target == MySkillsScope::Local {
                            "laptop"
                        } else {
                            "users"
                        },
                        14.0,
                        if selected {
                            crate::theme::Token::AccentFg.color(mode)
                        } else {
                            crate::theme::Token::FgMuted.color(mode)
                        },
                    ))
                    .child(scope_label.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.set_scope(target);
                        if target == MySkillsScope::Channels && this.channels_bridge.is_some() {
                            this.run_channels_refresh(cx);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        root = root.child(scope_track.test_support());
        if self.state.scope == MySkillsScope::Channels {
            return root.test_support();
        }
        root = root.child(
            div()
                .id("my-skills-toolbar-divider")
                .w(px(1.0))
                .h(px(18.0))
                .ml(px(4.0))
                .mr(px(2.0))
                .bg(crate::theme::Token::BorderSoft.color(mode))
                .test_support(),
        );

        {
            root = root.child(
                crate::chrome::field::field(
                    cx,
                    "my-skills-search-editor",
                    &self.state.search_query,
                    i18n::t(self.locale, "toolbar.searchPlaceholder"),
                    |page, text, _| page.state.search_query = text,
                )
                .toolbar_search("my-skills-search", self.mode, self.locale)
                .relative()
                .left(px(-4.))
                .min_w(px(112.))
                .max_w(px(crate::toolbar::BAR_SEARCH_W))
                .flex_1()
                .flex_basis(px(112.))
                .test_support(),
            );
            let enabled = self.state.enabled_profiles();
            if !enabled.is_empty() {
                let mut strip = div()
                    .id("agent-filter-strip")
                    .flex()
                    .items_center()
                    .h(px(32.0))
                    .flex_shrink_0()
                    .p(px(2.0))
                    .gap(px(2.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(crate::theme::Token::Border.color(mode))
                    .bg(crate::theme::Token::Well.color(mode))
                    .child(
                        div()
                            .id("agent-filter-all")
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(26.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .text_size(px(11.0))
                            .text_color(if self.state.agent_filter.is_none() {
                                crate::theme::Token::Accent.color(mode)
                            } else {
                                crate::theme::Token::FgMuted.color(mode)
                            })
                            .when(self.state.agent_filter.is_none(), |this| {
                                this.bg(crate::theme::Token::AccentSoft.color(mode))
                            })
                            .child(i18n::t(self.locale, "toolbar.all").to_string())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.agent_filter = None;
                                cx.notify();
                            }))
                            .test_support(),
                    );
                let mut lane = div()
                    .id("agent-filter-lane")
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .h(px(26.0))
                    .test_support();
                for profile in enabled
                    .into_iter()
                    .take(crate::pages::my_skills::toolbar_layout::AGENT_FILTER_MAX_VISIBLE)
                {
                    let id = profile.id.clone();
                    let active = self.state.agent_filter.as_deref() == Some(id.as_str());
                    let initial = profile
                        .display_name
                        .chars()
                        .next()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".to_string());
                    let filter_icon = crate::agent_icons::agent_icon_image(
                        &profile.id,
                        mode.is_light(),
                        14.0,
                        false,
                    )
                    .unwrap_or_else(|| div().child(initial.clone()).into_any_element());
                    lane = lane.child(
                        div()
                            .id(format!("agent-filter-{id}"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.0))
                            .rounded(px(7.0))
                            .text_size(px(11.0))
                            .text_color(if active {
                                crate::theme::Token::Accent.color(mode)
                            } else {
                                crate::theme::Token::FgMuted.color(mode)
                            })
                            .when(active, |this| {
                                this.bg(crate::theme::Token::AccentSoft.color(mode))
                            })
                            .when(!active, |this| this.opacity(0.6))
                            .aria_label(profile.display_name.clone())
                            .child(filter_icon)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.agent_filter =
                                    if this.state.agent_filter.as_deref() == Some(id.as_str()) {
                                        None
                                    } else {
                                        Some(id.clone())
                                    };
                                cx.notify();
                            }))
                            .test_support(),
                    );
                }
                strip = strip.child(lane);
                root = root.child(strip.test_support());
            }
        }

        let origin_active = self.state.source_filter
            != crate::pages::my_skills::filters::SourceFilter::All
            || self.state.repo_filter.is_some();
        let show_origin =
            self.state.skills.iter().any(|skill| skill.source.is_some()) || origin_active;
        if show_origin {
            let origin_tip = format!(
                "{} · {}",
                i18n::t(self.locale, "toolbar.source"),
                crate::pages::my_skills::origin_menu::repo_label(
                    self.locale,
                    self.state.source_filter,
                    self.state.repo_filter.as_deref()
                )
            );
            root = root.child(crate::chrome::dropdown(
                div()
                    .id("my-skills-origin-trigger")
                    .tooltip(move |window, cx| {
                        component::tooltip::Tooltip::new(origin_tip.clone()).build(window, cx)
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if origin_active {
                        crate::theme::Token::AccentSoftEdge.color(mode)
                    } else {
                        crate::theme::Token::Border.color(mode)
                    })
                    .bg(if origin_active {
                        crate::theme::Token::AccentSoft.color(mode)
                    } else {
                        crate::theme::Token::Input.color(mode)
                    })
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(crate::theme::Token::Fg.color(mode))
                    .child(crate::icons::icon(
                        "layers",
                        14.0,
                        crate::theme::Token::FgMuted.color(mode),
                    ))
                    .child(origin_count(scoped_count).to_string())
                    .child(crate::icons::icon(
                        "chevronDown",
                        11.0,
                        crate::theme::Token::FgMuted.color(mode),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.origin_menu_open = !this.origin_menu_open;
                        cx.notify();
                    }))
                    .test_support(),
                self.origin_menu_open
                    .then(|| origin_panel_view::origin_panel(self, cx).into_any_element()),
                false,
                cx,
                |page| page.origin_menu_open = false,
            ));
        } else {
            root = root.child(
                div()
                    .id("my-skills-count-chip")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(crate::theme::Token::Border.color(mode))
                    .bg(crate::theme::Token::Well.color(mode))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(crate::theme::Token::Fg.color(mode))
                    .child(crate::icons::icon(
                        "layers",
                        14.0,
                        if mode.is_light() {
                            crate::theme::Token::Accent.color(mode)
                        } else {
                            crate::theme::Token::AccentFg.color(mode)
                        },
                    ))
                    .child(scoped_count.to_string())
                    .test_support(),
            );
        }
        let sort_menu = self.sort_menu_open.then(|| {
            let mut panel = div()
                .id("my-skills-sort-panel")
                .w(px(148.))
                .text_size(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(6.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(crate::theme::Token::Border.color(mode))
                .bg(crate::theme::Token::Card.color(mode));
            for option in SORT_OPTIONS {
                let selected = self.state.sort_by == option;
                panel = panel.child(
                    crate::toolbar::keyboard_target(
                        div().id(format!("sort-row-{}", option.as_str())),
                        mode,
                    )
                    .role(Role::MenuItem)
                    .aria_selected(selected)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(7.0))
                    .when(selected, |this| {
                        this.bg(crate::theme::Token::PanelActive.color(mode))
                    })
                    .child(crate::icons::icon(
                        "check",
                        14.0,
                        if selected {
                            crate::theme::Token::Fg.color(mode)
                        } else {
                            crate::theme::Token::FgFaint.color(mode)
                        },
                    ))
                    .child(i18n::t(self.locale, sort_option_label_key(option)).to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.sort_by = option;
                        this.sort_menu_open = false;
                        cx.notify();
                    }))
                    .test_support(),
                );
            }
            panel.test_support()
        });
        let sort_active = self.state.sort_by != SortOption::Smart;
        root = root.child(crate::chrome::focus::dropdown(
            "my-skills-sort-trigger-focus",
            crate::toolbar::keyboard_target(div().id("my-skills-sort-trigger"), mode)
                .role(Role::Button)
                .aria_expanded(self.sort_menu_open)
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(if sort_active {
                    crate::theme::Token::AccentSoftEdge.color(mode)
                } else {
                    crate::theme::Token::Border.color(mode)
                })
                .bg(if sort_active {
                    crate::theme::Token::AccentSoft.color(mode)
                } else {
                    crate::theme::Token::Input.color(mode)
                })
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if sort_active {
                    if mode.is_light() {
                        crate::theme::Token::Accent.color(mode)
                    } else {
                        crate::theme::Token::Fg.color(mode)
                    }
                } else {
                    crate::theme::Token::Fg.color(mode)
                })
                .aria_label(format!(
                    "{}: {}",
                    i18n::t(self.locale, "toolbar.sort"),
                    i18n::t(self.locale, sort_option_label_key(self.state.sort_by))
                ))
                .child(crate::icons::icon(
                    "arrowUpDown",
                    14.0,
                    if sort_active {
                        if mode.is_light() {
                            crate::theme::Token::Accent.color(mode)
                        } else {
                            crate::theme::Token::Fg.color(mode)
                        }
                    } else {
                        crate::theme::Token::FgMuted.color(mode)
                    },
                ))
                .child(i18n::t(self.locale, sort_option_label_key(self.state.sort_by)).to_string())
                .child(crate::icons::icon(
                    "chevronDown",
                    11.0,
                    if sort_active {
                        if mode.is_light() {
                            crate::theme::Token::Accent.color(mode)
                        } else {
                            crate::theme::Token::Fg.color(mode)
                        }
                    } else {
                        crate::theme::Token::FgMuted.color(mode)
                    },
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sort_menu_open = !this.sort_menu_open;
                    cx.notify();
                }))
                .test_support(),
            sort_menu,
            false,
            window,
            cx,
            |page| page.sort_menu_open = false,
        ));
        root = root.child(crate::caption::drag_space());

        let mut actions = div()
            .flex()
            .flex_shrink_0()
            .ml_auto()
            .items_center()
            .gap(px(8.))
            .relative()
            .left(px(7.));
        use crate::toolbar::{BarButtonTone, BarIconButtonProps, icon_action};
        let count = self.state.pending_update_count();
        let updating = self.state.busy.as_deref() == Some("update_all");
        if count > 0 || updating {
            let label = if updating {
                i18n::t(self.locale, "common.updating").to_owned()
            } else {
                i18n::tf(
                    self.locale,
                    "toolbar.updateAllHint",
                    &[("count", &count.to_string())],
                )
            };
            actions = actions.child(icon_action(
                BarIconButtonProps {
                    test_id: Some("my-skills-update-all".into()),
                    label: Some(label),
                    loading: updating,
                    disabled: self.state.busy.is_some(),
                    tone: BarButtonTone::Warn,
                    ..Default::default()
                },
                mode,
                |ink| update_icon::face("toolbar", updating, ink, cx),
                cx.listener(|this, _, _, cx| this.run_update_all(cx)),
            ));
        }
        actions = actions
            .child(icon_action(
                BarIconButtonProps {
                    test_id: Some("my-skills-import".into()),
                    label: Some(i18n::t(self.locale, "toolbar.import").to_string()),
                    ..Default::default()
                },
                mode,
                |ink| crate::icons::icon("download", 14., ink),
                cx.listener(|this, _, _, cx| {
                    this.open_import(None, false, cx);
                    cx.notify();
                }),
            ))
            .child(icon_action(
                BarIconButtonProps {
                    test_id: Some("my-skills-refresh".into()),
                    label: Some(refresh_hint),
                    loading: self.state.manual_checking,
                    ..Default::default()
                },
                mode,
                |ink| {
                    if self.state.manual_checking {
                        update_icon::spin("my-skills-refresh-spin".into(), "refresh", 14., ink, cx)
                    } else {
                        crate::icons::icon("refresh", 14., ink)
                    }
                },
                cx.listener(|this, _, _, cx| this.run_check_updates(cx)),
            ))
            .child(
                div()
                    .id("my-skills-view")
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .h(px(32.0))
                    .px(px(2.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(crate::theme::Token::Border.color(mode))
                    .bg(crate::theme::Token::Well.color(mode))
                    .child(
                        crate::toolbar::view_slot(
                            "my-skills-view-grid",
                            "layoutGrid",
                            i18n::t(self.locale, "toolbar.viewGrid").to_string(),
                            !self.state.view_list,
                            mode,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.state.view_list {
                                this.board_scroll.reset();
                                this.state.set_view_list(false);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                    )
                    .child(
                        crate::toolbar::view_slot(
                            "my-skills-view-list",
                            "list",
                            i18n::t(self.locale, "toolbar.viewList").to_string(),
                            self.state.view_list,
                            mode,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.state.view_list {
                                this.board_scroll.reset();
                                this.state.set_view_list(true);
                            }
                            cx.notify();
                        }))
                        .test_support(),
                    )
                    .test_support(),
            );
        root.child(actions).test_support()
    }
}
