//! 发布者页视图骨架的无头测试：仓库列表 → 打开仓库 → 技能卡；空态。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::marketplace::publisher::read_side::{PublisherRepoRow, PublisherState};
use ss_gui_kit::pages::marketplace::publisher::view::PublisherPage;
use ss_gui_kit::pages::marketplace::types::MarketSkill;

#[gpui_kit::test]
fn publisher_page_opens_a_repo_and_selects_a_skill(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        repos: vec![PublisherRepoRow {
            repo: "repo".into(),
            source: "src".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pd-page").visible());
        assert!(window.find("pd-hero").visible());
        assert!(window.find("pub-repo-row-repo").visible());
        window.click("pub-repo-row-repo", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = view.read(cx).state();
        assert_eq!(state.active_repo.as_deref(), Some("src"));
        assert!(state.loading_skills);
    });

    view.update(cx, |page, _| {
        page.state_mut().loading_skills = false;
        page.state_mut().skills = vec![MarketSkill {
            name: "skill".into(),
            description: "d".into(),
            git_url: "https://github.com/owner/repo.git".into(),
            ..Default::default()
        }];
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pd-skill-list-row-0").visible());
        assert!(window.find("mk-card-skill").visible());
        let top = window.find("pd-hero").bounds().bottom();
        assert_eq!(window.find("mk-card-skill").bounds().top() - top, px(12.));
        window.click("mk-card-skill", cx);
        window.render_frame(cx);
        let hero = window.find("pd-hero").bounds();
        let detail = window.find("mk-detail-column").bounds();
        assert!(hero.right() <= detail.left());
        assert!(detail.top() <= hero.top());
        assert!(window.find("mk-detail-name").visible());
        assert!(window.find("mk-detail-git").visible());
        assert!(window.find("mk-detail-meta-source").visible());
        assert!(window.find("mk-detail-source").visible());
        assert!(window.find("mk-detail-install-skill").visible());
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state().selected.as_ref().unwrap().name,
            "skill"
        )
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("pd-crumb-publisher", cx);
        window.render_frame(cx);
        assert!(window.find("pub-repo-row-repo").visible());
        assert!(window.try_find("mk-detail-column").is_none());
        window.click("pd-crumb-publisher", cx);
        window.render_frame(cx);
        assert!(window.find("pd-none").visible());
    })
    .unwrap();
    cx.update(|cx| {
        let state = view.read(cx).state();
        assert!(state.active_repo.is_none());
        assert!(state.publisher_name.is_none());
        assert!(state.selected.is_none());
    });
}

#[gpui_kit::test]
fn publisher_page_shows_none_and_empty_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pd-none").visible());
    })
    .unwrap();

    let state = PublisherState {
        publisher_name: Some("me".into()),
        ..Default::default()
    };
    let (handle2, _view2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pd-empty").visible());
        assert_eq!(window.find("pd-stat-folder").label(), Some("0 个仓库"));
        assert_eq!(window.find("pd-stat-package").label(), Some("共 0 个技能"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn publisher_page_loading_skeleton_matches_card_grid(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        snapshot_status: ss_gui_kit::pages::marketplace::types::SnapshotStatusTag::Seeding,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pd-skeletons").visible());
        assert_eq!(window.find("pd-stat-folder").label(), Some("— 个仓库"));
        assert_eq!(window.find("pd-stat-package").label(), Some("共 — 个技能"));
        assert!(window.find("pd-skel-0-title").visible());
        assert!(window.find("pd-skel-0-line").visible());
        assert!(window.find("pd-skel-5-line").visible());
        assert!(window.try_find("pd-skel-6").is_none());
        window.render_frame(cx);
        let width = window.find("pd-scroll").bounds().size.width;
        assert_eq!(
            window.find("pd-skel-0").bounds().size.width,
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
fn publisher_repository_grid_renders_visible_rows_and_search_clamps_scroll(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        repos: (0..240)
            .map(|i| PublisherRepoRow {
                repo: format!("demo-{i}"),
                source: format!("me/demo-{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (handle, _page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("pub-repo-row-demo-0").visible());
        let width = w.find("pd-scroll").bounds().size.width;
        assert_eq!(
            w.find("pub-repo-row-demo-0").bounds().size.width,
            px(ss_gui_kit::card_shell::card_board_track_width(
                f32::from(width),
                ss_gui_kit::layout::PAGE_PAD,
                0.
            ))
        );
        assert!(w.try_find("pub-repo-row-demo-200").is_none());
        w.scroll(
            "pd-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-1100.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.try_find("pub-repo-row-demo-0").is_none());
        assert!(w.find("back-to-top").visible());
        w.click("pd-search-editor", cx);
        w.render_frame(cx);
        w.input("demo-", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("pub-repo-row-demo-0").is_none());
        assert!(w.find("back-to-top").visible());
        w.input("200", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("pub-repo-row-demo-200").visible());
        assert!(w.try_find("back-to-top").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn repository_search_preserves_detail_and_its_install_action(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::marketplace::{
        bridge::MarketplaceBridge, detail_state::SkillDetailPayload,
    };
    use std::{cell::Cell, rc::Rc};
    #[derive(Default)]
    struct TestBridge {
        installs: Cell<usize>,
    }
    impl MarketplaceBridge for TestBridge {
        fn install_skill(&self, url: &str, name: &str) -> Result<String, String> {
            assert_eq!((url, name), ("me/tools", "alpha"));
            self.installs.set(self.installs.get() + 1);
            Ok(name.to_owned())
        }
        fn uninstall_skill(&self, _: &str, _: &str) -> Result<String, String> {
            Err("unexpected uninstall".into())
        }
        fn skill_detail(&self, _: &str, _: &str) -> Result<SkillDetailPayload, String> {
            Ok(SkillDetailPayload {
                snapshot_status: "fresh".into(),
                ..Default::default()
            })
        }
    }
    let bridge = Rc::new(TestBridge::default());
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        active_repo: Some("me/tools".into()),
        skills: ["alpha", "beta"]
            .into_iter()
            .map(|name| MarketSkill {
                name: name.into(),
                source: Some("me/tools".into()),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (handle, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            let mut page = PublisherPage::new(state);
            page.set_bridge(bridge.clone());
            page
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mk-card-alpha", cx);
        w.render_frame(cx);
        w.click("pd-search-editor", cx);
        w.render_frame(cx);
        w.input("beta", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("mk-card-alpha").is_none());
        assert!(w.find("mk-card-beta").visible());
        assert!(w.find("mk-detail-install-alpha").visible());
        w.input("zzz", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("pd-empty").visible());
        assert!(w.try_find("mk-card-beta").is_none());
        w.click("mk-detail-install-alpha", cx);
    })
    .unwrap();
    assert_eq!(bridge.installs.get(), 1);
    page.read_with(cx, |page, _| {
        let state = page.state();
        assert!(state.skills[0].installed);
        assert!(!state.skills[1].installed);
        assert_eq!(state.selected.as_ref().unwrap().name, "alpha");
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("pd-search-clear", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mk-card-alpha").visible());
        assert!(w.find("mk-detail-installed-chip").visible());
        w.click("mk-card-alpha", cx);
        w.render_frame(cx);
        assert!(w.try_find("mk-detail-column").is_none());
        w.click("pd-back-btn", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(page.read(cx).state().active_repo.is_none()));
}

#[gpui_kit::test]
fn publisher_delays_only_empty_loads_and_restarts_delay_for_a_new_scope(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        started: true,
        loading_repos: true,
        ..Default::default()
    };
    let (handle, page) = common::open_window(cx, Some(size(px(960.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    let check = |cx: &mut TestAppContext, visible: bool| {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(w.try_find("pd-skeletons").is_some(), visible);
            assert!(w.try_find("pd-empty").is_none());
        })
        .unwrap();
        cx.run_until_parked();
    };
    let advance = |cx: &mut TestAppContext, ms| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(ms));
        cx.run_until_parked();
    };
    check(cx, false);
    advance(cx, 299);
    check(cx, false);
    cx.update(|cx| {
        page.update(cx, |p, cx| {
            let state = p.state_mut();
            state.loading_repos = false;
            state.open_repo("me/tools");
            cx.notify();
        })
    });
    check(cx, false);
    advance(cx, 299);
    check(cx, false);
    advance(cx, 1);
    check(cx, true);
    cx.update(|cx| {
        page.update(cx, |p, cx| {
            p.state_mut().skills.push(MarketSkill {
                name: "cached".into(),
                ..Default::default()
            });
            cx.notify();
        })
    });
    check(cx, false);
    cx.update_window(handle.into(), |_, w, _| {
        assert!(w.find("mk-card-cached").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn publisher_skill_search_keeps_scroll_until_results_are_empty(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let state = PublisherState {
        publisher_name: Some("me".into()),
        active_repo: Some("me/tools".into()),
        skills: (0..240)
            .map(|i| MarketSkill {
                name: format!("item-{i}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (handle, _page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mk-card-item-0").visible());
        w.scroll(
            "pd-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-1100.))),
            cx,
        );
        w.render_frame(cx);
        w.click("pd-search-editor", cx);
        w.input("item", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("mk-card-item-0").is_none());
        assert!(w.find("back-to-top").visible());
        w.input("-missing", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("pd-empty").visible());
        assert!(w.try_find("back-to-top").is_none());
    })
    .unwrap();
}
