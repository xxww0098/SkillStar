//! my_skills 交互验收：视图切换按钮、导入/刷新按钮点击、以及内容区真实滚动。
mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, ScrollDelta, TestAppContext, point, px, size};
use ss_gui_kit::pages::my_skills::filters::SkillRecord;
use ss_gui_kit::pages::my_skills::import_modal_state::Phase;
use ss_gui_kit::pages::my_skills::state::MySkillsState;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;

fn many_skills_state() -> MySkillsState {
    let skills = (0..30)
        .map(|i| SkillRecord {
            name: format!("skill-{i}"),
            ..Default::default()
        })
        .collect();
    MySkillsState {
        loading: false,
        skills,
        ..Default::default()
    }
}

#[gpui_kit::test]
fn my_skills_scroll_moves_content(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("skill-card-skill-9").is_none());
        let visible_before = window.find("skill-card-skill-0").visible();
        assert!(visible_before);
        assert!(window.try_find("back-to-top").is_none());
        window.scroll(
            "skills-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        assert!(window.try_find("skill-card-skill-0").is_none());
        assert!(window.find("skill-card-skill-2").visible());
        window.render_frame(cx);
        let button = window.find("back-to-top");
        assert_eq!(button.role(), Some(gpui_kit::Role::Button));
        assert_eq!(button.label(), Some("回到顶部"));
        let viewport = window.find("skills-scroll").bounds();
        assert_eq!(button.bounds().right(), viewport.right() - px(32.));
        assert_eq!(button.bounds().bottom(), viewport.bottom() - px(32.));
        window.click("back-to-top", cx);
    })
    .unwrap();
    cx.run_until_parked();
    for _ in 0..12 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.find("skill-card-skill-0").visible());
        assert!(window.try_find("back-to-top").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn my_skills_view_toggle_button_works(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-view-list", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.view_list));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-view-grid", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.view_list));
}

#[gpui_kit::test]
fn my_skills_import_and_refresh_buttons_are_wired(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-import", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).import_modal, Some(Phase::Input)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-modal-card").visible());
        window.click("my-skills-refresh", cx);
        // The first click hits the modal veil, not the control behind it.
        window.render_frame(cx);
        assert!(!view.read(cx).state.manual_checking);
        assert!(view.read(cx).import_modal.is_none());
        window.click("my-skills-refresh", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.manual_checking));
}

#[gpui_kit::test]
fn long_detail_scrolls_without_moving_board_header_or_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = many_skills_state();
    state.skills[0].description = "line of content\n".repeat(100);
    state.selected_skill = Some("skill-0".into());
    let (handle, _view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let close = window.find("close-detail-drawer").bounds();
        let body = window.find("skill-detail-scroll").bounds();
        let read = window.find("drawer-view-skill-md").bounds();
        let remove = window.find("drawer-uninstall-btn").bounds();
        let card = window.find("skill-card-skill-0").bounds();
        let before = window.find("drawer-description-skill-0").bounds();
        assert_eq!(
            window.find("skill-detail-skill-0").bounds().size.width,
            px(328.)
        );
        assert!(close.bottom() <= body.origin.y && body.bottom() <= read.origin.y);
        assert!(remove.bottom() <= px(600.));
        window.scroll(
            "skill-detail-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-200.))),
            cx,
        );
        assert!(window.find("drawer-description-skill-0").bounds().origin.y < before.origin.y);
        assert_eq!(window.find("close-detail-drawer").bounds(), close);
        assert_eq!(window.find("drawer-view-skill-md").bounds(), read);
        assert_eq!(window.find("drawer-uninstall-btn").bounds(), remove);
        assert_eq!(window.find("skill-card-skill-0").bounds(), card);
    })
    .unwrap();
}

#[gpui_kit::test]
fn share_paste_opens_preview_and_marks_already_installed_members(cx: &mut TestAppContext) {
    use ss_skills::share_install::{
        ShareCodeKind, ShareCodePayload, ShareCodeSkill, encode_share_code,
    };
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    let share = encode_share_code(
        ShareCodeKind::Deck,
        &ShareCodePayload {
            n: "sample".into(),
            d: "".into(),
            i: "".into(),
            s: vec![ShareCodeSkill {
                n: "SKILL-1".into(),
                u: "https://github.com/demo/cards".into(),
                c: None,
                p: None,
            }],
        },
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-import", cx);
        window.render_frame(cx);
        window.click("import-url", cx);
        window.render_frame(cx);
        window.input(&format!("sample {share}"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("import-share-existing").visible());
        assert_eq!(view.read(cx).import_share.as_ref().unwrap().kind, "deck");
        window.click("import-share-back2", cx);
        window.render_frame(cx);
        assert!(window.find("import-input").visible());
        assert!(view.read(cx).import_share.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn parked_import_reopens_the_same_phase_and_cancel_stops_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("my-skills-import", cx);
        w.render_frame(cx);
        assert!(w.find("import-hint").visible());
        w.input("sample/pack", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).import_url, "sample/pack");
        w.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(9_999));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("import-cancel").visible());
        assert!(w.try_find("import-park").is_none());
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("import-park", cx);
        window.render_frame(cx);
        assert!(window.try_find("import-modal-card").is_none());
        assert!(window.find("import-job").visible());
        window.click("import-job-open", cx);
        window.render_frame(cx);
        assert!(window.find("import-progress-label").visible());
        assert_eq!(view.read(cx).import_url, "sample/pack");
        window.click("import-park", cx);
        window.render_frame(cx);
        window.click("import-job-cancel", cx);
        window.render_frame(cx);
        assert!(view.read(cx).import_modal.is_none());
        assert!(window.try_find("import-job").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn share_install_does_not_offer_git_cancel_and_long_results_scroll(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::{ShareOutcome, ShareSkipped};
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage {
            import_modal: Some(Phase::ShareInstalling),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("import-loading").visible());
        assert!(w.try_find("import-cancel").is_none());
        assert!(w.try_find("import-park").is_none());
        view.update(cx, |page, cx| {
            page.import_modal = Some(Phase::Completed);
            page.import_flow.summary = Some(ShareOutcome {
                requested: 18,
                skipped: (0..18)
                    .map(|i| ShareSkipped {
                        name: format!("skill-{i}"),
                        reason: "repo_missing".into(),
                    })
                    .collect(),
                ..Default::default()
            });
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.find("import-summary").visible());
        assert_eq!(
            w.find("import-summary-scroll").bounds().size.height,
            px(220.)
        );
        let done = w.find("import-done").bounds();
        let top = w.find("import-skipped-0").bounds().origin.y;
        w.scroll(
            "import-summary-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-800.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("import-skipped-0").bounds().origin.y < top);
        assert_eq!(done, w.find("import-done").bounds());
        w.click("import-done", cx);
        assert!(view.read(cx).import_modal.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn import_audit_panel_limits_rows_and_prioritizes_selected_warnings(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::import_modal_state::{AuditEntry, AuditRow};
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage {
            import_modal: Some(Phase::Select),
            import_selected: ["a", "b", "c", "d", "z"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            import_audits: ["a", "b", "c", "d", "z", "ignored"]
                .into_iter()
                .map(|id| AuditRow {
                    skill: id.into(),
                    audits: vec![AuditEntry {
                        name: "review".into(),
                        result: if id == "z" || id == "ignored" {
                            "High".into()
                        } else {
                            "ok".into()
                        },
                    }],
                })
                .collect(),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("import-audit-count").visible());
        assert!(
            w.find("import-audit-z").bounds().origin.y < w.find("import-audit-a").bounds().origin.y
        );
        assert!(w.try_find("import-audit-ignored").is_none());
        assert!(w.try_find("import-audit-d").is_none());
        view.update(cx, |page, cx| {
            page.import_selected.clear();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("import-audits").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_return_to_top_yields_to_a_new_wheel_gesture(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, _page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(many_skills_state()))
    });
    let wheel = ScrollDelta::Pixels(point(px(0.), px(-600.)));
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.scroll("skills-scroll", wheel, cx);
        w.render_frame(cx);
        w.click("my-skills-search-editor", cx);
        w.render_frame(cx);
        // 跳过频道和本地两个范围按钮，反向到达列表末尾。
        for _ in 0..3 {
            w.press("shift-tab", cx);
            w.render_frame(cx);
        }
        w.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let tick = |cx: &mut TestAppContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    };
    for _ in 0..5 {
        tick(cx);
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let arrow = w.find("back-to-top-arrow").bounds();
        let button = w.find("back-to-top-face").bounds();
        assert_eq!(arrow.center().y, button.center().y - px(5.));
        assert!(w.find("skill-card-skill-0").visible());
        w.scroll("skills-scroll", wheel, cx);
    })
    .unwrap();
    for _ in 0..12 {
        tick(cx);
    }
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("skill-card-skill-0").is_none());
        assert!(w.find("back-to-top").visible());
    })
    .unwrap();
}
