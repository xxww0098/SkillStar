//! my_skills 页视图骨架的无头测试：toolbar 控件 id 与 scope / sort / view 的本地状态切换。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::my_skills::filters::{
    AgentProfileRecord, MySkillsScope, SkillRecord, SortOption, UpstreamChange,
};
use ss_gui_kit::pages::my_skills::state::MySkillsState;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;

#[gpui_kit::test]
fn my_skills_page_toolbar_ids_and_switch_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![
            SkillRecord {
                name: "alpha".into(),
                ..Default::default()
            },
            SkillRecord {
                name: "beta".into(),
                update_available: true,
                ..Default::default()
            },
        ],
        profiles: vec![AgentProfileRecord {
            id: "agent1".into(),
            display_name: "Agent 1".into(),
            enabled: true,
            targetable: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-page").visible());
        assert!(window.find("my-skills-toolbar").visible());
        assert!(window.find("my-skills-scope-local").visible());
        assert!(window.find("my-skills-search").visible());
        assert!(window.find("agent-filter-all").visible());
        assert!(window.find("agent-filter-agent1").visible());
        assert!(window.find("my-skills-sort-trigger").visible());
        assert!(window.find("my-skills-view").visible());
        assert!(window.find("skills-content").visible());
        assert!(window.find("skill-card-alpha").visible());
        assert!(window.find("skill-card-subtitle-alpha").visible());
        assert!(window.find("skill-card-source-alpha").visible());
        assert!(window.find("skill-slot-alpha-agent1").visible());
        assert!(window.find("skill-card-desc-alpha").visible());
        assert!(window.find("skill-card-update-beta").visible());
        window.click("my-skills-view-list", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.view_list));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-sort-trigger", cx);
        window.render_frame(cx);
        window.click("sort-row-updated", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.sort_by, SortOption::Updated));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("agent-filter-agent1", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.agent_filter.as_deref(), Some("agent1")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-scope-channels", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.scope, MySkillsScope::Channels));
}
#[gpui_kit::test]
fn my_skills_page_card_click_and_checkbox(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![
            SkillRecord {
                name: "alpha".into(),
                ..Default::default()
            },
            SkillRecord {
                name: "beta".into(),
                update_available: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-card-check-alpha").visible());
        window.click("skill-card-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected_skill.as_deref(), Some("alpha")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-detail-track").visible());
        assert!(window.find("skill-detail-alpha").visible());
        window.click("close-detail-drawer", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected_skill, None));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-card-check-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.selected_batch.contains("alpha")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("selection-bar").visible());
        assert!(window.find("selection-pill").visible());
        assert!(window.find("selection-count").visible());
        assert!(window.find("select-all-toggle-btn").visible());
        assert!(window.find("batch-build-deck-btn").visible());
        assert!(window.find("batch-translate-btn").visible());
        assert!(window.try_find("batch-update-count").is_none());
        assert_eq!(window.find("selection-pill").bounds().size.height, px(38.));
        window.click("select-all-toggle-btn", cx);
        window.render_frame(cx);
        assert!(window.find("batch-update-count").visible());
        assert!(window.find("batch-uninstall-btn").visible());
        assert!(window.find("selection-clear").visible());
        window.click("selection-clear", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.selected_batch.is_empty()));
}
#[gpui_kit::test]
fn my_skills_page_detail_drawer_sections(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            description: "desc".into(),
            git_url: "https://github.com/o/r".into(),
            author: Some("alice".into()),
            last_updated: "2025-01-02T03:04:05Z".into(),
            update_available: true,
            upstream_change: Some(UpstreamChange::Removed),
            agent_links: vec!["agent1".into()],
            ..Default::default()
        }],
        profiles: vec![AgentProfileRecord {
            id: "agent1".into(),
            display_name: "Agent 1".into(),
            enabled: true,
            targetable: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-detail-alpha").visible());
        assert!(window.try_find("skill-detail-source-0").is_some());
        assert!(window.try_find("drawer-author-alpha").is_some());
        assert!(window.try_find("drawer-upcalled-alpha").is_none());
        assert!(window.try_find("drawer-updated-alpha").is_some());
        assert!(window.try_find("drawer-upstream-block").is_some());
        assert!(window.try_find("drawer-agents-alpha").is_some());
        assert!(window.try_find("drawer-agent-row-alpha-agent1").is_some());
        assert!(window.try_find("drawer-toggle-alpha-agent1").is_some());
        assert!(window.try_find("drawer-update-btn").is_none());
        assert!(window.try_find("drawer-view-skill-md").is_some());
        assert!(window.try_find("drawer-uninstall-btn").is_some());
        window.click("drawer-view-skill-md", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).reader_open.as_deref(), Some("alpha")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        // The reader blocks the drawer until it has been dismissed.
        window.click("drawer-open-folder-btn", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).opened_folder.is_none()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("skill-md-close", cx);
        window.render_frame(cx);
        assert!(window.try_find("skill-md-card").is_none());
        window.click("drawer-open-folder-btn", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).opened_folder.as_deref(), Some("alpha")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-uninstall-btn", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.busy.as_deref(), Some("uninstall:alpha")));
}
#[gpui_kit::test]
fn my_skills_page_detail_drawer_update_action(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("beta".into()),
        skills: vec![SkillRecord {
            name: "beta".into(),
            update_available: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("drawer-update-btn").is_some());
        assert!(window.try_find("drawer-upstream-block").is_none());
        window.click("drawer-update-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.busy.as_deref(), Some("beta"));
        assert!(view.read(cx).state.updating_batch.contains("beta"));
    });
}
#[gpui_kit::test]
fn my_skills_page_detail_drawer_agent_toggle(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        profiles: vec![AgentProfileRecord {
            id: "agent1".into(),
            display_name: "Agent 1".into(),
            enabled: true,
            targetable: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-toggle-alpha-agent1", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.skills[0].agent_links,
            vec!["Agent 1".to_string()]
        );
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-agent-all-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.skills[0].agent_links.is_empty()));
}
#[gpui_kit::test]
fn my_skills_page_reader_host_phases(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::skill_reader_state::ReaderPhase;
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        reader_open: Some("alpha".into()),
        reader_phase: ReaderPhase::Ready {
            markdown: "---\ntitle: hi\n---\n# hi".into(),
        },
        reader_revealed: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-md-card").visible());
        let reader_card = window.find("skill-md-card").bounds();
        assert_eq!(reader_card.size.width, px(1040.0));
        assert_eq!(reader_card.size.height, px(720.0));
        assert!(window.find("skill-md-title").visible());
        assert!(window.try_find("skill-md-body").is_some());
        assert!(window.try_find("skill-md-reader").is_some());
        assert!(window.try_find("skill-md-front").is_some());
        assert!(window.try_find("skill-md-rest").is_some());
        window.click("skill-md-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).reader_open, None));
}
#[gpui_kit::test]
fn my_skills_page_reader_translation_column(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::reader_blocks::{MdBlock, split_markdown};
    use ss_gui_kit::pages::my_skills::skill_reader_state::ReaderPhase;
    cx.update(gpui_kit::init);
    let blocks = split_markdown("hello world");
    let source = blocks
        .iter()
        .find_map(|block| match block {
            MdBlock::Prose(text) => Some(text.clone()),
            MdBlock::Code(_) => None,
        })
        .unwrap();
    let state = MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        reader_open: Some("alpha".into()),
        reader_phase: ReaderPhase::Ready {
            markdown: "hello world".into(),
        },
        reader_revealed: true,
        reader_show_translation: true,
        reader_lookup: std::collections::BTreeMap::from([(
            source.trim().to_string(),
            "你好".into(),
        )]),
        reader_needs: vec![true],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-md-column").visible());
        assert!(window.find("skill-md-prose-0").visible());
        assert!(window.find("skill-md-translation").visible());
        assert!(window.find("skill-md-translate").visible());
        assert!(window.try_find("skill-md-translate-sweep").is_none());
        for id in ["skill-md-style", "skill-md-translate", "skill-md-close"] {
            assert_eq!(window.find(id).bounds().size, size(px(26.), px(26.)));
        }
        assert!(window.find("skill-md-style").visible());
        window.click("skill-md-style", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).reader_style.open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let menu = window.find("skill-md-style-menu").bounds();
        let line = window.find("skill-md-sample-line").bounds();
        let mark = window.find("skill-md-sample-mark").bounds();
        let framed = window.find("skill-md-sample-box").bounds();
        assert!(line.size.width > px(0.) && line.size.width < framed.size.width);
        assert_eq!(mark.size.width, line.size.width);
        assert!(window.find("skill-md-sample-fuzzy").bounds().bottom() <= menu.bottom());
        window.click("skill-md-style-dot", cx);
        window.render_frame(cx);
        assert_eq!(view.read(cx).reader_style.current_theme, "dot");
        assert!(!view.read(cx).reader_style.open);
        window.click("skill-md-translate", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).reader_show_translation));
}
#[gpui_kit::test]
fn translation_waits_only_mark_inflight_paragraphs(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::skill_reader_state::ReaderPhase;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        reader_open: Some("demo".into()),
        reader_phase: ReaderPhase::Ready {
            markdown: "One\n\nTwo".into(),
        },
        reader_revealed: true,
        reader_show_translation: true,
        reader_needs: vec![true, true],
        reader_inflight: ["One".to_string()].into_iter().collect(),
        ..Default::default()
    };
    let (handle, _) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("skill-md-translate-sweep").bounds().size,
            size(px(14.), px(14.))
        );
        assert_eq!(w.find("skill-md-pending-0").bounds().size.height, px(14.));
        assert!(w.try_find("skill-md-pending-1").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn my_skills_page_reader_blocked_translate_sets_config_error(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::skill_reader_state::ReaderPhase;
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        reader_open: Some("alpha".into()),
        reader_phase: ReaderPhase::Ready {
            markdown: "hello".into(),
        },
        reader_revealed: true,
        reader_needs: vec![true],
        reader_blocked: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-md-translate").visible());
        window.click("skill-md-translate", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).reader_config_error));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-md-config-error").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn my_skills_page_import_modal_host(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::Phase;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        import_modal: Some(Phase::Input),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-modal-card").visible());
        assert_eq!(
            window.find("import-modal-card").bounds().size.width,
            px(512.0)
        );
        assert!(window.find("import-modal-header").visible());
        assert!(window.find("import-input").visible());
        window.click_at("import-modal-veil", gpui_kit::point(px(5.), px(5.)), cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal.is_none()));
}
#[gpui_kit::test]
fn my_skills_page_import_select_body(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::{Phase, ScanView, SkillRow};
    cx.update(gpui_kit::init);
    let scan = ScanView {
        cached_at: Some("2026-12-01".into()),
        skills: vec![
            SkillRow {
                id: "alpha".into(),
                folder_path: "alpha-path".into(),
                installable: true,
                already_installed: true,
                ..Default::default()
            },
            SkillRow {
                id: "beta".into(),
                folder_path: "beta-path".into(),
                installable: true,
                already_installed: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let page = MySkillsPage {
        import_modal: Some(Phase::Select),
        import_scan: Some(scan),
        import_audits: vec![ss_gui_kit::pages::my_skills::import_modal_state::AuditRow {
            skill: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-select").visible());
        assert!(window.find("import-select-all").visible());
        assert!(window.find("import-select-list").visible());
        assert!(window.find("import-refresh-upstream").visible());
        assert!(window.find("import-reinstall-all").visible());
        assert!(window.try_find("import-audits").is_none());
        assert!(window.find("import-skill-alpha-path").visible());
        window.click("import-select-all", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.import_selected.contains("alpha"));
        assert!(page.import_selected.contains("beta"));
        assert_eq!(page.import_selected.len(), 2);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-audits").visible());
        window.click("import-skill-beta-path", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).import_selected.contains("beta")));
}
#[gpui_kit::test]
fn my_skills_page_import_input_body(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::Phase;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        import_modal: Some(Phase::Input),
        import_url: "https://github.com/o/r".into(),
        import_share_detected: true,
        import_history: vec!["https://github.com/o/r".into()],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-share-detected").visible());
        assert!(window.find("import-url").visible());
        assert!(window.find("import-scan").visible());
        assert!(window.find("import-deep-scan-start").visible());
        assert!(window.find("import-pick-file").visible());
        assert!(window.find("import-pick-folder").visible());
        assert!(window.find("import-history-0").visible());
        assert!(window.find("import-recent-repos").visible());
        assert!(window.find("import-recent-scroll").visible());
        window.click("import-scan", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal == Some(Phase::Scanning)));
}
#[gpui_kit::test]
fn my_skills_page_import_loading_completed_failed(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::Phase;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        import_modal: Some(Phase::Scanning),
        import_progress_label: "scanning repo".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-loading").visible());
        assert!(window.find("import-progress-label").visible());
        assert!(window.find("import-cancel").visible());
        assert!(window.try_find("import-park").is_none());
        window.click("import-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal.is_none()));

    let page = MySkillsPage {
        import_modal: Some(Phase::Completed),
        import_installed_count: 2,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-completed").visible());
        assert!(window.find("import-result").visible());
        assert!(window.try_find("import-summary").is_none());
        assert!(window.find("import-done").visible());
        window.click("import-done", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal.is_none()));

    let page = MySkillsPage {
        import_modal: Some(Phase::Failed),
        import_error: Some("boom".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-failed").visible());
        assert!(window.find("import-failed-title").visible());
        assert!(window.find("import-failed-message").visible());
        assert!(window.find("import-retry").visible());
        window.click("import-retry", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal == Some(Phase::Input)));
}
#[gpui_kit::test]
fn my_skills_page_import_share_preview_and_pack(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::{Phase, ShareSkill, ShareView};
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            skills: vec![SkillRecord {
                name: " SKILL-A ".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        import_modal: Some(Phase::SharePreview),
        import_share: Some(ShareView {
            kind: "url".into(),
            name: "deck".into(),
            description: "desc".into(),
            icon: "pkg".into(),
            skills: vec![
                ShareSkill {
                    n: "skill-a".into(),
                    u: "https://x/skill-a".into(),
                    c: None,
                    p: Some(true),
                },
                ShareSkill {
                    n: "skill-b".into(),
                    c: Some("example".into()),
                    ..Default::default()
                },
            ],
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-share-preview").visible());
        assert!(window.find("import-share-name").visible());
        assert!(window.find("import-share-list").visible());
        assert!(window.find("share-skill-0").visible());
        assert!(window.find("import-share-embedded").visible());
        assert!(window.find("import-share-private").visible());
        assert!(window.find("import-share-existing").visible());
        assert_eq!(
            window.find("import-share-install").label(),
            Some("安装 1 个技能")
        );
        assert!(window.find("import-share-back2").visible());
        assert!(window.find("import-share-install").visible());
        window.click("import-share-install", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal == Some(Phase::ShareInstalling)));

    let page = MySkillsPage {
        import_modal: Some(Phase::SharePreview),
        import_error: Some("bad share".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-share-error").visible());
        assert!(window.find("import-share-error-message").visible());
        window.click("import-share-back", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal == Some(Phase::Input)));

    let page = MySkillsPage {
        import_modal: Some(Phase::Pack),
        import_pack_name: "my pack".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-pack").visible());
        assert!(window.find("import-pack-name").visible());
        assert!(window.find("import-pack-create").visible());
        window.click("import-pack-create", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_modal.is_none()));
}
#[gpui_kit::test]
fn my_skills_page_origin_menu_sources_and_repos(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::filters::SkillRecord;
    use ss_gui_kit::pages::my_skills::filters::SourceFilter;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        skills: vec![
            SkillRecord {
                name: "alpha".into(),
                source: Some("owner/repo".into()),
                ..Default::default()
            },
            SkillRecord {
                name: "beta".into(),
                source: Some("owner/repo".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("my-skills-origin-panel").is_none());
        window.click("my-skills-origin-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).origin_menu_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-origin-panel").visible());
        assert_eq!(
            window.find("my-skills-origin-panel").bounds().size.width,
            px(340.0)
        );
        assert!(window.find("source-filter").visible());
        assert!(window.find("source-filter-all").visible());
        assert!(window.find("origin-repo-all").visible());
        assert!(window.find("origin-repo-row-owner/repo").visible());
        assert!(window.find("origin-repo-favorite-owner/repo").visible());
        assert!(window.find("origin-repo-reinstall-owner/repo").visible());
        assert!(window.find("origin-repo-remove-owner/repo").visible());
        window.click("origin-repo-favorite-owner/repo", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state.favorite_repos.contains("owner/repo"));
        assert!(page.state.repo_filter.is_none());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("origin-repo-reinstall-owner/repo", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.reinstalling_repo.as_deref(), Some("owner/repo"));
        assert!(page.state.repo_filter.is_none());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("origin-repo-remove-owner/repo", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.busy.as_deref(), Some("repo-remove:owner/repo"));
        assert!(page.state.repo_filter.is_none());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("my-skills-origin-panel").is_none());
        window.click("my-skills-origin-trigger", cx);
        window.render_frame(cx);
        window.click("origin-repo-name-owner/repo", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.repo_filter.as_deref(),
            Some("owner/repo")
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("my-skills-origin-panel").is_none());
        window.click("my-skills-origin-trigger", cx);
        window.render_frame(cx);
        window.click("source-filter-local", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(page.state.source_filter, SourceFilter::Local);
        assert!(page.state.repo_filter.is_none());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("my-skills-origin-panel").is_none());
        window.click("my-skills-origin-trigger", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("my-skills-origin-panel").bounds().size.width,
            px(220.)
        );
        assert!(window.try_find("origin-repo-all").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn my_skills_page_empty_states_and_error_banner(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::filters::SkillRecord;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-empty-title").visible());
        assert!(window.find("my-skills-empty-desc").visible());
        assert!(window.find("my-skills-goto-marketplace").visible());
        assert!(window.try_find("my-skills-clear-search").is_none());
    })
    .unwrap();
    drop(view);

    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            skills: vec![SkillRecord {
                name: "alpha".into(),
                ..Default::default()
            }],
            search_query: "zzz".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-empty-title").visible());
        assert!(window.find("my-skills-clear-search").visible());
        assert!(window.try_find("my-skills-goto-marketplace").is_none());
        window.click("my-skills-clear-search", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.search_query.is_empty()));

    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            error: Some("boom".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("my-skills-error").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn my_skills_page_spins_card_and_pulses_drawer_when_updating(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::filters::SkillRecord;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![SkillRecord {
            name: "beta".into(),
            update_available: true,
            ..Default::default()
        }],
        selected_skill: Some("beta".into()),
        busy: Some("beta".into()),
        updating_batch: std::iter::once("beta".to_string()).collect(),
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skill-card-update-spin-beta").visible());
        assert!(window.try_find("skill-update-dots-beta").is_none());
        assert!(window.find("skill-update-dots-drawer").visible());
        assert!(window.find("skill-update-dot-drawer-0").visible());
        assert!(window.find("skill-update-dot-drawer-2").visible());
        assert!(window.try_find("skill-card-update-beta").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn my_skills_page_channels_workspace_basics(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{
        ChannelSubscriptionView, InboxInvitation, LocalChannelsSnapshot, LocalSubscriptionRecord,
        SharedChannelDescriptor,
    };
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-workspace").visible());
        assert!(window.find("channels-list-pane").visible());
        assert_eq!(
            window.find("channels-list-pane").bounds().size.width,
            px(260.0)
        );
        assert!(window.find("channels-detail-pane").visible());
        assert!(window.find("channels-empty-local").visible());
        assert!(window.find("channels-github-sign-in").visible());
    })
    .unwrap();

    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    name: "team".into(),
                    ..Default::default()
                }],
                subscriptions: vec![LocalSubscriptionRecord {
                    view: ChannelSubscriptionView {
                        repository_id: 42,
                        ..Default::default()
                    },
                    ..Default::default()
                }],
            },
            inbox: vec![InboxInvitation {
                id: 7,
                repository_name: "team".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-workspace").visible());
        assert!(window.find("channels-item-42").visible());
        assert!(window.find("channels-detail-title").visible());
        assert!(window.find("channels-auto-update-toggle").visible());
        assert!(window.find("channels-export-btn").visible());
        assert!(window.find("channels-check-update-btn").visible());
        assert!(window.find("channels-create-btn").visible());
        assert!(window.find("channels-sign-out").visible());
        assert!(window.find("channels-inbox").visible());
        assert!(window.find("channels-inbox-row-7").visible());
        window.click("channels-item-42", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).channels.selected_repo_id, Some(42)));
}
#[gpui_kit::test]
fn my_skills_page_channels_modal_host(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{
        ActiveModal, ChannelReview, ChannelReviewSkill, GitHubOrgSummary,
    };
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            modal: Some(ActiveModal::Create),
            orgs: vec![GitHubOrgSummary {
                id: 1,
                login: "acme".into(),
                ..Default::default()
            }],
            create_name: "new-channel".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-modal-card").visible());
        assert_eq!(
            window.find("channels-modal-card").bounds().size.width,
            px(520.0)
        );
        assert!(window.find("channels-modal-title").visible());
        assert!(window.find("channels-create-org-acme").visible());
        assert!(window.find("channels-create-name-input").visible());
        assert!(window.find("channels-create-submit").visible());
        window.click("channels-modal-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).channels.modal.is_none()));

    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            modal: Some(ActiveModal::Review { repository_id: 1 }),
            review_data: Some(ChannelReview {
                title: "v1 release".into(),
                skills: vec![ChannelReviewSkill {
                    id: "a/b".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-review-header").visible());
        assert!(window.find("channels-review-skill-a-b").visible());
        assert!(window.find("channels-review-confirm").visible());
        window.click_at("channels-modal-veil", gpui_kit::point(px(5.), px(5.)), cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).channels.modal.is_none()));
}
#[gpui_kit::test]
fn my_skills_page_channels_detail_actions(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{
        ActiveModal, ChannelAutoUpdateState, ChannelSubscriptionView, LocalChannelsSnapshot,
        LocalSubscriptionRecord, SharedChannelDescriptor,
    };
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels_connected: true,
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    role: "owner".into(),
                    status: "active".into(),
                    name: "team".into(),
                    ..Default::default()
                }],
                subscriptions: vec![LocalSubscriptionRecord {
                    view: ChannelSubscriptionView {
                        repository_id: 42,
                        auto_update: ChannelAutoUpdateState {
                            enabled: false,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                }],
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-auto-update-toggle").visible());
        window.click("channels-auto-update-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            view.read(cx).channels.snapshot.subscriptions[0]
                .view
                .auto_update
                .enabled
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-export-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).channels.modal,
            Some(ActiveModal::ExportMarketplace { repository_id: 42 })
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-export-dir-input").visible());
        window.click("channels-modal-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).channels.modal.is_none()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-publish-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).channels.modal,
            Some(ActiveModal::Publish { repository_id: 42 })
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-modal-close", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-members-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).channels.modal,
            Some(ActiveModal::Members { repository_id: 42 })
        )
    });
}
#[gpui_kit::test]
fn my_skills_page_channels_inbox_and_modal_cancel(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{ActiveModal, InboxInvitation};
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            inbox: vec![InboxInvitation {
                id: 7,
                repository_name: "team".into(),
                ..Default::default()
            }],
            modal: Some(ActiveModal::Create),
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-inbox-accept-7").visible());
        assert!(window.find("channels-inbox-decline-7").visible());
        assert!(window.find("channels-create-cancel").visible());
        window.click("channels-inbox-accept-7", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).channels.busy_key.is_none());
        assert!(view.read(cx).channels.modal.is_none());
        assert_eq!(view.read(cx).channels.inbox[0].id, 7);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-create-btn", cx);
        window.render_frame(cx);
        window.click("channels-create-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).channels.modal.is_none()));
}
#[gpui_kit::test]
fn my_skills_page_channels_skill_rows(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{
        ActiveModal, ChannelSubscriptionView, LocalChannelsSnapshot, LocalSubscriptionRecord,
        SharedChannelDescriptor,
    };
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels_connected: true,
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    role: "owner".into(),
                    status: "active".into(),
                    name: "team".into(),
                    ..Default::default()
                }],
                subscriptions: vec![LocalSubscriptionRecord {
                    view: ChannelSubscriptionView {
                        repository_id: 42,
                        selected_skill_ids: vec!["s1".into()],
                        ..Default::default()
                    },
                    ..Default::default()
                }],
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-skills-section").visible());
        assert!(window.find("channels-skill-row-s1").visible());
        assert!(window.find("channels-rollback-s1").visible());
        window.click("channels-rollback-s1", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).channels.modal,
            Some(ActiveModal::Rollback {
                repository_id: 42,
                skill_id: "s1".into()
            })
        )
    });
}

#[gpui_kit::test]
fn my_skills_card_geometry_matches_the_shared_frame(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: vec![
            SkillRecord {
                name: "alpha".into(),
                ..Default::default()
            },
            SkillRecord {
                name: "beta".into(),
                ..Default::default()
            },
            SkillRecord {
                name: "gamma".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1082.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let alpha = window.find("skill-card-alpha").bounds();
        let beta = window.find("skill-card-beta").bounds();
        assert_eq!(alpha.size.width, px(336.0));
        assert_eq!(alpha.size.height, px(160.0));
        assert_eq!(alpha.origin.y, beta.origin.y);
        assert!(beta.origin.x > alpha.origin.x);
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_page_loading_skeleton_matches_card_grid(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("skills-skeleton").visible());
        assert!(window.find("skills-load-0-title").visible());
        assert!(window.find("skills-load-0-line").visible());
        assert!(window.find("skills-load-0-meta").visible());
        assert!(window.find("skills-load-5-title").visible());
        assert!(window.try_find("skill-skel-6").is_none());
        assert_eq!(window.find("skill-skel-0").bounds().size.width, px(336.0));
        assert_eq!(window.find("skill-skel-0").bounds().size.height, px(160.0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_page_channels_resume_revoked_and_apply_update_ids(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
    use ss_gui_kit::pages::my_skills::channels_types::{
        ChannelSubscriptionRemoteState, ChannelSubscriptionView, LocalChannelsSnapshot,
        LocalSubscriptionRecord, SharedChannelDescriptor,
    };
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    use ss_gui_kit::pages::my_skills::state::MySkillsState;
    cx.update(gpui_kit::init);

    let expired = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels_connected: false,
        channels_auth_expired: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| expired)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-refresh-auth").visible());
    })
    .unwrap();

    let pending = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    name: "team".into(),
                    status: "awaiting_app_installation".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle2, _view2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| pending)
    });
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-resume-pending-btn").visible());
    })
    .unwrap();

    let accepted = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    name: "team".into(),
                    status: "awaiting_invitation_acceptance".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle3, _view3) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| accepted)
    });
    cx.update_window(handle3.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-resume-accepted-btn").visible());
    })
    .unwrap();

    let with_update = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    name: "team".into(),
                    ..Default::default()
                }],
                subscriptions: vec![LocalSubscriptionRecord {
                    view: ChannelSubscriptionView {
                        repository_id: 42,
                        ..Default::default()
                    },
                    update_snapshot: Some(Default::default()),
                    ..Default::default()
                }],
            },
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle4, _view4) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| with_update)
    });
    cx.update_window(handle4.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-apply-update-btn").visible());
    })
    .unwrap();

    let revoked = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![SharedChannelDescriptor {
                    repository_id: 42,
                    owner: "org".into(),
                    name: "team".into(),
                    ..Default::default()
                }],
                subscriptions: vec![LocalSubscriptionRecord {
                    view: ChannelSubscriptionView {
                        repository_id: 42,
                        remote_state: ChannelSubscriptionRemoteState {
                            status: "revoked".into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                }],
            },
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle5, _view5) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| revoked)
    });
    cx.update_window(handle5.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-revoked-banner").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_page_detail_drawer_translate_and_extras_ids(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::detail_drawer_actions::{
        DrawerExtrasDto, DrawerSiblingSkill, ModifiedAgentCopyDto, UnmanagedAgentEntryDto,
    };
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            description: "hello world".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page = MySkillsPage {
        state,
        drawer_extras: DrawerExtrasDto {
            unmanaged_entries: vec![UnmanagedAgentEntryDto {
                skill_name: "alpha".into(),
                agent_id: "a1".into(),
                agent_display_name: "Agent 1".into(),
                target_dir: "/tmp/a1".into(),
                ..Default::default()
            }],
            modified_copies: vec![ModifiedAgentCopyDto {
                skill_name: "alpha".into(),
                agent_id: "a2".into(),
                agent_display_name: "Agent 2".into(),
                ..Default::default()
            }],
            beside_skills: vec![DrawerSiblingSkill {
                name: "sibling".into(),
                source: "org/repo".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("drawer-unmanaged-entries-card").visible());
        assert!(window.find("drawer-modified-copies-card").visible());
        assert!(window.find("drawer-beside-skills-card").visible());
        assert!(window.find("drawer-translate").visible());
        window.click("drawer-translate", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).drawer_show_translation));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("drawer-translate-sweep").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.drawer_translate.transport_failed = Some("hello world".into());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("drawer-translate-notice").visible());
        assert!(window.find("drawer-translate-retry").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_page_github_sign_in_dialog_ids(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("channels-github-sign-in").visible());
        window.click("channels-github-sign-in", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).github_sign_in_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("github-sign-in-veil").visible());
        assert!(window.find("github-sign-in-card").visible());
        assert!(window.find("github-sign-in-cancel").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.github_sign_in_phase = "waiting".into();
        page.github_sign_in_code = "ABCD-1234".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("github-sign-in-code").visible());
        assert!(window.find("github-sign-in-copy").visible());
        assert!(window.find("github-sign-in-open").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.github_sign_in_phase = "failed".into();
        page.github_sign_in_error = "boom".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("github-sign-in-error").visible());
        assert!(window.find("github-sign-in-retry").visible());
        window.click("github-sign-in-retry", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).github_sign_in_phase, "waiting"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("github-sign-in-cancel").is_some());
        window.click("github-sign-in-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).github_sign_in_open));
}

#[gpui_kit::test]
fn my_skills_page_publish_modal_phase_ids(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        publish_open: true,
        publish_phase: "checking".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-modal-veil").visible());
        assert!(window.find("publish-modal-card").visible());
        assert!(window.find("publish-modal-close").visible());
        assert!(window.find("publish-phase-checking").visible());
    })
    .unwrap();
    view.update(cx, |page, _| page.publish_phase = "publishing".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-publishing").visible());
    })
    .unwrap();
    view.update(cx, |page, _| page.publish_phase = "not_installed".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-not-installed").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.publish_phase = "not_authenticated".into()
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-not-authenticated").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.publish_phase = "not_installed".into();
        page.publish_git_download_url = "https://git-scm.com/downloads".into();
        page.publish_install_instructions = vec![("Homebrew".into(), "brew install git".into())];
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-git-download").visible());
        assert!(window.find("publish-install-0").visible());
        assert!(window.find("publish-recheck").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.publish_phase = "not_authenticated".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-sign-in").visible());
        assert!(window.find("publish-recheck").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.publish_phase = "ready".into();
        page.publish_ready_user = "alice".into();
        page.publish_repo_input = "repo".into();
        page.publish_desc = "desc".into();
        page.publish_private = true;
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-ready").visible());
        assert!(window.find("publish-ready-user").visible());
        assert!(window.find("publish-repo-input").visible());
        assert!(window.try_find("publish-repo-error").is_none());
        assert!(window.find("publish-visibility-label").visible());
        assert!(window.find("publish-private-switch").visible());
        assert!(window.find("publish-desc-input").visible());
        assert!(window.find("publish-submit").visible());
        window.click("publish-private-switch", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).publish_private));
    view.update(cx, |page, _| page.publish_phase = "done".into());
    view.update(cx, |page, _| page.publish_done_url = "https://x".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-done").visible());
        assert!(window.find("publish-done-url").visible());
        assert!(window.find("publish-copy-url").visible());
        assert!(window.find("publish-open-url").visible());
        assert!(window.find("publish-done-close").visible());
    })
    .unwrap();
    view.update(cx, |page, _| page.publish_phase = "error".into());
    view.update(cx, |page, _| page.publish_error = "boom".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("publish-phase-error").visible());
        assert!(window.find("publish-error-msg").visible());
        assert!(window.find("publish-retry").visible());
        window.click("publish-retry", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).publish_phase, "ready"));
}
