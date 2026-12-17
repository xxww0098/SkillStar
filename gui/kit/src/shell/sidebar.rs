use super::*;

const REPOSITORY_URL: &str = "https://github.com/xxww0098/SkillStar";

fn rail_button(button: Stateful<Div>, label: &'static str, mode: ThemeMode) -> Stateful<Div> {
    button
        .cursor_pointer()
        .aria_label(label.to_string())
        .hover(move |el| el.bg(Token::PanelHover.color(mode)))
        .active(move |el| el.bg(Token::PanelActive.color(mode)))
        .tooltip(move |window, cx| component::tooltip::Tooltip::new(label).build(window, cx))
}

impl ShellView {
    pub(super) fn sidebar(
        &mut self,
        caption_right: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mode = self.mode;
        let collapsed = self.state.collapsed;
        let rail_w = if collapsed { RAIL_COLLAPSED_W } else { RAIL_W };
        let github_handlers = sidebar_github::SidebarGitHubHandlers {
            on_entry: Some(Rc::new(cx.listener(
                |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                    this.github_entry_clicked(cx);
                },
            ))),
            on_refresh: Some(Rc::new(cx.listener(
                |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                    this.github_refresh_clicked(cx);
                },
            ))),
            on_logout: Some(Rc::new(cx.listener(
                |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                    this.github_logout_clicked(cx);
                },
            ))),
        };

        let brand_tip = i18n::t(self.locale, "sidebar.openRepository");
        let brand = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .relative()
            .left(px(
                if matches!(self.state.current_page, PageId::PublisherDetail) {
                    4.0
                } else {
                    0.0
                },
            ))
            .px(px(if collapsed { 0. } else { 12. }))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .pb(px(4.0))
            .child(
                div()
                    .id("sidebar-brand-mark")
                    .cursor_pointer()
                    .aria_label(brand_tip.to_owned())
                    .tooltip(move |window, cx| {
                        component::tooltip::Tooltip::new(brand_tip).build(window, cx)
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                        cx.open_url(REPOSITORY_URL);
                    })
                    .size(px(32.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .child(match brand_icon_image() {
                        Some(image) => gpui_kit::img(move |_: &mut Window, _: &mut App| {
                            Some(Ok(image.clone()))
                        })
                        .w(px(40.0))
                        .h(px(40.0))
                        .flex_shrink_0()
                        .mt(px(-4.0))
                        .into_any_element(),
                        None => div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .child("S")
                            .into_any_element(),
                    })
                    .test_support(),
            )
            .when(!collapsed, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .child("SkillStar"),
                        )
                        .child(
                            div()
                                .relative()
                                .top(px(-4.5))
                                .text_size(px(11.0))
                                .text_color(Token::FgMuted.color(mode))
                                .child(i18n::t(self.locale, "sidebar.tagline").to_string()),
                        ),
                )
            });

        let mode_button = |id: &'static str,
                           label: &'static str,
                           target: RailMode,
                           active: bool,
                           cx: &mut Context<Self>| {
            div()
                .id(id)
                .aria_label(label.to_owned())
                .flex_1()
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .rounded(px(16.0))
                .text_size(px(11.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    Token::Fg.color(mode)
                } else {
                    Token::FgMuted.color(mode)
                })
                .cursor_pointer()
                .when(collapsed, |el| {
                    el.tooltip(move |window, cx| {
                        component::tooltip::Tooltip::new(label).build(window, cx)
                    })
                })
                .child(crate::icons::icon(
                    if target == RailMode::Skills {
                        "layoutGrid"
                    } else {
                        "users"
                    },
                    if collapsed { 16. } else { 14. },
                    if active {
                        Token::AccentFg.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    },
                ))
                .when(!collapsed, |row| row.child(label.to_string()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.set_rail_mode(target);
                    cx.notify();
                }))
                .test_support()
        };
        let reduce = cx.reduce_motion();
        let track_w = rail_w - if collapsed { 12. } else { 24. };
        let slot_w = if collapsed {
            track_w - 10.
        } else {
            (track_w - 12.) / 2.
        };
        let slot = usize::from(self.state.rail_mode == RailMode::Accounts);
        let capsule = self.mode_glide.position(
            div()
                .id("mode-switch-motion")
                .absolute()
                .w(px(slot_w))
                .h(px(32.))
                .rounded(px(16.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::SegmentSelected.color(mode)),
            "mode-glide",
            slot,
            reduce,
            move |el, index| {
                if collapsed {
                    el.top(px(4. + 34. * index)).left(px(4.))
                } else {
                    el.top(px(4.)).left(px(4. + (slot_w + 2.) * index))
                }
            },
        );
        let switcher = div()
            .relative()
            .flex()
            .w(px(track_w))
            .when(collapsed, |bar| bar.flex_col().ml(px(-2.)))
            .when(!collapsed, |bar| bar.ml(px(4.)))
            .child(capsule)
            .p(px(4.0))
            .gap(px(2.0))
            .h(px(if collapsed { 76. } else { 42. }))
            .flex_shrink_0()
            .rounded(px(21.0))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
            .child(mode_button(
                "mode-skills",
                i18n::t(self.locale, "sidebar.modeSkills"),
                RailMode::Skills,
                self.state.rail_mode == RailMode::Skills,
                cx,
            ))
            .child(mode_button(
                "mode-accounts",
                i18n::t(self.locale, "sidebar.modeAccounts"),
                RailMode::Accounts,
                self.state.rail_mode == RailMode::Accounts,
                cx,
            ));

        let mut nav = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(NAV_GAP))
            .w_full()
            .when(collapsed, |el| el.w(px(44.)).ml(px(-2.)))
            .mt(px(8.0));
        if crate::nav::nav_box_shown(self.state.current_page) {
            nav = nav.child(
                self.nav_glide.position(
                    div()
                        .id("skills-nav-box")
                        .absolute()
                        .left(px(0.))
                        .w_full()
                        .h(px(NAV_ROW_H))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::SidebarBorder.color(mode))
                        .bg(Token::PanelActive.color(mode)),
                    "nav-glide",
                    self.state.nav_slot,
                    reduce,
                    |el, index| el.top(px(crate::layout::NAV_STRIDE * index)),
                ),
            );
        }
        for item in SKILLS_NAV {
            let selected =
                crate::desktop_shell::view_menu_checked(self.state.current_page, item.id);
            let label = i18n::t(self.locale, item.label_key);
            let row = div()
                .id(item.dom_id)
                .h(px(NAV_ROW_H))
                .w_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .when(!collapsed, |el| el.gap(px(10.)).px(px(10.)))
                .when(collapsed, |el| {
                    el.justify_center().tooltip(move |window, cx| {
                        component::tooltip::Tooltip::new(label).build(window, cx)
                    })
                })
                .rounded(px(8.0))
                .text_size(px(13.0))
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
                .when(!selected, |el| {
                    el.hover(move |s| s.bg(Token::PanelHover.color(mode)))
                })
                .aria_label(label.to_string())
                .child(crate::icons::icon(
                    item.icon,
                    if collapsed { 18. } else { 16. },
                    if selected {
                        item.icon_color.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    },
                ))
                .when(!collapsed, |row| row.child(label.to_string()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.set_current_page(item.id);
                    cx.notify();
                }))
                .test_support();
            nav = nav.child(row);
        }

        let accounts_nav: AnyElement = if let Some(page) = &self.accounts_page {
            let accounts = page.read(cx);
            let state = &accounts.state;
            let mut counts = std::collections::BTreeMap::new();
            for account in &state.accounts {
                *counts.entry(account.agent.clone()).or_insert(0usize) += 1;
            }
            let rail = AccountsRailView {
                agents: state.agents.clone(),
                selected: state.selected.clone(),
                counts,
                collapsed,
            };
            accounts_rail_element(
                &rail,
                &mut self.account_glide,
                mode,
                cx,
                |this, id, cx| {
                    if let Some(page) = &this.accounts_page {
                        page.update(cx, |page, cx| {
                            page.state.select_agent(id, None);
                            page.dismiss_menu(cx);
                            cx.notify();
                        });
                    }
                },
                |this, from, to, cx| {
                    if let Some(page) = &this.accounts_page {
                        page.update(cx, |page, cx| {
                            crate::pages::accounts::order::move_agent(
                                &mut page.state.agents,
                                from,
                                to,
                            );
                            page.commit_order(cx);
                            cx.notify();
                        });
                    }
                },
            )
        } else {
            div().into_any_element()
        };
        let accounts_nav = div()
            .id("sidebar-accounts-slot")
            .min_h(px(0.))
            .overflow_y_scroll()
            .mt(px(8.))
            .when(self.state.rail_mode == RailMode::Skills, |this| {
                this.hidden()
            })
            .child(accounts_nav)
            .test_support();

        let collapse_label = i18n::t(
            self.locale,
            if collapsed {
                "sidebar.expand"
            } else {
                "sidebar.collapse"
            },
        );
        let footer = div()
            .flex()
            .flex_shrink_0()
            .when(collapsed, |bar| bar.flex_col_reverse().gap(px(2.)))
            .w_full()
            .items_center()
            .justify_between()
            .px(px(4.0))
            .pt(px(8.0))
            .pb(px(16.0))
            .border_t_1()
            .border_color(Token::Border.color(mode))
            .child(
                rail_button(div().id("sidebar-collapse"), collapse_label, mode)
                    .relative()
                    .left(px(if collapsed { 0. } else { -8. }))
                    .size(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .child(crate::icons::icon(
                        if collapsed {
                            "panelLeftOpen"
                        } else {
                            "panelLeftClose"
                        },
                        15.0,
                        Token::FgMuted.color(mode),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.collapsed = !this.state.collapsed;
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                rail_button(
                    div().id("sidebar-theme"),
                    i18n::t(self.locale, "settings.backgroundStyle"),
                    mode,
                )
                .relative()
                .left(px(if collapsed {
                    0.
                } else if self.state.current_page == PageId::PublisherDetail {
                    4.0
                } else {
                    0.0
                }))
                .size(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .child(crate::icons::icon(
                    if self.mode.is_light() { "sun" } else { "moon" },
                    15.0,
                    Token::FgMuted.color(mode),
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = this.mode.toggled();
                    this.switch_theme(next, cx);
                    cx.notify();
                }))
                .test_support(),
            )
            .child(
                rail_button(
                    div().id("sidebar-settings"),
                    i18n::t(self.locale, "sidebar.settings"),
                    mode,
                )
                .relative()
                .left(px(if collapsed {
                    0.
                } else if self.state.current_page == PageId::PublisherDetail {
                    16.0
                } else {
                    8.0
                }))
                .size(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .when(self.state.settings_open, |el| {
                    el.bg(Token::PanelActive.color(mode))
                })
                .child(crate::icons::icon(
                    "settings",
                    15.0,
                    if self.state.settings_open {
                        Token::Fg.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    },
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.open_settings();
                    cx.notify();
                }))
                .test_support(),
            );

        div()
            .flex()
            .flex_col()
            .w(px(rail_w))
            .h_full()
            .ml(px(SHELL_GAP))
            .p(px(SHELL_GAP))
            .gap(px(2.0))
            .when(caption_right == 0., |rail| {
                rail.child(
                    div()
                        .id("sidebar-top-drag")
                        .flex_shrink_0()
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                        .h(px(crate::caption::traffic_light_lane(caption_right)
                            - SHELL_GAP
                            - 1.5))
                        .w_full()
                        .test_support(),
                )
            })
            .child(brand)
            .child(switcher)
            .child(
                nav.when(self.state.rail_mode == RailMode::Accounts, |this| {
                    this.hidden()
                }),
            )
            .child(accounts_nav)
            .child(div().flex_1())
            .child(sidebar_github::sidebar_github_entry(
                &self.github_auth,
                collapsed,
                self.locale,
                mode,
                &github_handlers,
            ))
            .child(footer)
    }
}

impl ShellView {
    pub fn github_auth(&self) -> &GitHubAuthSummary {
        &self.github_auth
    }

    pub fn set_github_auth(&mut self, summary: GitHubAuthSummary) {
        self.github_auth = summary;
    }

    pub fn set_github_auth_bridge(&mut self, bridge: Rc<dyn SidebarGitHubBridge>) {
        self.github_auth_bridge = Some(bridge);
    }

    /// `sidebar-github-entry`：已连接就进共享频道；未登录或过期就发起设备授权。
    fn github_entry_clicked(&mut self, cx: &mut Context<Self>) {
        if sidebar_github::sidebar_github_is_connected(&self.github_auth) {
            self.open_channels(cx);
            crate::events::publish_request_channels_scope(());
            return;
        }
        if let Some(page) = &self.my_skills_page
            && page.read(cx).github_hosted
        {
            page.update(cx, |page, cx| page.open_github_sign_in(cx));
            return;
        }
        if self.github_auth.polling {
            self.github_poll_clicked(cx);
            return;
        }
        self.github_login_clicked(cx);
    }

    fn github_login_clicked(&mut self, cx: &mut Context<Self>) {
        let Some(bridge) = self.github_auth_bridge.clone() else {
            return;
        };
        let result = bridge.login();
        self.apply_github_auth_summary(result, cx);
    }

    /// 等待授权时再点 `sidebar-github-entry`：轮询一次 `poll_device_flow`。
    fn github_poll_clicked(&mut self, cx: &mut Context<Self>) {
        let Some(bridge) = self.github_auth_bridge.clone() else {
            return;
        };
        let result = bridge.poll();
        if result.is_err() {
            // 拒绝 / 过期 / 出错后不能一直停在「等待授权」。
            self.github_auth.polling = false;
            self.github_auth.user_code = None;
            self.github_auth.state = "signed_out".into();
        }
        self.apply_github_auth_summary(result, cx);
    }

    pub(super) fn github_refresh_clicked(&mut self, cx: &mut Context<Self>) {
        let Some(bridge) = self.github_auth_bridge.clone() else {
            return;
        };
        if self.github_refresh_busy {
            return;
        }
        if let Some(worker) = bridge.worker() {
            self.github_refresh_busy = true;
            crate::domain_task::run(
                cx,
                move || worker.refresh(),
                |shell, result, cx| {
                    shell.github_refresh_busy = false;
                    shell.apply_github_auth_summary(result, cx);
                },
            );
        } else {
            self.apply_github_auth_summary(bridge.refresh(), cx);
        }
    }

    pub(super) fn github_logout_clicked(&mut self, cx: &mut Context<Self>) {
        if self.github_refresh_busy {
            return;
        }
        let Some(bridge) = self.github_auth_bridge.clone() else {
            return;
        };
        let result = bridge.logout();
        self.apply_github_auth_summary(result, cx);
    }

    fn apply_github_auth_summary(
        &mut self,
        result: Result<GitHubAuthSummary, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(mut summary) => {
                if summary.polling && summary.user_code.is_none() {
                    summary.user_code = self.github_auth.user_code.clone();
                }
                self.github_auth = summary;
                if let Some(page) = &self.my_skills_page {
                    page.update(cx, |page, cx| {
                        page.channels_connected =
                            sidebar_github::sidebar_github_is_connected(&self.github_auth);
                        page.channels_auth_expired = self.github_auth.state == "expired";
                        page.state.github = Some(crate::pages::my_skills::state::GitHubStatus {
                            state: self.github_auth.state.clone(),
                            login: self.github_auth.login.clone(),
                        });
                        if page.channels_connected {
                            page.resume_publish_after_sign_in(cx);
                        } else {
                            page.channels.inbox.clear();
                            page.channels.orgs.clear();
                            page.channels.inbox_epoch = page.channels.inbox_epoch.wrapping_add(1);
                            page.channels.loading = false;
                            page.close_channels_modal(cx);
                        }
                        if page.state.scope
                            == crate::pages::my_skills::filters::MySkillsScope::Channels
                        {
                            page.run_channels_refresh(cx);
                        }
                        cx.notify();
                    });
                }
            }
            Err(error) => crate::events::toast(error, crate::events::ToastTone::Error),
        }
        cx.notify();
    }
}
