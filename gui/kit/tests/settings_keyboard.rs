//! 设置页键盘路径和焦点归还。所有表单都在独立窗口内使用内存状态。
#![allow(clippy::unwrap_used, reason = "test window assertions")]
mod common;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{App, AppContext, Role, TestAppContext, Window, px, size};
use ss_gui_kit::pages::settings::{
    gh_mirror_state::MirrorPresetDto,
    sections::SettingsSectionId,
    settings_state::ProxyScheme,
    view::{SettingsPage, SettingsPageState},
};
use ss_gui_kit::shell::ShellView;

fn key(w: &mut Window, cx: &mut App, name: &str) {
    w.press(name, cx);
    w.render_frame(cx);
}

fn tabs(w: &mut Window, cx: &mut App, count: usize) {
    for _ in 0..count {
        key(w, cx, "tab");
    }
}

#[gpui_kit::test]
fn protocol_menu_contains_focus_and_restores_it_before_dismissing_settings(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("sidebar-settings", cx);
        w.render_frame(cx);
        w.click("settings-network", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        // 跨过翻译、存储、关于、面包屑、网络诊断。
        tabs(w, cx, 5);
        key(w, cx, "tab");
        let header = w.find("proxy-collapse");

        assert_eq!(header.expanded(), Some(false));
        key(w, cx, "space");
        assert_eq!(w.find("proxy-collapse").expanded(), Some(true));
        key(w, cx, "tab");
        assert_eq!(w.find("proxy-enabled").role(), Some(Role::Switch));
        assert_eq!(w.find("proxy-enabled").checked(), Some(false));
        key(w, cx, "tab");
        let trigger = "proxy-type-button";
        let original = w.focused(cx);
        key(w, cx, "enter");
        assert_eq!(w.find(trigger).expanded(), Some(true));
        let mut cycle = Vec::new();
        for item in ["http", "https", "socks5", "socks5h", "http"] {
            key(w, cx, "tab");
            let option = w.find(format!("proxy-type-{item}"));
            cycle.push(w.focused(cx));
            assert_eq!(option.role(), Some(Role::MenuItem));
            assert_eq!(option.selected(), Some(item == "http"));
        }
        assert_eq!(cycle[0], cycle[4]);
        assert!(
            cycle[..4]
                .iter()
                .enumerate()
                .all(|(i, x)| x.is_some() && !cycle[..i].contains(x))
        );
        key(w, cx, "escape");
        assert_eq!(w.focused(cx), original);
        assert_eq!(w.find(trigger).expanded(), Some(false));
        key(w, cx, "enter");
        key(w, cx, "shift-tab");
        assert_ne!(w.focused(cx), original);
        key(w, cx, "space");
        assert!(w.find("proxy-dns-hint").visible());
        assert!(w.find(trigger).label().unwrap().ends_with("SOCKS5H"));
        assert_eq!(w.focused(cx), original);
        key(w, cx, "escape");
        assert!(w.try_find("settings-dialog").is_none());
    })
    .unwrap();
}

fn network() -> SettingsPageState {
    SettingsPageState {
        active_section: SettingsSectionId::Network,
        mirror_presets: ["first", "second"]
            .into_iter()
            .map(|s| MirrorPresetDto {
                id: s.into(),
                name: s.into(),
                url: format!("https://{s}.example"),
                supports_clone: true,
            })
            .collect(),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn mirror_search_opens_the_form_and_keyboard_selects_a_source(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        query: "mirrorTest".into(),
        ..network()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("settings-result-settings.githubMirror", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.find("gh-mirror-collapse").expanded(), Some(true));
        w.click("gh-mirror-collapse", cx);
        w.render_frame(cx);
        key(w, cx, "enter");
        assert_eq!(w.find("gh-mirror-collapse").expanded(), Some(true));
        key(w, cx, "tab");
        key(w, cx, "space");
        assert!(page.read(cx).state.mirror_config.enabled);
        tabs(w, cx, 4);
        key(w, cx, "enter");
        assert_eq!(w.find("gh-entry-second").selected(), Some(true));
        assert_eq!(
            page.read(cx).state.mirror_config.preset_id.as_deref(),
            Some("second")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn busy_network_controls_reject_duplicate_requests(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        doctor_diagnosing: true,
        mirror_expanded: true,
        mirror_testing_id: Some("first".into()),
        ..network()
    };
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        for id in ["doctor-run", "gh-test-first", "gh-test-second"] {
            assert_eq!(w.find(id).disabled(), Some(true), "{id}");
        }
        w.click("gh-test-second", cx);
        assert_eq!(
            page.read(cx).state.mirror_testing_id.as_deref(),
            Some("first")
        );
        assert_eq!(w.find("gh-entry-first").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn standalone_proxy_menu_closes_on_escape_and_respects_an_outside_click(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        proxy_expanded: true,
        ..network()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("proxy-type-button", cx);
        w.render_frame(cx);
        key(w, cx, "escape");
        assert!(w.try_find("proxy-type-dropdown").is_none());
        assert_eq!(page.read(cx).state.proxy.proxy_type, ProxyScheme::Http);
        key(w, cx, "space");
        assert!(w.find("proxy-type-dropdown").visible());
        w.click("proxy-host", cx);
        w.render_frame(cx);
        assert!(w.try_find("proxy-type-dropdown").is_none());
        w.input("localhost", cx);
        w.press("enter", cx);
    })
    .unwrap();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(page.read(cx).state.proxy.host, "localhost");
    })
    .unwrap();
}

#[gpui_kit::test]
fn general_options_toggle_by_keyboard_without_reflow(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("ui-lang-zh-CN", cx);
        w.render_frame(cx);
        let r = w.find("ui-lang-en").bounds();
        key(w, cx, "tab");
        assert_eq!(w.find("ui-lang-en").bounds(), r);
        key(w, cx, "space");
        assert_eq!(page.read(cx).state.prefs.language, "en");
        assert_eq!(w.find("ui-lang-en").selected(), Some(true));
        for (id, expected) in [("bg-run-toggle", true), ("tray-quota-toggle", false)] {
            key(w, cx, "tab");
            let b = w.find(id);
            assert_eq!(b.role(), Some(Role::Switch));
            assert_eq!(b.checked(), Some(!expected));
            key(w, cx, "enter");
            assert_eq!(w.find(id).checked(), Some(expected));
            assert_eq!(w.find(id).bounds(), b.bounds());
        }
        // Dock 图标开关排在托盘额度之后，只在 macOS 画。
        #[cfg(target_os = "macos")]
        {
            key(w, cx, "tab");
            let b = w.find("dock-icon-toggle");
            assert_eq!(b.role(), Some(Role::Switch));
            assert_eq!(b.checked(), Some(true));
            key(w, cx, "enter");
            assert_eq!(w.find("dock-icon-toggle").checked(), Some(false));
            assert_eq!(w.find("dock-icon-toggle").bounds(), b.bounds());
            assert!(!page.read(cx).state.prefs.dock_icon);
        }
        // 跨到「技能更新」的分段选择器上。
        tabs(w, cx, 2);
        key(w, cx, "space");
        assert!(page.read(cx).state.skill_updates.auto_update);
        key(w, cx, "tab");
        key(w, cx, "enter");
        assert_eq!(page.read(cx).state.skill_updates.interval_minutes, 15.);
        assert_eq!(w.find("skill-update-interval-15").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn translation_scope_and_model_selection_work_without_a_mouse(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::translation_state::TranslationEngine;
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Translation,
        translation_models: (1..=18).map(|i| format!("model-{i}")).collect(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("settings-translation", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        tabs(w, cx, 4);
        for id in ["tran-descriptions", "tran-skill-md"] {
            let before = w.find(id).checked().unwrap();
            key(w, cx, "space");
            assert_eq!(w.find(id).checked(), Some(!before));
            key(w, cx, "tab");
        }
        tabs(w, cx, ss_core::translation::TRANSLATION_LANGUAGES.len() + 1);
        key(w, cx, "enter");
        assert_eq!(
            page.read(cx).state.translation.engine,
            TranslationEngine::Llm
        );
        tabs(w, cx, 4);
        let trigger = w.focused(cx);
        key(w, cx, "space");
        assert_eq!(w.find("tran-llm-model-button").expanded(), Some(true));
        tabs(w, cx, 18);
        w.render_frame(cx);
        let menu = w.find("tran-llm-model-list").bounds();
        let row = w.find("tran-llm-model-item-model-16").bounds();
        assert!(
            row.top() >= menu.top() && row.bottom() <= menu.bottom(),
            "{row:?} in {menu:?}"
        );
        assert!(row.bottom() <= w.find("settings-workbench").bounds().bottom());
        key(w, cx, "enter");
        assert_eq!(page.read(cx).state.translation.llm_model, "model-16");
        assert_eq!(w.focused(cx), trigger);
        key(w, cx, "enter");
        key(w, cx, "escape");
        assert_eq!(w.focused(cx), trigger);
        assert_eq!(w.find("tran-llm-model-button").expanded(), Some(false));
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_reveals_a_mirror_below_the_fold_before_selecting_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = network();
    state.mirror_expanded = true;
    for i in 2..11 {
        state.mirror_presets.push(MirrorPresetDto {
            id: format!("preset-{i}"),
            name: format!("Example {i}"),
            url: format!("https://mirror-{i}.example"),
            supports_clone: true,
        });
    }
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let bottom = w.find("settings-workbench").bounds().bottom();
        let id = "gh-entry-preset-10";
        assert!(w.find(id).bounds().top() > bottom);
        w.click("gh-mirror-enabled", cx);
        w.render_frame(cx);
        // 每个源的首选按钮、测速和拖动手柄各占一个 Tab 位置。
        tabs(w, cx, 31);
        w.render_frame(cx);
        let top = w.find("settings-breadcrumb-bar").bounds().bottom();
        assert!(w.find(id).bounds().bottom() <= bottom && w.find(id).bounds().top() >= top);
        key(w, cx, "enter");
        assert_eq!(
            page.read(cx).state.mirror_config.preset_id.as_deref(),
            Some("preset-10")
        );
        w.render_frame(cx);
        assert!(
            w.find(id).bounds().top() >= top && w.find(id).bounds().bottom() <= bottom,
            "selected entry should stay visible after moving to the top"
        );
    })
    .unwrap();
}
