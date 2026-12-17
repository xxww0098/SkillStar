use super::*;
use gpui_kit::{App, Role, Window};
use ss_gui_kit::pages::settings::agent_connections_state::{
    AgentFilter, AgentProfileDto, DeployMode, ManagedStateDto,
};

fn profiles(n: usize) -> SettingsPageState {
    SettingsPageState {
        active_section: SettingsSectionId::Agents,
        agent_profiles: (0..n)
            .map(|i| AgentProfileDto {
                id: format!("tool{i}"),
                display_name: format!("Tool {i}"),
                enabled: true,
                global_skills_dir: format!("/example/tool{i}"),
                ..Default::default()
            })
            .collect(),
        deploy_mode_available: true,
        ..Default::default()
    }
}

fn press(w: &mut Window, cx: &mut App, key: &str) {
    w.press(key, cx);
    w.render_frame(cx);
}

#[gpui_kit::test]
fn deploy_mode_can_be_set_before_linking_any_skill(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = profiles(2);
    state.agent_profiles[1].global_skills_dir.clear();
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("agent-links-tool1").is_none());
        let expand = "agent-links-tool0";
        assert_eq!(w.find(expand).role(), Some(Role::Button));
        assert_eq!(w.find(expand).expanded(), Some(false));
        w.click(expand, cx);
        w.render_frame(cx);
        assert_eq!(w.find(expand).expanded(), Some(true));
        assert_eq!(w.find("managed-skills-tool0").disabled(), Some(true));
        assert_eq!(w.find("agent-deploy-tool0-inherit").selected(), Some(true));
        w.click("agent-deploy-tool0-copy", cx);
        w.render_frame(cx);
        assert_eq!(
            page.read(cx).state.agent_overrides["tool0"],
            DeployMode::Copy
        );
        assert_eq!(w.find("agent-deploy-tool0-copy").selected(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn failed_shared_folder_read_blocks_stale_actions_and_retry_refreshes_both_agents(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let mut state = profiles(2);
    state.agent_profiles[1].global_skills_dir = "/example/tool0/".into();
    for p in &state.agent_profiles {
        state
            .linked_skills
            .insert(p.id.clone(), vec!["stale".into()]);
    }
    state.managed_states.insert(
        "/example/tool0".into(),
        ManagedStateDto {
            active_skill_names: vec!["stale".into()],
            ..Default::default()
        },
    );
    let fake = Rc::new(FakeBridge::default());
    *fake.link_error.borrow_mut() = Some("directory offline".into());
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(900.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("agent-links-tool0", cx);
        w.render_frame(cx);
        assert!(
            w.find("agent-read-error-tool0")
                .label()
                .unwrap()
                .contains("directory offline")
        );
        assert!(w.try_find("managed-status-tool0").is_none());
        assert!(w.try_find("linked-empty-tool0").is_none());
        for id in [
            "managed-skills-tool0",
            "unlink-all-tool0",
            "unlink-tool0-stale",
        ] {
            assert_eq!(w.find(id).disabled(), Some(true), "{id}");
            w.click(id, cx);
            w.render_frame(cx);
        }
        assert_eq!(*fake.calls.borrow(), ["links:tool0:Inspect"]);
        w.click("agent-links-tool1", cx);
        w.render_frame(cx);
        assert!(w.find("agent-read-error-tool1").visible());
        fake.link_error.borrow_mut().take();
        *fake.link_snapshot.borrow_mut() = ManagedStateDto {
            active_skill_names: vec!["current".into()],
            suspended_skill_names: vec!["paused".into()],
        };
        w.click("agent-read-retry-tool1", cx);
        w.render_frame(cx);
        assert!(w.try_find("agent-read-error-tool1").is_none());
        assert!(w.find("unlink-tool1-current").visible());
        assert!(w.try_find("unlink-tool1-stale").is_none());
        for id in ["tool0", "tool1"] {
            assert_eq!(page.read(cx).state.linked_skills[id], ["current"]);
            assert!(w.find(format!("agent-paused-{id}")).visible());
        }
        assert_ne!(w.find("managed-skills-tool1").disabled(), Some(true));
        assert_eq!(fake.calls.borrow().len(), 3);
    })
    .unwrap();
}

#[gpui_kit::test]
fn tab_reveals_offscreen_agents_and_keyboard_filters_the_list(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = profiles(13);
    state.deploy_mode_available = false;
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| SettingsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("agent-search-editor", cx);
        w.render_frame(cx);
        for _ in 0..13 {
            press(w, cx, "tab");
        }
        w.render_frame(cx);
        let row = w.find("agent-row-tool9").bounds();
        assert!(row.bottom() <= w.find("settings-workbench").bounds().bottom());
        let previous = w.focused(cx);
        press(w, cx, "space");
        w.render_frame(cx);
        assert_eq!(w.find("agent-toggle-tool9").checked(), Some(false));
        assert_eq!(w.focused(cx), previous);
        assert!(
            w.find("agent-row-tool9").bounds().bottom()
                <= w.find("settings-workbench").bounds().bottom()
        );
        assert!(page.read(cx).state.show_all_agents);
        assert_eq!(w.find("agent-show-more").expanded(), Some(true));
        assert!(w.try_find("agent-row-tool12").is_some());
        press(w, cx, "tab");
        press(w, cx, "space");
        assert!(!page.read(cx).state.show_all_agents);
        for _ in 0..11 {
            press(w, cx, "shift-tab");
        }
        press(w, cx, "enter");
        assert_eq!(page.read(cx).state.agent_filter, AgentFilter::Disabled);
        assert_eq!(w.find("agent-filter-disabled").selected(), Some(true));
        assert!(w.find("agent-row-tool9").visible());
        assert!(w.try_find("agent-row-tool0").is_none());
        press(w, cx, "tab");
        press(w, cx, "space");
        w.render_frame(cx);
        assert!(w.find("agent-clear-filters").visible());
        w.input("tool9", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(page.read(cx).state.agent_query, "tool9"));
}

#[gpui_kit::test]
fn pending_directory_locks_both_profiles_but_not_an_unrelated_switch(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = profiles(3);
    state.agent_profiles[1].global_skills_dir = "/example/tool0/".into();
    state.links_pending.insert("/example/tool0".into());
    state.expanded_agent = Some("tool0".into());
    state.managed_states.insert(
        "/example/tool0".into(),
        ManagedStateDto {
            active_skill_names: vec!["stale".into()],
            ..Default::default()
        },
    );
    let fake = Rc::new(FakeBridge::default());
    let (win, _) = common::open_window(cx, Some(size(px(1286.), px(900.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        for id in [
            "agent-toggle-tool0",
            "agent-toggle-tool1",
            "default-deploy-mode-copy",
            "agent-deploy-tool0-copy",
            "managed-skills-tool0",
            "unlink-all-tool0",
            "unlink-tool0-stale",
        ] {
            assert_eq!(w.find(id).disabled(), Some(true), "{id}");
            w.click(id, cx);
            w.render_frame(cx);
        }
        assert!(fake.calls.borrow().is_empty());
        assert_ne!(w.find("agent-toggle-tool2").disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn tab_reaches_last_unlink_in_wrapped_rows_and_enter_targets_its_skill(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut state = profiles(1);
    let snapshot = ManagedStateDto {
        active_skill_names: (0..60).map(|i| format!("example-skill-{i:02}")).collect(),
        ..Default::default()
    };
    state
        .managed_states
        .insert("/example/tool0".into(), snapshot.clone());
    let fake = Rc::new(FakeBridge::default());
    *fake.link_snapshot.borrow_mut() = snapshot;
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| page_with_fake(state, fake.clone()))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("agent-links-tool0", cx);
        w.render_frame(cx);
        let id = "unlink-tool0-example-skill-59";
        let bottom = w.find("settings-workbench").bounds().bottom();
        assert!(w.find(id).bounds().bottom() > bottom);
        // Switch, pause, unlink all, three deployment options, then each chip.
        for _ in 0..66 {
            press(w, cx, "tab");
        }
        w.render_frame(cx);
        let chip = w.find(id).bounds();
        assert!(chip.bottom() <= bottom);
        assert!(chip.top() >= w.find("settings-breadcrumb-bar").bounds().bottom());
        press(w, cx, "enter");
        assert!(
            fake.calls
                .borrow()
                .iter()
                .any(|call| call == r#"links:tool0:Unlink("example-skill-59")"#),
            "{:?}",
            fake.calls.borrow()
        );
    })
    .unwrap();
}
