use super::*;
use crate::pages::settings::actions;

impl SettingsPage {
    pub(super) fn general_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        use crate::pages::settings::parts::StatusTone;
        let label = |key| SharedString::from(i18n::t(self.locale, key).to_owned());
        let theme = self
            .preference_row(
                "settings.backgroundStyle",
                "settings.appearanceHint",
                if mode.is_light() { "sun" } else { "moon" },
                StatusTone::Amber,
                false,
            )
            .child(
                self.text_slider(
                    "appearance-motion",
                    usize::from(!mode.is_light()),
                    [
                        ("appearance-paper".into(), label("settings.backgroundPaper")),
                        (
                            "appearance-current".into(),
                            label("settings.backgroundCurrent"),
                        ),
                    ]
                    .into_iter(),
                    |page, index, cx| {
                        actions::set_background_style(
                            page,
                            if index == 0 { "paper" } else { "current" },
                            cx,
                        )
                    },
                    cx,
                ),
            );
        let language = self
            .preference_row(
                "settings.language",
                "settings.languageHint",
                "languages",
                StatusTone::Info,
                true,
            )
            .child(
                self.text_slider(
                    "ui-lang-motion",
                    normalize_selected(&self.state.prefs.language),
                    [
                        ("ui-lang-zh-CN".into(), "简体中文".into()),
                        ("ui-lang-en".into(), "English".into()),
                    ]
                    .into_iter(),
                    |page, index, _| {
                        actions::set_language(page, if index == 0 { "zh-CN" } else { "en" })
                    },
                    cx,
                ),
            );
        let mut runtime = self
            .preference_group("settings.group.runtimeUpdates")
            .child(
                self.preference_row(
                    "settings.backgroundRun",
                    "settings.backgroundRunHint",
                    "laptop",
                    StatusTone::Cyan,
                    false,
                )
                .child(
                    self.setting_switch(
                        "bg-run-toggle",
                        "settings.backgroundRun",
                        self.state.prefs.background_run,
                    )
                    .on_click(cx.listener(|page, _, _, cx| {
                        actions::set_background_run(page, !page.state.prefs.background_run);
                        cx.notify();
                    }))
                    .test_support(),
                ),
            )
            .child(
                self.preference_row(
                    "settings.trayQuota",
                    "settings.trayQuotaHint",
                    "gauge",
                    StatusTone::Amber,
                    true,
                )
                .child(
                    self.setting_switch(
                        "tray-quota-toggle",
                        "settings.trayQuota",
                        self.state.prefs.tray_quota_enabled,
                    )
                    .on_click(cx.listener(|page, _, _, cx| {
                        actions::set_tray_quota_enabled(page, !page.state.prefs.tray_quota_enabled);
                        cx.notify();
                    }))
                    .test_support(),
                ),
            );
        #[cfg(target_os = "macos")]
        {
            runtime = runtime.child(
                self.preference_row(
                    "settings.dockIcon",
                    "settings.dockIconHint",
                    "dock",
                    StatusTone::Info,
                    true,
                )
                .child(
                    self.setting_switch(
                        "dock-icon-toggle",
                        "settings.dockIcon",
                        self.state.prefs.dock_icon,
                    )
                    .on_click(cx.listener(|page, _, _, cx| {
                        actions::set_dock_icon(page, !page.state.prefs.dock_icon, cx);
                        cx.notify();
                    }))
                    .test_support(),
                ),
            );
        }
        let updates = &self.state.skill_updates;
        let policy = self
            .preference_row(
                "settings.skillUpdates",
                "settings.skillUpdatesHint",
                "refresh",
                StatusTone::Accent,
                true,
            )
            .child(
                self.text_slider(
                    "skill-update-mode-motion",
                    usize::from(updates.auto_update),
                    [
                        (
                            "skill-update-mode-manual".into(),
                            label("settings.skillUpdatesManual"),
                        ),
                        (
                            "skill-update-mode-auto".into(),
                            label("settings.skillUpdatesAuto"),
                        ),
                    ]
                    .into_iter(),
                    |page, index, _| actions::set_skill_updates_auto_update(page, index == 1),
                    cx,
                ),
            );
        runtime = runtime.child(policy);
        if updates.auto_update {
            let mut row = div()
                .id("skill-update-intervals")
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(6.))
                .py(px(12.))
                .px(px(18.))
                .bg(Token::Well.color(mode))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(crate::icons::icon("clock", 13., Token::FgMuted.color(mode)))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(Token::FgMuted.color(mode))
                        .child(label("settings.skillUpdatesInterval")),
                );
            for minutes in SKILL_UPDATE_INTERVALS {
                let key = match minutes {
                    15 => "settings.skillUpdatesEvery15",
                    30 => "settings.skillUpdatesEvery30",
                    60 => "settings.skillUpdatesEvery60",
                    360 => "settings.skillUpdatesEvery360",
                    _ => "settings.skillUpdatesEveryDay",
                };
                row = row.child(
                    self.option_button(
                        format!("skill-update-interval-{minutes}").into(),
                        i18n::t(self.locale, key),
                        updates.interval_minutes == f64::from(minutes),
                    )
                    .aria_selected(updates.interval_minutes == f64::from(minutes))
                    .on_click(cx.listener(move |page, _, _, cx| {
                        actions::set_skill_updates_interval(page, f64::from(minutes));
                        cx.notify();
                    }))
                    .test_support(),
                );
            }
            runtime = runtime.child(self.reveal_group(row));
        }
        div()
            .id("settings-general-section")
            .flex()
            .flex_col()
            .gap(px(16.))
            .w_full()
            .child(
                self.preference_group("settings.group.appearance")
                    .child(theme)
                    .child(language),
            )
            .child(runtime)
            .test_support()
    }

    pub(super) fn network_toggle(&self, mirror: bool, cx: &Context<Self>) -> Div {
        let (id, toggle, title, hint, expanded, enabled) = if mirror {
            (
                "gh-mirror-collapse",
                "gh-mirror-enabled",
                "settings.githubMirror",
                "settings.mirrorHint",
                self.state.mirror_expanded,
                self.state.mirror_config.enabled,
            )
        } else {
            (
                "proxy-collapse",
                "proxy-enabled",
                "settings.networkProxy",
                "settings.proxyHint",
                self.state.proxy_expanded,
                self.state.proxy.enabled,
            )
        };
        use crate::pages::settings::{gh_mirror_state::effective_url, parts::StatusTone};
        let (glyph, tone, endpoint) = if mirror {
            let config = &self.state.mirror_config;
            let presets = &self.state.mirror_presets;
            (
                "zap",
                StatusTone::Amber,
                effective_url(config, presets, &mirror_order(config, presets)),
            )
        } else {
            let proxy = &self.state.proxy;
            (
                "globe",
                StatusTone::Info,
                if proxy.host.is_empty() {
                    String::new()
                } else {
                    format!(
                        "{}://{}:{}",
                        proxy.proxy_type.as_str().to_ascii_uppercase(),
                        proxy.host,
                        proxy.port
                    )
                },
            )
        };
        let m = self.mode;
        let (ink, bg, edge) = Self::tone_colors(tone);
        let meta = (enabled && !endpoint.is_empty()).then(|| {
            div()
                .id(format!("{id}-endpoint"))
                .aria_label(endpoint.clone())
                .max_w(px(260.))
                .min_w(px(0.))
                .truncate()
                .rounded(px(7.))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(11.))
                .line_height(px(14.))
                .font_family(
                    gpui_kit::component::Theme::global(cx)
                        .mono_font_family
                        .clone(),
                )
                .text_color(ink.color(m))
                .bg(bg.color(m))
                .border_1()
                .border_color(edge.color(m))
                .tooltip(crate::chrome::tip(endpoint.clone()))
                .child(endpoint)
                .test_support()
                .into_any_element()
        });
        let has_meta = meta.is_some();
        let header = self
            .preference_row_with_meta(title, hint, glyph, tone, false, meta)
            .when(!has_meta, |el| el.py(px(if mirror { 16. } else { 14.5 })))
            .id(id)
            .role(Role::Button)
            .aria_label(st(self.locale, title))
            .aria_expanded(expanded)
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
            .cursor_pointer()
            .gap(px(12.))
            .pr(px(12.))
            .rounded_tl(px(15.))
            .when(!expanded, |s| s.rounded_bl(px(15.)))
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .child(crate::icons::icon(
                if expanded {
                    "chevronDown"
                } else {
                    "chevronRight"
                },
                14.,
                Token::FgMuted.color(m),
            ))
            .on_click(cx.listener(move |page, _, _, cx| {
                if mirror {
                    if expanded {
                        actions::save_mirror_config(page);
                    }
                    page.state.mirror_expanded = !expanded;
                } else {
                    if expanded
                        && page
                            .state
                            .edit_field
                            .as_deref()
                            .is_some_and(|id| id.starts_with("proxy-"))
                    {
                        actions::commit_text_edit(page);
                    }
                    page.state.proxy_expanded = !expanded;
                    page.state.proxy_type_open = false;
                }
                cx.notify();
            }))
            .test_support();
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .text_size(px(12.))
            .w_full()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .pr(px(18.))
                    .child(div().flex().flex_1().min_w(px(0.)).child(header))
                    .child(
                        self.setting_switch(toggle, title, enabled)
                            .on_click(cx.listener(move |page, _, _, cx| {
                                if mirror {
                                    actions::set_mirror_enabled(page, !enabled);
                                } else {
                                    actions::set_proxy_enabled(page, !enabled);
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    ),
            )
    }

    pub(super) fn network_status(&self, id: &'static str, status: &str) -> AnyElement {
        let saved = status == i18n::t(self.locale, "common.saved");
        let ink = if saved { Token::Ok } else { Token::Danger }.color(self.mode);
        div()
            .id(id)
            .role(Role::Status)
            .aria_label(status.to_owned())
            .w_full()
            .justify_end()
            .min_h(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(11.))
            .line_height(px(15.))
            .text_color(ink)
            .child(crate::icons::icon(
                if saved { "checkCircle" } else { "xCircle" },
                13.,
                ink,
            ))
            .child(div().min_w(px(0.)).child(status.to_owned()))
            .test_support()
            .into_any_element()
    }

    pub(super) fn network_body(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let outer = div()
            .id("settings-network-section")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.doctor_action(cx))
            .when(
                self.state.doctor_diagnosing
                    || self.state.doctor_error.is_some()
                    || self.state.doctor_diagnosis.is_some(),
                |s| s.child(self.doctor_panel(cx)),
            );
        let mut root = self.network_toggle(false, cx);
        if self.state.proxy_expanded {
            root = root.child(self.proxy_controls(window, cx));
        }
        outer.child(root).child(self.mirror_body(cx)).test_support()
    }

    fn proxy_controls(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (m, l) = (self.mode, self.locale);
        let form = &self.state.proxy_form;
        let current = self.state.proxy.proxy_type;
        let column = |key: &'static str| {
            div().flex().flex_col().min_w(px(0.)).gap(px(5.)).child(
                div()
                    .text_size(px(11.))
                    .line_height(px(13.))
                    .text_color(Token::FgMuted.color(m))
                    .child(st(l, key)),
            )
        };
        let menu = self.state.proxy_type_open.then(|| {
            let mut options = div()
                .id("proxy-type-dropdown")
                .w(px(128.))
                .p(px(4.))
                .flex()
                .flex_col()
                .bg(Token::Card.color(m))
                .border_1()
                .border_color(Token::Border.color(m))
                .rounded(px(8.));
            for scheme in PROXY_SCHEMES {
                options = options.child(
                    crate::toolbar::keyboard_target(
                        div().id(format!("proxy-type-{}", scheme.as_str())),
                        m,
                    )
                    .role(Role::MenuItem)
                    .aria_label(scheme.as_str().to_uppercase())
                    .aria_selected(scheme == current)
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .h(px(28.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(scheme == current, |s| {
                        s.bg(Token::AccentSoft.color(m))
                            .text_color(Token::AccentFg.color(m))
                    })
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .child(div().flex_1().child(scheme.as_str().to_uppercase()))
                    .when(scheme == current, |s| {
                        s.child(crate::icons::icon("check", 12., Token::Accent.color(m)))
                    })
                    .on_click(cx.listener(move |p, _, _, cx| {
                        actions::set_proxy_type(p, scheme);
                        cx.notify();
                    }))
                    .test_support(),
                );
            }
            options.test_support()
        });
        let trigger = crate::toolbar::keyboard_target(div().id("proxy-type-button"), m)
            .role(Role::Button)
            .aria_label(format!(
                "{} · {}",
                st(l, "settings.proxyType"),
                current.as_str().to_uppercase()
            ))
            .aria_expanded(self.state.proxy_type_open)
            .h(px(36.))
            .font_family(
                gpui_kit::component::Theme::global(cx)
                    .mono_font_family
                    .clone(),
            )
            .flex()
            .items_center()
            .px(px(8.))
            .rounded(px(10.))
            .cursor_pointer()
            .bg(Token::Card.color(m))
            .border_1()
            .border_color(Token::Border.color(m))
            .child(div().flex_1().child(current.as_str().to_uppercase()))
            .child(crate::icons::icon(
                if self.state.proxy_type_open {
                    "chevronDown"
                } else {
                    "chevronRight"
                },
                14.,
                Token::FgMuted.color(m),
            ))
            .on_click(cx.listener(|p, _, _, cx| {
                p.state.proxy_type_open = !p.state.proxy_type_open;
                cx.notify();
            }))
            .test_support();
        let picker = crate::chrome::focus::dropdown(
            "proxy-type-focus",
            trigger,
            menu,
            false,
            window,
            cx,
            |p| p.state.proxy_type_open = false,
        );
        let entry = |id: &'static str, key, value: &str, hint: &str| {
            column(key).child(
                self.reveal_group(
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .min_w(px(0.))
                        .h(px(36.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::Border.color(m))
                        .bg(Token::Card.color(m))
                        .when(
                            matches!(id, "proxy-host" | "proxy-port" | "proxy-bypass"),
                            |s| {
                                s.font_family(
                                    gpui_kit::component::Theme::global(cx)
                                        .mono_font_family
                                        .clone(),
                                )
                            },
                        )
                        .child(self.editor(id, value, hint, cx).code_size(12.)),
                ),
            )
        };
        let row = || div().flex().items_start().gap(px(12.));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(18.))
            .pt(px(13.))
            .pb(px(15.))
            .rounded_bl(px(15.))
            .rounded_br(px(15.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .child(
                row()
                    .child(
                        column("settings.proxyType")
                            .w(px(128.))
                            .flex_shrink_0()
                            .child(picker),
                    )
                    .child(
                        entry("proxy-host", "settings.proxyHost", &form.host, "127.0.0.1").flex_1(),
                    )
                    .child(
                        entry("proxy-port", "settings.proxyPort", &form.port, "7897")
                            .w(px(92.))
                            .flex_shrink_0(),
                    ),
            )
            .when(
                matches!(current, ProxyScheme::Socks5 | ProxyScheme::Socks5h),
                |s| {
                    s.child(
                        row()
                            .id("proxy-dns-hint")
                            .p(px(10.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(Token::InfoBorder.color(m))
                            .bg(Token::InfoBg.color(m))
                            .child(crate::icons::icon("info", 14., Token::Info.color(m)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.))
                                    .line_height(px(18.))
                                    .child(st(l, "settings.proxySocks5hHint")),
                            )
                            .test_support(),
                    )
                },
            )
            .child(
                row()
                    .child(
                        entry(
                            "proxy-user",
                            "settings.proxyUsername",
                            &form.user,
                            i18n::t(l, "common.optional"),
                        )
                        .flex_1(),
                    )
                    .child(
                        entry(
                            "proxy-pass",
                            "settings.proxyPassword",
                            &form.pass,
                            i18n::t(l, "common.optional"),
                        )
                        .flex_1(),
                    )
                    .child(
                        entry(
                            "proxy-bypass",
                            "settings.proxyBypass",
                            &form.bypass,
                            i18n::t(l, "settings.proxyBypassPlaceholder"),
                        )
                        .flex_1(),
                    ),
            )
            .when_some(self.state.proxy_status.as_deref(), |s, status| {
                s.child(self.network_status("proxy-status", status))
            })
    }
}
