//! Notice band 视图集成测试。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::events::{ToastRequest, ToastTone};
use ss_gui_kit::notice_band_view::NoticeBandView;

fn request(message: &str) -> ToastRequest {
    ToastRequest {
        tone: ToastTone::Info,
        message: message.into(),
        replace_key: None,
        pinned: false,
        action: None,
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: false,
    }
}

#[gpui_kit::test]
fn notice_band_shows_the_current_toast_and_close_marks_it_closing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| NoticeBandView::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("notice-band").is_none());
    })
    .unwrap();
    cx.update(|cx| view.update(cx, |view, _| view.push(&request("hello"), 0)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("notice-band").visible());
        assert!(window.find("notice-row-1").visible());
        window.click("notice-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).board.current().unwrap().closing));
}

use gpui_kit::test::TestEventExt as _;
use ss_gui_kit::events::{ToastAction, ToastKind, publish_toast_request};
use ss_gui_kit::shell::ShellView;
use std::{cell::Cell, rc::Rc, time::Duration};

fn advance(cx: &mut TestAppContext, ms: u64) {
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn undo_pauses_at_focus_and_activates_once_from_the_keyboard(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let band = cx.update(|cx| shell.read(cx).notice_band().unwrap().clone());
    let runs = Rc::new(Cell::new(0));
    let calls = runs.clone();
    let mut req = request("removed");
    req.undo = true;
    req.action = Some(ToastAction {
        label: "Undo".into(),
        run: Rc::new(move |_| calls.set(calls.get() + 1)),
    });
    publish_toast_request(req);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("notice-undo").label(), Some("5"));
        assert_eq!(w.find("notice-action").label(), Some("Undo"));
        assert_eq!(w.find("notice-close").bounds().size, size(px(28.), px(28.)));
    })
    .unwrap();
    advance(cx, 1250);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("notice-undo").label(), Some("4"));
        // Reach the action button without depending on how many inputs the current page has.
        w.focus_prev(cx);
        w.render_frame(cx);
        assert_eq!(w.find("notice-close").focused(), Some(true));
        w.press("shift-tab", cx);
        w.render_frame(cx);
        assert_eq!(w.find("notice-action").focused(), Some(true));
        w.render_frame(cx);
    })
    .unwrap();
    advance(cx, 6000);
    cx.update(|cx| assert!(band.read(cx).board.current().unwrap().held));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("notice-undo").label(), Some("4"));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(runs.get(), 1);
        assert!(w.try_find("notice-action").is_none());
        assert!(w.try_find("notice-undo").is_none());
        assert_eq!(w.find("notice-message").label(), Some("已恢复"));
        w.blur(cx);
        w.render_frame(cx);
    })
    .unwrap();
    advance(cx, 1500);
    advance(cx, 205);
    cx.update(|cx| assert_eq!(band.read(cx).board.entry_count(), 0));
}

#[gpui_kit::test]
fn hovering_and_keyboard_focus_hold_independently_and_escape_only_dismisses_notice(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let (handle, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let band = cx.update(|cx| shell.read(cx).notice_band().unwrap().clone());
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("sidebar-settings", cx);
        w.render_frame(cx);
    })
    .unwrap();
    publish_toast_request(request("Saved"));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.hover("notice-close", cx);
    })
    .unwrap();
    advance(cx, 4000);
    cx.update(|cx| assert!(band.read(cx).board.current().unwrap().held));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.focus_prev(cx);
        w.render_frame(cx);
        assert_eq!(w.find("notice-close").focused(), Some(true));
        w.hover("settings-close", cx);
        w.render_frame(cx);
    })
    .unwrap();
    advance(cx, 4000);
    cx.update(|cx| assert!(band.read(cx).board.current().unwrap().held));
    cx.update_window(handle.into(), |_, w, cx| {
        w.key_down("escape", false, cx);
        w.render_frame(cx);
        assert!(w.find("settings-dialog").visible());
    })
    .unwrap();
    advance(cx, 210);
    cx.update(|cx| assert_eq!(band.read(cx).board.entry_count(), 0));
}

#[gpui_kit::test]
fn pending_notice_stays_until_settled_and_replacement_survives_old_exit(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let band = cx.update(|cx| shell.read(cx).notice_band().unwrap().clone());
    let mut req = request("Restarting");
    req.kind = Some(ToastKind::Progress);
    req.replace_key = Some("restart".into());
    req.pending = Some(true);
    publish_toast_request(req.clone());
    cx.update_window(handle.into(), |_, w, cx| w.render_frame(cx))
        .unwrap();
    advance(cx, 20000);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("notice-progress").visible());
        w.click("notice-close", cx);
        w.hover("sidebar-settings", cx);
        w.render_frame(cx);
    })
    .unwrap();
    req.pending = Some(false);
    req.message = "Ready".into();
    publish_toast_request(req);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.blur(cx);
        w.render_frame(cx);
    })
    .unwrap();
    advance(cx, 400);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("notice-row-1").visible());
        assert!(w.try_find("notice-progress").is_none());
        assert_eq!(w.find("notice-message").label(), Some("Ready"));
    })
    .unwrap();
    advance(cx, 2650);
    advance(cx, 210);
    cx.update(|cx| assert_eq!(band.read(cx).board.entry_count(), 0));
}
