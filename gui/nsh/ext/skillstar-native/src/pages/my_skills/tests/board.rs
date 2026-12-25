//! 看板与选择条的无头用例（Kit 的 tests/my_skills_page.rs 里卡片、选择条、空搜索
//! 和来源菜单的那几条）。

use std::{rc::Rc, sync::{Arc, Mutex}};

use crate::{
    pages::my_skills::{
        actions::MySkillsActions,
        filters::{AgentProfileRecord, SkillRecord},
        state::MySkillsState,
    },
    test_support::Steps,
};

use super::{install_shell_subscriptions, open_with_state, open_with_state_in};
use crate::test_support::geom::{near, rect, settled_rect, visible};

fn state_with(skills: &[&str], profiles: &[(&str, &str, bool)]) -> MySkillsState {
    MySkillsState {
        loading: false,
        skills: skills
            .iter()
            .map(|name| SkillRecord {
                name: (*name).into(),
                ..Default::default()
            })
            .collect(),
        profiles: profiles
            .iter()
            .map(|(id, name, targetable)| AgentProfileRecord {
                id: (*id).into(),
                display_name: (*name).into(),
                targetable: *targetable,
                enabled: true,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// 记动作调用的假桥：日志是 `Arc<Mutex<..>>`（过 `Steps` 的 Send 边界），
/// 假桥本身在引擎线程的那一步里造（页面字段持 `Rc`）。
#[derive(Default)]
struct RecordingActions {
    log: Arc<Mutex<Vec<String>>>,
}

impl MySkillsActions for RecordingActions {
    fn inspect_drawer(&self, _skill: &str) -> crate::pages::my_skills::detail_drawer_actions::DrawerExtrasDto {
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
        action: crate::pages::my_skills::actions::RecoveryAction,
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
    ) -> Result<crate::pages::my_skills::detail_drawer_actions::ToggleOutcome, String> {
        self.log
            .lock()
            .unwrap()
            .push(format!("toggle:{skill_name}:{agent_id}"));
        Ok(crate::pages::my_skills::detail_drawer_actions::ToggleOutcome::Applied)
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
    ) -> Result<crate::pages::my_skills::updates::UpdateReport, String> {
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

/// 点卡片选中（打开详情列随批次三进来），勾选框进批次，选择条出现并能全选 / 清空；
/// 药丸高 38，带待更新的卡进批次后计数胶囊与批量卸载出现
/// （Kit 的 `my_skills_page_card_click_and_checkbox` 的选择条段）。
#[test]
fn card_click_selects_and_the_selection_bar_toggles_and_clears() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha", "beta"], &[]);
    state.skills[1].update_available = true;
    let mut app = open_with_state(&steps, state);
    app.press("id:skill-card-alpha")?;
    let (selected, batch) = steps.step(&mut app, |page, _cx| {
        (page.state.selected_skill.clone(), page.state.selected_batch.clone())
    });
    assert_eq!(selected.as_deref(), Some("alpha"));
    assert!(batch.is_empty(), "opening the card does not tick the batch");
    // 勾选框：alpha 进批次，选择条挂出来（alpha 没有待更新：没有计数胶囊）。
    app.press("id:skill-card-check-alpha")?;
    app.wait_for("id:selection-bar")?;
    app.wait_for("id:selection-pill")?;
    app.wait_for("id:selection-count")?;
    app.wait_for("id:select-all-toggle-btn")?;
    app.wait_for("id:batch-build-deck-btn")?;
    app.wait_for("id:batch-translate-btn")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:batch-update-count"), Ok(0));
    assert_eq!(
        crate::test_support::geom::rect(&app, "id:selection-pill").h,
        38.0,
        "the pill keeps its 38 pt height"
    );
    // 全选把 beta（有待更新）也带上：计数胶囊与批量卸载出现，清除全收。
    app.press("id:select-all-toggle-btn")?;
    app.wait_for("id:batch-update-count")?;
    app.wait_for("id:batch-uninstall-btn")?;
    app.wait_for("id:selection-clear")?;
    let batch = steps.step(&mut app, |page, _cx| page.state.selected_batch.clone());
    assert_eq!(batch.len(), 2, "select-all takes the whole filtered set");
    app.press("id:selection-clear")?;
    let batch = steps.step(&mut app, |page, _cx| page.state.selected_batch.clone());
    assert!(batch.is_empty());
    Ok(())
}

/// 检索词筛掉全部 → 「清掉筛选」，点了把检索词清空。
#[test]
fn empty_search_offers_clear_and_it_resets_the_query() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha"], &[]);
    state.search_query = "zzz".into();
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:my-skills-empty-title")?;
    app.wait_for("id:my-skills-clear-search")?;
    app.press("id:my-skills-clear-search")?;
    let query = steps.step(&mut app, |page, _cx| page.state.search_query.clone());
    assert!(query.is_empty());
    Ok(())
}

/// 选择条的「连接到 agent」菜单：点 agent 行调批量桥并清空选择（Kit 的
/// `my_skills_batch_link_menu_calls_the_bridge`）。
#[test]
fn the_link_menu_calls_the_bridge_and_clears_the_batch() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&["alpha"], &[("agent1", "Agent 1", true)]));
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, _cx| {
        let fake = Rc::new(RecordingActions { log });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
    });
    let log = outside;
    // 先勾上 alpha，再开菜单、点 agent 行。
    app.press("id:skill-card-check-alpha")?;
    app.wait_for("id:batch-link-trigger")?;
    app.press("id:batch-link-trigger")?;
    app.wait_for("id:selection-link-agent-agent1")?;
    app.press("id:selection-link-agent-agent1")?;
    let batch = steps.step(&mut app, |page, _cx| {
        (page.state.selected_batch.clone(), ())
    }).0;
    assert!(batch.is_empty(), "a finished batch link clears the selection");
    assert_eq!(log.lock().unwrap().as_slice(), ["batch_link:alpha:agent1"]);
    Ok(())
}

/// 卡上的「更新」钮按名单直达桥（Kit 的
/// `my_skills_toolbar_refresh_and_update_click_call_the_bridge` 的更新段）。
#[test]
fn the_card_update_button_calls_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha", "gamma"], &[]);
    state.skills[0].update_available = true;
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(RecordingActions { log });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
        cx.notify();
    });
    let log = outside;
    app.wait_for("id:skill-card-update-alpha")?;
    // 忙着的时候这一颗不接（Kit 同款：busy 期间点不动）。
    steps.step(&mut app, |page, cx| {
        page.state.busy = Some("remove".into());
        cx.notify();
    });
    app.press("id:skill-card-update-alpha")?;
    assert!(
        log.lock().unwrap().is_empty(),
        "a busy board takes no card updates"
    );
    steps.step(&mut app, |page, cx| {
        page.state.busy = None;
        cx.notify();
    });
    app.press("id:skill-card-update-alpha")?;
    assert_eq!(log.lock().unwrap().as_slice(), ["update:alpha"]);
    Ok(())
}

/// 选择条的「批量卸载」走确认卡，确定后按名单卸载并清空选择（Kit 的
/// `my_skills_batch_actions_call_the_bridge` 的卸载段）。
#[test]
fn batch_uninstall_confirms_then_uninstalls() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&["alpha"], &[]));
    // 「技能库变了」的补读走跨页订阅（夹具不默认装）：先装上，卸载后的选择
    // 才能被订阅驱动的 reload 收掉。
    steps.step(&mut app, |_page, cx| install_shell_subscriptions(cx));
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, _cx| {
        let fake = Rc::new(RecordingActions { log });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
    });
    let log = outside;
    app.press("id:skill-card-check-alpha")?;
    app.wait_for("id:batch-uninstall-btn")?;
    app.press("id:batch-uninstall-btn")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    assert_eq!(log.lock().unwrap().as_slice(), ["uninstall_many:alpha"]);
    // apply 只清忙标；选择随「技能库变了」的补读收掉（Kit 的 notify_library_change，
    // nsh 走夹具装上的订阅）。
    let (batch, busy) = steps.until(&mut app, "the reload drops the uninstalled names", |page| {
        page.state
            .selected_batch
            .is_empty()
            .then(|| (page.state.selected_batch.clone(), page.state.busy.clone()))
    });
    assert!(batch.is_empty(), "a finished uninstall clears the selection");
    assert_eq!(busy, None, "the synchronous uninstall leaves no busy mark");
    Ok(())
}

/// 「连接到 agent」菜单的几何与 dismissal：菜单贴触发器的左边、在它上方 6 pt（Kit 把
/// 菜单下沿放在连 agent 钮下沿之上 30，钮 24 高），超过六个 agent 在 198 高的滚区里滚，按到菜单外面收掉菜单、选择与抽屉不动
/// （Kit 的 `selection_menu_scroll_and_dismiss_preserve_the_underlying_drawer`）。
#[test]
fn the_link_menu_geometry_and_outside_click_dismiss() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let ids: Vec<String> = (1..=12).map(|index| format!("agent{index}")).collect();
    let names: Vec<String> = (1..=12).map(|index| format!("Agent {index}")).collect();
    let profiles: Vec<(&str, &str, bool)> = ids
        .iter()
        .zip(names.iter())
        .map(|(id, name)| (id.as_str(), name.as_str(), true))
        .collect();
    let mut state = state_with(&["alpha"], &profiles);
    state.toggle_batch_member("alpha");
    state.selected_skill = Some("alpha".into());
    let mut app = super::open_with_state_in(
        &steps,
        state,
        nsh_engine::Size::new(nsh_engine::Points(960.0), nsh_engine::Points(600.0)),
    );
    app.press("id:batch-link-trigger")?;
    app.wait_for("id:selection-link-agent-agent1")?;
    let screen = app.screen();
    let trigger = screen
        .layout("id:batch-link-trigger")
        .map_err(|error| error.to_string())?
        .expect("the trigger is on screen")
        .bounds;
    let menu = screen
        .layout("id:selection-link-menu")
        .map_err(|error| error.to_string())?
        .expect("the menu is on screen")
        .bounds;
    assert_eq!(menu.size.width.0, 224., "the menu keeps its 224 pt width");
    assert_eq!(menu.origin.x.0, trigger.origin.x.0, "the menu hugs the trigger's left");
    assert_eq!(
        trigger.origin.y.0 - (menu.origin.y.0 + menu.size.height.0),
        6.0,
        "the menu sits 6 pt above the trigger (Kit's bottom(30) over a 24 pt button)"
    );
    let scroll = screen
        .layout("id:selection-link-agents-scroll")
        .map_err(|error| error.to_string())?
        .expect("the scroll area is on screen")
        .bounds;
    assert_eq!(
        scroll.size.height.0,
        crate::pages::my_skills::selection_bar::LINK_AGENTS_VIEW_H,
        "twelve agents scroll inside the 198 pt window"
    );
    // 点卡片中心，第一下由遮罩接收，第二下才到卡片。
    let card = rect(&app, "id:skill-card-alpha");
    let backdrop = rect(&app, "id:batch-link-backdrop");
    app.press_at(
        "id:batch-link-backdrop",
        nsh_engine::Point::new(
            nsh_engine::Points(card.x + card.w / 2.0 - backdrop.x),
            nsh_engine::Points(card.y + card.h / 2.0 - backdrop.y),
        ),
    )?;
    let menu_gone = app
        .screen()
        .count("id:selection-link-menu")
        .map_err(|error| error.to_string())?;
    assert_eq!(menu_gone, 0, "an outside press dismisses the menu");
    assert!(!visible(&app, "id:batch-link-backdrop"));
    let (batch, selected) = steps.step(&mut app, |page, _cx| {
        (
            page.state.selected_batch.clone(),
            page.state.selected_skill.clone(),
        )
    });
    assert_eq!(batch, ["alpha".to_string()].into_iter().collect());
    assert_eq!(selected.as_deref(), Some("alpha"));
    app.press("id:skill-card-alpha")?;
    assert!(steps.step(&mut app, |page, _cx| page.state.selected_skill.is_none()));
    Ok(())
}

/// 来源菜单：按仓库过滤、本地过滤收掉仓库列表、面板宽度跟着列表走
/// （Kit 的 `my_skills_page_origin_menu_sources_and_repos` 的状态部分）。
#[test]
fn the_origin_menu_filters_by_repo_and_source() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha", "beta"], &[]);
    for skill in &mut state.skills {
        skill.source = Some("owner/repo".into());
    }
    let mut app = open_with_state(&steps, state);
    app.press("id:my-skills-origin-trigger")?;
    app.wait_for("id:my-skills-origin-panel")?;
    // 带仓库列表时面板 340 宽（Kit 的 my-skills-origin-panel 同值）。
    let wide = crate::test_support::geom::rect(&app, "id:my-skills-origin-panel").w;
    assert_eq!(wide, 340.0, "the panel with the repo list is 340 pt wide");
    app.wait_for("id:origin-repo-row-owner/repo")?;
    app.press("id:origin-repo-name-owner/repo")?;
    let (repo_filter, menu_open) = steps.step(&mut app, |page, _cx| {
        (page.state.repo_filter.clone(), page.origin_menu_open)
    });
    assert_eq!(repo_filter.as_deref(), Some("owner/repo"));
    assert!(!menu_open, "picking a repo closes the menu");
    // 再开：本地过滤把仓库列表收掉，仓库过滤一并清空。
    app.press("id:my-skills-origin-trigger")?;
    app.wait_for("id:source-filter-local")?;
    app.press("id:source-filter-local")?;
    let (source_filter, repo_filter) = steps.step(&mut app, |page, _cx| {
        (page.state.source_filter, page.state.repo_filter.clone())
    });
    assert_eq!(source_filter, crate::pages::my_skills::filters::SourceFilter::Local);
    assert!(repo_filter.is_none());
    // 本地过滤下面板收窄到 220,仓库列表整个收掉。
    app.press("id:my-skills-origin-trigger")?;
    app.wait_for("id:my-skills-origin-panel")?;
    let narrow = crate::test_support::geom::rect(&app, "id:my-skills-origin-panel").w;
    assert_eq!(narrow, 220.0, "the local-only panel is 220 pt wide");
    let screen = app.screen();
    assert_eq!(screen.count("id:origin-repo-all"), Ok(0), "no repo list under the local filter");
    Ok(())
}

/// 来源菜单的「移除来源」走确认卡（`confirm-ok`），确定后按名单卸载
/// （Kit 的 `my_skills_page_origin_menu_sources_and_repos` 的 confirm 段）。
#[test]
fn removing_a_source_confirms_then_uninstalls_its_skills() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha", "beta"], &[]);
    for skill in &mut state.skills {
        skill.source = Some("owner/repo".into());
    }
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, _cx| {
        let fake = Rc::new(RecordingActions { log });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
    });
    let log = outside;
    app.press("id:my-skills-origin-trigger")?;
    app.wait_for("id:origin-repo-remove-owner/repo")?;
    app.press("id:origin-repo-remove-owner/repo")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    let busy = steps.step(&mut app, |page, _cx| page.state.busy.clone());
    assert_eq!(busy.as_deref(), None, "the remove finishes synchronously");
    assert_eq!(log.lock().unwrap().as_slice(), ["uninstall_many:alpha,beta"]);
    Ok(())
}

/// 选中里有待更新 → 「批量更新」带计数；点了按名单调桥（Kit 的
/// `my_skills_batch_actions_call_the_bridge` 的更新段）。
#[test]
fn batch_update_counts_and_calls_the_bridge() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["alpha", "beta"], &[]);
    state.skills[0].update_available = true;
    let mut app = open_with_state(&steps, state);
    let log = Arc::new(Mutex::new(Vec::new()));
    let inside = log.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(RecordingActions { log: inside });
        page.actions = Some(fake as Rc<dyn MySkillsActions>);
        page.state.toggle_batch_member("alpha");
        page.state.toggle_batch_member("beta");
        cx.notify();
    });
    // 没有待更新的 beta 不计入；计数胶囊只有有待更新时才挂。
    app.wait_for("id:batch-update-btn")?;
    app.wait_for("id:batch-update-count")?;
    app.press("id:batch-update-btn")?;
    assert_eq!(log.lock().unwrap().as_slice(), ["update:alpha"]);
    Ok(())
}

/// 一行卡片的网格几何：卡高 160，alpha 和 beta 同一排，beta 在右边；相邻两排之间
/// 有 16 的缝（`list` 的 `row_gap` + 步长，skill_cards 的看板同款——Kit 的
/// `my_skills_card_geometry_matches_the_shared_frame`；窗口宽随默认夹具）。
#[test]
fn card_grid_geometry_matches_the_shared_frame() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&["alpha", "beta", "gamma"], &[]));
    app.wait_for("id:skill-card-alpha")?;
    app.wait_for("id:skill-card-gamma")?;
    let screen = app.screen();
    let alpha = screen
        .layout("id:skill-card-alpha")
        .map_err(|error| error.to_string())?
        .expect("alpha is on screen");
    let beta = screen
        .layout("id:skill-card-beta")
        .map_err(|error| error.to_string())?
        .expect("beta is on screen");
    assert_eq!(alpha.bounds.size.height.0, crate::layout::SKILL_CARD_H);
    assert_eq!(alpha.bounds.origin.y.0, beta.bounds.origin.y.0);
    assert!(beta.bounds.origin.x.0 > alpha.bounds.origin.x.0);
    Ok(())
}

/// 相邻卡片的缝：网格模式两排之间 16，列表模式每张卡之间 8
/// （nsh 的 `list` 步长 = 行高 + 缝，对齐 skill_cards 看板的修正）。
#[test]
fn board_rows_keep_their_gaps() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(
        &steps,
        state_with(&["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"], &[]),
    );
    app.wait_for("id:skill-card-a1")?;
    let screen = app.screen();
    let a1 = screen
        .layout("id:skill-card-a1")
        .map_err(|error| error.to_string())?
        .expect("a1 is on screen");
    let a5 = screen
        .layout("id:skill-card-a5")
        .map_err(|error| error.to_string())?
        .expect("a5 is on screen");
    assert_eq!(
        a5.bounds.origin.y.0 - a1.bounds.origin.y.0,
        crate::layout::SKILL_CARD_H + crate::layout::CARD_GAP,
        "grid rows keep one card gap between them"
    );
    // 列表模式：每张卡竖排，相邻两张之间 8。
    app.press("id:my-skills-view-list")?;
    let screen = app.screen();
    let a1 = screen
        .layout("id:skill-card-a1")
        .map_err(|error| error.to_string())?
        .expect("a1 is on screen");
    let a2 = screen
        .layout("id:skill-card-a2")
        .map_err(|error| error.to_string())?
        .expect("a2 is on screen");
    assert_eq!(
        a2.bounds.origin.y.0 - a1.bounds.origin.y.0,
        crate::layout::SKILL_CARD_H + crate::card_shell::LIST_GAP,
        "list cards keep the list gap between them"
    );
    Ok(())
}

/// 虚拟列表的行跟着滚动重绑：滚轮一跳到底，最后一张卡在屏上且位置在滚动区里，
/// 最前面那张不在（行闭包在 `dynamic` 里读 `at.index()`，nsh-core 的虚拟列表
/// 「Each cell's content is made once」——格子回收去显示另一行时行内容要重绑）。
#[test]
fn a_wheel_jump_to_the_bottom_rebinds_the_rows() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let names: Vec<String> = (0..60).map(|index| format!("s{index:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = open_with_state(&steps, state_with(&names, &[]));
    app.wait_for("id:skill-card-s00")?;
    app.wheel(
        "id:skills-scroll",
        nsh_core::geometry::point(nsh_core::geometry::Points(0.0), nsh_core::geometry::Points(40000.0)),
    )?;
    app.wait_until(
        "the last row lands on screen",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:skill-card-s59")
                .ok()
                .flatten()
                .is_some_and(|card| card.bounds.size.width.0 > 0.)
        },
    )?;
    let screen = app.screen();
    let scroller = screen
        .layout("id:skills-scroll")
        .map_err(|error| error.to_string())?
        .expect("the scroller is on screen");
    let last = screen
        .layout("id:skill-card-s59")
        .map_err(|error| error.to_string())?
        .expect("the last card is on screen");
    assert!(
        last.bounds.origin.y.0 >= scroller.bounds.origin.y.0
            && last.bounds.origin.y.0 < scroller.bounds.origin.y.0 + scroller.bounds.size.height.0,
        "the last card sits inside the scroller (last {:?} scroller {:?})",
        last.bounds,
        scroller.bounds,
    );
    // 最前面那张不在屏上：找不到；在树上（未隐藏的旧格子）也不行，位置必须出滚动区。
    if let Some(first) = screen
        .layout("id:skill-card-s00")
        .map_err(|error| error.to_string())?
    {
        let above = first.bounds.origin.y.0 + first.bounds.size.height.0 <= scroller.bounds.origin.y.0;
        let below = first.bounds.origin.y.0 >= scroller.bounds.origin.y.0 + scroller.bounds.size.height.0;
        assert!(
            above || below,
            "the first card left the scroller (first {:?})",
            first.bounds,
        );
    }
    // 回收的格子不仅要更新图文，点击也要指向新技能。
    app.press("id:skill-card-s59")?;
    let selected = steps.step(&mut app, |page, _cx| page.state.selected_skill.clone());
    assert_eq!(selected.as_deref(), Some("s59"));
    Ok(())
}

/// 滚轮滚动移动内容、过阈值出「回到顶部」（右下角 32 内缩），点了回到顶且按钮退场
/// （Kit 的 `my_skills_scroll_moves_content`）。
#[test]
fn a_wheel_scroll_moves_content_and_back_to_top_returns() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let names: Vec<String> = (0..30).map(|index| format!("s{index:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = open_with_state(&steps, state_with(&names, &[]));
    app.wait_for("id:skill-card-s00")?;
    assert_eq!(app.screen().count("id:back-to-top"), Ok(0));
    app.wheel(
        "id:skills-scroll",
        nsh_core::geometry::point(nsh_core::geometry::Points(0.0), nsh_core::geometry::Points(600.0)),
    )?;
    app.wait_for("id:back-to-top")?;
    let screen = app.screen();
    let scroller = screen
        .layout("id:skills-scroll")
        .map_err(|error| error.to_string())?
        .expect("the scroller is on screen");
    let button = screen
        .layout("id:back-to-top")
        .map_err(|error| error.to_string())?
        .expect("back-to-top is on screen");
    assert_eq!(
        button.bounds.origin.x.0 + button.bounds.size.width.0,
        scroller.bounds.origin.x.0 + scroller.bounds.size.width.0 - 32.,
        "the button hugs the scroller's right edge minus 32"
    );
    assert_eq!(
        button.bounds.origin.y.0 + button.bounds.size.height.0,
        scroller.bounds.origin.y.0 + scroller.bounds.size.height.0 - 32.,
        "the button hugs the scroller's bottom edge minus 32"
    );
    app.press("id:back-to-top")?;
    app.wait_until(
        "the first card is back",
        std::time::Duration::from_secs(2),
        |screen| screen.layout("id:skill-card-s00").ok().flatten().is_some(),
    )?;
    app.wait_for_gone("id:back-to-top", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 键盘回到顶部：焦点在搜索框里，反向 Tab 到列表末尾的「回到顶部」，回车按它——第一张卡
/// 回来、按钮退场；之后滚轮照样能再滚下去、按钮再出（Kit 的同名用例）。
#[test]
fn keyboard_return_to_top_yields_to_a_new_wheel_gesture() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let names: Vec<String> = (0..30).map(|index| format!("s{index:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = open_with_state(&steps, state_with(&names, &[]));
    app.wait_for("id:skill-card-s00")?;
    let wheel = nsh_core::geometry::point(
        nsh_core::geometry::Points(0.0),
        nsh_core::geometry::Points(600.0),
    );
    app.wheel("id:skills-scroll", wheel)?;
    app.wait_for("id:back-to-top")?;
    app.type_text("id:my-skills-search-editor", "")?;
    // 焦点在搜索框里：反向跳过频道、本地两个范围钮，落到「回到顶部」。
    for _ in 0..3 {
        app.press_key("shift+tab")?;
    }
    app.press_key("enter")?;
    app.wait_until(
        "the first card is back at the top",
        std::time::Duration::from_secs(2),
        |screen| {
            matches!((screen.layout("id:skill-card-s00"), screen.layout("id:skills-scroll")), (Ok(Some(first)), Ok(Some(scroller))) if first.bounds.origin.y.0 >= scroller.bounds.origin.y.0 - 1.0)
        },
    )?;
    app.wait_for_gone("id:back-to-top", std::time::Duration::from_secs(2))?;
    // 滚轮一下：又滚下去，按钮再出，最前面那张离开滚动区。
    app.wheel("id:skills-scroll", wheel)?;
    app.wait_for("id:back-to-top")?;
    app.wait_until(
        "the first card leaves the scroller again",
        std::time::Duration::from_secs(2),
        |screen| {
            matches!((screen.layout("id:skill-card-s00"), screen.layout("id:skills-scroll")), (first, Ok(Some(scroller))) if match first { Ok(Some(first)) => first.bounds.origin.y.0 + first.bounds.size.height.0 <= scroller.bounds.origin.y.0 + 1.0, _ => true })
        },
    )?;
    Ok(())
}

/// 切换视图（网格 / 列表）把滚动记忆清零：滚下去再切，回到第一张卡
/// （Kit 的 view 切换 reset 语义；键盘回顶的动画让位于滚轮一节在 nsh 是
/// `reset()` 立即归零，scroll_top.rs 的无头用例钉着按钮本体）。
#[test]
fn view_toggle_resets_the_scroll() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let names: Vec<String> = (0..30).map(|index| format!("s{index:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = open_with_state(&steps, state_with(&names, &[]));
    app.wait_for("id:skill-card-s00")?;
    app.wheel(
        "id:skills-scroll",
        nsh_core::geometry::point(nsh_core::geometry::Points(0.0), nsh_core::geometry::Points(600.0)),
    )?;
    app.wait_for("id:back-to-top")?;
    app.press("id:my-skills-view-list")?;
    app.wait_until(
        "the first card is back after the toggle",
        std::time::Duration::from_secs(2),
        |screen| screen.layout("id:skill-card-s00").ok().flatten().is_some(),
    )?;
    app.wait_for_gone("id:back-to-top", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 网格滚到底再切列表：第一张卡回到顶上、筛选还在、行距是列表的缝；列表再滚到底、
/// 切回网格同理（卡组页 `tests/layout.rs` 的同款做法；`list` 按视图换 key 后
/// 回顶当拍归位，Kit 的 view 切换 reset 语义）。
#[test]
fn switching_views_keeps_the_filter_and_returns_to_the_top() -> Result<(), String> {
    use crate::test_support::geom::{near, visible};

    let steps = Arc::new(Steps::new("step"));
    let names: Vec<String> = (0..60).map(|index| format!("s{index:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut state = state_with(&names, &[]);
    // 筛出含「1」的 15 张卡：s01、s10..s19、s21、s31、s41、s51。
    state.search_query = "1".into();
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:skill-card-s01")?;
    // 网格滚到底：最后一张在屏上，第一张滚出视口。
    app.wheel(
        "id:skills-scroll",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(0.0),
            nsh_core::geometry::Points(40000.0),
        ),
    )?;
    app.wait_until(
        "the last grid row lands on screen",
        std::time::Duration::from_secs(2),
        |screen| screen.layout("id:skill-card-s51").ok().flatten().is_some(),
    )?;
    assert!(visible(&app, "id:skill-card-s51"), "the end of the grid is reachable");
    assert!(!visible(&app, "id:skill-card-s01"), "the grid start scrolled away");

    // 切到列表：从头开始，筛选留着，行距是列表的缝。
    app.press("id:my-skills-view-list")?;
    app.wait_until(
        "the first card is back after the toggle",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:skill-card-s01")
                .ok()
                .flatten()
                .is_some_and(|card| !card.clipped)
        },
    )?;
    assert!(
        visible(&app, "id:skill-card-s01"),
        "the list view starts at the top"
    );
    let s10 = crate::test_support::geom::rect(&app, "id:skill-card-s10");
    let s11 = crate::test_support::geom::rect(&app, "id:skill-card-s11");
    assert!(
        near(s11.y - s10.bottom(), crate::card_shell::LIST_GAP),
        "list rows keep the list gap: {s10:?} {s11:?}"
    );
    let kept = steps.step(&mut app, |page, _cx| page.state.search_query.clone());
    assert_eq!(kept, "1", "the filter stays through the toggle");

    // 列表滚到底、切回网格同理。
    app.wheel(
        "id:skills-scroll",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(0.0),
            nsh_core::geometry::Points(40000.0),
        ),
    )?;
    app.wait_until(
        "the last list row lands on screen",
        std::time::Duration::from_secs(2),
        |screen| screen.layout("id:skill-card-s51").ok().flatten().is_some(),
    )?;
    assert!(visible(&app, "id:skill-card-s51"), "the end of the list is reachable");
    assert!(!visible(&app, "id:skill-card-s01"), "the list start scrolled away");
    app.press("id:my-skills-view-grid")?;
    app.wait_until(
        "the first card is back after the toggle back",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .layout("id:skill-card-s01")
                .ok()
                .flatten()
                .is_some_and(|card| !card.clipped)
        },
    )?;
    assert!(
        visible(&app, "id:skill-card-s01"),
        "the grid view starts at the top again"
    );
    let s10 = crate::test_support::geom::rect(&app, "id:skill-card-s10");
    // 网格一行三张：竖向的邻行是同一列的 s13。
    let s13 = crate::test_support::geom::rect(&app, "id:skill-card-s13");
    assert!(
        near(s13.y - s10.bottom(), crate::layout::CARD_GAP),
        "grid rows keep the card gap: {s10:?} {s13:?}"
    );
    Ok(())
}

/// 更新中的卡片转 spinner（不亮 chevronsUp）、抽屉头是三点脉冲
/// （Kit 的 `my_skills_page_spins_card_and_pulses_drawer_when_updating`）。
#[test]
fn spins_card_and_pulses_drawer_when_updating() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&["beta"], &[]);
    state.skills[0].update_available = true;
    state.selected_skill = Some("beta".into());
    state.busy = Some("beta".into());
    state.updating_batch = std::iter::once("beta".to_string()).collect();
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:skill-card-update-spin-beta")?;
    let screen = app.screen();
    assert_eq!(screen.count("id:skill-update-dots-beta"), Ok(0));
    assert_eq!(screen.count("id:skill-card-update-beta"), Ok(0));
    app.wait_for("id:skill-update-dots-drawer")?;
    app.wait_for("id:skill-update-dot-drawer-0")?;
    app.wait_for("id:skill-update-dot-drawer-2")?;
    Ok(())
}


/// 1082×784 的窗、24 张卡（Kit `desktop_parity::long_grid_remains_inside_the_workspace`）：滚动区
/// 宽 1080，首卡离滚动区左 20、上 12，滚动区的底不出窗（长列表在它里面滚），工作区和滚动区
/// 一样大；勾选出选择条、不开详情列；点卡片开的详情列贴在滚动区右边、宽 352。Kit 另有一句
/// 「第 9 张卡没挂上」——它的虚拟列表只挂看得见的行，nsh 的 `list` 多留几行，不比。
#[test]
fn a_long_grid_stays_inside_the_workspace() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let owned: Vec<String> = (0..24).map(|n| format!("sample-{n}")).collect();
    let names: Vec<&str> = owned.iter().map(String::as_str).collect();
    let mut app = open_with_state_in(
        &steps,
        state_with(&names, &[]),
        nsh_engine::Size::new(nsh_engine::Points(1082.0), nsh_engine::Points(784.0)),
    );
    app.wait_for("id:skill-card-sample-0")?;
    let scroll = rect(&app, "id:skills-scroll");
    let body = rect(&app, "id:skills-body");
    let first = rect(&app, "id:skill-card-sample-0");
    assert!(near(scroll.w, 1080.0), "the scroll area spans the window: {scroll:?}");
    assert!(
        near(first.x - scroll.x, 20.0) && near(first.y - scroll.y, 12.0),
        "the first card's inset: {first:?} in {scroll:?}"
    );
    assert!(
        scroll.bottom() <= 784.0,
        "the scroll area ends inside the window: {scroll:?}"
    );
    assert!(
        near(body.w, scroll.w) && near(body.h, scroll.h),
        "the body is as big as its scroll area: {body:?} vs {scroll:?}"
    );
    app.press("id:skill-card-check-sample-0")?;
    app.wait_for("id:selection-bar")?;
    assert!(visible(&app, "id:selection-bar"));
    assert_eq!(
        app.screen().count("id:my-skills-detail-track"),
        Ok(0),
        "ticking a card opens no detail track"
    );
    app.press("id:skill-card-sample-0")?;
    app.wait_for("id:my-skills-detail-track")?;
    let track = rect(&app, "id:my-skills-detail-track");
    let scroll = rect(&app, "id:skills-scroll");
    assert!(
        track.x >= scroll.right() && near(track.w, 352.0),
        "the detail track sits right of the scroll area, 352 wide: {track:?} vs {scroll:?}"
    );
    Ok(())
}

/// 1202×784 的窗、7 张卡（Kit `grid_fills_resized_workspace_and_list_keeps_card_height`）：卡片跟着
/// 窗口放宽到 376、最后一张一样宽；选中的那张 396；切到列表视图，卡宽 = 滚动区 − 40、卡高 160。
#[test]
fn the_grid_fills_a_resized_workspace_and_the_list_keeps_the_card_height() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state_in(
        &steps,
        state_with(&["s0", "s1", "s2", "s3", "s4", "s5", "s6"], &[]),
        nsh_engine::Size::new(nsh_engine::Points(1202.0), nsh_engine::Points(784.0)),
    );
    app.wait_for("id:skill-card-s0")?;
    app.wait_for("id:skill-card-s6")?;
    let first = rect(&app, "id:skill-card-s0");
    let last = rect(&app, "id:skill-card-s6");
    assert!(near(first.w, 376.0), "the card fills the wider window: {first:?}");
    assert!(near(last.w, first.w), "every card is as wide: {last:?}");
    app.press("id:skill-card-s0")?;
    app.wait_for("id:my-skills-detail-track")?;
    assert!(
        near(rect(&app, "id:skill-card-s0").w, 396.0),
        "the selected card is 396 wide: {:?}",
        rect(&app, "id:skill-card-s0")
    );
    app.press("id:my-skills-view-list")?;
    app.wait(std::time::Duration::from_millis(120))?;
    settled_rect(&mut app, "id:skill-card-s0");
    let scroll = rect(&app, "id:skills-scroll");
    let card = rect(&app, "id:skill-card-s0");
    assert!(
        near(card.w, scroll.w - 40.0) && near(card.h, 160.0),
        "a list card spans the scroll area less its insets and keeps its height: {card:?} in {scroll:?}"
    );
    Ok(())
}
