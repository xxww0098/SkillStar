//! 设置页视图骨架的无头测试：分区导航、面包屑、搜索与结果。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
#[cfg(target_os = "macos")]
use gpui_kit::Role;
use ss_gui_kit::pages::settings::sections::SettingsSectionId;
use ss_gui_kit::pages::settings::view::{SettingsPage, SettingsPageState};

#[gpui_kit::test]
fn settings_page_nav_switch_and_breadcrumb(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-workbench").visible());
        assert_eq!(
            window.find("settings-nav-box").bounds(),
            window.find("settings-agents").bounds()
        );
        assert!(window.find("settings-agents").visible());
        assert!(window.find("settings-breadcrumb-root").visible());
        assert!(window.find("settings-breadcrumb-current").visible());
        assert!(window.find("settings-section-body").visible());
        window.click("settings-storage", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.active_section,
            SettingsSectionId::Storage
        );
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-section-body").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_page_search_results_choose_section_and_empty_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::default())
    });
    view.update(cx, |page, _| page.state.query = "deploy".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-results").visible());
        assert!(window.try_find("settings-nav-box").is_none());
        assert!(
            window
                .find("settings-result-settings.defaultDeployMode")
                .visible()
        );
        assert!(window.find("settings-search-clear").visible());
        window.click("settings-result-settings.defaultDeployMode", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.active_section,
            SettingsSectionId::Agents
        );
        assert!(view.read(cx).state.query.is_empty());
    });
    view.update(cx, |page, _| {
        page.state.query = "zzzzzz-no-such-setting".into()
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-search-empty").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn settings_general_section_controls_toggle_prefs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-general-section").visible());
        assert!(window.find("bg-run-toggle").visible());
        window.click("ui-lang-en", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.prefs.language, "en"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("bg-run-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.prefs.background_run));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("tray-quota-toggle").visible());
        window.click("tray-quota-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.prefs.tray_quota_enabled));
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn settings_general_section_toggles_the_dock_icon_after_the_tray_entry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let toggle = window.find("dock-icon-toggle");
        assert!(toggle.visible());
        assert_eq!(toggle.role(), Some(Role::Switch));
        assert_eq!(toggle.checked(), Some(true));
        assert!(
            toggle.bounds().origin.y > window.find("tray-quota-toggle").bounds().origin.y
        );
        window.click("dock-icon-toggle", cx);
        window.render_frame(cx);
        assert_eq!(window.find("dock-icon-toggle").checked(), Some(false));
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.prefs.dock_icon));
}

#[gpui_kit::test]
fn settings_network_section_proxy_controls_open_and_pick_scheme(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-network-section").visible());
        assert!(window.find("doctor-run").visible());
        window.click("proxy-collapse", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.proxy_expanded));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("proxy-host").visible());
        assert!(window.find("proxy-type-button").visible());
        assert_eq!(
            window.find("proxy-host").bounds().origin.y,
            window.find("proxy-port").bounds().origin.y
        );
        assert_eq!(
            window.find("proxy-host").bounds().origin.y,
            window.find("proxy-type-button").bounds().origin.y
        );
        assert!(window.try_find("proxy-dns-hint").is_none());
        window.click("proxy-type-button", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("proxy-type-dropdown").visible());
        window.click("proxy-type-socks5", cx);
        window.render_frame(cx);
        assert!(window.find("proxy-dns-hint").visible());
        assert!(window.try_find("proxy-type-dropdown").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.proxy.proxy_type,
            ss_gui_kit::pages::settings::settings_state::ProxyScheme::Socks5
        );
    });
}
#[gpui_kit::test]
fn settings_translation_section_controls_and_model_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Translation,
        translation_models: vec!["gpt-4o-mini".into()],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-translation-section").visible());
        assert!(window.find("tran-descriptions").visible());
        assert!(window.try_find("tran-llm-base-url").is_none());
        window.click("tran-target-ja", cx);
        window.render_frame(cx);
        window.click("tran-engine-llm", cx);
        window.render_frame(cx);
        let base = window.find("tran-llm-base-url").bounds();
        let key = window.find("tran-llm-key").bounds();
        assert_eq!(base.top(), key.top());
        assert_eq!(base.size.height, px(36.));
        assert!((base.size.width - key.size.width).abs() <= px(1.));
        assert_eq!(key.left() - base.right(), px(12.));
        assert!(window.try_find("tran-llm-key-clear").is_none());
        assert!(window.try_find("tran-llm-key-state").is_none());
        assert!(window.try_find("tran-llm-model-confirm").is_none());
        let machine = window.find("tran-engine-machine").bounds();
        let llm = window.find("tran-engine-llm").bounds();
        assert_eq!(machine.size, size(px(72.), px(32.)));
        assert_eq!(llm.left() - machine.right(), px(2.));
        assert_eq!(window.find("tran-llm-pull").bounds().size.height, px(36.));
        window.click("tran-descriptions", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let config = &view.read(cx).state.translation;
        assert!(!config.translate_descriptions);
        assert_eq!(config.target_lang, "ja");
        assert_eq!(config.engine.as_str(), "llm");
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-llm-model-button", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("tran-llm-model-menu").visible());
        assert!(window.find("tran-llm-model-item-gpt-4o-mini").visible());
        assert!(window.find("tran-llm-model-total").visible());
        window.click("tran-llm-model-search", cx);
        window.render_frame(cx);
        window.input("custom-model", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(view.read(cx).state.translation_model_query, "custom-model");
        window.render_frame(cx);
        assert!(window.try_find("tran-llm-model-item-gpt-4o-mini").is_none());
        window.click("tran-llm-model-custom-option", cx);
        window.render_frame(cx);
        assert_eq!(view.read(cx).state.translation.llm_model, "custom-model");
        window.click("tran-engine-machine", cx);
        window.render_frame(cx);
        assert!(window.try_find("tran-llm-base-url").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_storage_skeleton_then_overview_and_path_structure(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage_loading: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("storage-skeleton").is_none());
        assert!(window.try_find("storage-retry").is_none());
        assert!(window.find("storage-overview").visible());
        assert_eq!(window.find("storage-clean").disabled(), Some(true));
        assert!(window.try_find("storage-total").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(299));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("storage-skeleton").is_none());
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("storage-skeleton").visible());
        assert!(window.find("storage-skel-total").visible());
        assert!(window.find("storage-skel-bar").visible());
        assert!(window.find("storage-skel-meta").visible());
        let bar = window.find("storage-skel-bar").bounds().size.width;
        for (id, ratio) in [("storage-skel-total", 0.36), ("storage-skel-meta", 0.62)] {
            assert!((window.find(id).bounds().size.width - bar * ratio).abs() <= px(1.));
        }
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state.storage_loading = false;
        page.state.storage = Some(
            ss_gui_kit::pages::settings::storage_state::StorageOverviewDto {
                config_bytes: 83000.,
                hub_bytes: 32313740.,
                local_bytes: 4147140.,
                cache_bytes: 47981123.,
                data_root_path: "~/Demo".into(),
                hub_root_path: "~/Demo/hub".into(),
                is_hub_under_data: true,
                ..Default::default()
            },
        );
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("storage-breakdown").visible());
        assert!(window.try_find("storage-intake").is_none());
        assert!(window.try_find("storage-health").is_none());
        let total = window.find("storage-total");
        assert_eq!(total.label(), Some("76.65 MB"));
        assert!(
            window.find("storage-path-toggle").bounds().bottom()
                <= window.find("storage-overview").bounds().top()
        );
        assert!(total.bounds().bottom() < window.find("storage-breakdown").bounds().top());
        assert!(window.find("storage-part-config").bounds().size.width >= px(3.));
        let delete = window.find("storage-del-hub").bounds();
        let open = window.find("storage-open-hub").bounds();
        assert_eq!(delete.size, size(px(30.), px(30.)));
        assert_eq!(open.left() - delete.right(), px(6.));
        assert_eq!(open.size, delete.size);
        assert!(
            window
                .find("storage-detail-hub")
                .label()
                .unwrap()
                .contains("30.82 MB")
        );
        window.click("storage-path-toggle", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("storage-path-structure").visible());
        assert!(window.find("storage-clean").visible());
        let data = window.find("storage-path-storageSourceData");
        let hub = window.find("storage-path-storageSourceHub");
        assert_eq!(data.label(), Some("~/Demo"));
        assert_eq!(hub.label(), Some("~/Demo/hub"));
        assert!(data.bounds().right() < hub.bounds().left());
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_about_section_shows_its_actions(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::about_state::{
        GitStatus, InstallInstruction, ReleaseOutcome, ReleaseRecord,
    };
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::About,
        about: ss_gui_kit::pages::settings::about_state::AboutSnapshot {
            version: "9.9.9".into(),
            data_root: "/data".into(),
            gh_install_command: Some("demo-gh".into()),
            git_status: Some(GitStatus::NotInstalled {
                os: "Demo".into(),
                download_url: "https://example.test".into(),
                install_instructions: vec![InstallInstruction {
                    label: "demo".into(),
                    command: "demo-git".into(),
                }],
            }),
            release_check: Some(ReleaseRecord {
                last_checked_unix: 0,
                current_version: "9.9.9".into(),
                outcome: ReleaseOutcome::Available {
                    tag: "v10".into(),
                    name: "demo".into(),
                    url: String::new(),
                    notes: "test".into(),
                    published_at: "2026-12-01T00:00:00Z".into(),
                    asset_name: String::new(),
                    asset_url: String::new(),
                    asset_size: 0,
                    asset_sha256: String::new(),
                },
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-about-section").visible());
        assert!(window.find("about-check-update").visible());
        assert!(window.find("about-open-data").visible());
        assert!(window.find("git-install").visible());
        assert!(window.find("gh-install").visible());
        assert_eq!(window.find("about-env").label(), Some("v9.9.9"));
        assert_eq!(window.find("about-release-name").label(), Some("demo"));
        assert!(
            window
                .find("about-published")
                .label()
                .unwrap()
                .contains("2026-12-01")
        );
        assert!(window.find("about-no-asset").visible());
        assert!(window.try_find("about-download").is_none());
        assert!(window.find("about-view-release").visible());
        for (id, value) in [
            ("copy-git-command-0", "demo-git"),
            ("copy-gh-command", "demo-gh"),
        ] {
            window.click(id, cx);
            window.render_frame(cx);
            assert!(window.find(format!("{id}-copied")).visible());
            assert_eq!(
                cx.read_from_clipboard().and_then(|v| v.text()).as_deref(),
                Some(value)
            );
        }
    })
    .unwrap();
    view.update(cx, |page, cx| {
        if let Some(ReleaseRecord {
            outcome:
                ReleaseOutcome::Available {
                    name,
                    tag,
                    notes,
                    asset_name,
                    asset_url,
                    ..
                },
            ..
        }) = page.state.about.release_check.as_mut()
        {
            *name = tag.clone();
            *notes = "Release notes. ".repeat(128);
            *asset_name = "demo.dmg".into();
            *asset_url = "https://example.test/demo.dmg".into();
        }
        cx.notify();
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("about-release-name").is_none());
        assert!(w.try_find("about-no-asset").is_none());
        assert!(
            w.find("about-published")
                .label()
                .unwrap()
                .contains("demo.dmg")
        );
        let notes = w.find("about-release-notes").bounds();
        assert!(notes.size.height <= px(72.));
        assert!(notes.bottom() <= w.find("about-published").bounds().top());
        assert!(
            w.find("about-download").bounds().right()
                < w.find("about-view-release").bounds().left()
        );
    })
    .unwrap();
}
#[gpui_kit::test]
fn settings_general_skill_updates_toggle_and_interval_choice(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        skill_updates: ss_gui_kit::pages::settings::skill_updates_state::SkillUpdatesDto {
            auto_update: true,
            interval_minutes: 60.0,
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-update-mode-auto").visible());
        assert!(window.find("skill-update-interval-60").visible());
        window.click("skill-update-interval-30", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.skill_updates.interval_minutes, 30.0));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-update-mode-manual", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.skill_updates.auto_update));
}
#[gpui_kit::test]
fn settings_agents_section_filter_show_more_and_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let profiles: Vec<ss_gui_kit::pages::settings::agent_connections_state::AgentProfileDto> = (0
        ..12)
        .map(
            |i| ss_gui_kit::pages::settings::agent_connections_state::AgentProfileDto {
                id: format!("agent{i}"),
                display_name: format!("Agent {i}"),
                enabled: i % 2 == 0,
                global_skills_dir: format!("/tmp/agent{i}"),
                ..Default::default()
            },
        )
        .collect();
    let mut managed = std::collections::BTreeMap::new();
    managed.insert(
        "/tmp/agent0".to_string(),
        ss_gui_kit::pages::settings::agent_connections_state::ManagedStateDto {
            active_skill_names: vec!["x".into()],
            ..Default::default()
        },
    );
    let state = SettingsPageState {
        active_section: SettingsSectionId::Agents,
        agent_profiles: profiles,
        managed_states: managed,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-agents-section").visible());
        assert!(window.find("agent-filter-bar").visible());
        assert_eq!(window.find("agent-search").bounds().size.width, px(510.0));
        assert!(window.find("agent-row-agent0").visible());
        assert!(window.try_find("managed-skills-agent0").is_none());
        window.click("agent-links-agent0", cx);
        window.render_frame(cx);
        assert!(window.find("managed-skills-agent0").visible());
        assert!(window.find("unlink-agent0-x").visible());
        assert!(window.try_find("agent-show-more").is_some());
    })
    .unwrap();
    view.update(cx, |page, _| page.state.show_all_agents = true);
    cx.update(|cx| assert!(view.read(cx).state.show_all_agents));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("agent-filter-disabled", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.agent_filter,
            ss_gui_kit::pages::settings::agent_connections_state::AgentFilter::Disabled
        )
    });
}
#[gpui_kit::test]
fn settings_network_mirror_collapse_and_entry_ids(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        mirror_presets: vec![
            ss_gui_kit::pages::settings::gh_mirror_state::MirrorPresetDto {
                id: "p1".into(),
                name: "P1".into(),
                url: "https://p1".into(),
                supports_clone: true,
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("gh-mirror-collapse").visible());
        window.click("gh-mirror-collapse", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.mirror_expanded));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("gh-mirror-section").visible());
        assert!(window.find("gh-entry-p1").visible());
        assert!(window.find("gh-grip-p1").visible());
        assert!(window.find("gh-url-p1").visible());
        assert!(window.find("gh-test-p1").visible());
        assert!(window.find("gh-slot-p1").visible());
        assert!(window.find("gh-notice").visible());
        assert!(window.find("gh-primary").visible());
        assert!(window.try_find("gh-custom-url").is_none());
        window.click("gh-entry-custom", cx);
        window.render_frame(cx);
        assert!(window.find("gh-custom-url").visible());
        assert!(
            window.find("gh-entry-custom").bounds().origin.y
                < window.find("gh-entry-p1").bounds().origin.y
        );
        window.click("gh-entry-p1", cx);
        window.render_frame(cx);
        assert!(window.try_find("gh-custom-url").is_none());
        assert_eq!(
            view.read(cx).state.mirror_config.preset_id.as_deref(),
            Some("p1")
        );
    })
    .unwrap();
}
#[gpui_kit::test]
fn settings_storage_backups_and_residual_ids(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(ss_gui_kit::pages::settings::storage_state::StorageOverviewDto::default()),
        storage_backups: vec![ss_gui_kit::pages::settings::storage_state::BackupEntryDto {
            id: "my skill/x".into(),
            skill_name: "My".into(),
            size_bytes: 144152.,
            called: Some("demo".into()),
            ..Default::default()
        }],
        disallow_junction: vec!["agent-0".into()],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("storage-backups-count").label(),
            Some("1 · 140.77 KB")
        );
        assert!(
            window
                .find("backup-called-my-skill-x")
                .label()
                .unwrap()
                .contains("demo")
        );
        assert!(window.find("backup-reason-my-skill-x").label().is_some());
        assert!(window.try_find("storage-backups-clear").is_some());
        assert!(window.try_find("backup-row-my-skill-x").is_some());
        assert!(window.try_find("backup-reveal-my-skill-x").is_some());
        assert!(window.try_find("backup-restore-my-skill-x").is_some());
        assert!(window.try_find("storage-open-hub").is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn storage_health_limits_intake_and_only_enables_actionable_items(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::storage_state::{IntakeItemDto, StorageOverviewDto};
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(StorageOverviewDto {
            hub_bytes: 60.,
            local_bytes: 20.,
            cache_bytes: 40.,
            config_bytes: 0.,
            intake: (0..9)
                .map(|i| IntakeItemDto {
                    agent_id: "agent".into(),
                    skill: format!("demo{i}"),
                    kind: "conflict".into(),
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(950.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("storage-health").visible());
        assert!(w.find("storage-intake-preview").visible());
        assert!(w.try_find("storage-intake").is_none());
        assert!(w.try_find("storage-intake-row-7").is_some());
        assert!(w.try_find("storage-intake-row-8").is_none());
        assert!(w.try_find("storage-part-config").is_none());
        let hub = w.find("storage-part-hub").bounds();
        let cache = w.find("storage-part-cache").bounds();
        let local = w.find("storage-part-local").bounds();
        // 同比重分段的边缘分别对齐到物理像素，允许半个逻辑点的取整差。
        assert!((hub.size.width - cache.size.width).abs() <= px(0.5));
        assert_eq!(cache.left() - hub.right(), px(2.));
        assert_eq!(local.left() - cache.right(), px(2.));
        assert!((hub.size.width - local.size.width * 2.).abs() <= px(1.));
        view.update(cx, |page, cx| {
            page.state.storage.as_mut().unwrap().intake[8].kind = "relink".into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.find("storage-intake").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shared_pause_counts_and_linked_panel_match_the_same_snapshot(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::agent_connections_state::{AgentProfileDto, ManagedStateDto};
    cx.update(gpui_kit::init);
    let mut state = SettingsPageState {
        active_section: SettingsSectionId::Agents,
        expanded_agent: Some("codex".into()),
        deploy_mode_available: true,
        ..Default::default()
    };
    state.prefs.language = "en".into();
    for id in ["codex", "cursor", "disabled"] {
        state.agent_profiles.push(AgentProfileDto {
            id: id.into(),
            display_name: id.into(),
            enabled: id != "disabled",
            global_skills_dir: "/shared".into(),
            ..Default::default()
        });
    }
    state.managed_states.insert(
        "/shared".into(),
        ManagedStateDto {
            active_skill_names: vec!["one".into()],
            suspended_skill_names: vec!["two".into(), "two".into(), "three".into()],
        },
    );
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("agent-paused-codex").label(), Some("2 paused"));
        assert_eq!(w.find("agent-paused-cursor").label(), Some("2 paused"));
        assert!(w.try_find("agent-paused-disabled").is_none());
        assert_eq!(
            w.find("managed-status-codex").label(),
            Some("2 paused · 1 still active")
        );
        assert_eq!(
            w.find("agent-deploy-codex-choices").bounds().size.height,
            px(38.)
        );
        assert_eq!(w.find("unlink-codex-one").bounds().size.height, px(18.));
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state
            .managed_states
            .get_mut("/shared")
            .unwrap()
            .active_skill_names
            .clear()
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("managed-status-codex").label(), Some("2 paused"));
        assert!(w.try_find("unlink-all-codex").is_none());
        assert!(w.find("agent-links-cursor").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn search_reveals_the_selected_row_below_the_fold(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = SettingsPageState {
        query: "skillUpdates".into(),
        ..Default::default()
    };
    state.prefs.language = "en".into();
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(320.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("settings-result-settings.skillUpdates").label(),
            Some("General / Skill Updates")
        );
        w.click("settings-result-settings.skillUpdates", cx);
        w.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert!(view.read(cx).state.query.is_empty());
        assert_eq!(
            w.find("settings-breadcrumb-current").label(),
            Some("General")
        );
        let item = w.find("skill-update-mode-auto").bounds();
        assert!(
            item.origin.y >= px(48.) && item.bottom() <= px(320.),
            "{item:?}"
        );
        w.click("settings-breadcrumb-root", cx);
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("settings-result-settings.storage").label(),
            Some("Storage / Storage")
        );
    })
    .unwrap();
}
