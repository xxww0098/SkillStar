//! settings 余项接线的集成测试：文本输入、关于/诊断/LLM 桥、存储动作。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::settings::about_state::{ReleaseOutcome, ReleaseRecord};
use ss_gui_kit::pages::settings::bridge::SettingsBridge;
use ss_gui_kit::pages::settings::gh_mirror_state::MirrorPresetDto;
use ss_gui_kit::pages::settings::network_doctor_state::{DiagnosisDto, HostCheckDto};
use ss_gui_kit::pages::settings::sections::SettingsSectionId;
use ss_gui_kit::pages::settings::storage_state::{
    BackupEntryDto, CacheCleanDto, ClearBackupsReportDto, ForceDeleteReportDto, IntakePreviewDto, RepairApplyDto,
    RepairPreviewDto, StorageOverviewDto,
};
use ss_gui_kit::pages::settings::view::{SettingsPage, SettingsPageState};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct TestDataDir {
    path: PathBuf,
}

impl TestDataDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "skillstar-settings-residual-{}-{label}",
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

#[derive(Default)]
struct FakeBridge {
    calls: RefCell<Vec<String>>,
    link_error: RefCell<Option<String>>,
    link_snapshot: RefCell<ss_gui_kit::pages::settings::agent_connections_state::ManagedStateDto>,
    backups: RefCell<Vec<BackupEntryDto>>,
    backup_error: RefCell<Option<String>>,
    backup_reads: std::cell::Cell<usize>,
    overview_reads: std::cell::Cell<usize>,
    preview: RefCell<Option<Result<Vec<String>, String>>>,
    async_preview: bool,
    release: Option<ReleaseRecord>,
    diagnosis: Option<DiagnosisDto>,
    proxy_error: Option<String>,
    models: Vec<String>,
}

impl FakeBridge {
    fn recorded(&self, name: &str) -> bool {
        self.calls.borrow().iter().any(|call| call == name)
    }
}

impl SettingsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn SettingsBridge + Send>> {
        if !self.async_preview {
            return None;
        }
        Some(Box::new(Self {
            preview: self.preview.clone(),
            ..Default::default()
        }))
    }

    fn save_prefs(
        &self,
        _: &ss_gui_kit::pages::settings::settings_state::PrefsDto,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push("save_prefs".to_string());
        Ok(())
    }
    fn save_tray_quota_enabled(&self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn save_proxy(
        &self,
        _: &ss_gui_kit::pages::settings::settings_state::ProxyDto,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push("save_proxy".into());
        self.proxy_error.clone().map_or(Ok(()), Err)
    }
    fn save_skill_updates(
        &self,
        _: &ss_gui_kit::pages::settings::skill_updates_state::SkillUpdatesDto,
    ) -> Result<(), String> {
        Ok(())
    }
    fn save_translation(
        &self,
        _: &ss_gui_kit::pages::settings::translation_state::TranslationConfigDto,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push("save_translation".to_string());
        Ok(())
    }
    fn toggle_profile(&self, _: &str) -> Result<bool, String> {
        Ok(true)
    }
    fn deploy(
        &self,
        _: &ss_gui_kit::pages::settings::bridge::ModeChange,
    ) -> Result<ss_skills::deployment::ReconcileModeReport, String> {
        Ok(Default::default())
    }
    fn links(
        &self,
        agent: &str,
        _: bool,
        command: ss_gui_kit::pages::settings::bridge::LinkCommand,
    ) -> Result<ss_gui_kit::pages::settings::bridge::LinkResult, String> {
        self.calls
            .borrow_mut()
            .push(format!("links:{agent}:{command:?}"));
        if let Some(error) = self.link_error.borrow().clone() {
            return Err(error);
        }
        Ok(ss_gui_kit::pages::settings::bridge::LinkResult {
            snapshot: self.link_snapshot.borrow().clone(),
            ..Default::default()
        })
    }
    fn save_mirror_config(
        &self,
        _: &ss_gui_kit::pages::settings::gh_mirror_state::MirrorConfigDto,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push("save_mirror_config".into());
        Ok(())
    }
    fn storage_overview(&self) -> Result<StorageOverviewDto, String> {
        self.overview_reads.set(self.overview_reads.get()+1);
        Ok(StorageOverviewDto::default())
    }
    fn clear_all_caches(&self) -> Result<CacheCleanDto, String> {
        self.calls.borrow_mut().push("clear_all_caches".to_string());
        Ok(CacheCleanDto {
            repos_removed: 1,
            history_cleared: 2,
        })
    }
    fn preview_skill_repair(&self) -> Result<RepairPreviewDto, String> {
        Ok(RepairPreviewDto {
            issues: 1,
            steps: vec!["fix".to_string()],
            untouched: vec![],
        })
    }
    fn apply_skill_repair(&self) -> Result<RepairApplyDto, String> {
        Ok(RepairApplyDto {
            applied: 1,
            failed: vec![],
        })
    }
    fn preview_agent_intake(&self) -> Result<IntakePreviewDto, String> {
        Ok(IntakePreviewDto {
            steps: vec![],
            reported: vec![],
            would_apply: 0,
        })
    }
    fn apply_agent_intake(&self) -> Result<RepairApplyDto, String> {
        Ok(RepairApplyDto {
            applied: 0,
            failed: vec![],
        })
    }
    fn preview_force_delete_installed_skills(&self) -> Result<Vec<String>, String> {
        self.preview.borrow().clone().unwrap_or_else(|| Ok(vec![]))
    }
    fn uninstall_previewed_skills(
        &self,
        confirmed: Vec<String>,
    ) -> Result<Option<ForceDeleteReportDto>, String> {
        if self.preview_force_delete_installed_skills()? != confirmed {
            return Ok(None);
        }
        self.calls.borrow_mut().push("uninstall-previewed".into());
        Ok(Some(Default::default()))
    }
    fn force_delete_repo_caches(&self) -> Result<usize, String> {
        self.calls.borrow_mut().push("delete-caches".to_string());
        Ok(0)
    }
    fn list_backups(&self) -> Result<Vec<BackupEntryDto>, String> {
        self.backup_reads.set(self.backup_reads.get()+1);
        if let Some(error)=self.backup_error.borrow().clone() {
            return Err(error);
        }
        Ok(self.backups.borrow().clone())
    }
    fn restore_backup(&self, id: &str) -> Result<String, String> {
        Ok(id.to_string())
    }
    fn clear_all_backups(&self) -> Result<ClearBackupsReportDto, String> {
        self.calls.borrow_mut().push("clear_all_backups".into());
        let removed_count = self.backups.take().len();
        Ok(ClearBackupsReportDto {
            removed_count,
            freed_bytes: 1024,
        })
    }
    fn about_snapshot(
        &self,
    ) -> Result<ss_gui_kit::pages::settings::about_state::AboutSnapshot, String> {
        Ok(Default::default())
    }
    fn run_release_check(&self) -> Result<ReleaseRecord, String> {
        self.calls
            .borrow_mut()
            .push("run_release_check".to_string());
        self.release.clone().ok_or_else(|| "no release".to_string())
    }
    fn release_record(&self) -> Result<Option<ReleaseRecord>, String> {
        Ok(self.release.clone())
    }
    fn diagnose_network(&self) -> Result<DiagnosisDto, String> {
        self.calls.borrow_mut().push("diagnose_network".to_string());
        self.diagnosis
            .clone()
            .ok_or_else(|| "no diagnosis".to_string())
    }
    fn save_llm_key(&self, _: &str) -> Result<(), String> {
        self.calls.borrow_mut().push("save_llm_key".to_string());
        Ok(())
    }
    fn pull_llm_models(&self, _: &str) -> Result<Vec<String>, String> {
        self.calls.borrow_mut().push("pull_llm_models".to_string());
        Ok(self.models.clone())
    }
    fn test_mirror(&self, address: &str) -> Result<u64, String> {
        self.calls
            .borrow_mut()
            .push(format!("test_mirror:{address}"));
        Ok(7)
    }
}

fn page_with_fake(state: SettingsPageState, fake: Rc<FakeBridge>) -> SettingsPage {
    let mut page = SettingsPage::new(state);
    page.set_bridge(fake);
    page
}

#[gpui_kit::test]
fn about_doctor_and_llm_buttons_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge {
        release: Some(ReleaseRecord {
            last_checked_unix: 1,
            current_version: "0.2.1".to_string(),
            outcome: ReleaseOutcome::UpToDate,
        }),
        diagnosis: Some(DiagnosisDto {
            proxy_enabled: false,
            proxy_type: None,
            checks: vec![HostCheckDto {
                id: "github".to_string(),
                ..Default::default()
            }],
            recommendations: vec![],
        }),
        models: vec!["m1".to_string(), "m2".to_string()],
        ..Default::default()
    });
    let state = SettingsPageState {
        active_section: SettingsSectionId::About,
        llm_key_saved: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("about-check-update", cx);
    })
    .unwrap();
    assert!(fake.recorded("run_release_check"));
    cx.update(|cx| assert!(view.read(cx).state.about.release_check.is_some()));
    cx.update(|cx| assert!(!view.read(cx).state.about_checking));

    view.update(cx, |page, _| {
        page.state.active_section = SettingsSectionId::Network
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("doctor-run", cx);
    })
    .unwrap();
    assert!(fake.recorded("diagnose_network"));
    cx.update(|cx| {
        assert_eq!(
            view.read(cx)
                .state
                .doctor_diagnosis
                .as_ref()
                .unwrap()
                .checks
                .len(),
            1
        )
    });

    view.update(cx, |page, _| {
        page.state.active_section = SettingsSectionId::Translation
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-engine-llm", cx);
        window.render_frame(cx);
        window.click("tran-llm-pull", cx);
    })
    .unwrap();
    assert!(fake.recorded("pull_llm_models"));
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.translation_models,
            vec!["m1".to_string(), "m2".to_string()]
        );
    });
    cx.update(|cx| assert!(view.read(cx).state.translation_model_menu_open));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("tran-llm-key-clear", cx);
    })
    .unwrap();
    assert!(fake.recorded("save_llm_key"));
    cx.update(|cx| assert!(!view.read(cx).state.llm_key_saved));

    view.update(cx, |page, _| {
        page.state.active_section = SettingsSectionId::Network;
        page.state.mirror_expanded = true;
        page.state.mirror_presets = vec![MirrorPresetDto {
            id: "p1".to_string(),
            name: "P1".to_string(),
            url: "https://p1.example".to_string(),
            supports_clone: true,
        }];
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("gh-test-p1", cx);
    })
    .unwrap();
    assert!(fake.recorded("test_mirror:https://p1.example"));
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.mirror_test_results.get("p1"),
            Some(&Ok(7u64))
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("gh-entry-custom", cx);
        window.render_frame(cx);
        window.click("gh-custom-url", cx);
        window.render_frame(cx);
        window.input("https://custom.example", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("gh-test-custom", cx);
    })
    .unwrap();
    assert!(fake.recorded("test_mirror:https://custom.example"));
    cx.update(|cx| {
        let state = &view.read(cx).state;
        assert_eq!(
            state.mirror_config.custom_url.as_deref(),
            Some("https://custom.example")
        );
        assert_eq!(state.mirror_config.preset_id, None);
        assert_eq!(state.mirror_test_results.get("custom"), Some(&Ok(7)));
    });
}

#[gpui_kit::test]
fn proxy_text_field_edit_commits_through_real_bridge(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("proxy-edit");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let mut state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        ..Default::default()
    };
    state.proxy_expanded = true;
    let mut page = SettingsPage::new(state);
    page.set_bridge(ss_gui_kit::pages::settings::bridge::real_bridge());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proxy-host", cx);
        window.input("127.0.0.1", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.proxy.host, "127.0.0.1"));
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.proxy_form.host, "127.0.0.1");
        assert_eq!(
            page.state.proxy_status.as_deref(),
            Some(ss_gui_kit::i18n::t(page.locale, "common.saved"))
        );
    });
    assert_eq!(
        wait_json(&dir.config_file("proxy.json"))["host"],
        "127.0.0.1"
    );
}

#[gpui_kit::test]
fn storage_clean_and_repair_preview_use_real_bridge(cx: &mut TestAppContext) {
    let dir = TestDataDir::new("storage");
    let _guard = enter(&dir);
    cx.update(gpui_kit::init);
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        ..Default::default()
    };
    let mut page = SettingsPage::new(state);
    page.set_bridge(ss_gui_kit::pages::settings::bridge::real_bridge());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });

    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).state.storage.is_some()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("storage-clean", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(
            page.state.storage_status.as_deref(),
            Some(ss_gui_kit::i18n::t(page.locale, "settings.cacheEmpty"))
        );
    });
    cx.update(|cx| assert!(view.read(cx).state.storage.is_some()));

    view.update(cx, |page, cx| {
        page.state.storage.as_mut().unwrap().health_issue_count = 1.;
        cx.notify();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("storage-repair-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).state.storage_status.is_some()));
}

#[gpui_kit::test]
fn settings_copy_and_cache_confirmation_reach_their_targets(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut state = SettingsPageState {
        active_section: SettingsSectionId::About,
        ..Default::default()
    };
    state.about.version = "1.2.3".to_owned();
    state.about.data_root = "/demo/skillstar".to_owned();
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    for (id, expected) in [
        ("copy-version", "1.2.3"),
        ("copy-data-root", "/demo/skillstar"),
    ] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .unwrap();
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(expected)
        );
    }
    view.update(cx, |page, _| {
        page.state.active_section = SettingsSectionId::Storage
    });
    for confirm in ["confirm-cancel", "confirm-ok"] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("storage-del-cache", cx);
            window.render_frame(cx);
            assert!(!fake.recorded("delete-caches"));
            window.click(confirm, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(fake.recorded("delete-caches"), confirm == "confirm-ok");
    }
}

#[gpui_kit::test]
fn doctor_keeps_previous_checks_on_retry_and_dismisses_error_with_report(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        doctor_diagnosis: Some(DiagnosisDto {
            checks: vec![HostCheckDto {
                label: "Example".into(),
                url: "https://example.org".into(),
                status: "fail".into(),
                detail: Some("Timeout".into()),
                ..Default::default()
            }],
            recommendations: vec!["enable_proxy".into()],
            ..Default::default()
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("doctor-run", cx);
        w.render_frame(cx);
        for id in [
            "doctor-summary",
            "doctor-error",
            "doctor-url-0",
            "doctor-detail-0",
            "doctor-suggestions",
        ] {
            assert!(w.find(id).visible());
        }
        w.click("doctor-dismiss", cx);
        w.render_frame(cx);
        assert!(w.try_find("doctor-report").is_none());
        assert!(view.read(cx).state.doctor_diagnosis.is_none());
        assert!(view.read(cx).state.doctor_error.is_none());
        view.update(cx, |p, cx| {
            p.state.doctor_diagnosing = true;
            p.state.doctor_slow = true;
            cx.notify();
        });
        w.render_frame(cx);
        w.click("doctor-run", cx);
        assert!(w.find("doctor-slow").visible());
        assert!(w.try_find("doctor-dismiss").is_none());
    })
    .unwrap();
    assert_eq!(*fake.calls.borrow(), ["diagnose_network"]);
}

#[gpui_kit::test]
fn proxy_status_tracks_save_outcome_and_clears_on_typing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge {
        proxy_error: Some("read-only".into()),
        ..Default::default()
    });
    let state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        proxy_expanded: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("doctor-report").is_none());
        assert_eq!(
            w.find("proxy-user").bounds().origin.y,
            w.find("proxy-bypass").bounds().origin.y
        );
        w.click("proxy-enabled", cx);
        w.render_frame(cx);
        assert!(w.find("proxy-status").visible());
        assert!(
            view.read(cx)
                .state
                .proxy_status
                .as_ref()
                .is_some_and(|s| s.contains("read-only"))
        );
        w.click("proxy-host", cx);
        w.input("example.org", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("proxy-status").is_none());
        w.click("proxy-collapse", cx);
        assert_eq!(view.read(cx).state.proxy.host, "example.org");
        assert!(!view.read(cx).state.proxy_expanded);
    })
    .unwrap();
    assert_eq!(*fake.calls.borrow(), ["save_proxy", "save_proxy"]);
}

#[gpui_kit::test]
fn testing_secondary_mirror_preserves_priority_until_drag(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        mirror_expanded: true,
        mirror_presets: ["first", "second"]
            .into_iter()
            .map(|id| MirrorPresetDto {
                id: id.into(),
                name: id.into(),
                url: format!("https://{id}.example"),
                supports_clone: true,
            })
            .collect(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("gh-test-second", cx);
        w.render_frame(cx);
        assert_eq!(*fake.calls.borrow(), ["test_mirror:https://second.example"]);
        assert!(
            w.find("gh-entry-first").bounds().origin.y
                < w.find("gh-entry-second").bounds().origin.y
        );
        let grip = w.find("gh-grip-second").bounds().center();
        let first = w.find("gh-entry-first").bounds();
        // 用手柄抓住第二行，将行中心拖过首行的中心线。
        w.drag(grip, gpui_kit::point(grip.x, first.top() + px(3.)), cx);
        w.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.mirror_config.preset_id.as_deref(),
            Some("second")
        )
    });
    assert_eq!(
        *fake.calls.borrow(),
        ["test_mirror:https://second.example", "save_mirror_config"]
    );
}

#[gpui_kit::test]
fn storage_uninstall_previews_only_confirmed_names_and_keeps_long_list_scrollable(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(Default::default()),
        storage_requested: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    let names = (0..200)
        .map(|n| format!("demo-skill-{n:03}"))
        .collect::<Vec<_>>();
    for action in ["cancel", "stale", "commit"] {
        fake.preview.replace(Some(Ok(names.clone())));
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("storage-del-hub", cx);
            w.render_frame(cx);
            let body = w.find("confirm-body");
            let text = body.label().unwrap();
            assert!(text.contains("demo-skill-000") && text.contains("demo-skill-199"));
            assert!(body.bounds().size.height <= px(200.));
            assert!(w.find("confirm-ok").bounds().bottom() <= px(600.));
            assert!(!fake.recorded("uninstall-previewed"));
            if action == "stale" {
                fake.preview.replace(Some(Ok(vec!["added".to_string()])));
            }
            w.click(
                if action == "cancel" {
                    "confirm-cancel"
                } else {
                    "confirm-ok"
                },
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(fake.recorded("uninstall-previewed"), action == "commit");
        if action == "stale" {
            cx.update(|cx| {
                let page = view.read(cx);
                assert!(page.state.storage_status.as_ref().unwrap().contains(
                    &ss_gui_kit::pages::settings::settings_strings::st(
                        page.locale,
                        "settings.uninstallListChanged"
                    )
                ));
            });
        }
    }
}

#[gpui_kit::test]
fn storage_background_preview_handles_errors_and_empty_lists(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge {
        async_preview: true,
        ..Default::default()
    });
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(Default::default()),
        storage_requested: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1120.), px(760.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    for result in [
        Err("read-error".to_owned()),
        Ok(vec![]),
        Ok(vec!["alpha".to_owned()]),
    ] {
        let show = result.as_ref().is_ok_and(|names| !names.is_empty());
        fake.preview.replace(Some(result.clone()));
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("storage-del-hub", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(w.try_find("confirm-body").is_some(), show);
            assert!(view.read(cx).state.storage_busy.is_none());
            if show {
                w.click("confirm-cancel", cx);
            } else {
                let message = view.read(cx).state.storage_status.as_ref().unwrap();
                assert!(!message.is_empty());
                if result.is_err() {
                    assert!(message.contains("read-error"));
                }
            }
        })
        .unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn editing_mirror_clears_feedback_and_collapse_commits_current_order(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let mut state = SettingsPageState {
        active_section: SettingsSectionId::Network,
        mirror_expanded: true,
        ..Default::default()
    };
    state.mirror_config.enabled = true;
    state.mirror_config.preset_id = Some("old".into());
    state.mirror_config.order = Some(vec!["custom".into(), "p1".into()]);
    state.mirror_presets = vec![MirrorPresetDto {
        id: "p1".into(),
        name: "Demo".into(),
        url: "https://p1.example".into(),
        supports_clone: true,
    }];
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("gh-test-custom", cx);
        assert!(fake.calls.borrow().is_empty());
        w.click("gh-slot-custom", cx);
        assert!(fake.recorded("save_mirror_config"));
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state
            .mirror_test_results
            .insert("custom".into(), Ok(12));
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("gh-custom-url", cx);
        w.input("  https://mirror.example/team/  ", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("mirror-readout").is_none());
        assert!(view.read(cx).state.mirror_test_results.is_empty());
        w.click("gh-mirror-collapse", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("gh-mirror-collapse-endpoint").label(),
            Some("https://mirror.example/team/")
        );
        let state = &view.read(cx).state;
        assert!(!state.mirror_expanded);
        assert_eq!(
            state.mirror_config.custom_url.as_deref(),
            Some("https://mirror.example/team/")
        );
        assert_eq!(state.mirror_config.preset_id, None);
        assert!(state.edit_field.is_none());
        assert!(state.mirror_status.is_some());
        w.click("gh-mirror-collapse", cx);
        w.render_frame(cx);
        w.click("gh-entry-p1", cx);
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).state.mirror_config.preset_id.as_deref(),
            Some("p1")
        );
        assert_eq!(
            w.find("gh-mirror-collapse-endpoint").label(),
            Some("https://p1.example")
        );
    })
    .unwrap();
}

#[path = "settings_residual/storage.rs"]
mod storage;

#[path = "settings_residual/agents.rs"]
mod agents;
