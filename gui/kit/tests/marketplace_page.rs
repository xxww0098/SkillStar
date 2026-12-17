//! marketplace 页骨架的无头测试：tab 切换 / 排序 / 卡片选择 / 空态 / 官方列表。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::marketplace::bridge::MarketplaceBridge;
use ss_gui_kit::pages::marketplace::detail_state::{DetailPhase, SkillDetails};
use ss_gui_kit::pages::marketplace::read_side::ReadSideState;
use ss_gui_kit::pages::marketplace::types::{MarketSkill, MarketTabId, PublisherRecord};
use ss_gui_kit::pages::marketplace::view::MarketplacePage;
use std::cell::RefCell;
use std::rc::Rc;

#[gpui_kit::test]
fn marketplace_page_renders_tabs_skills_and_click_selects(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "a".into(),
        description: "hello".into(),
        source: Some("org".into()),
        ..Default::default()
    };
    let state = ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-tabs").visible());
        assert!(window.find("mk-tab-trending").visible());
        assert!(window.find("mk-count-chip").visible());
        assert!(window.find("mk-card-a").visible());
        window.click("mk-tab-trending", cx);
        window.click("mk-sort-updated", cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = view.read(cx).state();
        assert_eq!(state.tab, MarketTabId::Trending);
        assert_eq!(state.sort.as_str(), "updated");
        assert_eq!(state.selected.as_ref().unwrap().name, "a");
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-detail-column").visible());
        assert_eq!(
            window.find("mk-detail-column").bounds().size.width,
            px(352.0)
        );
        let scroll = window.find("mk-detail-scroll").bounds();
        assert!(window.find("close-market-detail-drawer").bounds().bottom() <= scroll.origin.y);
        assert!(scroll.bottom() <= window.find("mk-detail-install-a").bounds().origin.y);
        assert!(window.find("mk-detail-source").visible());
        assert!(window.find("mk-detail-description").visible());
        window.click("close-market-detail-drawer", cx);
        window.click("mk-view-list", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = view.read(cx).state();
        assert!(state.selected.is_none());
        assert!(state.view_list);
    });
}

#[gpui_kit::test]
fn marketplace_page_shows_skeleton_empty_and_official_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skeleton = ReadSideState::default();
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skeleton))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-skeletons").visible());
    })
    .unwrap();

    let empty = ReadSideState {
        loading: false,
        snapshot_status: ss_gui_kit::pages::marketplace::types::SnapshotStatusTag::Miss,
        ..Default::default()
    };
    let (handle2, _view2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(empty))
    });
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-empty").visible());
        assert!(window.find("mk-empty-sync").visible());
    })
    .unwrap();

    let search_empty = ReadSideState {
        loading: false,
        query: "zz".into(),
        ..Default::default()
    };
    let (handle4, _view4) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(search_empty))
    });
    cx.update_window(handle4.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-empty").visible());
        assert!(window.find("mk-empty-clear").visible());
    })
    .unwrap();

    let official = ReadSideState {
        loading: false,
        tab: MarketTabId::Official,
        publishers: vec![PublisherRecord {
            name: "pub".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle3, _view3) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(official))
    });
    cx.update_window(handle3.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-publishers-count").visible());
        assert!(window.find("pub-card-pub").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn marketplace_page_detail_column_follows_selection_and_phase(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "a".into(),
        source: Some("src".into()),
        description: "desc".into(),
        git_url: "https://github.com/demo/toolbox".into(),
        ..Default::default()
    };
    let state = ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
        window.render_frame(cx);
        assert!(window.find("mk-detail-loading").visible());
        assert!(window.find("mk-detail-pulse-1").visible());
        assert!(window.find("mk-detail-pulse-3").visible());
        assert!(window.find("mk-detail-git").visible());
    })
    .unwrap();

    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state().selected.is_some());
        assert_eq!(page.detail().phase, DetailPhase::Loading);
        assert_eq!(
            page.detail().current.as_ref().unwrap().source.as_deref(),
            Some("src")
        );
    });

    view.update(cx, |page, _| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails {
            summary: Some("sum".into()),
            weekly_installs: Some("1.2k".into()),
            github_stars: Some(42.0),
            first_seen: Some("2025-01-01".into()),
            security_audits: vec![
                ss_gui_kit::pages::marketplace::detail_state::SecurityAudit {
                    name: "audit".into(),
                    result: "pass".into(),
                },
            ],
            ..Default::default()
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-detail-description").visible());
        assert!(window.find("mk-detail-metadata").visible());
        assert!(window.find("mk-detail-git").visible());
        let metadata = window.find("mk-detail-metadata").bounds();
        let git = window.find("mk-detail-git").bounds();
        assert!(metadata.top() <= git.top() && git.bottom() <= metadata.bottom());
        assert!(git.bottom() <= window.find("mk-detail-audits").bounds().top());
        assert!(window.find("mk-detail-meta-weekly").visible());
        assert!(window.find("mk-detail-meta-stars").visible());
        assert!(window.find("mk-detail-meta-seen").visible());
        assert!(window.find("mk-detail-audits").visible());
        window.click("close-market-detail-drawer", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state().selected.is_none());
        assert!(page.detail().current.is_none());
    });
}

#[gpui_kit::test]
fn marketplace_page_skill_md_overlay_opens_and_closes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "a".into(),
        source: Some("src".into()),
        description: "desc".into(),
        ..Default::default()
    };
    let state = ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails {
            readme: Some("line1\nline2".into()),
            ..Default::default()
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-view-skill-md").visible());
        window.click("mk-view-skill-md", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).skill_md().is_some()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-skill-md-overlay").visible());
        assert_eq!(
            window.find("mk-skill-md-card").bounds().size.width,
            px(560.0)
        );
        assert!(window.find("mk-skill-md-body").visible());
        window.click("mk-skill-md-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).skill_md().is_none()));
}

#[gpui_kit::test]
fn marketplace_loading_skeleton_matches_card_grid(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ss_gui_kit::pages::marketplace::read_side::ReadSideState {
        loading: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ss_gui_kit::pages::marketplace::view::MarketplacePage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-skeletons").visible());
        assert!(window.find("mk-skel-0-mark").visible());
        assert!(window.find("mk-skel-0-title").visible());
        assert!(window.find("mk-skel-0-line1").visible());
        assert!(window.find("mk-skel-5-line2").visible());
        assert!(window.try_find("mk-skel-6").is_none());
        assert_eq!(window.find("mk-skel-0").bounds().size.height, px(160.0));
        window.render_frame(cx);
        let width = window.find("mk-scroll").bounds().size.width;
        assert_eq!(
            window.find("mk-skel-0").bounds().size.width,
            px(ss_gui_kit::card_shell::card_board_track_width(
                f32::from(width),
                ss_gui_kit::layout::PAGE_PAD,
                0.
            ))
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn marketplace_snapshot_banner_detail_toggle_and_retry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ss_gui_kit::pages::marketplace::read_side::ReadSideState {
        snapshot_error: Some(ss_gui_kit::pages::marketplace::types::SnapshotErrorInfo {
            kind: ss_gui_kit::pages::marketplace::types::SnapshotStatusTag::RemoteError,
            scope: "s".into(),
            detail: "boom".into(),
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            let mut page = MarketplacePage::new(state);
            page.set_bridge(Rc::new(RecordingBridge {
                calls: Rc::default(),
                outcome: Ok(String::new()),
            }));
            page
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-snapshot-banner").visible());
        assert!(window.find("mk-banner-detail-toggle").visible());
        assert!(window.find("mk-banner-retry").visible());
        window.click("mk-banner-detail-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state().snapshot_banner_detail_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-banner-detail").visible());
        window.click("mk-banner-retry", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let state = view.read(cx).state();
        assert!(state.synced_flash);
        assert!(!state.refreshing);
        assert!(state.snapshot_error.is_none());
        assert!(!state.snapshot_banner_detail_open);
    });
}

struct RecordingBridge {
    calls: Rc<RefCell<Vec<(String, String)>>>,
    outcome: Result<String, String>,
}

impl MarketplaceBridge for RecordingBridge {
    fn sync_scope(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn install_skill(&self, url: &str, name: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push((url.to_string(), name.to_string()));
        self.outcome.clone()
    }

    fn uninstall_skill(&self, source: &str, name: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push((source.to_owned(), name.to_owned()));
        self.outcome.clone()
    }
}

#[gpui_kit::test]
fn marketplace_install_button_calls_the_real_bridge_and_marks_installed(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "a".into(),
        source: Some("src".into()),
        description: "desc".into(),
        ..Default::default()
    };
    let state = ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();

    let calls = Rc::new(RefCell::new(Vec::new()));
    view.update(cx, |page, _| {
        page.detail_mut().phase = DetailPhase::Ready(SkillDetails::default());
        page.set_bridge(Rc::new(RecordingBridge {
            calls: calls.clone(),
            outcome: Ok("a".into()),
        }));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-detail-install-a").visible());
        window.click("mk-detail-install-a", cx);
    })
    .unwrap();

    assert_eq!(
        calls.borrow().as_slice(),
        &[("src".to_string(), "a".to_string())]
    );
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state().skills[0].installed);
        assert!(page.state().loaded_skills[0].installed);
        assert!(!page.state().busy.contains("a"));
    });
}

#[gpui_kit::test]
fn card_install_uses_git_url_without_opening_the_drawer(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "example".into(),
        source: Some("owner/repo".into()),
        git_url: "https://github.com/owner/repo.git".into(),
        ..Default::default()
    };
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut page = MarketplacePage::new(ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    });
    page.set_bridge(Rc::new(RecordingBridge {
        calls: calls.clone(),
        outcome: Ok("example".into()),
    }));
    let (handle, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-act-example", cx);
    })
    .unwrap();
    assert_eq!(
        calls.borrow().as_slice(),
        &[(
            "https://github.com/owner/repo.git".to_string(),
            "example".to_string()
        )]
    );
    cx.update(|cx| {
        assert!(page.read(cx).state().skills[0].installed);
        assert!(page.read(cx).state().selected.is_none());
    });
}

#[gpui_kit::test]
fn long_boards_mount_visible_rows_and_reset_on_view_and_tab_changes(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let state = ReadSideState {
        loading: false,
        skills: (0..300)
            .map(|i| MarketSkill {
                name: format!("s{i}"),
                ..Default::default()
            })
            .collect(),
        publishers: (0..200)
            .map(|i| PublisherRecord {
                name: format!("p{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (win, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.find("mk-card-s0").visible());
        assert!(w.try_find("mk-card-s250").is_none());
        w.scroll(
            "mk-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-900.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.try_find("mk-card-s0").is_none());
        assert!(w.find("back-to-top").visible());
        w.click("mk-view-list", cx);
        w.render_frame(cx);
        let first = w.find("mk-card-s0").bounds();
        assert_eq!(w.find("mk-card-s1").bounds().top() - first.bottom(), px(8.));
        assert!(w.try_find("back-to-top").is_none());
        w.scroll(
            "mk-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-900.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("mk-card-s6").visible());
        assert!(w.try_find("mk-card-s0").is_none());
        w.click("mk-tab-official", cx);
        w.render_frame(cx);
        let header = w.find("mk-publishers-count").bounds();
        assert!(header.bottom() <= w.find("pub-card-p0").bounds().top());
        assert_eq!(
            w.find("pub-card-p1").bounds().top() - w.find("pub-card-p0").bounds().bottom(),
            px(16.)
        );
        assert!(w.try_find("pub-card-p150").is_none());
        w.scroll(
            "mk-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-30000.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.try_find("mk-publishers-count").is_none());
        assert!(w.find("pub-card-p199").visible());
        w.click("back-to-top", cx);
    })
    .unwrap();
    for _ in 0..12 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.find("mk-publishers-count").visible());
        assert!(w.find("pub-card-p0").visible());
        assert!(w.try_find("back-to-top").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn marketplace_uninstall_confirms_once_and_cancel_keeps_the_skill(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let skill = MarketSkill {
        name: "report".into(),
        source: Some("owner/tools".into()),
        installed: true,
        ..Default::default()
    };
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut page = MarketplacePage::new(ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    });
    page.set_bridge(Rc::new(RecordingBridge {
        calls: calls.clone(),
        outcome: Ok("report".into()),
    }));
    let (handle, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    for action in ["escape", "confirm-cancel", "confirm-ok"] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("mk-act-report", cx);
            window.render_frame(cx);
            let cancel = window.find("confirm-cancel").bounds();
            let ok = window.find("confirm-ok").bounds();
            assert_eq!(cancel.size, size(px(88.), px(28.)));
            assert_eq!(ok.size, cancel.size);
            assert_eq!(ok.left() - cancel.right(), px(8.));
            assert!((ok.right() + cancel.left() - window.viewport_size().width).abs() <= px(1.));
            assert!(calls.borrow().is_empty());
            if action == "escape" {
                window.press("escape", cx);
            } else {
                window.click(action, cx);
            }
            window.render_frame(cx);
            assert!(window.try_find("confirm-ok").is_none());
        })
        .unwrap();
        cx.update(|cx| {
            let state = page.read(cx).state();
            assert_eq!(state.skills[0].installed, action != "confirm-ok");
            assert_eq!(state.loaded_skills[0].installed, action != "confirm-ok");
            assert!(state.selected.is_none());
        });
    }
    assert_eq!(
        calls.borrow().as_slice(),
        &[("owner/tools".to_string(), "report".to_string())]
    );
}

#[gpui_kit::test]
fn market_banners_keep_their_actions_and_forward_the_original_command(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ShellEvent, ShellEventBus};
    use ss_gui_kit::pages::marketplace::types::{SnapshotErrorInfo, SnapshotStatusTag};
    cx.update(gpui_kit::init);
    let input = "npx skills add northwind-lab/toolbox --skill workflow-guide";
    let received = Rc::new(RefCell::new(Vec::new()));
    let output = received.clone();
    let (win, view) = common::open_window(cx, Some(size(px(754.), px(540.))), |_, cx| {
        let bus = cx.new(|_| ShellEventBus);
        cx.new(|cx| {
            cx.subscribe(&bus, move |_, _, event: &ShellEvent, _| {
                if let ShellEvent::RequestImportSource(request) = event {
                    output
                        .borrow_mut()
                        .push((request.input.clone(), request.auto_scan));
                }
            })
            .detach();
            let mut state = ReadSideState::default();
            state.on_search_input(input);
            state.refreshing = true;
            state.snapshot_error = Some(SnapshotErrorInfo {
                kind: SnapshotStatusTag::RemoteError,
                scope: "leaderboard".into(),
                detail: "long remote error ".repeat(40),
            });
            let mut page = MarketplacePage::new(state);
            page.set_bus(bus);
            page
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let area = w.find("market-content").bounds();
        let snap = w.find("mk-snapshot-banner").bounds();
        let action = w.find("mk-direct-source-import").bounds();
        assert!(w.try_find("mk-snapshot-status").is_none());
        assert_eq!(
            w.find("mk-direct-source-banner").bounds().size.height,
            px(53.)
        );
        assert_eq!(snap.left(), area.left() + px(21.));
        assert_eq!(snap.top(), area.top() + px(13.));
        assert!(snap.size.height <= px(44.));
        assert!(action.top() > snap.bottom());
        assert_eq!(action.right(), snap.right() - px(15.));
        assert!(w.find("mk-banner-retry").bounds().right() < snap.right());
        w.click("mk-banner-detail-toggle", cx);
        w.render_frame(cx);
        assert!(w.find("mk-banner-detail").visible());
        w.click("mk-direct-source-import", cx);
    })
    .unwrap();
    assert_eq!(*received.borrow(), [(input.to_owned(), true)]);
    view.update(cx, |page, _| {
        let state = page.state_mut();
        assert!(state.snapshot_banner_detail_open);
        state.on_search_input("different");
        assert!(!state.snapshot_banner_detail_open);
        assert!(state.snapshot_error.is_none());
        state.snapshot_banner_detail_open = true;
        state.select_tab(MarketTabId::Official);
        assert!(!state.snapshot_banner_detail_open);
    });
}
