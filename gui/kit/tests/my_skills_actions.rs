//! my_skills 动作桥接线：点击真的走到 `MySkillsActions`（假桥记录调用）。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::my_skills::actions::RecoveryAction;
use ss_gui_kit::pages::my_skills::actions::{BatchLinkReport, MySkillsActions};
use ss_gui_kit::pages::my_skills::detail_drawer_actions::{DrawerExtrasDto, ToggleOutcome};
use ss_gui_kit::pages::my_skills::detail_facts::AgentLinkReport;
use ss_gui_kit::pages::my_skills::filters::{AgentProfileRecord, SkillRecord};
use ss_gui_kit::pages::my_skills::state::MySkillsState;
use ss_gui_kit::pages::my_skills::updates::UpdateReport;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;

#[derive(Default)]
struct FakeActions {
    log: Rc<RefCell<Vec<String>>>,
    toggle_outcome: RefCell<Option<ToggleOutcome>>,
    pending: usize,
    extras: DrawerExtrasDto,
    skills: RefCell<Vec<SkillRecord>>,
}

impl FakeActions {
    fn take_log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
    fn record(&self, line: String) {
        self.log.borrow_mut().push(line);
    }
}

impl MySkillsActions for FakeActions {
    fn inspect_drawer(&self, _: &str) -> DrawerExtrasDto {
        self.extras.clone()
    }
    fn recover_deployment(
        &self,
        skill: &str,
        agent: &str,
        action: RecoveryAction,
    ) -> Result<Option<String>, String> {
        self.record(format!("recover:{skill}:{agent}:{action:?}"));
        Ok(Some("saved".into()))
    }
    fn uninstall_skill(&self, name: &str) -> Result<(), String> {
        self.record(format!("uninstall:{name}"));
        Ok(())
    }

    fn uninstall_skills(&self, names: &[String]) -> Result<(), String> {
        self.record(format!("uninstall_many:{}", names.join(",")));
        Ok(())
    }

    fn toggle_skill_agent(
        &self,
        skill_name: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<ToggleOutcome, String> {
        self.record(format!("toggle:{skill_name}:{agent_id}:{enable}"));
        Ok(self
            .toggle_outcome
            .borrow()
            .clone()
            .unwrap_or(ToggleOutcome::Applied))
    }

    fn set_skill_agent_links(
        &self,
        skill_name: &str,
        agent_ids: &[String],
        enable: bool,
    ) -> Result<AgentLinkReport, String> {
        self.record(format!(
            "set_links:{skill_name}:{}:{enable}",
            agent_ids.join(",")
        ));
        Ok(AgentLinkReport {
            total: agent_ids.len(),
            ..Default::default()
        })
    }

    fn open_skill_folder(&self, name: &str) -> Result<(), String> {
        self.record(format!("open:{name}"));
        Ok(())
    }

    fn check_updates(&self) -> Result<usize, String> {
        self.record("check_updates".to_string());
        Ok(self.pending)
    }

    fn update_skills(
        &self,
        names: &[String],
        _settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<UpdateReport, String> {
        self.record(format!("update:{}", names.join(",")));
        Ok(UpdateReport::default())
    }

    fn batch_link_to_agent(
        &self,
        names: &[String],
        agent_id: &str,
    ) -> Result<BatchLinkReport, String> {
        self.record(format!("batch_link:{}:{agent_id}", names.join(",")));
        Ok(BatchLinkReport {
            linked: names.len() as u32,
            skipped: Vec::new(),
        })
    }

    fn unlink_from_all_agents(&self, names: &[String]) -> Result<usize, String> {
        self.record(format!("unlink_all:{}", names.join(",")));
        Ok(names.len())
    }

    fn load_skills(&self) -> Result<Vec<SkillRecord>, String> {
        Ok(self.skills.borrow().clone())
    }
}

fn state_with(selected: bool) -> MySkillsState {
    MySkillsState {
        loading: false,
        selected_skill: if selected { Some("alpha".into()) } else { None },
        skills: vec![SkillRecord {
            name: "alpha".into(),
            update_available: true,
            ..Default::default()
        }],
        profiles: vec![AgentProfileRecord {
            id: "agent1".into(),
            display_name: "Agent 1".into(),
            enabled: true,
            targetable: true,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn my_skills_drawer_uninstall_click_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let page = MySkillsPage {
        state: state_with(true),
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-uninstall-btn", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["uninstall:alpha".to_string()]);
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(
            page.state.skills.is_empty(),
            "a successful uninstall drops the record"
        );
        assert_eq!(page.state.busy, None);
    });
}

#[gpui_kit::test]
fn my_skills_drawer_agent_toggle_calls_the_bridge_and_rolls_back_on_skip(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let page = MySkillsPage {
        state: state_with(true),
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-toggle-alpha-agent1", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["toggle:alpha:agent1:true".to_string()]
    );
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.skills[0].agent_links,
            vec!["Agent 1".to_string()]
        );
    });

    fake.toggle_outcome.replace(Some(ToggleOutcome::Skipped {
        code: "foreign_link".into(),
        path: "/tmp/x".into(),
        reason: "collision".into(),
    }));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("drawer-toggle-alpha-agent1", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.skills[0].agent_links,
            vec!["Agent 1".to_string()],
            "a skipped toggle rolls the optimistic link back"
        );
    });
}

#[gpui_kit::test]
fn my_skills_toolbar_refresh_and_update_click_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions {
        pending: 1,
        ..Default::default()
    });
    let state = state_with(false);
    *fake.skills.borrow_mut() = state.skills.clone();
    let page = MySkillsPage {
        state,
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("my-skills-refresh", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["check_updates".to_string()]);
    cx.update(|cx| {
        assert!(!view.read(cx).state.checking_updates);
        assert!(!view.read(cx).state.manual_checking);
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skill-card-update-alpha", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec!["check_updates".to_string(), "update:alpha".to_string()]
    );
}

#[gpui_kit::test]
fn my_skills_batch_actions_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let mut state = state_with(false);
    *fake.skills.borrow_mut() = state.skills.clone();
    state.selected_batch = ["alpha".to_string()].into_iter().collect();
    let page = MySkillsPage {
        state,
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("batch-unlink-all-btn").is_none());
        window.click("batch-link-trigger", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("selection-link-menu").bounds().size.width,
            px(224.)
        );
        window.click("batch-unlink-all-btn", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["unlink_all:alpha".to_string()]);
    cx.update(|cx| assert!(view.read(cx).state.selected_batch.is_empty()));

    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.state.selected_batch = ["alpha".to_string()].into_iter().collect();
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("batch-uninstall-btn", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        vec![
            "unlink_all:alpha".to_string(),
            "uninstall_many:alpha".to_string()
        ]
    );
}

#[gpui_kit::test]
fn my_skills_batch_link_menu_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let mut state = state_with(false);
    *fake.skills.borrow_mut() = state.skills.clone();
    state.selected_batch = ["alpha".to_string()].into_iter().collect();
    let page = MySkillsPage {
        state,
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("batch-link-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.link_menu_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("selection-link-agent-agent1", cx);
    })
    .unwrap();
    assert_eq!(fake.take_log(), vec!["batch_link:alpha:agent1".to_string()]);
    cx.update(|cx| assert!(view.read(cx).state.selected_batch.is_empty()));
}

#[gpui_kit::test]
fn opening_a_card_inspects_and_recovers_only_its_agent_copies(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::detail_drawer_actions::{
        ModifiedAgentCopyDto, UnmanagedAgentEntryDto,
    };
    cx.update(gpui_kit::init);
    let state = state_with(false);
    let fake = Rc::new(FakeActions {
        skills: RefCell::new(state.skills.clone()),
        extras: DrawerExtrasDto {
            unmanaged_entries: vec![
                UnmanagedAgentEntryDto {
                    skill_name: "alpha".into(),
                    agent_id: "editor".into(),
                    can_adopt_to_hub: true,
                    ..Default::default()
                },
                UnmanagedAgentEntryDto {
                    skill_name: "alpha".into(),
                    agent_id: "link".into(),
                    is_symlink: true,
                    ..Default::default()
                },
            ],
            modified_copies: vec![ModifiedAgentCopyDto {
                skill_name: "alpha".into(),
                agent_id: "copy".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    });
    let page = MySkillsPage {
        state,
        actions: Some(fake.clone()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(1300.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("skill-card-alpha", cx);
        w.render_frame(cx);
        assert!(w.try_find("drawer-adopt-unmanaged-link").is_none());
        for id in [
            "takeover-unmanaged-link",
            "adopt-unmanaged-editor",
            "overwrite-copy-copy",
            "adopt-copy-copy",
        ] {
            w.click(format!("drawer-{id}"), cx);
            w.render_frame(cx);
        }
        w.click("skill-card-alpha", cx);
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        [
            "recover:alpha:link:TakeOver",
            "recover:alpha:editor:AdoptDirectory",
            "recover:alpha:copy:OverwriteCopy",
            "recover:alpha:copy:AdoptCopy"
        ]
    );
    cx.update(|cx| assert_eq!(view.read(cx).drawer_extras, DrawerExtrasDto::default()));
}

#[gpui_kit::test]
fn sibling_skill_opens_a_scoped_import_preview(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::detail_drawer_actions::DrawerSiblingSkill;
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: state_with(true),
        drawer_extras: DrawerExtrasDto {
            beside_skills: vec![DrawerSiblingSkill {
                name: "beta".into(),
                source: "example/repo".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("drawer-beside-install-beta", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.import_modal.is_some());
        let parsed = ss_skills::source_resolver::parse_install_input(&page.import_url).unwrap();
        assert_eq!(parsed.source, "example/repo");
        assert_eq!(parsed.skills, ["beta"]);
    });
}

#[gpui_kit::test]
fn skill_link_failure_retries_the_original_direction_and_expires_its_saved_mark(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::{
        events,
        save_status::{SAVED_MS, SavePhase},
    };
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let mut state = state_with(true);
    state.skills[0].agent_links = vec!["other".into(), "agent1".into()];
    fake.toggle_outcome.replace(Some(ToggleOutcome::Skipped {
        code: "foreign_link".into(),
        path: "/tmp/foreign".into(),
        reason: "blocked".into(),
    }));
    let notices = Rc::new(RefCell::new(Vec::new()));
    let log = notices.clone();
    let subscription =
        events::subscribe_notify(Rc::new(move |event| log.borrow_mut().push(event.clone())));
    let (win, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage {
            state,
            actions: Some(fake.clone()),
            ..Default::default()
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("drawer-toggle-alpha-agent1", cx);
        w.render_frame(cx);
        assert!(w.find("save-retry-link:alpha:agent1").visible());
        assert_eq!(
            view.read(cx).state.skills[0].agent_links,
            ["other", "agent1"]
        );
    })
    .unwrap();
    events::unsubscribe_notify(subscription);
    assert!(notices.borrow().iter().any(|n| n.pinned
        && n.action.is_some()
        && n.replace_key.as_deref() == Some("skill-toggle-skip")));
    fake.toggle_outcome.replace(None);
    cx.update_window(win.into(), |_, w, cx| {
        w.click("save-retry-link:alpha:agent1", cx);
        w.render_frame(cx);
        assert!(w.try_find("save-retry-link:alpha:agent1").is_none());
        assert!(w.find("save-link:alpha:agent1").visible());
        let page = view.read(cx);
        assert_eq!(page.state.skills[0].agent_links, ["other"]);
        assert_eq!(
            page.links
                .marks
                .save_mark("link:alpha:agent1")
                .unwrap()
                .phase,
            SavePhase::Saved
        );
    })
    .unwrap();
    assert_eq!(
        fake.take_log(),
        ["toggle:alpha:agent1:false", "toggle:alpha:agent1:false"]
    );
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(SAVED_MS - 1));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(view.read(cx).links.marks.mark_count(), 1));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(2));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(view.read(cx).links.marks.mark_count(), 0));
}

#[gpui_kit::test]
fn pending_agent_blocks_its_own_slot_and_master_but_not_a_different_agent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let fake = Rc::new(FakeActions::default());
    let mut state = state_with(true);
    state.profiles.push(AgentProfileRecord {
        id: "agent2".into(),
        display_name: "Agent 2".into(),
        enabled: true,
        targetable: true,
        ..Default::default()
    });
    let view = cx.new(|_| MySkillsPage {
        state,
        actions: Some(fake.clone()),
        ..Default::default()
    });
    view.update(cx, |page, cx| {
        page.links.pending.insert("alpha::agent1".into());
        page.run_toggle_agent_link("alpha", "agent1", "Agent 1", true, cx);
        page.run_master_agent_toggle("alpha", cx);
        page.run_toggle_agent_link("alpha", "agent2", "Agent 2", true, cx);
        assert_eq!(fake.take_log(), ["toggle:alpha:agent2:true"]);
        assert_eq!(page.state.skills[0].agent_links, ["Agent 2"]);
        page.links.pending.clear();
        page.run_master_agent_toggle("alpha", cx);
        assert_eq!(
            fake.take_log(),
            ["toggle:alpha:agent2:true", "set_links:alpha:agent1:true"]
        );
    });
}

#[gpui_kit::test]
fn selection_menu_scroll_and_dismiss_preserve_the_underlying_drawer(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let mut state = state_with(true);
    state.toggle_batch_member("alpha");
    state.profiles = (1..=12)
        .map(|index| AgentProfileRecord {
            id: format!("agent{index}"),
            display_name: format!("Agent {index}"),
            enabled: true,
            targetable: true,
            ..Default::default()
        })
        .collect();
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let card = window.find("skill-card-alpha").bounds();
        let trigger = window.find("batch-link-trigger").bounds();
        let pill = window.find("selection-pill").bounds();
        assert!(
            pill.left() >= px(0.) && pill.right() <= window.find("skills-scroll").bounds().right()
        );
        window.click("batch-link-trigger", cx);
        window.render_frame(cx);
        let menu = window.find("selection-link-menu").bounds();
        assert_eq!(menu.left(), trigger.left());
        assert_eq!(menu.bottom() + px(6.), trigger.top());
        assert_eq!(
            window
                .find("selection-link-agents-scroll")
                .bounds()
                .size
                .height,
            px(198.)
        );
        let unlink = window.find("batch-unlink-all-btn").bounds();
        let first = window.find("selection-link-agent-agent1").bounds();
        window.scroll(
            "selection-link-agents-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.find("selection-link-agent-agent1").bounds().top() < first.top());
        assert_eq!(window.find("batch-unlink-all-btn").bounds(), unlink);
        window.click_at("selection-link-dismiss", card.center(), cx);
        window.render_frame(cx);
        assert!(window.try_find("selection-link-menu").is_none());
        assert_eq!(window.find("skill-card-alpha").bounds(), card);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.state.selected_batch.contains("alpha"));
        assert_eq!(page.state.selected_skill.as_deref(), Some("alpha"));
    });
}
