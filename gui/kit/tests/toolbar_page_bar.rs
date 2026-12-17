//! PageBar 组合壳的无头测试。
#![allow(clippy::unwrap_used, reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it")]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::InteractiveElement as _;
use gpui_kit::TestSupportExt as _;
use gpui_kit::{AppContext, Context, IntoElement, ParentElement as _, Render, TestAppContext, Window, div, px, size};
use ss_gui_kit::theme::ThemeMode;
use ss_gui_kit::toolbar::{
    BarButtonTone, BarIconButtonProps, BarPrimaryProps, BarSearchInputProps, BarSecondaryProps,
    BarSegmentSlotProps, BarSegmentTone, BarViewToggleProps, PageBarProps, bar_count, bar_icon_button,
    bar_primary, bar_search_input, bar_segment_slot, bar_segmented, bar_secondary, bar_text_chip,
    bar_view_toggle, page_bar,
};

struct Harness;

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(page_bar(
            PageBarProps {
                drag_id: Some("toolbar-test".into()),
                search: Some(div().id("bar-search-x").child("q").test_support().into_any_element()),
                filters: vec![bar_text_chip("filter")],
                actions: vec![bar_count("3")],
                ..Default::default()
            },
            ThemeMode::default(),
        ))
    }
}

#[gpui_kit::test]
fn page_bar_renders_its_slots(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(200.))), |_, cx| {
        cx.new(|_| Harness)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("toolbar-test-drag").visible());
        assert!(window.find("bar-search-x").visible());
        assert!(window.find("bar-text-chip").visible());
        assert!(window.find("bar-count").visible());
    })
    .unwrap();
}

struct SegmentHarness;

impl Render for SegmentHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(bar_segmented(
            Some("view-toggle"),
            vec![
                bar_segment_slot(
                    BarSegmentSlotProps {
                        test_id: "view-grid".into(),
                        label: Some("grid".into()),
                        selected: true,
                        tone: BarSegmentTone::Mode,
                    },
                    ThemeMode::default(),
                ),
                bar_segment_slot(
                    BarSegmentSlotProps {
                        test_id: "view-list".into(),
                        label: Some("list".into()),
                        selected: false,
                        tone: BarSegmentTone::Mode,
                    },
                    ThemeMode::default(),
                ),
            ],
            ThemeMode::default(),
        ))
    }
}

#[gpui_kit::test]
fn bar_segmented_renders_its_slots(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(200.))), |_, cx| {
        cx.new(|_| SegmentHarness)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("view-toggle").visible());
        assert!(window.find("view-grid").visible());
        assert!(window.find("view-list").visible());
    })
    .unwrap();
}

struct ViewToggleHarness;

impl Render for ViewToggleHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(bar_view_toggle(
                BarViewToggleProps {
                    grid_test_id: "toggle-grid".into(),
                    list_test_id: "toggle-list".into(),
                    test_id: Some("toggle-track".into()),
                    list_mode: false,
                },
                ThemeMode::default(),
            ))
            .child(bar_search_input(
                BarSearchInputProps {
                    value: "abc".into(),
                    placeholder: "search".into(),
                    input_test_id: "search-input".into(),
                    box_test_id: Some("search-box".into()),
                    clear_test_id: Some("search-clear".into()),
                },
                ThemeMode::default(),
            ))
    }
}

#[gpui_kit::test]
fn bar_view_toggle_and_search_input_render(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(200.))), |_, cx| {
        cx.new(|_| ViewToggleHarness)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("toggle-track").visible());
        assert!(window.find("toggle-grid").visible());
        assert!(window.find("toggle-list").visible());
        assert!(window.find("search-box").visible());
        assert!(window.find("search-input").visible());
        assert!(window.find("search-clear").visible());
    })
    .unwrap();
}

struct ButtonHarness;

impl Render for ButtonHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(bar_primary(
                BarPrimaryProps { test_id: Some("btn-primary".into()), label: "Go".into(), disabled: false },
                ThemeMode::default(),
            ))
            .child(bar_secondary(
                BarSecondaryProps { test_id: Some("btn-secondary".into()), label: "Back".into(), disabled: false },
                ThemeMode::default(),
            ))
            .child(bar_icon_button(
                BarIconButtonProps {
                    test_id: Some("btn-icon".into()),
                    label: Some("More".into()),
                    loading: false,
                    disabled: false,
                    active: false,
                    tone: BarButtonTone::Default,
                },
                ThemeMode::default(),
            ))
    }
}

#[gpui_kit::test]
fn bar_primary_secondary_and_icon_button_render(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(800.), px(200.))), |_, cx| {
        cx.new(|_| ButtonHarness)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("btn-primary").visible());
        assert!(window.find("btn-secondary").visible());
        assert!(window.find("btn-icon").visible());
        assert!(window.find("btn-icon-face").visible());
    })
    .unwrap();
}
