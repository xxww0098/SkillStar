//! 通用分区（外观、语言、运行与更新）和网络分区（代理、加速源的收放开关）。
//! 滑块的槽位在 [`super::controls::text_slider`]；端点胶囊是标题旁的 `meta`。

use nsh_core::prelude::*;

use crate::i18n;
use crate::pages::settings::gh_mirror_state::{self as mirror, effective_url};
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_state::{PROXY_SCHEMES, ProxyScheme};
use crate::pages::settings::settings_strings::st;
use crate::pages::settings::skill_updates_state::SKILL_UPDATE_INTERVALS;
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::{ThemeMode, Token};

use super::actions;

fn mode() -> ThemeMode {
    crate::theme::mode().get()
}

/// 通用分区：外观、语言、后台运行、托盘额度、（macOS）Dock 图标、技能更新。
pub(super) fn general_body(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let label = |key: &str| i18n::t(page.locale, key).to_owned();
    let theme = controls::preference_row(
        page,
        "settings.backgroundStyle",
        "settings.appearanceHint",
        if m.is_light() { "sun" } else { "moon" },
        StatusTone::Amber,
        false,
        m,
    )
    .child(controls::text_slider(
        cx,
        "appearance-motion",
        usize::from(!m.is_light()),
        &[
            ("appearance-paper".into(), label("settings.backgroundPaper")),
            ("appearance-current".into(), label("settings.backgroundCurrent")),
        ],
        |page, index, _cx| {
            actions::set_background_style(page, if index == 0 { "paper" } else { "current" })
        },
        m,
    ));
    let language = controls::preference_row(
        page,
        "settings.language",
        "settings.languageHint",
        "languages",
        StatusTone::Info,
        true,
        m,
    )
    .child(controls::text_slider(
        cx,
        "ui-lang-motion",
        super::normalize_selected(&page.state.prefs.language),
        &[("ui-lang-zh-CN".into(), "简体中文".into()), ("ui-lang-en".into(), "English".into())],
        |page, index, _cx| actions::set_language(page, if index == 0 { "zh-CN" } else { "en" }),
        m,
    ));
    let mut runtime = controls::preference_group(page, "settings.group.runtimeUpdates", m)
        .child(
            controls::preference_row(
                page,
                "settings.backgroundRun",
                "settings.backgroundRunHint",
                "laptop",
                StatusTone::Cyan,
                false,
                m,
            )
            .child(
                controls::setting_switch(
                    page,
                    "bg-run-toggle",
                    "settings.backgroundRun",
                    page.state.prefs.background_run,
                    m,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    actions::set_background_run(page, !page.state.prefs.background_run);
                    cx.notify();
                })),
            ),
        )
        .child(
            controls::preference_row(
                page,
                "settings.trayQuota",
                "settings.trayQuotaHint",
                "gauge",
                StatusTone::Amber,
                true,
                m,
            )
            .child(
                controls::setting_switch(
                    page,
                    "tray-quota-toggle",
                    "settings.trayQuota",
                    page.state.prefs.tray_quota_enabled,
                    m,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    actions::set_tray_quota_enabled(page, !page.state.prefs.tray_quota_enabled);
                    cx.notify();
                })),
            ),
        );
    #[cfg(target_os = "macos")]
    {
        runtime = runtime.child(
            controls::preference_row(
                page,
                "settings.dockIcon",
                "settings.dockIconHint",
                "dock",
                StatusTone::Info,
                true,
                m,
            )
            .child(
                controls::setting_switch(
                    page,
                    "dock-icon-toggle",
                    "settings.dockIcon",
                    page.state.prefs.dock_icon,
                    m,
                )
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    actions::set_dock_icon(page, !page.state.prefs.dock_icon);
                    cx.notify();
                })),
            ),
        );
    }
    let updates = &page.state.skill_updates;
    let policy = controls::preference_row(
        page,
        "settings.skillUpdates",
        "settings.skillUpdatesHint",
        "refresh",
        StatusTone::Accent,
        true,
        m,
    )
    .child(controls::text_slider(
        cx,
        "skill-update-mode-motion",
        usize::from(updates.auto_update),
        &[
            (
                "skill-update-mode-manual".into(),
                label("settings.skillUpdatesManual"),
            ),
            ("skill-update-mode-auto".into(), label("settings.skillUpdatesAuto")),
        ],
        |page, index, _cx| actions::set_skill_updates_auto_update(page, index == 1),
        m,
    ));
    runtime = runtime.child(policy);
    if updates.auto_update {
        let mut row = view()
            .test_id("skill-update-intervals")
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(6.0))
            .py(px(12.0))
            .px(px(18.0))
            .bg(Token::Well.color(m))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .child(crate::icons::icon("clock", 13.0, Token::FgMuted.color(m)))
            .child(
                view()
                    .flex_1()
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(m))
                    .child(text(label("settings.skillUpdatesInterval"))),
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
                controls::option_button(
                    &format!("skill-update-interval-{minutes}"),
                    i18n::t(page.locale, key),
                    updates.interval_minutes == f64::from(minutes),
                    m,
                )
                .accessibility_state(AccessibilityState {
                    selected: updates.interval_minutes == f64::from(minutes),
                    ..AccessibilityState::default()
                })
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    actions::set_skill_updates_interval(page, f64::from(minutes));
                    cx.notify();
                })),
            );
        }
        runtime = runtime.child(row);
    }
    view()
        .test_id("settings-general-section")
        .flex()
        .flex_col()
        .gap(px(16.0))
        .w_full()
        .child(
            controls::preference_group(page, "settings.group.appearance", m)
                .child(theme)
                .child(language),
        )
        .child(runtime)
        .into_element()
}

/// 网络分区的收放开关行：`mirror` 是加速源那一份，`false` 是代理。
pub(super) fn network_toggle(page: &SettingsPage, mirror_toggle: bool, cx: &PageCx) -> nsh_core::element::View {
    let m = mode();
    let (id, toggle, title, hint, expanded, enabled) = if mirror_toggle {
        (
            "gh-mirror-collapse",
            "gh-mirror-enabled",
            "settings.githubMirror",
            "settings.mirrorHint",
            page.state.mirror_expanded,
            page.state.mirror_config.enabled,
        )
    } else {
        (
            "proxy-collapse",
            "proxy-enabled",
            "settings.networkProxy",
            "settings.proxyHint",
            page.state.proxy_expanded,
            page.state.proxy.enabled,
        )
    };
    let (glyph, tone, endpoint) = if mirror_toggle {
        let config = &page.state.mirror_config;
        let presets = &page.state.mirror_presets;
        (
            "zap",
            StatusTone::Amber,
            effective_url(config, presets, &mirror::mirror_order(config, presets)),
        )
    } else {
        let proxy = &page.state.proxy;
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
    let (ink, bg, edge) = controls::tone_colors(tone);
    let meta = (enabled && !endpoint.is_empty()).then(|| {
        view()
            .test_id(&format!("{id}-endpoint"))
            .label(endpoint.clone())
            .max_w(px(260.0))
            .min_w(px(0.0))
            .rounded(px(7.0))
            .px(px(8.0))
            .py(px(3.0))
            .text_size(px(11.0))
            .line_height(px(14.0))
            .font_family(MONO_FONT)
            .text_color(ink.color(m))
            .bg(bg.color(m))
            .border_1()
            .border_color(edge.color(m))
            .tooltip(crate::chrome::tip(endpoint.clone()))
            .child(text(endpoint).truncate())
            .into_element()
    });
    let has_meta = meta.is_some();
    let mut header = controls::preference_row_with_meta(
        page,
        title,
        hint,
        glyph,
        tone,
        false,
        meta,
        m,
    );
    if !has_meta {
        header = header.py(px(if mirror_toggle { 16.0 } else { 14.5 }));
    }
    let mut header = crate::toolbar::focus_ring(
        header.test_id(id).cursor_pointer().gap(px(12.0)).pr(px(12.0)),
        m,
    )
    .role(AccessibilityRole::Button)
    .label(st(page.locale, title))
    .accessibility_state(AccessibilityState {
        expanded: Some(expanded),
        ..AccessibilityState::default()
    })
    .rounded_tl(px(15.0));
    if !expanded {
        header = header.rounded_bl(px(15.0));
    }
    let header = header
        .hover(move |s| s.bg(Token::PanelHover.color(m)))
        .child(crate::icons::icon(
            if expanded { "chevronDown" } else { "chevronRight" },
            14.0,
            Token::FgMuted.color(m),
        ))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            if mirror_toggle {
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
        }));
    view()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_size(px(12.0))
        .w_full()
        .overflow_hidden()
        .child(
            view()
                .flex()
                .items_center()
                .pr(px(18.0))
                .child(view().flex().flex_1().min_w(px(0.0)).child(header))
                .child(
                    controls::setting_switch(page, toggle, title, enabled, m).on_press(
                        cx.listener(move |page, cx, _event: &PressEvent| {
                            if mirror_toggle {
                                actions::set_mirror_enabled(page, !enabled);
                            } else {
                                actions::set_proxy_enabled(page, !enabled);
                            }
                            cx.notify();
                        }),
                    ),
                ),
        )
}

/// 网络分区：诊断入口与面板、代理、加速源。
pub(super) fn network_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let mut outer = view()
        .test_id("settings-network-section")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(super::doctor::doctor_action(page, cx));
    if page.state.doctor_diagnosing
        || page.state.doctor_error.is_some()
        || page.state.doctor_diagnosis.is_some()
    {
        outer = outer.child(super::doctor::doctor_panel(page, cx));
    }
    let mut root = network_toggle(page, false, cx);
    if page.state.proxy_expanded {
        root = root.child(proxy_controls(page, cx));
    }
    outer
        .child(root)
        .child(super::mirrors::mirror_body(page, cx))
        .into_element()
}

/// 代理展开区：类型下拉、主机、端口、账号、密码、绕过名单和保存读数。
fn proxy_controls(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let form = page.state.proxy_form.clone();
    let current = page.state.proxy.proxy_type;
    let column = |key: &'static str| {
        view()
            .flex()
            .flex_col()
            .min_w(px(0.0))
            .gap(px(5.0))
            .child(
                view()
                    .text_size(px(11.0))
                    .line_height(px(13.0))
                    .text_color(Token::FgMuted.color(m))
                    .child(text(st(l, key))),
            )
    };
    let menu = page.state.proxy_type_open.then(|| {
        let mut options = view()
            .test_id("proxy-type-dropdown")
            .w(px(128.0))
            .p(px(4.0))
            .flex()
            .flex_col()
            .rounded(px(8.0))
            .map(|el| crate::material::Surface::Floating.style(el, m));
        for scheme in PROXY_SCHEMES {
            let is_current = scheme == current;
            let mut item = crate::toolbar::keyboard_target(
                view().test_id(&format!("proxy-type-{}", scheme.as_str())),
                m,
            )
            .role(AccessibilityRole::Button)
            .label(scheme.as_str().to_uppercase())
            .accessibility_state(AccessibilityState {
                selected: is_current,
                ..AccessibilityState::default()
            })
            .flex()
            .items_center()
            .px(px(8.0))
            .h(px(28.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .child(view().flex_1().child(text(scheme.as_str().to_uppercase())));
            if is_current {
                item = item
                    .bg(Token::AccentSoft.color(m))
                    .text_color(Token::AccentFg.color(m))
                    .child(crate::icons::icon("check", 12.0, Token::Accent.color(m)));
            }
            options = options.child(item.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                actions::set_proxy_type(page, scheme);
                cx.notify();
            })));
        }
        options.into_element()
    });
    let trigger = crate::toolbar::keyboard_target(view().test_id("proxy-type-button"), m)
        .role(AccessibilityRole::Button)
        .label(format!(
            "{} · {}",
            st(l, "settings.proxyType"),
            current.as_str().to_uppercase()
        ))
        .accessibility_state(AccessibilityState {
            expanded: Some(page.state.proxy_type_open),
            ..AccessibilityState::default()
        })
        .h(px(36.0))
        .font_family(MONO_FONT)
        .flex()
        .items_center()
        .px(px(8.0))
        .rounded(px(10.0))
        .cursor_pointer()
        .bg(Token::Card.color(m))
        .border_1()
        .border_color(Token::Border.color(m))
        .child(view().flex_1().child(text(current.as_str().to_uppercase())))
        .child(crate::icons::icon(
            if page.state.proxy_type_open {
                "chevronDown"
            } else {
                "chevronRight"
            },
            14.0,
            Token::FgMuted.color(m),
        ))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.state.proxy_type_open = !page.state.proxy_type_open;
            cx.notify();
        }));
    // 触发器 36 高，不是工具栏控件：间隙照 Kit 的写法算（`top(38)` 减高度），是 2。
    let picker = crate::chrome::menu_at(
        trigger,
        menu,
        crate::chrome::Anchor::BottomLeft,
        crate::chrome::menu_gap(crate::chrome::Anchor::BottomLeft, 36.0),
        cx,
        |page| page.state.proxy_type_open = false,
    );
    let row = || view().flex().items_start().gap(px(12.0));
    let mut root = view()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .px(px(18.0))
        .pt(px(13.0))
        .pb(px(15.0))
        .rounded_bl(px(15.0))
        .rounded_br(px(15.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .child(
            row()
                .child(
                    column("settings.proxyType")
                        .w(px(128.0))
                        .flex_shrink_0()
                        .child(picker),
                )
                .child(
                    entry_field(page, cx, "proxy-host", "settings.proxyHost", form.host.clone(), "127.0.0.1".into(), l, m)
                        .flex_1(),
                )
                .child(
                    entry_field(page, cx, "proxy-port", "settings.proxyPort", form.port.clone(), "7897".into(), l, m)
                        .w(px(92.0))
                        .flex_shrink_0(),
                ),
        );
    if matches!(current, ProxyScheme::Socks5 | ProxyScheme::Socks5h) {
        root = root.child(
            row()
                .test_id("proxy-dns-hint")
                .p(px(10.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::InfoBorder.color(m))
                .bg(Token::InfoBg.color(m))
                .child(crate::icons::icon("info", 14.0, Token::Info.color(m)))
                .child(
                    view()
                        .flex_1()
                        .text_size(px(11.0))
                        .line_height(px(18.0))
                        .child(text(st(l, "settings.proxySocks5hHint"))),
                ),
        );
    }
    let mut root = root.child(
        row()
            .child(
                entry_field(page, cx, "proxy-user", "settings.proxyUsername", form.user.clone(), i18n::t(l, "common.optional").to_owned(), l, m)
                    .flex_1(),
            )
            .child(
                entry_field(page, cx, "proxy-pass", "settings.proxyPassword", form.pass.clone(), i18n::t(l, "common.optional").to_owned(), l, m)
                    .flex_1(),
            )
            .child(
                entry_field(
                    page,
                    cx,
                    "proxy-bypass",
                    "settings.proxyBypass",
                    form.bypass.clone(),
                    i18n::t(l, "settings.proxyBypassPlaceholder").to_owned(),
                    l,
                    m,
                )
                .flex_1(),
            ),
    );
    if let Some(status) = page.state.proxy_status.as_deref() {
        root = root.child(controls::network_status(page, "proxy-status", status, m));
    }
    root.into_element()
}

/// 代理行里的一个受控输入框（`entry` 闭包收成了函数：`&mut page` 进闭包
/// 会把整段渲染的借用钉死）。
#[allow(clippy::too_many_arguments, reason = "受控输入框要带上页面、桥通道、id、标题、值、占位与主题七样")]
fn entry_field(
    page: &mut SettingsPage,
    cx: &PageCx,
    id: &'static str,
    key: &'static str,
    value: String,
    hint: String,
    l: crate::i18n::Locale,
    m: ThemeMode,
) -> nsh_core::element::View {
    view()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .gap(px(5.0))
        .child(
            view()
                .text_size(px(11.0))
                .line_height(px(13.0))
                .text_color(Token::FgMuted.color(m))
                .child(text(st(l, key))),
        )
        .child(
            view()
                .flex()
                .items_center()
                .min_w(px(0.0))
                .h(px(36.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Card.color(m))
                .child(
                    controls::editor(page, cx, id, &value, &hint, move |page, text, _cx| {
                        on_edit(page, id, text);
                    })
                    .code_size(12.0),
                ),
        )
}

/// 代理输入框的受控 onChange：代理行清保存读数，其余字段只是草稿。
pub(super) fn on_edit(page: &mut SettingsPage, id: &'static str, text: String) {
    if id.starts_with("proxy-") {
        page.state.proxy_status = None;
    } else if id == "gh-custom-url" {
        page.state.mirror_status = None;
        page.state
            .mirror_test_results
            .remove(crate::pages::settings::gh_mirror_state::CUSTOM_ENTRY_ID);
    }
    page.state.edit_field = Some(id.into());
    page.state.edit_draft = text;
}
