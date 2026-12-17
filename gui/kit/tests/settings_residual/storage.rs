use super::*;

#[gpui_kit::test]
fn backup_actions_notify_without_overwriting_repair_summary(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    use ss_gui_kit::pages::settings::settings_strings::st;
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.backups.borrow_mut().push(BackupEntryDto {
        id: "demo".into(),
        skill_name: "demo".into(),
        size_bytes: 1024.,
        ..Default::default()
    });
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(Default::default()),
        storage_backups: fake.list_backups().unwrap(),
        storage_requested: true,
        storage_status: Some("repair summary".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(1600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("backup-restore-demo", cx);
        w.render_frame(cx);
        assert_eq!(seen.borrow()[0].0, ToastTone::Success);
        assert!(seen.borrow()[0].1.contains("demo"));
        w.click("storage-backups-clear", cx);
        w.render_frame(cx);
        fake.backups.borrow_mut().push(BackupEntryDto {
            id: "new".into(),
            skill_name: "new".into(),
            ..Default::default()
        });
        w.click("confirm-ok", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!fake.recorded("clear_all_backups"));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let page = view.read(cx);
        assert_eq!(page.state.storage_backups.len(), 2);
        assert_eq!(
            seen.borrow()[1],
            (
                ToastTone::Error,
                st(page.locale, "settings.backupsClearFailed")
            )
        );
        w.click("storage-backups-clear", cx);
        w.render_frame(cx);
        w.click("confirm-ok", cx);
    })
    .unwrap();
    cx.run_until_parked();
    unsubscribe_notify(id);
    assert!(fake.recorded("clear_all_backups"));
    assert_eq!(seen.borrow().len(), 3);
    assert_eq!(seen.borrow()[2].0, ToastTone::Success);
    assert!(seen.borrow()[2].1.contains('2'));
    cx.update(|cx| {
        let state = &view.read(cx).state;
        assert!(state.storage_backups.is_empty());
        assert_eq!(state.storage_status.as_deref(), Some("repair summary"));
    });
}

#[gpui_kit::test]
fn failed_backup_refresh_keeps_the_last_snapshot_and_retries_only_that_read(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    fake.backups.borrow_mut().push(BackupEntryDto {
        id: "demo".into(),
        skill_name: "Demo".into(),
        ..Default::default()
    });
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage_requested: true,
        storage: Some(Default::default()),
        storage_status: Some("repair summary".into()),
        storage_backups: fake.backups.borrow().clone(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(1600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        *fake.backup_error.borrow_mut() = Some("permission denied".into());
        w.click("backup-restore-demo", cx);
        w.render_frame(cx);
        assert_eq!(
            page.read(cx).state.storage_status.as_deref(),
            Some("repair summary")
        );
        assert!(
            w.find("storage-backups-error")
                .label()
                .unwrap()
                .contains("permission denied")
        );
        assert!(w.find("backup-row-demo").visible());
        assert_ne!(w.find("backup-reveal-demo").disabled(), Some(true));
        for id in ["backup-restore-demo", "storage-backups-clear"] {
            assert_eq!(w.find(id).disabled(), Some(true));
            w.click(id, cx);
            w.render_frame(cx);
            assert!(w.try_find("confirm-ok").is_none());
        }
        w.click("storage-backups-retry", cx);
        w.render_frame(cx);
        assert!(w.find("storage-backups-error").visible());
        fake.backup_error.borrow_mut().take();
        fake.backups.borrow_mut().clear();
        w.click("storage-backups-retry", cx);
        w.render_frame(cx);
        assert!(w.try_find("storage-backups-error").is_none());
        assert!(w.try_find("backup-row-demo").is_none());
        assert!(w.find("storage-backups-empty").visible());
        assert_eq!(
            page.read(cx).state.storage_status.as_deref(),
            Some("repair summary")
        );
        assert_eq!(fake.overview_reads.get(), 1);
        assert_eq!(fake.backup_reads.get(), 3);
    })
    .unwrap();
}

#[gpui_kit::test]
fn unread_backups_are_never_presented_as_an_empty_list(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    *fake.backup_error.borrow_mut() = Some("unavailable".into());
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, Some(size(px(1286.), px(1600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("storage-backups-error").visible());
        assert!(w.try_find("storage-backups-empty").is_none());
        assert!(w.try_find("storage-backups-count").is_none());
        assert!(w.try_find("storage-skeleton").is_none());
        assert!(w.find("storage-overview").visible());
    })
    .unwrap();
}

fn press(w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, key: &str) {
    w.press(key, cx);
    w.render_frame(cx);
}

#[gpui_kit::test]
fn keyboard_cancels_cache_confirmation_and_only_explicit_confirmation_calls_the_bridge(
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
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    for step in ["escape", "cancel", "ok"] {
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("storage-open-hub", cx);
            w.render_frame(cx);
            press(w, cx, "tab");
            press(w, cx, "space");
            assert!(w.find("confirm-body").visible());
            assert!(!fake.recorded("delete-caches"));
            assert_eq!(
                w.find("confirm-cancel").role(),
                Some(gpui_kit::Role::Button)
            );
            assert_eq!(w.find("confirm-ok").role(), Some(gpui_kit::Role::Button));
            if step == "escape" {
                press(w, cx, "escape");
            } else {
                press(w, cx, "tab");
                if step == "ok" {
                    press(w, cx, "tab");
                }
                press(w, cx, "space");
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("confirm-body").is_none(), "{step}");
            assert_eq!(fake.recorded("delete-caches"), step == "ok");
        })
        .unwrap();
    }
    assert_eq!(
        fake.calls
            .borrow()
            .iter()
            .filter(|v| v.as_str() == "delete-caches")
            .count(),
        1
    );
}

#[gpui_kit::test]
fn busy_maintenance_leaves_directory_access_and_disables_writes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = SettingsPageState {
        active_section: SettingsSectionId::Storage,
        storage: Some(Default::default()),
        storage_requested: true,
        storage_busy: Some("storage-clean".into()),
        storage_backups: vec![BackupEntryDto {
            id: "demo".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, Some(size(px(1286.), px(1600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        for id in [
            "storage-clean",
            "storage-del-hub",
            "storage-del-cache",
            "storage-backups-clear",
            "backup-restore-demo",
        ] {
            assert_eq!(w.find(id).disabled(), Some(true), "{id}");
            w.click(id, cx);
            w.render_frame(cx);
        }
        assert!(w.try_find("confirm-body").is_none());
        assert!(fake.calls.borrow().is_empty());
        for id in [
            "storage-open-hub",
            "storage-path-toggle",
            "backup-reveal-demo",
        ] {
            assert_ne!(w.find(id).disabled(), Some(true));
            assert_eq!(w.find(id).role(), Some(gpui_kit::Role::Button));
        }
        w.click("storage-path-toggle", cx);
        w.render_frame(cx);
        assert_eq!(w.find("storage-path-toggle").expanded(), Some(true));
        press(w, cx, "enter");
        assert_eq!(w.find("storage-path-toggle").expanded(), Some(false));
    })
    .unwrap();
}

#[gpui_kit::test]
fn about_keyboard_skips_pending_check_and_scrolls_to_copy_controls(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::settings::about_state::{AboutSnapshot, GitStatus, InstallInstruction};
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeBridge::default());
    let state = SettingsPageState {
        active_section: SettingsSectionId::About,
        about_checking: true,
        about: AboutSnapshot {
            version: "1.2.3".into(),
            data_root: "/demo/skillstar".into(),
            gh_installed: true,
            git_status: Some(GitStatus::NotInstalled {
                os: "Example".into(),
                download_url: "https://example.org".into(),
                install_instructions: (0..8)
                    .map(|i| InstallInstruction {
                        label: "Demo".into(),
                        command: format!("demo-{i}"),
                    })
                    .collect(),
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("about-check-update").disabled(), Some(true));
        w.click("copy-version", cx);
        w.render_frame(cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|v| v.text()).as_deref(),
            Some("1.2.3")
        );
        // 发布页、Git 安装页、八条安装命令。
        for _ in 0..10 {
            press(w, cx, "tab");
        }
        w.render_frame(cx);
        assert!(
            w.find("copy-git-command-7").bounds().bottom()
                <= w.find("settings-workbench").bounds().bottom()
        );
        press(w, cx, "space");
        assert_eq!(
            cx.read_from_clipboard().and_then(|v| v.text()).as_deref(),
            Some("demo-7")
        );
        assert!(w.find("copy-git-command-7-copied").visible());
        press(w, cx, "tab");
        w.render_frame(cx);
        assert!(
            w.find("copy-data-root").bounds().bottom()
                <= w.find("settings-workbench").bounds().bottom()
        );
        press(w, cx, "enter");
        assert_eq!(
            cx.read_from_clipboard().and_then(|v| v.text()).as_deref(),
            Some("/demo/skillstar")
        );
        assert!(!fake.recorded("run_release_check"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn real_restore_preserves_live_edits_and_clear_removes_only_confirmed_snapshots(
    cx: &mut TestAppContext,
) {
    use ss_core::infra::paths;
    use ss_skills::backup::{BackupReason, archive_skill, list_backups};
    let dir = TestDataDir::new("backup-roundtrip");
    let _guard = enter(&dir);
    let installed = paths::agents_skill_dir("guide");
    let restored = paths::agents_skill_dir("guide-restored");
    for path in [&installed, &restored, &paths::skills_backups_dir()] {
        assert!(path.starts_with(dir.path()));
    }
    let archived = "---\nname: guide\ndescription: Archive sample\n---\nOriginal text\n";
    let live = "---\nname: guide\ndescription: Edited sample\n---\nNewer text\n";
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(installed.join("SKILL.md"), archived).unwrap();
    let backup = archive_skill("guide", &installed, BackupReason::UpdateOverwrite)
        .unwrap()
        .unwrap();
    std::fs::write(installed.join("SKILL.md"), live).unwrap();

    cx.update(gpui_kit::init);
    let mut settings = SettingsPage::new(SettingsPageState {
        active_section: SettingsSectionId::Storage,
        ..Default::default()
    });
    settings.set_bridge(ss_gui_kit::pages::settings::bridge::real_bridge());
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(1600.))), |_, cx| {
        cx.new(|_| settings)
    });
    cx.update_window(win.into(), |_, w, cx| w.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(page.read(cx).state.storage_backups.len(), 1);
        w.click(format!("backup-restore-{}", backup.id), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let read = |dir: &Path| std::fs::read_to_string(dir.join("SKILL.md")).unwrap();
    assert_eq!(read(&installed), live);
    let copy = read(&restored);
    assert!(
        copy.contains("name: guide-restored") && copy.contains("Original text"),
        "{copy}"
    );
    for confirm in [false, true] {
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("storage-backups-clear", cx);
            w.render_frame(cx);
            assert!(w.find("confirm-body").label().unwrap().contains('1'));
            if confirm {
                w.click("confirm-ok", cx);
            } else {
                w.press("escape", cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(list_backups().unwrap().is_empty(), confirm);
        assert_eq!(read(&installed), live);
        assert_eq!(read(&restored), copy);
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("storage-backups-empty").visible());
        assert!(w.try_find("storage-backups-clear").is_none());
    })
    .unwrap();
}
