//! skill_cards 页骨架的无头测试：deck 卡渲染、点选、视图切换、空态 / 无匹配。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::skill_cards::deck_query::{AgentRailProfile, DeckRecord};
use ss_gui_kit::pages::skill_cards::state::SkillCardsState;
use ss_gui_kit::pages::skill_cards::view::SkillCardsPage;

fn deck(id: &str, name: &str) -> DeckRecord {
    DeckRecord {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn skill_cards_page_renders_decks_and_selection(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![deck("a", "Alpha"), deck("b", "Beta")],
        loaded: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-card-a").visible());
        assert!(window.find("deck-card-b").visible());
        window.click("deck-card-b", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(view.read(cx).state().selected_deck_id.as_deref(), Some("b"));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-members-empty").visible());
        window.click("deck-view-list", cx);
    })
    .unwrap();

    cx.update(|cx| assert!(view.read(cx).state().view_list));
}

#[gpui_kit::test]
fn skill_cards_page_shows_the_detail_drawer_for_the_selected_deck(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![DeckRecord {
            id: "a".into(),
            name: "Alpha".into(),
            description: "desc".into(),
            skills: vec!["s1".into(), "s2".into()],
            ..Default::default()
        }],
        installed_skills: HashSet::from(["s1".to_string()]),
        rail_agents: vec![AgentRailProfile {
            id: "codex".into(),
            display_name: "Codex".into(),
            icon: None,
        }],
        loaded: true,
        selected_deck_id: Some("a".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-detail-scroll").visible());
        assert_eq!(
            window.find("deck-detail-drawer").bounds().size.width,
            px(328.0)
        );
        assert!(window.find("deck-member-s1").visible());
        assert!(window.find("deck-member-checkCircle-s1").visible());
        assert!(window.find("deck-member-alertTriangle-s2").visible());
        assert!(window.find("deck-drawer-toggle-a-codex").visible());
        window.click("deck-drawer-toggle-a-codex", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = view.read(cx).state();
        assert_eq!(state.decks[0].agent_links, Some(vec!["codex".to_string()]));
        assert!(state.link_pending.contains("a:codex"));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("close-deck-detail-drawer", cx);
    })
    .unwrap();

    view.update(cx, |page, cx| {
        assert_eq!(page.state().selected_deck_id.as_deref(), Some("a"));
        page.state_mut().finish_link_toggle("a", "codex");
        cx.notify();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("close-deck-detail-drawer", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state().selected_deck_id.is_none()));
}

#[gpui_kit::test]
fn skill_cards_page_shows_empty_and_no_match_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let empty = SkillCardsState {
        loaded: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(empty))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-empty").visible());
        assert!(window.find("deck-empty-icon").visible());
        assert!(window.find("deck-empty-create").visible());
    })
    .unwrap();

    let no_match = SkillCardsState {
        decks: vec![deck("a", "Alpha")],
        search_query: "zzz".into(),
        loaded: true,
        ..Default::default()
    };
    let (handle2, _view2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(no_match))
    });
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-no-match").visible());
        assert!(window.find("deck-no-match-title").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn skill_cards_page_deck_rail_slot_toggles_on_click(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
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
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-rail-a-codex").visible());
        window.click("deck-rail-a-codex", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state().decks[0].agent_links,
            Some(vec!["codex".to_string()])
        );
        assert!(view.read(cx).state().link_pending.contains("a:codex"));
    });
}

#[gpui_kit::test]
fn skill_cards_page_opens_create_import_and_share_dialogs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![deck("a", "Alpha")],
        loaded: true,
        selected_deck_id: Some("a".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-new-btn", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).create_group_state().is_some()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pack-dialog").visible());
        assert!(window.find("group-editor-veil").visible());
    })
    .unwrap();

    cx.update(|cx| view.update(cx, |view, _| view.close_create_group()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-import-btn", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).import_state().is_some()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-card").visible());
    })
    .unwrap();

    cx.update(|cx| view.update(cx, |view, _| view.close_import()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("deck-drawer-share", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).share_state().open.is_some()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("share-veil").visible());
    })
    .unwrap();
}

struct RecordingCreateBridge {
    payloads: Rc<RefCell<Vec<ss_gui_kit::pages::skill_cards::create_group_state::CommitPayload>>>,
}

impl ss_gui_kit::pages::skill_cards::bridge::CreateGroupBridge for RecordingCreateBridge {
    fn installed_skill_rows(
        &self,
    ) -> Result<Vec<ss_gui_kit::pages::skill_cards::create_group_logic::DeckSkillRow>, String> {
        Ok(vec![])
    }

    fn existing_deck_names(&self, _exclude_id: Option<&str>) -> Result<Vec<String>, String> {
        Ok(vec![])
    }

    fn commit_deck(
        &self,
        payload: ss_gui_kit::pages::skill_cards::create_group_state::CommitPayload,
    ) -> Result<(), String> {
        self.payloads.borrow_mut().push(payload);
        Ok(())
    }
}

#[gpui_kit::test]
fn skill_cards_page_create_group_ok_commits_through_the_bridge(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::skill_cards::create_group_logic::DeckSkillRow;

    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        loaded: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    let payloads = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let bridge = Rc::new(RecordingCreateBridge {
            payloads: payloads.clone(),
        });
        view.update(cx, |page, cx| {
            page.open_create_group(cx);
            {
                let create = page.create_group_state_mut().unwrap();
                create.name = "My Pack".into();
                create.set_rows(vec![DeckSkillRow {
                    name: "alpha".into(),
                    description: "A".into(),
                }]);
                create.members.push("alpha".into());
            }
            page.set_create_bridge(bridge);
        });
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("pack-create").visible());
        window.click("pack-create", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).create_group_state().is_none());
        assert_eq!(payloads.borrow().len(), 1);
        assert_eq!(payloads.borrow()[0].name, "My Pack");
        assert_eq!(payloads.borrow()[0].members, vec!["alpha".to_string()]);
    });
}

struct RecordingImportBridge;

impl ss_gui_kit::pages::skill_cards::bridge::DeckImportBridge for RecordingImportBridge {
    fn parse_share_code(
        &self,
        text: &str,
    ) -> Result<ss_gui_kit::pages::skill_cards::deck_import_state::ParsedShareCode, String> {
        Ok(
            ss_gui_kit::pages::skill_cards::deck_import_state::ParsedShareCode {
                kind: "deck".into(),
                name: format!("parsed-{text}"),
                ..Default::default()
            },
        )
    }

    fn looks_like_share_code(&self, _text: &str) -> bool {
        true
    }

    fn looks_like_repo_source(&self, _text: &str) -> bool {
        false
    }

    fn install_share_code(
        &self,
        _parsed: &ss_gui_kit::pages::skill_cards::deck_import_state::ParsedShareCode,
    ) -> Result<ss_gui_kit::pages::skill_cards::deck_import_state::ImportDone, String> {
        Ok(
            ss_gui_kit::pages::skill_cards::deck_import_state::ImportDone {
                requested: 1,
                installed: vec!["alpha".into()],
                ..Default::default()
            },
        )
    }

    fn install_bundle(
        &self,
        _path: &str,
    ) -> Result<ss_gui_kit::pages::skill_cards::deck_import_state::ImportDone, String> {
        Ok(Default::default())
    }
}

#[gpui_kit::test]
fn skill_cards_page_import_submit_commits_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        loaded: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.open_import();
            page.import_state_mut().unwrap().value = "agd-abc".into();
            page.set_import_bridge(Rc::new(RecordingImportBridge));
        });
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-import-submit").visible());
        window.click("deck-import-submit", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let import = view.read(cx).import_state().unwrap();
        assert_eq!(import.phase.as_str(), "completed");
        assert_eq!(import.done.requested, 1);
    });
}

struct RecordingShareBridge;

impl ss_gui_kit::pages::skill_cards::bridge::DeckShareBridge for RecordingShareBridge {
    fn build_deck_share_code(
        &self,
        deck: &ss_gui_kit::pages::skill_cards::share_sheet_state::ShareDeck,
    ) -> Result<ss_gui_kit::pages::skill_cards::share_sheet_state::ShareCodeOutcome, String> {
        Ok(
            ss_gui_kit::pages::skill_cards::share_sheet_state::ShareCodeOutcome {
                code: format!("CODE-{}", deck.name),
                remote_count: 1,
                local_count: 0,
            },
        )
    }

    fn export_deck_bundle(
        &self,
        _deck: &ss_gui_kit::pages::skill_cards::share_sheet_state::ShareDeck,
        _out_dir: Option<&str>,
    ) -> Result<String, String> {
        Ok("/tmp/deck.agd".into())
    }

    fn reveal_in_file_manager(&self, _folder: &str) -> Result<(), String> {
        Ok(())
    }
}

#[gpui_kit::test]
fn skill_cards_page_share_sheet_generates_code_and_exports_through_the_bridge(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![deck("a", "Alpha")],
        loaded: true,
        selected_deck_id: Some("a".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update(|cx| {
        view.update(cx, |page, cx| {
            page.set_share_bridge(Rc::new(RecordingShareBridge));
            page.open_share_for_selected(cx);
        });
    });
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).share_state().code.as_deref(),
            Some("CODE-Alpha")
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("share-veil").visible());
        assert!(window.find("share-code").visible());
        window.click("share-export", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).share_state().export_path.as_deref(),
            Some("/tmp/deck.agd")
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("share-export-path").visible());
        window.click("share-close", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).share_state().open.is_none());
    });
}

#[gpui_kit::test]
fn skill_cards_page_share_code_click_marks_copied(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![deck("a", "Alpha")],
        loaded: true,
        selected_deck_id: Some("a".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update(|cx| {
        view.update(cx, |page, cx| {
            page.set_share_bridge(Rc::new(RecordingShareBridge));
            page.open_share_for_selected(cx);
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("share-code", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).share_copied());
    });
}

#[gpui_kit::test]
fn skill_cards_page_loading_skeleton_matches_card_grid(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        loaded: false,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-skeleton").visible());
        assert!(window.try_find("share-sheet-layer").is_none());
        assert!(window.find("deck-skel-0-title").visible());
        assert!(window.find("deck-skel-0-line").visible());
        assert!(window.find("deck-skel-0-meta").visible());
        assert!(window.find("deck-skel-5-title").visible());
        assert!(window.try_find("deck-skel-6").is_none());
        assert_eq!(window.find("deck-skel-0").bounds().size.width, px(336.0));
        assert_eq!(window.find("deck-skel-0").bounds().size.height, px(160.0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn overflowing_agent_rail_scrolls_without_opening_the_deck(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: vec![DeckRecord {
            id: "a".into(),
            name: "Alpha".into(),
            skills: vec!["s1".into()],
            ..Default::default()
        }],
        rail_agents: (0..10)
            .map(|i| AgentRailProfile {
                id: format!("p{i}"),
                display_name: format!("Agent {i}"),
                icon: None,
            })
            .collect(),
        loaded: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let start = window.find("deck-rail-a-p0").bounds().origin.x;
        for _ in 0..2 {
            window.click("deck-rail-a-next", cx);
            window.render_frame(cx);
        }
        let last = window.find("deck-rail-a-p9").bounds().origin.x;
        assert_eq!(last - start, px(204.));
        window.click("deck-rail-a-p9", cx);
        window.render_frame(cx);
        window.click("deck-rail-a-prev", cx);
        window.render_frame(cx);
        assert_eq!(window.find("deck-rail-a-p1").bounds().origin.x, start);
    })
    .unwrap();
    cx.update(|cx| {
        let state = view.read(cx).state();
        assert_eq!(state.decks[0].agent_links, Some(vec!["p9".to_string()]));
        assert!(state.selected_deck_id.is_none());
    });
}

#[gpui_kit::test]
fn deck_board_virtualizes_rows_and_keeps_the_filter_when_switching_views(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = SkillCardsState {
        decks: (0..300)
            .map(|i| deck(&i.to_string(), if i % 2 == 0 { "Hidden" } else { "Found" }))
            .collect(),
        search_query: "Found".into(),
        loaded: true,
        ..Default::default()
    };
    let (window, _) = common::open_window(cx, Some(size(px(1082.), px(784.))), |_, cx| {
        cx.new(|_| SkillCardsPage::new(state))
    });
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("deck-card-0").is_none());
        assert!(w.try_find("deck-card-299").is_none());
        assert!(w.find("deck-card-1").visible());
        w.scroll(
            "deck-grid",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-40000.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.try_find("deck-card-1").is_none());
        assert!(w.find("deck-card-299").visible());
        w.click("deck-view-list", cx);
        w.render_frame(cx);
        assert!(w.try_find("deck-card-0").is_none());
        let first = w.find("deck-card-1").bounds();
        assert_eq!(
            w.find("deck-card-3").bounds().top() - first.bottom(),
            px(8.)
        );
        assert_eq!(w.find("deck-card-7").bounds().top() - first.top(), px(504.));
        assert!(w.try_find("back-to-top").is_none());
    })
    .unwrap();
}
