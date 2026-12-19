//! settings 真设置接线的集成测试：点开关 → 走真实保存 API → 落盘。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::settings::agent_connections_state::AgentProfileDto;
use ss_gui_kit::pages::settings::bridge;
use ss_gui_kit::pages::settings::sections::SettingsSectionId;
use ss_gui_kit::pages::settings::view::{SettingsPage, SettingsPageState};
use ss_gui_kit::theme::ThemeMode;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct TestDataDir {
    path: PathBuf,
}

impl TestDataDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "skillstar-settings-wiring-{}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp data dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn config_file(&self, name: &str) -> PathBuf {
        self.path.join("config").join(name)
    }
}

impl Drop for TestDataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn enter(data: &TestDataDir) -> std::sync::MutexGuard<'static, ()> {
    let guard = ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // SAFETY: 这个测试二进制里碰 SKILLSTAR_DATA_DIR 的测试都先持有 ENV_LOCK，
    // 同一时刻只有一个测试在改/读它。
    unsafe {
        std::env::set_var("SKILLSTAR_DATA_DIR", data.path());
        std::env::set_var("SKILLSTAR_HUB_DIR", data.path().join("hub"));
        std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", data.path());
        std::env::set_var("HOME", data.path());
        std::env::set_var("USERPROFILE", data.path());
    }
    ss_skills::deployment::invalidate_profile_cache();
    guard
}

/// translation 配置走 ss-core 的后台 writer 线程，写盘是异步的：轮询等它出现。
fn wait_json(path: &Path) -> serde_json::Value {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(path) {
            return serde_json::from_str(&text).expect("saved file is valid JSON");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let text = std::fs::read_to_string(path).expect("saved file exists");
    serde_json::from_str(&text).expect("saved file is valid JSON")
}

/// 等某个字段变成期望值（translation 的保存是后台线程异步落盘）。
fn wait_json_field(path: &Path, key: &str, expected: &serde_json::Value) -> serde_json::Value {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(path)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
            && value.get(key) == Some(expected)
        {
            return value;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let value = wait_json(path);
    assert_eq!(value[key], *expected);
    value
}

fn page_with_real_bridge(state: SettingsPageState) -> SettingsPage {
    let mut page = SettingsPage::new(state);
    page.set_bridge(bridge::real_bridge());
    page
}

#[gpui_kit::test]
fn settings_click_writes_gui_prefs_to_disk(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("prefs");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_real_bridge(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("ui-lang-en", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("gui_prefs.json"))["language"],
        "en"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("bg-run-toggle", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("gui_prefs.json"))["background_run"],
        true
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tray-quota-toggle", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("gui_prefs.json"))["tray_quota_enabled"],
        false
    );
    // Dock 图标那一行只在 macOS 的常规设置里。
    #[cfg(target_os = "macos")]
    {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("dock-icon-toggle", cx);
        })
        .unwrap();
        assert_eq!(
            wait_json(&dir.config_file("gui_prefs.json"))["dock_icon"],
            false
        );
    }

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("appearance-paper", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("gui_prefs.json"))["background_style"],
        "paper"
    );
    // 外观走的是整份基础字段写，不能把刚关掉的 Dock 图标写回开。
    #[cfg(target_os = "macos")]
    assert_eq!(
        wait_json(&dir.config_file("gui_prefs.json"))["dock_icon"],
        false
    );
    cx.update(|cx| assert_eq!(view.read(cx).mode, ThemeMode::Paper));
}

#[gpui_kit::test]
fn settings_click_writes_skill_updates_and_translation(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("updates");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::General,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_real_bridge(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-update-mode-auto", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.skill_updates.auto_update));
    let saved = wait_json(&dir.config_file("skill_updates.json"));
    assert_eq!(saved["auto_update"], true);
    assert_eq!(saved["interval_minutes"], 60);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-update-interval-30", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("skill_updates.json"))["interval_minutes"],
        30
    );

    view.update(cx, |page, _| {
        page.state.active_section = SettingsSectionId::Translation
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-descriptions", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.translation.translate_descriptions));
    let saved = wait_json_field(
        &dir.config_file("translation.json"),
        "translate_descriptions",
        &serde_json::Value::Bool(false),
    );
    assert_eq!(saved["translate_skill_md"], true);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-skill-md", cx);
    })
    .unwrap();
    wait_json_field(
        &dir.config_file("translation.json"),
        "translate_skill_md",
        &serde_json::Value::Bool(false),
    );
    view.update(cx, |page, _| {
        page.state.translation.llm_model = "sample-model".into();
        page.state.translation.llm_model_pinned = false;
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-engine-llm", cx);
        window.render_frame(cx);
        window.click("tran-llm-model-confirm", cx);
        window.render_frame(cx);
        assert!(window.try_find("tran-llm-model-confirm").is_none());
    })
    .unwrap();
    let saved = wait_json_field(
        &dir.config_file("translation.json"),
        "llm_model_pinned",
        &serde_json::Value::Bool(true),
    );
    assert_eq!(saved["llm_model"], "sample-model");
}

#[gpui_kit::test]
fn settings_click_writes_agent_toggle_and_deploy_mode(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("agents");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Agents,
        agent_profiles: vec![AgentProfileDto {
            id: "claude".to_string(),
            display_name: "Claude Code".to_string(),
            ..Default::default()
        }],
        deploy_mode_available: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_real_bridge(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("agent-toggle-claude", cx);
        window.click("agent-toggle-claude", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).state.agent_profiles[0].enabled));
    let profiles =
        std::fs::read_to_string(dir.config_file("profiles.toml")).expect("profiles.toml written");
    assert!(profiles.contains("claude = true"), "{profiles}");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("default-deploy-mode-copy", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        ss_skills::agents::get_default_deploy_mode(),
        ss_skills::agents::AgentDeployMode::Copy
    );
}

#[gpui_kit::test]
fn settings_click_writes_proxy_config(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("proxy");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let mut state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        ..Default::default()
    };
    state.proxy_expanded = true;
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_real_bridge(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proxy-type-button", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proxy-type-socks5", cx);
    })
    .unwrap();
    assert_eq!(
        wait_json(&dir.config_file("proxy.json"))["proxy_type"],
        "socks5"
    );

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proxy-enabled", cx);
    })
    .unwrap();
    assert_eq!(wait_json(&dir.config_file("proxy.json"))["enabled"], true);
}

#[test]
fn load_settings_state_reads_saved_settings() {
    let dir = TestDataDir::new("load");
    let _guard = enter(&dir);
    std::fs::create_dir_all(dir.path().join("config")).unwrap();
    std::fs::write(
        dir.config_file("gui_prefs.json"),
        r#"{"language":"en","background_style":"paper","background_run":true,"tray_quota_enabled":false,"dock_icon":false}"#,
    )
    .unwrap();
    std::fs::write(
        dir.config_file("skill_updates.json"),
        r#"{"auto_update":true,"interval_minutes":30}"#
    )
    .unwrap();
    std::fs::write(
        dir.config_file("translation.json"),
        r#"{"translate_descriptions":false}"#,
    )
    .unwrap();

    let state = ss_gui_kit::pages::settings::real_data::load_settings_state();
    assert_eq!(state.about, Default::default());
    assert_eq!(state.prefs.language, "en");
    assert_eq!(state.prefs.background_style, "paper");
    assert!(state.prefs.background_run);
    assert!(!state.prefs.tray_quota_enabled);
    assert!(!state.prefs.dock_icon);
    assert!(state.skill_updates.auto_update);
    assert_eq!(state.skill_updates.interval_minutes, 30.0);
    assert!(!state.translation.translate_descriptions);
    assert_eq!(state.proxy_form.port, state.proxy.port.to_string());
}

#[test]
fn dock_icon_reads_as_shown_unless_the_key_says_false() {
    let dir = TestDataDir::new("dock-icon");
    let _guard = enter(&dir);
    std::fs::create_dir_all(dir.path().join("config")).unwrap();
    let prefs = |raw: &str| {
        std::fs::write(dir.config_file("gui_prefs.json"), raw).unwrap();
        bridge::load_gui_prefs().dock_icon
    };
    // 升级上来的配置里没有这个键；类型不对也不该把图标藏起来。
    assert!(prefs(r#"{"language":"zh-CN"}"#));
    assert!(prefs(r#"{"dock_icon":"no"}"#));
    assert!(!prefs(r#"{"dock_icon":false}"#));
    assert!(prefs(r#"{"dock_icon":true}"#));
}
#[gpui_kit::test]
fn expanded_agent_controls_manage_only_the_directory_snapshot(cx: &mut TestAppContext) {
    use ss_skills::{agents, deployment};
    let dir = TestDataDir::new("managed");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let profile = agents::list_profiles()
        .into_iter()
        .find(|p| p.id == "antigravity")
        .unwrap();
    assert!(profile.global_skills_dir.starts_with(dir.path()));
    if !profile.enabled {
        agents::toggle_profile(&profile.id).unwrap();
    }
    deployment::invalidate_profile_cache();
    let hub = ss_core::infra::paths::hub_skills_dir();
    assert!(hub.starts_with(dir.path()));
    for name in ["alpha", "beta", "unlinked"] {
        let folder = hub.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: demo\n---\n# {name}\n"),
        )
        .unwrap();
        if name != "unlinked" {
            deployment::toggle_skill_for_agent(name, &profile.id, true).unwrap();
        }
    }
    let global = profile.global_skills_dir;
    let agent = AgentProfileDto {
        id: profile.id.clone(),
        display_name: profile.display_name,
        enabled: true,
        global_skills_dir: global.to_string_lossy().into_owned(),
        synced_count: 2.,
        ..Default::default()
    };
    let state = SettingsPageState {
        active_section: SettingsSectionId::Agents,
        agent_profiles: vec![
            agent.clone(),
            AgentProfileDto {
                id: "same-folder".into(),
                display_name: "Second".into(),
                ..agent
            },
        ],
        deploy_mode_available: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_real_bridge(state))
    });
    let click = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    click(cx, "agent-links-antigravity");
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.linked_skills["antigravity"],
            ["alpha", "beta"]
        )
    });
    click(cx, "agent-deploy-antigravity-copy");
    assert_eq!(
        agents::get_agent_deploy_mode_override("antigravity"),
        Some(agents::AgentDeployMode::Copy)
    );
    assert!(!ss_core::infra::fs_ops::is_link(&global.join("alpha")));
    assert!(global.join("alpha/SKILL.md").is_file());
    click(cx, "managed-skills-antigravity");
    assert!(!global.join("alpha").exists());
    cx.update(|cx| assert!(view.read(cx).state.linked_skills["same-folder"].is_empty()));
    click(cx, "agent-links-antigravity");
    click(cx, "agent-links-antigravity");
    // 暂停期间有人在原位置放了自己的技能。先仅恢复 alpha，再移走冲突项重试。
    let occupied = global.join("beta");
    std::fs::create_dir_all(&occupied).unwrap();
    std::fs::write(occupied.join("SKILL.md"), "local content").unwrap();
    click(cx, "managed-skills-antigravity");
    assert_eq!(
        std::fs::read_to_string(occupied.join("SKILL.md")).unwrap(),
        "local content"
    );
    assert!(global.join("alpha/SKILL.md").is_file());
    assert_eq!(agents::suspended_global_skill_names(&global), ["beta"]);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let state = &view.read(cx).state;
        for id in ["antigravity", "same-folder"] {
            assert_eq!(state.linked_skills[id], ["alpha"]);
            assert!(w.find(format!("agent-paused-{id}")).visible());
        }
        assert!(w.try_find("unlink-antigravity-beta").is_none());
    })
    .unwrap();
    std::fs::rename(&occupied, dir.path().join("saved-local-beta")).unwrap();
    click(cx, "managed-skills-antigravity");
    assert!(agents::suspended_global_skill_names(&global).is_empty());
    assert_eq!(
        std::fs::read_to_string(occupied.join("SKILL.md")).unwrap(),
        std::fs::read_to_string(hub.join("beta/SKILL.md")).unwrap()
    );
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.linked_skills["same-folder"],
            ["alpha", "beta"]
        )
    });
    assert!(!global.join("unlinked").exists());
    click(cx, "unlink-antigravity-beta");
    assert!(!global.join("beta").exists());
    assert!(global.join("alpha").exists());
    click(cx, "agent-deploy-antigravity-inherit");
    assert_eq!(agents::get_agent_deploy_mode_override("antigravity"), None);
    click(cx, "unlink-all-antigravity");
    assert!(!global.join("alpha").exists());
    assert!(hub.join("alpha/SKILL.md").is_file());
    cx.update(|cx| assert!(view.read(cx).state.linked_skills["same-folder"].is_empty()));
}

#[gpui_kit::test]
fn about_probes_tools_on_first_visit_and_preserves_a_newer_check(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::about_state::{ReleaseOutcome, ReleaseRecord};
    let dir = TestDataDir::new("about");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            page_with_real_bridge(SettingsPageState {
                active_section: SettingsSectionId::General,
                ..Default::default()
            })
        })
    });
    let manual = ReleaseRecord {
        last_checked_unix: 1234,
        current_version: bridge::product_version(),
        outcome: ReleaseOutcome::UpToDate,
    };
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(view.read(cx).state.about.git_status.is_none());
        w.click("settings-about", cx);
        w.render_frame(cx);
        view.update(cx, |p, cx| {
            p.state.about.release_check = Some(manual.clone());
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let snapshot = &view.read(cx).state.about;
        assert!(snapshot.git_status.is_some());
        assert_eq!(snapshot.version, bridge::product_version());
        assert_eq!(snapshot.release_check.as_ref(), Some(&manual));
        assert!(w.find("about-checks").visible());
        assert!(w.find("about-open-data").visible());
    })
    .unwrap();
}

/// GitHub 的匿名额度用完：胶囊写「稍后自动重试」，下面一行说出几点恢复，
/// 不按检查失败报。
#[gpui_kit::test]
fn about_shows_a_rate_limited_check_as_a_wait_not_a_failure(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::about_state::{ReleaseOutcome, ReleaseRecord, resets_at_label};
    let dir = TestDataDir::new("about-rate-limited");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            page_with_real_bridge(SettingsPageState {
                active_section: SettingsSectionId::General,
                ..Default::default()
            })
        })
    });
    let resets_at_unix = chrono::Local::now().timestamp() + 20 * 60;
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("settings-about", cx);
        w.render_frame(cx);
        view.update(cx, |p, cx| {
            p.state.about.release_check = Some(ReleaseRecord {
                last_checked_unix: 1234,
                current_version: bridge::product_version(),
                outcome: ReleaseOutcome::RateLimited { resets_at_unix },
            });
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("about-checks").label(), Some("稍后自动重试"));
        let line = w
            .find("about-update-rate-limited")
            .label()
            .unwrap_or_default()
            .to_owned();
        let time = resets_at_label(resets_at_unix, chrono::Local::now().timestamp());
        assert!(
            line == format!("本机网络的 GitHub 匿名接口额度（每小时 60 次）已用完，{time} 恢复后会自动重新检查。"),
            "{line}"
        );
        assert!(w.try_find("about-update-failed").is_none());
    })
    .unwrap();
}

/// 后台的版本检查（启动后、运行期间每小时）写下记录后，关于页重读的是
/// 盘上的那份，而且只认这份运行中的版本自己的：别的版本写下的不算
/// （升级刚装完时它还写着旧版本看到的答案）。
#[gpui_kit::test]
fn the_background_record_is_read_for_the_running_version_only(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::about_state::ReleaseOutcome;
    let dir = TestDataDir::new("about-background-record");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let record_path = dir.path().join("state").join("app").join("release_check.json");
    std::fs::create_dir_all(record_path.parent().unwrap()).unwrap();
    let write = |current_version: &str, reason: &str| {
        std::fs::write(
            &record_path,
            format!(
                r#"{{"last_checked_unix":1000,"current_version":"{current_version}","outcome":{{"kind":"failed","reason":"{reason}"}}}}"#
            ),
        )
        .unwrap();
    };
    let running = bridge::product_version();

    write("0.0.0", "written by the version that was just replaced");
    assert_eq!(bridge::real_bridge().release_record().unwrap(), None);

    write(&running, "GitHub answered HTTP 502");
    let record = bridge::real_bridge()
        .release_record()
        .unwrap()
        .expect("the running version's own record");
    assert_eq!(record.current_version, running);
    assert_eq!(
        record.outcome,
        ReleaseOutcome::Failed {
            reason: "GitHub answered HTTP 502".to_string()
        }
    );
}

#[gpui_kit::test]
fn agent_registry_loads_on_entry_and_refreshes_on_return(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("agents-reopen");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let mut state = ss_gui_kit::pages::settings::real_data::load_settings_state();
    assert!(state.agent_profiles.is_empty() && state.managed_states.is_empty());
    state.active_section = SettingsSectionId::General;
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            let mut page = SettingsPage::new(state);
            bridge::attach_settings_bridge(&mut page);
            page
        })
    });
    let visit = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).state.agent_profiles.is_empty()));
    visit(cx, "settings-agents");
    let was_enabled = cx.update(|cx| {
        view.read(cx)
            .state
            .agent_profiles
            .iter()
            .find(|p| p.id == "claude")
            .unwrap()
            .enabled
    });
    visit(cx, "settings-general");
    let enabled = ss_skills::agents::toggle_profile("claude").unwrap();
    assert_ne!(enabled, was_enabled);
    visit(cx, "settings-agents");
    cx.update(|cx| {
        let state = &view.read(cx).state;
        assert!(state.deploy_mode_available);
        assert_eq!(
            state
                .agent_profiles
                .iter()
                .find(|p| p.id == "claude")
                .unwrap()
                .enabled,
            enabled
        );
        assert_eq!(state.linked_skills.contains_key("claude"), enabled);
        assert!(state.links_pending.is_empty());
    });
}
