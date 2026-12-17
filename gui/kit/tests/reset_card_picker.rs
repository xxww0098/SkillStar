//! reset card 种类选择器测试。
#![allow(clippy::unwrap_used, reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it")]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::reset_card::UsableResetCard;
use ss_gui_kit::pages::accounts::reset_card_view::ResetCardKindPickerView;

#[gpui_kit::test]
fn reset_card_kind_picker_lists_and_selects(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let view = ResetCardKindPickerView {
        cards: vec![
            UsableResetCard { key: "five_hour".into(), label: "5h".into(), count: 1 },
            UsableResetCard { key: "week".into(), label: "Week".into(), count: 2 },
        ],
        chosen: "five_hour".into(),
    };
    let (handle, view) = common::open_window(cx, Some(size(px(400.), px(200.))), |_, cx| {
        cx.new(|_| view)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("reset-card-picker").visible());
        assert!(window.find("reset-card-option-five_hour").visible());
        assert!(window.find("reset-card-option-week").visible());
        window.click("reset-card-option-week", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).chosen, "week"));
}

#[gpui_kit::test]
fn reset_card_confirm_view_body_follows_chosen(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::reset_card_view::ResetCardConfirmView;
    cx.update(gpui_kit::init);
    let view = ResetCardConfirmView {
        cards: vec![
            UsableResetCard { key: "five_hour".into(), label: "5h".into(), count: 1 },
            UsableResetCard { key: "week".into(), label: "Week".into(), count: 2 },
        ],
        chosen: "five_hour".into(),
    };
    let (handle, view) = common::open_window(cx, Some(size(px(400.), px(300.))), |_, cx| {
        cx.new(|_| view)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("reset-card-confirm").visible());
        assert!(window.find("reset-card-confirm-body").visible());
        window.click("reset-card-option-week", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).chosen, "week"));
    cx.update(|cx| assert!(view.read(cx).body().contains("Week")));
}
