//! skill_cards 域桥接线的点击回归：deck 卡 / 详情抽屉的 agent toggle 必须真的
//! 调 `SkillCardsBridge::toggle_deck_agent`，而不是只改本地 state。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-*-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::skill_cards::bridge::SkillCardsBridge;
use ss_gui_kit::pages::skill_cards::deck_query::{
    AgentRailProfile, DeckRecord, DeckSnapshot, LinkReport,
};
use ss_gui_kit::pages::skill_cards::state::SkillCardsState;
use ss_gui_kit::pages::skill_cards::view::SkillCardsPage;

#[derive(Default)]
struct RecordingSkillCardsBridge {
    toggles: Rc<RefCell<Vec<(String, String, bool)>>>,
    snapshot: DeckSnapshot,
    fail_toggle: bool,
    linked_all: RefCell<Vec<String>>,
    duplicates: Rc<RefCell<Vec<String>>>,
    deletes: Rc<RefCell<Vec<String>>>,
}

impl SkillCardsBridge for RecordingSkillCardsBridge {
    fn snapshot(&self) -> Result<DeckSnapshot, String> {
        Ok(self.snapshot.clone())
    }

    fn toggle_deck_agent(
        &self,
        deck_id: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<LinkReport, String> {
        self.toggles
            .borrow_mut()
            .push((deck_id.to_string(), agent_id.to_string(), enable));
        if self.fail_toggle {
            Err("toggle failed".to_string())
        } else {
            Ok(LinkReport::default())
        }
    }

    fn link_all(&self, id: &str) -> Result<LinkReport, String> {
        self.linked_all.borrow_mut().push(id.to_owned());
        Ok(LinkReport::default())
    }

    fn duplicate_deck(&self, _deck_id: &str) -> Result<(), String> {
        self.duplicates.borrow_mut().push(_deck_id.to_string());
        Ok(())
    }

    fn delete_deck(&self, _deck_id: &str) -> Result<(), String> {
        self.deletes.borrow_mut().push(_deck_id.to_string());
        Ok(())
    }
}

fn state_with_one_deck(selected: bool) -> SkillCardsState {
    SkillCardsState {
        decks: vec![DeckRecord {
            id: "a".into(),
            name: "Alpha".into(),
            skills: vec!["s1".into()],
            ..Default::default()
        }],
        rail_agents: vec![AgentRailProfile {
            id: "codex".into(),
            display_name: "Codex".into(),
            icon: None,
        }],
        loaded: true,
        selected_deck_id: selected.then(|| "a".to_string()),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn deck_rail_toggle_click_calls_the_skill_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let calls: Rc<RefCell<Vec<(String, String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(false)))
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.set_skill_bridge(Rc::new(RecordingSkillCardsBridge {
                toggles: calls.clone(),
                ..Default::default()
            }));
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-rail-a-codex", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            calls.borrow().as_slice(),
            &[("a".to_string(), "codex".to_string(), true)]
        );
        let state = view.read(cx).state();
        assert_eq!(state.decks[0].agent_links, Some(vec!["codex".to_string()]));
        assert!(
            state.link_pending.is_empty(),
            "the bridge round-trip clears the pending slot"
        );
    });
}

#[gpui_kit::test]
fn deck_drawer_toggle_click_calls_the_skill_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let calls: Rc<RefCell<Vec<(String, String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(true)))
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.set_skill_bridge(Rc::new(RecordingSkillCardsBridge {
                toggles: calls.clone(),
                ..Default::default()
            }));
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-drawer-toggle-a-codex", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            calls.borrow().as_slice(),
            &[("a".to_string(), "codex".to_string(), true)]
        );
        assert!(view.read(cx).state().link_pending.is_empty());
    });
}

#[gpui_kit::test]
fn deck_rail_toggle_click_rolls_back_when_the_bridge_fails(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let calls: Rc<RefCell<Vec<(String, String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(false)))
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.set_skill_bridge(Rc::new(RecordingSkillCardsBridge {
                toggles: calls.clone(),
                fail_toggle: true,
                ..Default::default()
            }));
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-rail-a-codex", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(calls.borrow().len(), 1);
        let state = view.read(cx).state();
        assert_eq!(
            state.decks[0].agent_links, None,
            "a failed bridge call rolls the flip back"
        );
        assert!(state.link_pending.is_empty());
    });
}

#[gpui_kit::test]
fn refresh_replaces_state_from_the_skill_bridge_snapshot(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let snapshot = DeckSnapshot {
        decks: vec![DeckRecord {
            id: "b".into(),
            name: "Beta".into(),
            ..Default::default()
        }],
        installed_skills: vec!["s9".into()],
        agents: Vec::new(),
    };
    let (_, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(SkillCardsState::default()))
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.set_skill_bridge(Rc::new(RecordingSkillCardsBridge {
                snapshot,
                ..Default::default()
            }));
            assert!(page.refresh());
        });
    });
    cx.update(|cx| {
        let state = view.read(cx).state();
        assert_eq!(state.decks[0].id, "b");
        assert!(state.installed_skills.contains("s9"));
        assert!(state.loaded);
    });
}

#[gpui_kit::test]
fn deck_share_click_opens_the_share_sheet_for_that_deck(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(false)))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-share-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert_eq!(
            page.share_state()
                .open
                .as_ref()
                .map(|deck| deck.name.clone()),
            Some("Alpha".to_string())
        );
    });
}

#[gpui_kit::test]
fn deck_more_menu_duplicate_calls_the_skill_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingSkillCardsBridge::default());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(false)))
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_skill_bridge(bridge.clone())));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-more-a", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state().deck_menu_id.as_deref(), Some("a")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-menu-duplicate-a").visible());
        window.click("deck-menu-duplicate-a", cx);
    })
    .unwrap();
    assert_eq!(bridge.duplicates.borrow().as_slice(), &["a".to_string()]);
    cx.update(|cx| assert!(view.read(cx).state().deck_menu_id.is_none()));
}

#[gpui_kit::test]
fn deck_more_menu_delete_calls_the_skill_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingSkillCardsBridge::default());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state_with_one_deck(false)))
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_skill_bridge(bridge.clone())));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-more-a", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-menu-delete-a").visible());
        window.click("deck-menu-delete-a", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(bridge.deletes.borrow().as_slice(), &["a".to_string()]);
}

#[gpui_kit::test]
fn drawer_links_all_and_cancels_delete(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = state_with_one_deck(true);
    let bridge = Rc::new(RecordingSkillCardsBridge {
        snapshot: DeckSnapshot {
            decks: state.decks.clone(),
            agents: state.rail_agents.clone(),
            ..Default::default()
        },
        ..Default::default()
    });
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update(|cx| view.update(cx, |page, _| page.set_skill_bridge(bridge.clone())));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.find("deck-detail-scroll").bounds().bottom()
                <= window.find("deck-drawer-edit").bounds().top()
        );
        window.click("deck-drawer-link-all", cx);
        window.render_frame(cx);
        window.click("deck-drawer-more", cx);
        window.render_frame(cx);
        assert!(
            window.find("deck-menu-delete-a").bounds().bottom()
                <= window.find("deck-drawer-more").bounds().top()
        );
        window.click("deck-menu-delete-a", cx);
        window.render_frame(cx);
        window.click("confirm-cancel", cx);
        window.render_frame(cx);
        assert!(window.find("deck-detail-drawer").visible());
    })
    .unwrap();
    assert_eq!(bridge.linked_all.borrow().as_slice(), ["a"]);
    assert!(bridge.deletes.borrow().is_empty());
}
