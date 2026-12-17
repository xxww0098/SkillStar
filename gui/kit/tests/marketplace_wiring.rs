//! marketplace 余项接线的集成测试：详情加载、scope 同步、翻译与 publisher 同步。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-*-in-tests does not reach it"
)]

mod common;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::marketplace::bridge::{MarketplaceBridge, TranslationFillReport};
use ss_gui_kit::pages::marketplace::detail_state::{DetailPhase, SkillDetailPayload, SkillDetails};
use ss_gui_kit::pages::marketplace::detail_translate::ModelRejection;
use ss_gui_kit::pages::marketplace::publisher::read_side::{PublisherRepoRow, PublisherState};
use ss_gui_kit::pages::marketplace::publisher::view::PublisherPage;
use ss_gui_kit::pages::marketplace::read_side::ReadSideState;
use ss_gui_kit::pages::marketplace::types::{
    MarketSkill, MarketTabId, SnapshotErrorInfo, SnapshotStatusTag,
};
use ss_gui_kit::pages::marketplace::view::MarketplacePage;

/// 可控的市场桥假件：记录每个真实调用，也供页面在同步/翻译/详情路径上读回值。
#[derive(Default)]
struct FakeMarketplaceBridge {
    detail_queue: RefCell<VecDeque<Result<SkillDetailPayload, String>>>,
    detail_calls: RefCell<Vec<(String, String)>>,
    sync_calls: RefCell<Vec<String>>,
    sync_error: RefCell<Option<String>>,
    descriptions_enabled: Cell<bool>,
    description_choices: RefCell<HashMap<String, bool>>,
    needs: Cell<bool>,
    lookups: RefCell<HashMap<String, String>>,
    blocked: Cell<bool>,
    set_choice_calls: RefCell<Vec<(String, bool)>>,
    fill_calls: RefCell<Vec<Vec<String>>>,
    fill_done: RefCell<Option<String>>,
    fill_rejection: RefCell<Option<ModelRejection>>,
    fill_error: Cell<bool>,
}

impl MarketplaceBridge for FakeMarketplaceBridge {
    fn install_skill(&self, _url: &str, name: &str) -> Result<String, String> {
        Ok(name.to_string())
    }

    fn uninstall_skill(&self, _source: &str, name: &str) -> Result<String, String> {
        Ok(name.to_string())
    }

    fn skill_detail(&self, source: &str, name: &str) -> Result<SkillDetailPayload, String> {
        self.detail_calls
            .borrow_mut()
            .push((source.to_string(), name.to_string()));
        self.detail_queue
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Err("no detail queued".to_string()))
    }

    fn sync_scope(&self, scope: &str) -> Result<(), String> {
        self.sync_calls.borrow_mut().push(scope.to_string());
        match self.sync_error.borrow().clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn descriptions_enabled(&self) -> bool {
        self.descriptions_enabled.get()
    }

    fn description_choice(&self, name: &str) -> Option<bool> {
        self.description_choices.borrow().get(name).copied()
    }

    fn needs_translation(&self, _text: &str) -> bool {
        self.needs.get()
    }

    fn translation_lookup(&self, source: &str) -> Option<String> {
        self.lookups.borrow().get(source).cloned()
    }

    fn descriptions_blocked(&self) -> bool {
        self.blocked.get()
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        self.set_choice_calls
            .borrow_mut()
            .push((name.to_string(), translated));
        self.description_choices
            .borrow_mut()
            .insert(name.to_string(), translated);
        Ok(())
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<TranslationFillReport, String> {
        self.fill_calls.borrow_mut().push(sources.to_vec());
        if self.fill_error.get() {
            return Err("fill failed".to_string());
        }
        if let Some(done_text) = self.fill_done.borrow().clone() {
            for source in sources {
                self.lookups
                    .borrow_mut()
                    .insert(source.clone(), done_text.clone());
            }
        }
        let done_text = self.fill_done.borrow().clone().unwrap_or_default();
        Ok(TranslationFillReport {
            done: sources
                .iter()
                .map(|source| (source.clone(), done_text.clone()))
                .collect(),
            rejection: self.fill_rejection.borrow().clone(),
        })
    }
}

fn detail_payload(status: &str, summary: Option<&str>) -> SkillDetailPayload {
    SkillDetailPayload {
        data: SkillDetails {
            summary: summary.map(str::to_string),
            ..Default::default()
        },
        snapshot_status: status.to_string(),
        snapshot_updated_at: None,
        error: None,
    }
}

fn skill_fixture() -> MarketSkill {
    MarketSkill {
        name: "a".into(),
        source: Some("src".into()),
        description: "hello".into(),
        ..Default::default()
    }
}

fn skill_state(skill: MarketSkill) -> ReadSideState {
    ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn marketplace_card_click_loads_detail_through_the_detail_loader(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("fresh", Some("full summary"))));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skill_state(skill_fixture())))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(
            bridge.detail_calls.borrow().as_slice(),
            &[("src".to_string(), "a".to_string())]
        );
        let page = view.read(cx);
        assert_eq!(
            page.detail().phase,
            DetailPhase::Ready(SkillDetails {
                summary: Some("full summary".into()),
                ..Default::default()
            })
        );
        assert!(bridge.sync_calls.borrow().is_empty());
    });
}

#[gpui_kit::test]
fn stale_detail_payload_syncs_the_detail_scope_once_then_rereads(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("stale", Some("stale summary"))));
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("fresh", Some("fresh summary"))));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skill_state(skill_fixture())))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            &["skill_detail:src/a".to_string()]
        );
        assert_eq!(bridge.detail_calls.borrow().len(), 2);
        assert_eq!(
            view.read(cx).detail().phase,
            DetailPhase::Ready(SkillDetails {
                summary: Some("fresh summary".into()),
                ..Default::default()
            })
        );
    });
}

#[gpui_kit::test]
fn detail_failure_then_retry_rereads_through_the_loader_and_syncs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Err("boom".to_string()));
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("fresh", Some("retried summary"))));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skill_state(skill_fixture())))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(matches!(
            &view.read(cx).detail().phase,
            DetailPhase::Failed(error) if error == "boom"
        ));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-detail-retry").visible());
        window.click("mk-detail-retry", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            &["skill_detail:src/a".to_string()]
        );
        assert_eq!(bridge.detail_calls.borrow().len(), 2);
        assert_eq!(
            view.read(cx).detail().phase,
            DetailPhase::Ready(SkillDetails {
                summary: Some("retried summary".into()),
                ..Default::default()
            })
        );
    });
}

#[gpui_kit::test]
fn refresh_uses_the_current_scope_sync_then_reloads(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            MarketplacePage::new(ReadSideState {
                loading: false,
                ..Default::default()
            })
        })
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-refresh", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            &["leaderboard_all".to_string()]
        );
        assert!(view.read(cx).state().synced_flash);
        assert!(!view.read(cx).state().refreshing);
    });

    view.update(cx, |page, _| {
        page.state_mut().tab = MarketTabId::Hot;
        page.state_mut().query = "query".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-refresh", cx);
    })
    .unwrap();
    cx.update(|_| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice()[1],
            "search_seed:query"
        );
    });
}

#[gpui_kit::test]
fn empty_sync_and_banner_retry_use_the_current_scope_sync(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            MarketplacePage::new(ReadSideState {
                loading: false,
                snapshot_status: SnapshotStatusTag::Miss,
                ..Default::default()
            })
        })
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-empty-sync", cx);
    })
    .unwrap();
    cx.update(|_| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            &["leaderboard_all".to_string()]
        );
    });

    let bridge2 = Rc::new(FakeMarketplaceBridge::default());
    let (handle2, view2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            MarketplacePage::new(ReadSideState {
                loading: false,
                snapshot_error: Some(SnapshotErrorInfo {
                    kind: SnapshotStatusTag::RemoteError,
                    scope: "s".into(),
                    detail: "boom".into(),
                }),
                ..Default::default()
            })
        })
    });
    view2.update(cx, |page, _| page.set_bridge(bridge2.clone()));
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-banner-retry", cx);
    })
    .unwrap();
    cx.update(|_| {
        assert_eq!(
            bridge2.sync_calls.borrow().as_slice(),
            &["leaderboard_all".to_string()]
        );
    });
}

#[gpui_kit::test]
fn translation_button_writes_choice_and_fills_description(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge.needs.set(true);
    bridge.fill_done.replace(Some("你好".to_string()));
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("fresh", None)));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skill_state(skill_fixture())))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
        window.render_frame(cx);
        assert!(window.find("mk-detail-translate").visible());
        window.click("mk-detail-translate", cx);
    })
    .unwrap();

    assert_eq!(
        bridge.set_choice_calls.borrow().as_slice(),
        &[("a".to_string(), true)]
    );
    assert_eq!(
        bridge.fill_calls.borrow().as_slice(),
        &[vec!["hello".to_string()]]
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-drawer-translation").visible());
        assert!(window.find("mk-detail-translate").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn translation_retry_after_failed_fill_uses_the_real_fill_path(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge.needs.set(true);
    bridge.fill_error.set(true);
    bridge.fill_done.replace(Some("你好".to_string()));
    bridge
        .detail_queue
        .borrow_mut()
        .push_back(Ok(detail_payload("fresh", None)));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MarketplacePage::new(skill_state(skill_fixture())))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mk-card-a", cx);
        window.render_frame(cx);
        window.click("mk-detail-translate", cx);
        window.render_frame(cx);
        assert!(window.find("mk-translate-retry").visible());
    })
    .unwrap();
    assert_eq!(bridge.fill_calls.borrow().len(), 1);

    bridge.fill_error.set(false);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("mk-translate-retry", cx);
    })
    .unwrap();
    cx.update(|_| {
        assert_eq!(bridge.fill_calls.borrow().len(), 2);
        assert_eq!(
            bridge.set_choice_calls.borrow().last(),
            Some(&("a".to_string(), true))
        );
    });
}

#[gpui_kit::test]
fn publisher_sync_button_syncs_the_current_publisher_scope(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    let state = PublisherState {
        publisher_name: Some("Me".into()),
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
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("pd-sync-btn", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            &["publisher_repos:me".to_string()]
        );
        assert!(view.read(cx).state().refreshed_flash);
        assert!(!view.read(cx).state().refreshing);
    });
}

#[gpui_kit::test]
fn visible_cards_queue_uncached_descriptions_once_and_skip_hidden_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    bridge.descriptions_enabled.set(true);
    bridge.needs.set(true);
    *bridge.fill_done.borrow_mut() = Some("翻译".into());
    bridge
        .lookups
        .borrow_mut()
        .insert("description 2".into(), "已有译文".into());
    bridge
        .description_choices
        .borrow_mut()
        .insert("item-3".into(), false);
    let skills = (0..90)
        .map(|i| MarketSkill {
            name: format!("item-{i}"),
            description: format!("description {}", if i == 1 { 0 } else { i }),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let state = ReadSideState {
        loading: false,
        skills: skills.clone(),
        loaded_skills: skills,
        ..Default::default()
    };
    let (handle, _page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            let mut page = MarketplacePage::new(state);
            page.set_bridge(bridge.clone());
            page
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(bridge.fill_calls.borrow().is_empty());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(25));
    cx.run_until_parked();
    {
        let calls = bridge.fill_calls.borrow();
        assert_eq!(calls.len(), 1);
        assert!((2..=20).contains(&calls[0].len()));
        assert_eq!(
            calls[0]
                .iter()
                .filter(|s| s.as_str() == "description 0")
                .count(),
            1
        );
        for skipped in [2, 3, 89] {
            assert!(!calls[0].contains(&format!("description {skipped}")));
        }
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.scroll(
            "mk-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-900.))),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(25));
    cx.run_until_parked();
    let calls = bridge.fill_calls.borrow();
    assert_eq!(calls.len(), 2);
    assert!(!calls[1].iter().any(|s| calls[0].contains(s)));
}

#[gpui_kit::test]
fn publisher_failure_expands_details_and_retries_the_same_repo(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(FakeMarketplaceBridge::default());
    *bridge.sync_error.borrow_mut() = Some("offline".into());
    let state = PublisherState {
        publisher_name: Some("Owner".into()),
        active_repo: Some("owner/repo".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| PublisherPage::new(state))
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("pd-sync-btn", cx);
        w.render_frame(cx);
        assert!(w.find("pd-error").visible());
        assert!(w.try_find("pd-banner-detail").is_none());
        w.click("pd-banner-detail-toggle", cx);
        w.render_frame(cx);
        assert!(w.find("pd-banner-detail").visible());
        *bridge.sync_error.borrow_mut() = None;
        w.click("pd-banner-retry", cx);
        w.render_frame(cx);
        assert!(w.try_find("pd-error").is_none());
        assert_eq!(
            bridge.sync_calls.borrow().as_slice(),
            ["repo_skills:owner/repo", "repo_skills:owner/repo"]
        );
    })
    .unwrap();
}
