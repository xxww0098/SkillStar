//! 顶栏的无头用例（Kit 的 tests/my_skills_page.rs 首条与 tests/toolbar_keyboard.rs
//! 里更新全部按钮的那条）。

use std::sync::Arc;

use crate::{
    i18n::Locale,
    pages::my_skills::{
        filters::{AgentProfileRecord, SkillRecord},
        state::MySkillsState,
    },
    test_support::{
        Steps,
        geom::{near, rect},
    },
};

use super::open_with_state;

/// 等一个元素消失的上限。
const GONE: std::time::Duration = std::time::Duration::from_secs(5);

fn state_with(skills: &[(&str, bool)]) -> MySkillsState {
    MySkillsState {
        loading: false,
        skills: skills
            .iter()
            .map(|(name, update)| SkillRecord {
                name: (*name).into(),
                update_available: *update,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn narrow_toolbar_keeps_actions_visible_and_all_agent_filters_mounted() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&[("alpha", true)]);
    state.profiles = (1..=7).map(|i| AgentProfileRecord {
        id: format!("agent{i}"),
        display_name: format!("Agent {i}"),
        targetable: true,
        enabled: true,
        ..Default::default()
    }).collect();
    // 960 pt window, expanded sidebar and workspace margins.
    let mut app = super::open_with_state_in(
        &steps,
        state,
        nsh_engine::Size::new(nsh_engine::Points(756.), nsh_engine::Points(584.)),
    );
    app.wait_for("id:agent-filter-viewport")?;
    let bar = rect(&app, "id:my-skills-drag");
    assert!(bar.h > crate::toolbar::PAGE_BAR_BAND_MIN_HEIGHT);
    assert_eq!(app.screen().count("id:agent-filter-agent7").map_err(|e| e.to_string())?, 1);
    let list = rect(&app, "id:my-skills-view-list");
    for id in ["my-skills-import", "my-skills-refresh", "my-skills-view-grid", "my-skills-view-list"] {
        let button = rect(&app, &format!("id:{id}"));
        assert!(button.x >= bar.x && button.right() <= bar.right(), "{id}: {button:?}");
        assert!(button.bottom() <= bar.bottom());
        assert!(near(button.y + button.h / 2., list.y + list.h / 2.));
    }
    app.press("id:my-skills-view-list")?;
    assert!(steps.step(&mut app, |page, _cx| page.state.view_list));
    Ok(())
}

/// 范围 / 视图 / 排序的本地状态切换都从顶栏走（Kit 的
/// `my_skills_page_toolbar_ids_and_switch_actions`）。
#[test]
fn toolbar_switches_view_sort_and_scope() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&[("alpha", false)]));
    app.wait_for("id:my-skills-view-list")?;
    app.press("id:my-skills-view-list")?;
    let view_list = steps.step(&mut app, |page, _cx| page.state.view_list);
    assert!(view_list);
    // 排序菜单：开面板（离触发器下方 6——Kit 的 `chrome::menu_at` 对 32 高的控件）、点
    // 「最近更新」。
    app.press("id:my-skills-sort-trigger")?;
    app.wait_for("id:my-skills-sort-panel")?;
    let (trigger, panel) = (rect(&app, "id:my-skills-sort-trigger"), rect(&app, "id:my-skills-sort-panel"));
    assert!(
        near(panel.y - trigger.bottom(), 6.0),
        "the sort menu keeps Kit's distance from its trigger: {trigger:?} {panel:?}"
    );
    app.press("id:sort-row-updated")?;
    let sort_by = steps.step(&mut app, |page, _cx| page.state.sort_by);
    assert_eq!(sort_by, crate::pages::my_skills::filters::SortOption::Updated);
    // 范围切到共享频道（工作区随批次五进来；状态先钉住）。
    app.press("id:my-skills-scope-channels")?;
    let scope = steps.step(&mut app, |page, _cx| page.state.scope);
    assert_eq!(scope, crate::pages::my_skills::filters::MySkillsScope::Channels);
    Ok(())
}

/// 「更新全部」按钮：计数不受当前筛选影响、忙时锁住、更新中换成「更新中」加三点
/// （Kit 的 `skill_update_action_uses_full_count_and_locks_while_busy`）。
#[test]
fn the_update_all_button_counts_and_locks_while_busy() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&[("alpha", true), ("beta", true), ("gamma", false)]);
    state.search_query = "alpha".into();
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:my-skills-update-all")?;
    // 筛选只剩 alpha，但按钮数的是全部待更新：2 个（读无障碍标签）。
    app.wait_until(
        "the update-all label counts every pending skill",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility(Some("id:my-skills-update-all"))
                .ok()
                .flatten()
                .and_then(|node| node.label)
                .is_some_and(|label| label.contains("2"))
        },
    )?;
    // 忙时按钮进 disabled，按不动（无障碍树里直接读 disabled 位）。
    steps.step(&mut app, |page, cx| {
        page.state.busy = Some("remove".into());
        cx.notify();
    });
    let disabled = app
        .screen()
        .accessibility(Some("id:my-skills-update-all"))
        .map_err(|error| error.to_string())?
        .expect("the update-all button is mounted")
        .disabled;
    assert!(disabled, "the busy button takes no presses");
    // 忙清掉再点：进更新中（updating_batch 带上全部待更新）。
    steps.step(&mut app, |page, cx| {
        page.state.busy = None;
        cx.notify();
    });
    app.press("id:my-skills-update-all")?;
    let (busy, batch) = steps.step(&mut app, |page, _cx| {
        (page.state.busy.clone(), page.state.updating_batch.clone())
    });
    assert_eq!(busy.as_deref(), Some("update_all"));
    assert_eq!(batch.len(), 2);
    // 更新中：图标换成三颗点，无障碍标签换成「更新中」（英文带三点）。
    app.wait_for("id:skill-update-dots-toolbar")?;
    for index in 0..3 {
        app.wait_for(&format!("id:skill-update-dot-toolbar-{index}"))?;
    }
    let updating = app
        .screen()
        .accessibility(Some("id:my-skills-update-all"))
        .map_err(|error| error.to_string())?
        .expect("the update-all button is mounted")
        .label;
    assert_eq!(
        updating.as_deref(),
        Some(crate::i18n::t(Locale::default(), "common.updating")),
        "the label does not say it is updating"
    );
    Ok(())
}

/// 筛选条：点一枚 agent 只留它的卡；再点同一枚、或点「全部」，都放开
/// （Kit 的 `my_skills_agent_filter_strip_narrows_on_press`）。
#[test]
fn the_agent_filter_strip_narrows_the_cards_on_press() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut state = state_with(&[("alpha", false), ("gamma", false)]);
    // 卡的 agent 链接记的是智能体的显示名（照 Kit 的 `skill_in_scope`）。
    state.skills[0].agent_links = vec!["Agent 1".into()];
    state.skills[1].agent_links = vec!["Agent 2".into()];
    state.profiles = [("agent1", "Agent 1"), ("agent2", "Agent 2")]
        .map(|(id, name)| AgentProfileRecord {
            id: id.into(),
            display_name: name.into(),
            enabled: true,
            targetable: true,
            ..Default::default()
        })
        .to_vec();
    let mut app = open_with_state(&steps, state);
    app.wait_for("id:skill-card-alpha")?;
    app.wait_for("id:skill-card-gamma")?;
    app.press("id:agent-filter-agent2")?;
    app.wait_for_gone("id:skill-card-alpha", GONE)?;
    app.wait_for("id:skill-card-gamma")?;
    let filter = steps.step(&mut app, |page, _cx| page.state.agent_filter.clone());
    assert_eq!(filter.as_deref(), Some("agent2"));
    // 再点同一枚：放开。
    app.press("id:agent-filter-agent2")?;
    app.wait_for("id:skill-card-alpha")?;
    // 换一枚只剩它那一张；「全部」放开。
    app.press("id:agent-filter-agent1")?;
    app.wait_for_gone("id:skill-card-gamma", GONE)?;
    app.wait_for("id:skill-card-alpha")?;
    app.press("id:agent-filter-all")?;
    app.wait_for("id:skill-card-gamma")?;
    let filter = steps.step(&mut app, |page, _cx| page.state.agent_filter.clone());
    assert_eq!(filter, None, "all clears the filter");
    Ok(())
}

/// 记动作调用的假桥（工具栏两条用例共用）：日志过 Send 边界，假桥在引擎线程装。
struct RecordingActions {
    log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl crate::pages::my_skills::actions::MySkillsActions for RecordingActions {
    fn inspect_drawer(
        &self,
        _skill: &str,
    ) -> crate::pages::my_skills::detail_drawer_actions::DrawerExtrasDto {
        Default::default()
    }
    fn uninstall_skill(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn uninstall_skills(&self, _names: &[String]) -> Result<(), String> {
        Ok(())
    }
    fn recover_deployment(
        &self,
        _skill: &str,
        _agent: &str,
        _action: crate::pages::my_skills::actions::RecoveryAction,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn toggle_skill_agent(
        &self,
        _skill_name: &str,
        _agent_id: &str,
        _enable: bool,
    ) -> Result<crate::pages::my_skills::detail_drawer_actions::ToggleOutcome, String> {
        Ok(crate::pages::my_skills::detail_drawer_actions::ToggleOutcome::Applied)
    }
    fn set_skill_agent_links(
        &self,
        _skill_name: &str,
        _agent_ids: &[String],
        _enable: bool,
    ) -> Result<crate::pages::my_skills::detail_facts::AgentLinkReport, String> {
        Ok(Default::default())
    }
    fn open_skill_folder(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn check_updates(&self) -> Result<usize, String> {
        self.log
            .lock()
            .unwrap()
            .push("check_updates".into());
        Ok(0)
    }
    fn update_skills(
        &self,
        _names: &[String],
        _settled: &(dyn Fn(&str, ss_skills::update::SettledUpdate) + Sync),
    ) -> Result<crate::pages::my_skills::updates::UpdateReport, String> {
        Ok(Default::default())
    }
    fn batch_link_to_agent(
        &self,
        _names: &[String],
        _agent_id: &str,
    ) -> Result<crate::pages::my_skills::actions::BatchLinkReport, String> {
        Ok(Default::default())
    }
    fn unlink_from_all_agents(&self, _names: &[String]) -> Result<usize, String> {
        Ok(0)
    }
    fn load_skills(&self) -> Result<Vec<SkillRecord>, String> {
        Ok(Vec::new())
    }
}

/// 顶栏「导入」开输入相，「刷新」调 check_updates（Kit 的
/// `my_skills_import_and_refresh_buttons_are_wired`）。
#[test]
fn import_and_refresh_buttons_are_wired() -> Result<(), String> {
    use std::rc::Rc;
    use std::sync::Mutex;

    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&[("alpha", false)]));
    let log = Arc::new(Mutex::new(Vec::new()));
    let outside = log.clone();
    steps.step(&mut app, move |page, cx| {
        let fake = Rc::new(RecordingActions { log: outside });
        page.actions = Some(fake as Rc<dyn crate::pages::my_skills::actions::MySkillsActions>);
        cx.notify();
    });
    app.wait_for("id:my-skills-import")?;
    app.press("id:my-skills-import")?;
    let phase = steps.step(&mut app, |page, _cx| page.import_modal);
    assert_eq!(
        phase,
        Some(crate::pages::my_skills::import_modal_state::Phase::Input)
    );
    // 弹窗层盖着顶栏：Esc 收掉之后「刷新」才点得到。
    app.press_keys(&["Escape"])?;
    app.press("id:my-skills-refresh")?;
    assert_eq!(
        log.lock().unwrap().as_slice(),
        ["check_updates".to_string()]
    );
    Ok(())
}

/// 搜索框打字筛卡、清空按钮复原（Kit 的 toolbar_keyboard.rs
/// `typing_filters_cards_and_clear_resets_the_editor`）。
#[test]
fn typing_filters_cards_and_clear_resets_the_editor() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, state_with(&[("alpha", false), ("beta", false)]));
    app.wait_for("id:skill-card-alpha")?;
    app.wait_for("id:skill-card-beta")?;
    app.type_text("id:my-skills-search-editor", "alp")?;
    app.wait_until(
        "only alpha stays on the board",
        std::time::Duration::from_secs(2),
        |screen| {
            screen.layout("id:skill-card-alpha").ok().flatten().is_some()
                && screen.layout("id:skill-card-beta").ok().flatten().is_none()
        },
    )?;
    app.press("id:my-skills-search-clear")?;
    app.wait_until(
        "beta comes back after the clear",
        std::time::Duration::from_secs(2),
        |screen| {
            screen.layout("id:skill-card-beta").ok().flatten().is_some()
        },
    )?;
    let query = steps.step(&mut app, |page, _cx| page.state.search_query.clone());
    assert_eq!(query, "");
    Ok(())
}

#[test]
fn agent_filter_strip_and_origin_trigger_use_pointer_cursor() -> Result<(), String> {
    use std::collections::HashMap;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use nsh_core::prelude::*;
    use nsh_core::{ApproxTextEngine, Cursor, MountBatch, MountItem, NodeId};
    use nsh_engine::{Engine, EngineConfig, MountSink, Root};

    use crate::{
        page::Cx,
        pages::my_skills::{MySkillsPage, host::MySkillsHost},
        shell::PageHost,
        test_support,
    };

    struct ChannelSink(mpsc::Sender<MountBatch>);

    impl MountSink for ChannelSink {
        fn submit(&self, batch: MountBatch) {
            // Receiver may have exited once assertions complete or time out.
            self.0.send(batch).ok();
        }
    }

    #[component]
    fn CursorHarness() -> impl IntoElement {
        let page = Cx::live(MySkillsPage::default());
        page.update(|page| {
            let mut state = state_with(&[("alpha", false)]);
            state.skills[0].source = Some("owner/repo".into());
            state.profiles = [("agent1", "Agent 1"), ("agent2", "Agent 2")]
                .map(|(id, name)| AgentProfileRecord {
                    id: id.into(),
                    display_name: name.into(),
                    enabled: true,
                    targetable: true,
                    ..Default::default()
                })
                .to_vec();
            page.state = state;
        });
        let host = MySkillsHost::with(page);
        test_support::window(move || host.view())
    }

    let config = EngineConfig {
        viewport: test_support::WINDOW,
        environment: test_support::desktop_environment(),
        ..EngineConfig::new(Root::of::<CursorHarness>())
    };
    let (tx, rx) = mpsc::channel();
    let _engine = Engine::start(config, || ApproxTextEngine, ChannelSink(tx))
        .map_err(|err| format!("failed to start nsh engine for cursor test: {err}"))?;

    let pointer_ids = [
        "agent-filter-all",
        "agent-filter-agent1",
        "agent-filter-agent2",
        "my-skills-origin-trigger",
    ];
    let required_ids = [
        "agent-filter-strip",
        "agent-filter-all",
        "agent-filter-agent1",
        "agent-filter-agent2",
        "my-skills-origin-trigger",
    ];
    let mut test_ids: HashMap<String, NodeId> = HashMap::new();
    let mut cursors: HashMap<NodeId, Cursor> = HashMap::new();
    let deadline = Instant::now() + Duration::from_secs(5);

    while Instant::now() < deadline {
        let all_ready = required_ids
            .iter()
            .all(|id| test_ids.get(*id).is_some_and(|node| cursors.contains_key(node)));
        if all_ready {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let batch = match rx.recv_timeout(remaining) {
            Ok(batch) => batch,
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        for item in batch.items {
            match item {
                MountItem::ViewProps { id, props } => {
                    if let Some(test_id) = props.test_id {
                        test_ids.insert(test_id.to_string(), id);
                    }
                }
                MountItem::ViewStyle { id, style } => {
                    cursors.insert(id, style.cursor);
                }
                _ => {}
            }
        }
    }

    for test_id in pointer_ids {
        let node = test_ids
            .get(test_id)
            .ok_or_else(|| format!("missing ViewProps for test_id `{test_id}`"))?;
        let cursor = cursors
            .get(node)
            .ok_or_else(|| format!("missing ViewStyle for test_id `{test_id}`"))?;
        assert_eq!(
            *cursor,
            Cursor::Pointer,
            "`{test_id}` should use Cursor::Pointer, got {cursor:?}"
        );
    }

    let strip_node = test_ids
        .get("agent-filter-strip")
        .ok_or_else(|| "missing ViewProps for test_id `agent-filter-strip`".to_owned())?;
    let strip_cursor = cursors
        .get(strip_node)
        .ok_or_else(|| "missing ViewStyle for test_id `agent-filter-strip`".to_owned())?;
    assert_ne!(
        *strip_cursor,
        Cursor::Pointer,
        "`agent-filter-strip` outer container must not use Cursor::Pointer"
    );
    Ok(())
}
