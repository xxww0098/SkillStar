//! accounts 左侧 agent 竖排骨架测试。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::collections::BTreeMap;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::rail::AccountsRailView;
use ss_gui_kit::pages::accounts::types::AgentRow;

#[gpui_kit::test]
fn accounts_rail_view_rows_click_select(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut counts = BTreeMap::new();
    counts.insert("codex".to_string(), 2usize);
    let view = AccountsRailView {
        agents: vec![
            AgentRow {
                id: "codex".into(),
                display_name: "Codex".into(),
                ..Default::default()
            },
            AgentRow {
                id: "claude".into(),
                display_name: "Claude".into(),
                ..Default::default()
            },
        ],
        selected: Some("codex".into()),
        counts,
        collapsed: false,
    };
    let (handle, view) =
        common::open_window(cx, Some(size(px(300.), px(800.))), |_, cx| cx.new(|_| view));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("accounts-rail").visible());
        assert!(window.find("accounts-rail-box").visible());
        assert!(window.find("rail-codex").visible());
        assert!(window.find("rail-grip-codex").visible());
        assert!(window.find("rail-icon-codex").visible());
        assert!(window.find("rail-name-codex").visible());
        assert!(window.find("rail-count-codex").visible());
        assert_eq!(view.read(cx).active_index(), 0);
        window.click("rail-claude", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).selected.as_deref(), Some("claude"));
        assert_eq!(view.read(cx).active_index(), 1);
    });
}
#[gpui_kit::test]
fn accounts_rail_view_collapsed_hides_name_and_count(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let view = AccountsRailView {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        collapsed: true,
        ..Default::default()
    };
    let (handle, _view) =
        common::open_window(cx, Some(size(px(100.), px(400.))), |_, cx| cx.new(|_| view));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("rail-codex").visible());
        assert!(window.find("rail-icon-codex").visible());
        let icon = window.find("rail-icon-codex").bounds();
        assert_eq!(icon.size.width, px(18.));
        assert_eq!(icon.center(), window.find("rail-codex").bounds().center());
        assert!(window.try_find("rail-name-codex").is_none());
        assert!(window.try_find("rail-count-codex").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn rail_tracks_press_threshold_axis_cancellation_and_half_stride(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, test::TestEventExt as _};
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(230.), px(400.))), |_, cx| {
        cx.new(|_| AccountsRailView {
            agents: ["codex", "claude", "grok"]
                .into_iter()
                .map(|id| AgentRow {
                    id: id.into(),
                    display_name: id.into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let at = w.find("rail-codex").bounds().center();
        let start = |w: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            w.pointer_move(at, None, cx);
            w.pointer_down(at, Left, cx);
        };
        start(w, cx);
        let jitter = at + point(px(4.), px(5.));
        w.pointer_move(jitter, Some(Left), cx);
        assert!(!cx.has_active_drag());
        w.pointer_up(jitter, Left, cx);
        assert_eq!(view.read(cx).selected.as_deref(), Some("codex"));
        w.render_frame(cx);
        start(w, cx);
        w.pointer_move(at + point(px(17.), px(3.)), Some(Left), cx);
        w.pointer_move(at + point(px(17.), px(44.)), Some(Left), cx);
        assert!(!cx.has_active_drag());
        w.pointer_up(at + point(px(17.), px(44.)), Left, cx);
        w.render_frame(cx);
        start(w, cx);
        let far = at + point(px(0.), px(72.));
        w.pointer_move(far, Some(Left), cx);
        assert!(cx.has_active_drag());
        w.render_frame(cx);
        assert!(w.find("drag-preview").visible());
        w.press("escape", cx);
        assert!(!cx.has_active_drag());
        w.pointer_up(far, Left, cx);
        assert_eq!(view.read(cx).active_index(), 0);
        w.render_frame(cx);
        start(w, cx);
        let next = at + point(px(0.), px(19.));
        w.pointer_move(next, Some(Left), cx);
        w.pointer_up(next, Left, cx);
        assert_eq!(view.read(cx).active_index(), 1);
        assert_eq!(view.read(cx).agents[0].id, "claude");
    })
    .unwrap();
}

#[gpui_kit::test]
fn grip_reorders_by_keyboard_and_reduced_drag_only_marks_a_valid_gap(cx: &mut TestAppContext) {
    use gpui_kit::{CursorStyle, MouseButton::Left, point, test::TestEventExt as _};
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(230.), px(400.))), |_, cx| {
        cx.new(|_| AccountsRailView {
            agents: ["codex", "claude", "grok"]
                .into_iter()
                .map(|id| AgentRow {
                    id: id.into(),
                    display_name: id.into(),
                    ..Default::default()
                })
                .collect(),
            selected: Some("codex".into()),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        cx.set_reduce_motion(true);
        w.render_frame(cx);
        w.press("tab", cx);
        w.press("alt-down", cx);
        assert_eq!(view.read(cx).active_index(), 1);
        w.press("alt-down", cx);
        assert_eq!(view.read(cx).active_index(), 2);
        w.press("alt-up", cx);
        assert_eq!(view.read(cx).active_index(), 1);
        let source = w.find("rail-codex").bounds();
        let first = w.find("rail-claude").bounds();
        let at = source.center();
        w.pointer_move(at, None, cx);
        w.pointer_down(at, Left, cx);
        w.pointer_move(at + point(px(0.), px(7.)), Some(Left), cx);
        assert_eq!(cx.active_drag_cursor_style(), Some(CursorStyle::ClosedHand));
        assert!(w.try_find("drag-hint").is_none());
        w.pointer_move(first.center(), Some(Left), cx);
        let hint = w.find("drag-hint").bounds();
        assert!(hint.size.width > px(150.) && hint.size.height <= px(2.));
        assert!(hint.center().y < first.center().y);
        assert!(w.try_find("drag-preview").is_none());
        assert_eq!(w.find("rail-codex").bounds(), source);
        assert_eq!(w.find("rail-claude").bounds(), first);
        let outside = point(px(100.), px(250.));
        w.pointer_move(outside, Some(Left), cx);
        assert!(w.try_find("drag-hint").is_none());
        w.pointer_up(outside, Left, cx);
        assert!(!cx.has_active_drag());
        assert_eq!(view.read(cx).active_index(), 1);
        assert!(w.try_find("drag-landing").is_none());
    })
    .unwrap();
}
