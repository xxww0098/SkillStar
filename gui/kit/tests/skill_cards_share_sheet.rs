//! 分享弹窗的交互测试：打开后的 veil / code / export 面。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::skill_cards::{
    bridge::DeckShareBridge,
    deck_query::DeckRecord,
    share_sheet_state::{ShareCodeOutcome, ShareDeck},
    state::SkillCardsState,
    view::SkillCardsPage,
};
use std::rc::Rc;

struct Demo;
impl DeckShareBridge for Demo {
    fn build_deck_share_code(&self, _: &ShareDeck) -> Result<ShareCodeOutcome, String> {
        Ok(ShareCodeOutcome {
            code: "agd-xxx".into(),
            remote_count: 1,
            local_count: 2,
        })
    }
    fn export_deck_bundle(&self, _: &ShareDeck, _: Option<&str>) -> Result<String, String> {
        Ok("/tmp/deck.agd".into())
    }
    fn reveal_in_file_manager(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
fn open(cx: &mut gpui_kit::Context<SkillCardsPage>) -> SkillCardsPage {
    let mut page = SkillCardsPage::new(SkillCardsState {
        loaded: true,
        decks: vec![DeckRecord {
            id: "d".into(),
            name: "Deck".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    page.set_share_bridge(Rc::new(Demo));
    page.open_share_for_deck("d", cx);
    page
}

#[gpui_kit::test]
fn share_sheet_view_shows_the_sheet_after_open(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) =
        common::open_window(cx, Some(size(px(800.), px(700.))), |_, cx| cx.new(open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("share-veil").visible());
        assert_eq!(window.find("share-card").bounds().size.width, px(460.0));
        assert!(window.find("share-close").visible());
        assert!(window.find("share-code").visible());
        assert!(window.find("share-export").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn share_sheet_view_shows_code_excluded_and_export_path(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) =
        common::open_window(cx, Some(size(px(800.), px(700.))), |_, cx| cx.new(open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("share-code-excluded").visible());
        window.click("share-code", cx);
        window.render_frame(cx);
        window.click("share-export", cx);
        window.render_frame(cx);
        assert!(window.find("share-export-path").visible());
        assert!(window.find("share-open-folder").visible());
        window.click("share-close", cx);
        window.render_frame(cx);
        assert!(window.try_find("share-card").is_none());
    })
    .unwrap();
}
