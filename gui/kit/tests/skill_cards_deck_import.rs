//! 直接测试卡组页面挂载的导入弹窗。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, base::Root, px, size};
use ss_gui_kit::pages::skill_cards::{
    deck_import_state::{DeckImportState, ImportDone, SkippedEntry},
    view::SkillCardsPage,
};

fn open(cx: &mut TestAppContext, state: DeckImportState) -> WindowHandle<Root> {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(700.))), |_, cx| {
        cx.new(|_| {
            let mut page = SkillCardsPage::default();
            page.open_import();
            *page.import_state_mut().unwrap() = state;
            page
        })
    });
    handle
}

#[gpui_kit::test]
fn deck_import_view_input_phase_shows_the_smart_field_and_detected_banner(cx: &mut TestAppContext) {
    let state = DeckImportState {
        value: "agd-abcdefghijklmnopqrstuvwxyz123456789".into(),
        ..Default::default()
    };
    let handle = open(cx, state);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-card").visible());
        assert_eq!(
            window.find("deck-import-card").bounds().size.width,
            px(512.0)
        );
        assert!(window.find("deck-import-input").visible());
        assert!(window.find("deck-import-submit").visible());
        assert!(window.find("deck-import-pick-file").visible());
        assert!(window.find("deck-import-detected").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn deck_import_view_installing_completed_and_failed_phases(cx: &mut TestAppContext) {
    let mut installing = DeckImportState::default();
    installing.begin("running");
    installing.slow = true;
    let handle = open(cx, installing);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-progress").visible());
        assert!(window.find("deck-import-background").visible());
        window.click("deck-import-background", cx);
        window.render_frame(cx);
        assert!(window.try_find("deck-import-card").is_none());
        window.click("deck-import-job", cx);
        window.render_frame(cx);
        assert!(window.find("deck-import-progress").visible());
    })
    .unwrap();

    let mut completed = DeckImportState::default();
    completed.finish(ImportDone {
        installed: vec!["a".into()],
        existing: vec!["b".into()],
        skipped: vec![SkippedEntry {
            name: "c".into(),
            reason: "missing".into(),
        }],
        name_taken: true,
        ..Default::default()
    });
    let handle2 = open(cx, completed);
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-completed").visible());
        for id in [
            "deck-installed",
            "deck-existing",
            "deck-skipped",
            "deck-name-taken",
            "deck-import-done",
        ] {
            assert!(window.find(id).visible(), "{id}");
        }
        window.click("deck-import-done", cx);
        window.render_frame(cx);
        assert!(window.try_find("deck-import-card").is_none());
    })
    .unwrap();

    let mut failed = DeckImportState::default();
    failed.fail("nope");
    let handle3 = open(cx, failed);
    cx.update_window(handle3.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-retry").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn cli_handoff_preserves_flags_and_bad_share_codes_never_open_as_files(cx: &mut TestAppContext) {
    use ss_gui_kit::{
        events,
        i18n::Locale,
        pages::skill_cards::{bridge::DeckImportBridge, real_bridge::RealDeckImportBridge},
    };
    use std::{cell::RefCell, rc::Rc};
    let received = Rc::new(RefCell::new(Vec::new()));
    let log = received.clone();
    let sub = events::subscribe_request_import_source(Rc::new(move |req| {
        log.borrow_mut().push(req.clone())
    }));
    cx.update(gpui_kit::init);
    let real = Rc::new(RealDeckImportBridge::new(Locale::ZhCn));
    let bad = "agd-abcdefghijklmnopqrstuvwxyz123456789";
    let error = real.parse_share_code(bad).unwrap_err();
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| {
            let mut p = SkillCardsPage::default();
            p.set_import_bridge(real.clone());
            p.open_import();
            p.import_state_mut().unwrap().value = bad.into();
            p
        })
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-import-submit", cx);
        window.render_frame(cx);
        assert_eq!(page.read(cx).import_state().unwrap().error, error);
        window.click("deck-import-retry", cx);
        window.render_frame(cx);
        assert_eq!(page.read(cx).import_state().unwrap().value, bad);
    })
    .unwrap();
    for input in [
        "demo/tools",
        "npx skills add demo/tools --skill beta",
        "https://github.com/demo/tools",
    ] {
        page.update(cx, |p, cx| {
            p.open_import();
            p.import_state_mut().unwrap().value = input.into();
            cx.notify();
        });
        cx.update_window(win.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("deck-import-repo-detected").visible());
            window.click("deck-import-submit", cx);
            window.render_frame(cx);
            assert!(window.try_find("deck-import-card").is_none());
        })
        .unwrap();
        let req = received.borrow_mut().pop().unwrap();
        assert_eq!(req.input, input);
        assert!(req.auto_scan);
    }
    events::unsubscribe_request_import_source(sub);
}
