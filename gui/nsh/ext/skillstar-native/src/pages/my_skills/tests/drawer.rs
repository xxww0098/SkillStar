//! 详情抽屉的无头用例（Kit 的 tests/my_skills_page.rs 里 drawer 那几条、
//! tests/my_skills_actions.rs 里恢复卡与旁侧技能那两条、
//! tests/my_skills_interactions.rs 的长详情滚动）。

use std::{rc::Rc, sync::{Arc, Mutex}};

use crate::{
    pages::my_skills::{
        actions::{MySkillsActions, RecoveryAction},
        detail_drawer_actions::{DrawerExtrasDto, ToggleOutcome},
        filters::{AgentProfileRecord, SkillRecord, UpstreamChange},
        state::MySkillsState,
        updates::UpdateReport,
    },
    test_support::Steps,
};

use super::open_with_state;

fn state_with(skills: Vec<SkillRecord>, profiles: Vec<AgentProfileRecord>) -> MySkillsState {
    MySkillsState {
        loading: false,
        skills,
        profiles,
        ..Default::default()
    }
}

fn agent(id: &str, display: &str) -> AgentProfileRecord {
    AgentProfileRecord {
        id: id.into(),
        display_name: display.into(),
        enabled: true,
        targetable: true,
        ..Default::default()
    }
}

/// 记动作调用的假桥：日志和开关的闸门都是 `Arc<Mutex<..>>`（过 `Steps` 的 Send 边界），
/// 假桥本身在引擎线程的那一步里造（页面字段持 `Rc`）。动作同步完成（没有 worker），
/// 每次按压之后页面已经落定。
struct RecordingActions {
    log: Arc<Mutex<Vec<String>>>,
    toggle_outcome: Arc<Mutex<Option<ToggleOutcome>>>,
}

impl MySkillsActions for RecordingActions {
    fn inspect_drawer(&self, _skill: &str) -> DrawerExtrasDto {
        Default::default()
    }
    fn uninstall_skill(&self, name: &str) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("uninstall:{name}"));
        Ok(())
    }
    fn uninstall_skills(&self, names: &[String]) -> Result<(), String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("uninstall_many:{}", names.join(",")));
        Ok(())
    }
    fn recover_deployment(
        &self,
        skill: &str,
        agent: &str,
        action: RecoveryAction,
    ) -> Result<Option<String>, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("recover:{skill}:{agent}:{action:?}"));
        Ok(Some("saved".into()))
    }
    fn toggle_skill_agent(
        &self,
        skill_name: &str,
        agent_id: &str,
        _enable: bool,
    ) -> Result<ToggleOutcome, String> {
        let outcome = self
            .toggle_outcome
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(ToggleOutcome::Applied);
        self.log
            .lock()
            .unwrap()
            .push(format!("toggle:{skill_name}:{agent_id}"));
        Ok(outcome)
    }
    fn set_skill_agent_links(
        &self,
        skill_name: &str,
        agent_ids: &[String],
        _enable: bool,
    ) -> Result<crate::pages::my_skills::detail_facts::AgentLinkReport, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("set_links:{skill_name}:{}", agent_ids.join(",")));
        Ok(crate::pages::my_skills::detail_facts::AgentLinkReport {
            total: agent_ids.len(),
            ..Default::default()
        })
    }
    fn open_skill_folder(&self, name: &str) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("open:{name}"));
        Ok(())
    }
    fn check_updates(&self) -> Result<usize, String> {
        self.log.lock().unwrap().push("check_updates".into());
        Ok(0)
    }
    fn update_skills(
        &self,
        names: &[String],
        _settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<UpdateReport, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("update:{}", names.join(",")));
        Ok(Default::default())
    }
    fn batch_link_to_agent(
        &self,
        names: &[String],
        agent_id: &str,
    ) -> Result<crate::pages::my_skills::actions::BatchLinkReport, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("batch_link:{}:{agent_id}", names.join(",")));
        Ok(crate::pages::my_skills::actions::BatchLinkReport {
            linked: names.len() as u32,
            ..Default::default()
        })
    }
    fn unlink_from_all_agents(&self, names: &[String]) -> Result<usize, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("unlink_all:{}", names.join(",")));
        Ok(names.len())
    }
    fn load_skills(&self) -> Result<Vec<SkillRecord>, String> {
        Ok(Vec::new())
    }
}

fn alpha_with_facts() -> SkillRecord {
    SkillRecord {
        name: "alpha".into(),
        description: "desc".into(),
        git_url: "https://github.com/o/r".into(),
        author: Some("alice".into()),
        last_updated: "2025-01-02T03:04:05Z".into(),
        update_available: true,
        upstream_change: Some(UpstreamChange::Removed),
        agent_links: vec!["agent1".into()],
        ..Default::default()
    }
}

/// 抽屉的分节：来源、作者、更新时间、上游块、agent 区与操作脚都挂出来；
/// 上游被移除的技能不出现更新按钮（Kit 的 `my_skills_page_detail_drawer_sections`）。
#[test]
fn drawer_sections_mount_and_close() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(vec![alpha_with_facts()], vec![agent("agent1", "Agent 1")]);
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:skill-detail-alpha")?;
    app.wait_for("id:skill-detail-source-0")?;
    app.wait_for("id:drawer-author-alpha")?;
    app.wait_for("id:drawer-updated-alpha")?;
    app.wait_for("id:drawer-upstream-block")?;
    app.wait_for("id:drawer-agents-alpha")?;
    app.wait_for("id:drawer-agent-row-alpha-agent1")?;
    app.wait_for("id:drawer-toggle-alpha-agent1")?;
    app.wait_for("id:drawer-view-skill-md")?;
    app.wait_for("id:drawer-uninstall-btn")?;
    // 上游被移除 → 更新按钮收掉；写错的 id（Kit 历史上的 upcalled）不存在。
    let screen = app.screen();
    assert_eq!(
        screen.count("id:drawer-update-btn"),
        Ok(0),
        "a removed upstream hides the update action"
    );
    assert_eq!(screen.count("id:drawer-upcalled-alpha"), Ok(0));
    app.press("id:close-detail-drawer")?;
    let selected = steps.step(&mut app, |page, _cx| page.state.selected_skill.clone());
    assert_eq!(selected, None);
    Ok(())
}

/// 阅读器开着时挡住抽屉（弹窗层盖住一切），收掉后「打开目录」才走
/// （Kit 的 `my_skills_page_detail_drawer_sections` 的阅读器段）。
#[test]
fn the_reader_blocks_the_drawer_until_it_is_dismissed() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(vec![alpha_with_facts()], vec![agent("agent1", "Agent 1")]);
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    app.press("id:drawer-view-skill-md")?;
    let reader_open = steps.step(&mut app, |page, _cx| page.reader_open.clone());
    assert_eq!(reader_open.as_deref(), Some("alpha"));
    // 阅读器盖住抽屉：按不到「打开目录」，目录也没被打开。
    assert!(
        app.press("id:drawer-open-folder-btn").is_err(),
        "the reader covers the drawer buttons"
    );
    let opened = steps.step(&mut app, |page, _cx| page.opened_folder.clone());
    assert_eq!(opened, None);
    app.press("id:skill-md-close")?;
    app.wait_for_gone("id:skill-md-card", std::time::Duration::from_secs(2))?;
    app.press("id:drawer-open-folder-btn")?;
    let opened = steps.step(&mut app, |page, _cx| page.opened_folder.clone());
    assert_eq!(opened.as_deref(), Some("alpha"));
    Ok(())
}

/// 「卸载」走确认卡（`confirm-ok`），确定后按名单直达桥、技能从库与选择里收掉
/// （Kit 的 `my_skills_drawer_uninstall_click_calls_the_bridge`；无桥时不动库，
/// 见 actions::dispatch_action 的早退）。
#[test]
fn drawer_uninstall_confirms_then_uninstalls() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(vec![alpha_with_facts()], vec![agent("agent1", "Agent 1")]);
    state.selected_skill = Some("alpha".into());
    state.toggle_batch_member("alpha");
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, _cx| {
        let fake = Rc::new(RecordingActions {
            log: outside,
            toggle_outcome: Arc::new(Mutex::new(None)),
        });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
    });
    app.press("id:drawer-uninstall-btn")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    let state_now = steps.step(&mut app, |page, _cx| {
        (
            page.state.busy.clone(),
            page.state.skills.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            page.state.selected_batch.clone(),
            page.state.selected_skill.clone(),
        )
    });
    assert_eq!(
        log.lock().unwrap().as_slice(),
        ["uninstall:alpha"],
        "the confirm reaches the bridge"
    );
    assert_eq!(state_now.0, None, "the synchronous uninstall leaves no busy mark");
    assert!(state_now.1.is_empty(), "a successful uninstall drops the record");
    assert!(state_now.2.is_empty(), "the batch drops the uninstalled skill");
    assert_eq!(state_now.3, None, "the drawer closes with the skill");
    Ok(())
}

/// 抽屉的「更新」：有更新可用才挂，点了把这一只排进更新中
/// （Kit 的 `my_skills_page_detail_drawer_update_action`）。
#[test]
fn drawer_update_action() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "beta".into(),
            update_available: true,
            ..Default::default()
        }],
        Vec::new(),
    );
    state.selected_skill = Some("beta".into());
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:drawer-update-btn")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:drawer-upstream-block"), Ok(0));
    app.press("id:drawer-update-btn")?;
    let (busy, batch) = steps.step(&mut app, |page, _cx| {
        (
            page.state.busy.clone(),
            page.state.updating_batch.clone(),
        )
    });
    assert_eq!(busy.as_deref(), Some("beta"));
    assert!(batch.contains("beta"), "the skill joins the updating batch");
    Ok(())
}

/// agent 开关：单只翻面写 displayName，总开关全关收掉
/// （Kit 的 `my_skills_page_detail_drawer_agent_toggle`）。
#[test]
fn drawer_agent_toggle_then_master_all_off() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        vec![agent("agent1", "Agent 1")],
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:drawer-toggle-alpha-agent1")?;
    app.press("id:drawer-toggle-alpha-agent1")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    assert_eq!(links, vec!["Agent 1".to_string()]);
    app.press("id:drawer-agent-all-alpha")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    assert!(links.is_empty(), "the master switch turns every link off");
    Ok(())
}

/// 恢复卡按技能 + agent 走桥：软链没有「收编进库」，改过的副本两个动作都有；
/// 点过的卡片把抽屉收掉时，恢复卡清空（Kit 的恢复卡用例）。
#[test]
fn recovery_chips_call_the_bridge_and_reset_with_the_drawer() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        Vec::new(),
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    let outcome = Arc::new(Mutex::new(None));
    let extras = DrawerExtrasDto {
        unmanaged_entries: vec![
            crate::pages::my_skills::detail_drawer_actions::UnmanagedAgentEntryDto {
                skill_name: "alpha".into(),
                agent_id: "editor".into(),
                can_adopt_to_hub: true,
                ..Default::default()
            },
            crate::pages::my_skills::detail_drawer_actions::UnmanagedAgentEntryDto {
                skill_name: "alpha".into(),
                agent_id: "link".into(),
                is_symlink: true,
                ..Default::default()
            },
        ],
        modified_copies: vec![crate::pages::my_skills::detail_drawer_actions::ModifiedAgentCopyDto {
            skill_name: "alpha".into(),
            agent_id: "copy".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page_extras = extras.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(RecordingActions {
            log: outside,
            toggle_outcome: outcome,
        });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
        page.drawer_extras = page_extras;
        cx.notify();
    });
    app.wait_for("id:drawer-takeover-unmanaged-link")?;
    let screen = app.screen();
    assert_eq!(
        screen.count("id:drawer-adopt-unmanaged-link"),
        Ok(0),
        "a symlink offers no adopt-into-hub"
    );
    for id in [
        "drawer-takeover-unmanaged-link",
        "drawer-adopt-unmanaged-editor",
        "drawer-overwrite-copy-copy",
        "drawer-adopt-copy-copy",
    ] {
        app.press(&format!("id:{id}"))?;
    }
    // 点卡片把抽屉收掉：恢复卡清空（打开详情时重新盘点）。
    app.press("id:skill-card-alpha")?;
    let card_extras = steps.step(&mut app, |page, _cx| {
        (page.state.selected_skill.clone(), page.drawer_extras.clone())
    });
    assert_eq!(card_extras.0, None);
    assert_eq!(card_extras.1, DrawerExtrasDto::default());
    assert_eq!(
        log.lock().unwrap().as_slice(),
        [
            "recover:alpha:link:TakeOver",
            "recover:alpha:editor:AdoptDirectory",
            "recover:alpha:copy:OverwriteCopy",
            "recover:alpha:copy:AdoptCopy"
        ]
    );
    Ok(())
}

/// 旁侧技能：装它带着自己的来源开预览（Kit 的 `sibling_skill_opens_a_scoped_import_preview`）。
#[test]
fn sibling_skill_opens_a_scoped_import_preview() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        Vec::new(),
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    steps.step(&mut app, |page, cx| {
        page.drawer_extras = DrawerExtrasDto {
            beside_skills: vec![crate::pages::my_skills::detail_drawer_actions::DrawerSiblingSkill {
                name: "beta".into(),
                source: "example/repo".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        cx.notify();
    });
    app.press("id:drawer-beside-install-beta")?;
    let (modal, url) = steps.step(&mut app, |page, _cx| {
        (page.import_modal.is_some(), page.import_url.clone())
    });
    assert!(modal, "the sibling install opens the import preview");
    let parsed = ss_skills::source_resolver::parse_install_input(&url)
        .expect("the scoped input parses");
    assert_eq!(parsed.source, "example/repo");
    assert_eq!(parsed.skills, ["beta"]);
    Ok(())
}

/// 链接被拒时那一行出现重试，重试按原来的方向再试一次
/// （Kit 的 `skill_link_failure_retries_the_original_direction_and_expires_its_saved_mark`）。
#[test]
fn a_skipped_link_offers_retry_in_the_original_direction() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            agent_links: vec!["other".into(), "agent1".into()],
            ..Default::default()
        }],
        vec![agent("agent1", "Agent 1")],
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    let outcome = Arc::new(Mutex::new(Some(ToggleOutcome::Skipped {
        code: "foreign_link".into(),
        path: "/tmp/foreign".into(),
        reason: "blocked".into(),
    })));
    let inside_outcome = outcome.clone();
    steps.step(&mut app, move |page, _cx| {
        let fake = Rc::new(RecordingActions {
            log: outside,
            toggle_outcome: inside_outcome,
        });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
    });
    app.press("id:drawer-toggle-alpha-agent1")?;
    app.wait_for("id:save-retry-link:alpha:agent1")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    assert_eq!(links, vec!["other".to_string(), "agent1".to_string()]);
    assert_eq!(log.lock().unwrap().as_slice(), ["toggle:alpha:agent1"]);
    // 放行闸门再按重试：按原来的方向（还是停用）再来一次，这次落上。
    *outcome.lock().unwrap() = None;
    app.press("id:save-retry-link:alpha:agent1")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    assert_eq!(links, vec!["other".to_string()]);
    assert_eq!(
        log.lock().unwrap().as_slice(),
        ["toggle:alpha:agent1", "toggle:alpha:agent1"]
    );
    Ok(())
}

/// 长详情在抽屉里自己滚：头和操作脚不动，看板卡片也不动
/// （Kit 的 `my_skills_interactions::long_detail_scrolls_without_moving_board_header_or_actions`）。
#[test]
fn a_long_detail_scrolls_inside_the_drawer_only() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "skill-0".into(),
            description: "line of content\n".repeat(100),
            ..Default::default()
        }],
        Vec::new(),
    );
    state.selected_skill = Some("skill-0".into());
    // Kit 的这条用例跑在 960×600 的矮窗里。
    let mut app = super::open_with_state_in(
        &steps,
        state,
        nsh_engine::Size::new(nsh_engine::Points(960.0), nsh_engine::Points(600.0)),
    );
    app.wait_for("id:skill-detail-scroll")?;
    let screen = app.screen();
    let close = screen
        .layout("id:close-detail-drawer")
        .map_err(|error| error.to_string())?
        .expect("the close button is laid out");
    let body = screen
        .layout("id:skill-detail-scroll")
        .map_err(|error| error.to_string())?
        .expect("the body scroll is laid out");
    let read = screen
        .layout("id:drawer-view-skill-md")
        .map_err(|error| error.to_string())?
        .expect("the view button is laid out");
    let remove = screen
        .layout("id:drawer-uninstall-btn")
        .map_err(|error| error.to_string())?
        .expect("the uninstall button is laid out");
    let card = screen
        .layout("id:skill-card-skill-0")
        .map_err(|error| error.to_string())?
        .expect("the card is laid out");
    let description_before = screen
        .layout("id:drawer-description-skill-0")
        .map_err(|error| error.to_string())?
        .expect("the description is laid out");
    let sheet = screen
        .layout("id:skill-detail-skill-0")
        .map_err(|error| error.to_string())?
        .expect("the sheet is laid out");
    assert_eq!(
        sheet.bounds.size.width.0,
        crate::layout::DETAIL_COLUMN_W - 2.0 * crate::layout::SKILL_SCROLL_PT,
        "the sheet fills the detail column minus its padding"
    );
    assert!(close.bounds.bottom() <= body.bounds.origin.y);
    assert!(body.bounds.bottom() <= read.bounds.origin.y);
    assert!(remove.bounds.bottom().0 <= 600., "the footer fits the window");
    // 正文往下滚：只有抽屉里的内容动。
    app.scroll("id:skill-detail-scroll", nsh_engine::Points(200.))?;
    let screen = app.screen();
    let description_after = screen
        .layout("id:drawer-description-skill-0")
        .map_err(|error| error.to_string())?
        .expect("the description is laid out");
    assert!(description_after.bounds.origin.y.0 < description_before.bounds.origin.y.0);
    assert_eq!(
        screen
            .layout("id:close-detail-drawer")
            .map_err(|error| error.to_string())?
            .expect("close is laid out")
            .bounds,
        close.bounds
    );
    assert_eq!(
        screen
            .layout("id:drawer-uninstall-btn")
            .map_err(|error| error.to_string())?
            .expect("uninstall is laid out")
            .bounds,
        remove.bounds
    );
    assert_eq!(
        screen
            .layout("id:skill-card-skill-0")
            .map_err(|error| error.to_string())?
            .expect("the card is laid out")
            .bounds,
        card.bounds
    );
    Ok(())
}

/// 在途的开关只挡住自己的槽位和总开关，别的 agent 照常；清了在途总开关才走
/// （Kit 的 `pending_agent_blocks_its_own_slot_and_master_but_not_a_different_agent`）。
#[test]
fn pending_agent_blocks_its_own_slot_and_master_but_not_a_different_agent() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            ..Default::default()
        }],
        vec![agent("agent1", "Agent 1"), agent("agent2", "Agent 2")],
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    let outcome = Arc::new(Mutex::new(None));
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(RecordingActions {
            log: outside,
            toggle_outcome: outcome,
        });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
        page.links.pending.insert("alpha::agent1".into());
        cx.notify();
    });
    app.press("id:drawer-toggle-alpha-agent1")?;
    app.press("id:drawer-agent-all-alpha")?;
    app.press("id:drawer-toggle-alpha-agent2")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    assert_eq!(links, vec!["Agent 2".to_string()]);
    assert_eq!(log.lock().unwrap().as_slice(), ["toggle:alpha:agent2"]);
    // 清了在途：总开关走批量。
    steps.step(&mut app, |page, cx| {
        page.links.pending.clear();
        cx.notify();
    });
    app.press("id:drawer-agent-all-alpha")?;
    let links = steps.step(&mut app, |page, _cx| page.state.skills[0].agent_links.clone());
    // 总开关把还没连上的那只连上（Kit 同款：`set_links:alpha:agent1`）。
    assert_eq!(links, vec!["Agent 2".to_string(), "Agent 1".to_string()]);
    assert_eq!(
        log.lock().unwrap().as_slice(),
        ["toggle:alpha:agent2", "set_links:alpha:agent1"]
    );
    Ok(())
}

/// 抽屉的恢复卡三张与「译」按钮挂出；点了进译中相（sweep），传输失败出
/// 提示与重试（Kit 的 `my_skills_page_detail_drawer_translate_and_extras_ids`）。
#[test]
fn drawer_translate_and_extras_cards_mount() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(
        vec![SkillRecord {
            name: "alpha".into(),
            description: "hello world".into(),
            ..Default::default()
        }],
        vec![agent("agent1", "Agent 1")],
    );
    state.selected_skill = Some("alpha".into());
    let mut app = open_with_state(&steps, state);
    let extras = DrawerExtrasDto {
        unmanaged_entries: vec![crate::pages::my_skills::detail_drawer_actions::UnmanagedAgentEntryDto {
            skill_name: "alpha".into(),
            agent_id: "a1".into(),
            agent_display_name: "Agent 1".into(),
            target_dir: "/tmp/a1".into(),
            ..Default::default()
        }],
        modified_copies: vec![crate::pages::my_skills::detail_drawer_actions::ModifiedAgentCopyDto {
            skill_name: "alpha".into(),
            agent_id: "a2".into(),
            agent_display_name: "Agent 2".into(),
            ..Default::default()
        }],
        beside_skills: vec![crate::pages::my_skills::detail_drawer_actions::DrawerSiblingSkill {
            name: "sibling".into(),
            source: "org/repo".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let page_extras = extras.clone();
    steps.step(&mut app, move |page, cx| {
        page.drawer_extras = page_extras;
        cx.notify();
    });
    app.wait_for("id:drawer-unmanaged-entries-card")?;
    app.wait_for("id:drawer-modified-copies-card")?;
    app.wait_for("id:drawer-beside-skills-card")?;
    app.wait_for("id:drawer-translate")?;
    app.press("id:drawer-translate")?;
    let showing = steps.step(&mut app, |page, _cx| page.drawer_show_translation);
    assert!(showing);
    app.wait_for("id:drawer-translate-sweep")?;
    steps.step(&mut app, |page, cx| {
        page.drawer_translate.transport_failed = Some("hello world".into());
        cx.notify();
    });
    app.wait_for("id:drawer-translate-notice")?;
    app.wait_for("id:drawer-translate-retry")?;
    Ok(())
}

type InspectGate = (
    std::sync::mpsc::Sender<String>,
    std::sync::mpsc::Receiver<()>,
);

#[derive(Clone)]
struct GatedWorkerActions {
    skills: Arc<Mutex<Vec<SkillRecord>>>,
    profiles: Arc<Vec<AgentProfileRecord>>,
    extras: Arc<std::collections::BTreeMap<String, DrawerExtrasDto>>,
    gate: Arc<Mutex<Option<InspectGate>>>,
}

impl MySkillsActions for GatedWorkerActions {
    fn worker(&self) -> Option<Box<dyn MySkillsActions + Send>> {
        Some(Box::new(self.clone()))
    }
    fn inspect_drawer(&self, skill: &str) -> DrawerExtrasDto {
        let gate = self.gate.lock().unwrap().take();
        if let Some((entered_tx, release_rx)) = gate {
            entered_tx.send(skill.to_owned()).ok();
            release_rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .ok();
        }
        self.extras.get(skill).cloned().unwrap_or_default()
    }
    fn recover_deployment(
        &self,
        _skill: &str,
        _agent: &str,
        _action: RecoveryAction,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn uninstall_skill(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn uninstall_skills(&self, _names: &[String]) -> Result<(), String> {
        Ok(())
    }
    fn toggle_skill_agent(
        &self,
        _skill_name: &str,
        _agent_id: &str,
        _enable: bool,
    ) -> Result<ToggleOutcome, String> {
        Ok(ToggleOutcome::Applied)
    }
    fn set_skill_agent_links(
        &self,
        skill_name: &str,
        agent_ids: &[String],
        enable: bool,
    ) -> Result<crate::pages::my_skills::detail_facts::AgentLinkReport, String> {
        let mut skills = self.skills.lock().unwrap();
        if let Some(skill) = skills.iter_mut().find(|s| s.name == skill_name) {
            for id in agent_ids {
                let display = self
                    .profiles
                    .iter()
                    .find(|p| &p.id == id)
                    .map(|p| p.display_name.clone())
                    .unwrap_or_else(|| id.clone());
                skill.agent_links.retain(|l| l != id && l != &display);
                if enable {
                    skill.agent_links.push(display);
                }
            }
        }
        Ok(crate::pages::my_skills::detail_facts::AgentLinkReport {
            total: agent_ids.len(),
            ..Default::default()
        })
    }
    fn open_skill_folder(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn check_updates(&self) -> Result<usize, String> {
        Ok(0)
    }
    fn update_skills(
        &self,
        _names: &[String],
        _settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<UpdateReport, String> {
        Ok(Default::default())
    }
    fn batch_link_to_agent(
        &self,
        names: &[String],
        _agent_id: &str,
    ) -> Result<crate::pages::my_skills::actions::BatchLinkReport, String> {
        Ok(crate::pages::my_skills::actions::BatchLinkReport {
            linked: names.len() as u32,
            ..Default::default()
        })
    }
    fn unlink_from_all_agents(&self, names: &[String]) -> Result<usize, String> {
        Ok(names.len())
    }
    fn load_skills(&self) -> Result<Vec<SkillRecord>, String> {
        Ok(self.skills.lock().unwrap().clone())
    }
}

/// 总开关触发的异步重查在途时：同一技能保留 `drawer_extras`，同源技能卡片不消失、
/// 滚动节点不重建、智能体区块不跳动；切换到另一技能或关闭抽屉时才立即清空。
#[test]
fn master_toggle_keeps_drawer_extras_and_scroll_while_reinspect_is_in_flight() -> Result<(), String>
{
    let steps = Arc::new(Steps::new("step"));
    let profiles: Vec<AgentProfileRecord> = (1..=7)
        .map(|i| agent(&format!("agent{i}"), &format!("Agent {i}")))
        .collect();
    let skills = vec![
        SkillRecord {
            name: "alpha".into(),
            description: "alpha description".into(),
            git_url: "https://github.com/o/alpha".into(),
            ..Default::default()
        },
        SkillRecord {
            name: "beta".into(),
            description: "beta description".into(),
            git_url: "https://github.com/o/beta".into(),
            ..Default::default()
        },
    ];
    let mut extras_map = std::collections::BTreeMap::new();
    extras_map.insert(
        "alpha".to_string(),
        DrawerExtrasDto {
            beside_skills: (1..=6)
                .map(|i| crate::pages::my_skills::detail_drawer_actions::DrawerSiblingSkill {
                    name: format!("alpha-sibling-{i}"),
                    source: "org/repo".into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        },
    );
    extras_map.insert(
        "beta".to_string(),
        DrawerExtrasDto {
            beside_skills: vec![
                crate::pages::my_skills::detail_drawer_actions::DrawerSiblingSkill {
                    name: "beta-sibling".into(),
                    source: "org/repo".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    );
    let gate = Arc::new(Mutex::new(None));
    let worker_actions = GatedWorkerActions {
        skills: Arc::new(Mutex::new(skills.clone())),
        profiles: Arc::new(profiles.clone()),
        extras: Arc::new(extras_map),
        gate: gate.clone(),
    };
    let state = state_with(skills, profiles);
    let mut app = super::open_with_state_in(
        &steps,
        state,
        nsh_engine::Size::new(nsh_engine::Points(960.0), nsh_engine::Points(600.0)),
    );
    let setup_actions = worker_actions.clone();
    steps.step(&mut app, move |page, _cx| {
        page.actions = Some(Rc::new(setup_actions) as Rc<dyn MySkillsActions>);
    });

    app.press("id:skill-card-alpha")?;
    app.wait_for("id:drawer-beside-skills-card")?;
    steps.until(&mut app, "alpha drawer extras settled", |page| {
        (page.drawer_extras_skill.as_deref() == Some("alpha")).then_some(())
    });

    app.scroll("id:skill-detail-scroll", nsh_engine::Points(240.))?;
    let screen_before = app.screen();
    let scroll_id_before = screen_before
        .id("id:skill-detail-scroll")
        .map_err(|error| error.to_string())?;
    let agents_y_before = screen_before
        .layout("id:drawer-agents-alpha")
        .map_err(|error| error.to_string())?
        .expect("the agents section is laid out")
        .bounds
        .origin
        .y;

    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    *gate.lock().unwrap() = Some((entered_tx, release_rx));
    let mut release = Some(release_tx);
    app.press("id:drawer-agent-all-alpha")?;
    let entered = entered_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("alpha reinspect never entered: {error}"))?;
    assert_eq!(entered, "alpha");

    let beside_count = steps.step(&mut app, |page, _cx| page.drawer_extras.beside_skills.len());
    assert_eq!(beside_count, 6, "same-skill reinspect keeps existing extras");
    let screen_inflight = app.screen();
    assert_eq!(
        screen_inflight.count("id:drawer-beside-skills-card"),
        Ok(1),
        "beside skills card stays mounted while reinspect is in flight"
    );
    assert_eq!(
        screen_inflight
            .id("id:skill-detail-scroll")
            .map_err(|error| error.to_string())?,
        scroll_id_before,
        "detail scroller node stays stable while reinspect is in flight"
    );
    let agents_y_inflight = screen_inflight
        .layout("id:drawer-agents-alpha")
        .map_err(|error| error.to_string())?
        .expect("the agents section stays laid out")
        .bounds
        .origin
        .y;
    assert_eq!(
        agents_y_inflight, agents_y_before,
        "agents section does not jump while reinspect is in flight"
    );

    drop(release.take());
    steps.until(&mut app, "master toggle completed", |page| {
        let all_linked = page
            .state
            .skills
            .iter()
            .find(|s| s.name == "alpha")
            .is_some_and(|s| s.agent_links.len() == 7);
        (page.links.pending.is_empty() && all_linked).then_some(())
    });
    let screen_after = app.screen();
    assert_eq!(
        screen_after.count("id:drawer-beside-skills-card"),
        Ok(1),
        "beside skills card remains mounted after reinspect completes"
    );
    let agents_y_after = screen_after
        .layout("id:drawer-agents-alpha")
        .map_err(|error| error.to_string())?
        .expect("the agents section is laid out after reinspect")
        .bounds
        .origin
        .y;
    assert_eq!(
        agents_y_after, agents_y_before,
        "agents section stays in place after reinspect completes"
    );

    // 切换到 beta 时应立即清空 alpha 的旧 extras，避免串到新技能上。
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    *gate.lock().unwrap() = Some((entered_tx, release_rx));
    let mut release = Some(release_tx);
    app.press("id:skill-card-beta")?;
    let entered = entered_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("beta inspect never entered: {error}"))?;
    assert_eq!(entered, "beta");

    let beta_extras = steps.step(&mut app, |page, _cx| page.drawer_extras.clone());
    assert_eq!(
        beta_extras,
        DrawerExtrasDto::default(),
        "switching to another skill clears stale extras immediately"
    );
    assert_eq!(app.screen().count("id:drawer-beside-skills-card"), Ok(0));

    drop(release.take());
    app.wait_for("id:drawer-beside-item-beta-sibling")?;

    app.press("id:close-detail-drawer")?;
    let closed = steps.step(&mut app, |page, _cx| {
        (page.drawer_extras.clone(), page.drawer_extras_skill.clone())
    });
    assert_eq!(closed.0, DrawerExtrasDto::default());
    assert_eq!(closed.1, None);
    Ok(())
}
