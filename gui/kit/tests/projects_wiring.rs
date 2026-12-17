//! projects 页按钮 → ProjectsBridge 的接线测试：点击走 flow，状态落账。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};

use ss_gui_kit::pages::projects::bridge::{ProjectsBridge, SaveAndSyncResult, SkillsListSnapshot};
use ss_gui_kit::pages::projects::model::{
    CopyRecord, CopyStateTag, CopyStatusSnapshot, DeployMode, PendingPlanOperation,
    PendingProjectSkillPlan, PlanAction, ProjectEntry, ProjectPlanApprovalRecord, RegistrySnapshot,
};
use ss_gui_kit::pages::projects::state::ProjectsState;
use ss_gui_kit::pages::projects::view::ProjectsPage;

fn project(name: &str, path: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.into(),
        path: path.into(),
        created_at: String::new(),
    }
}

fn pending_plan() -> PendingProjectSkillPlan {
    PendingProjectSkillPlan {
        plan_id: "p1".into(),
        plan_hash: "h1".into(),
        canonical_root: "/w/alpha".into(),
        is_registered: true,
        owner: "owner".into(),
        affected_agents: vec!["codex".into()],
        operations: vec![PendingPlanOperation {
            name: "demo".into(),
            action: PlanAction::Create,
            skill_path: ".agents/skills/demo".into(),
        }],
        expires_at: String::new(),
        approved: false,
        approval_source: None,
    }
}

#[derive(Default)]
struct RecordingBridge {
    calls: RefCell<Vec<String>>,
    skills: RefCell<BTreeMap<String, SkillsListSnapshot>>,
    copies: RefCell<BTreeMap<String, CopyStatusSnapshot>>,
    save_count: RefCell<usize>,
    retry_records: RefCell<Vec<CopyRecord>>,
    pending: RefCell<Option<PendingProjectSkillPlan>>,
    approval: RefCell<Option<ProjectPlanApprovalRecord>>,
}

impl RecordingBridge {
    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl ProjectsBridge for RecordingBridge {
    fn registry(&self) -> Result<RegistrySnapshot, String> {
        self.calls.borrow_mut().push("registry".into());
        Ok(RegistrySnapshot::default())
    }

    fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String> {
        self.calls
            .borrow_mut()
            .push(format!("skills_list:{project}"));
        Ok(self
            .skills
            .borrow()
            .get(project)
            .cloned()
            .unwrap_or_default())
    }

    fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String> {
        self.calls
            .borrow_mut()
            .push(format!("copy_status:{project}"));
        self.copies
            .borrow()
            .get(project)
            .cloned()
            .ok_or_else(|| "no copy status".to_string())
    }

    fn save_and_sync(
        &self,
        path: &str,
        _agents: &BTreeMap<String, Vec<String>>,
        _deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String> {
        self.calls
            .borrow_mut()
            .push(format!("save_and_sync:{path}"));
        let count = *self.save_count.borrow();
        Ok(SaveAndSyncResult { count })
    }

    fn retry_copies(&self, project: &str) -> Result<Vec<CopyRecord>, String> {
        self.calls
            .borrow_mut()
            .push(format!("retry_copies:{project}"));
        Ok(self.retry_records.borrow().clone())
    }

    fn forget_copy(&self, project: &str, rel: &str, skill: &str) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("forget_copy:{project}:{rel}:{skill}"));
        Ok(())
    }

    fn register(&self, path: &str) -> Result<ProjectEntry, String> {
        self.calls.borrow_mut().push(format!("register:{path}"));
        Ok(project("beta", path))
    }

    fn update_path(&self, name: &str, path: &str) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("update_path:{name}:{path}"));
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("remove:{name}"));
        Ok(())
    }

    fn pending_project_skill_plan(&self, project_root: &str) -> Option<PendingProjectSkillPlan> {
        self.calls
            .borrow_mut()
            .push(format!("pending:{project_root}"));
        self.pending.borrow().clone()
    }

    fn approve_project_skill_plan(
        &self,
        plan_id: &str,
        plan_hash: &str,
    ) -> Option<Result<ProjectPlanApprovalRecord, String>> {
        self.calls
            .borrow_mut()
            .push(format!("approve:{plan_id}:{plan_hash}"));
        let record = self.approval.borrow().clone()?;
        if let Some(plan) = self.pending.borrow_mut().as_mut() {
            plan.approved = true;
            plan.approval_source = Some(record.source);
        }
        Some(Ok(record))
    }
}

#[gpui_kit::test]
fn project_card_click_loads_skills_copy_status_and_pending_plan_through_the_bridge(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha"), project("beta", "/w/beta")],
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    let bridge = Rc::new(RecordingBridge::default());
    bridge.skills.borrow_mut().insert(
        "alpha".into(),
        SkillsListSnapshot {
            agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
            deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
        },
    );
    let alpha_copy = CopyStatusSnapshot {
        project: project("alpha", "/w/alpha"),
        agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
        deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
        copies: vec![CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state: CopyStateTag::Current,
            detail: None,
        }],
        rules: vec!["CLAUDE.md".into()],
    };
    bridge
        .copies
        .borrow_mut()
        .insert("alpha".into(), alpha_copy);
    *bridge.pending.borrow_mut() = Some(pending_plan());
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("project-card-0", cx);
    })
    .unwrap();

    let calls = bridge.calls();
    assert!(
        calls.contains(&"skills_list:alpha".to_string()),
        "{calls:?}"
    );
    assert!(
        calls.contains(&"copy_status:alpha".to_string()),
        "{calls:?}"
    );
    assert!(calls.contains(&"pending:/w/alpha".to_string()), "{calls:?}");

    cx.update(|cx| {
        let page = view.read(cx);
        let state = page.state();
        assert_eq!(state.selected.as_ref().unwrap().name, "alpha");
        assert_eq!(state.assigned_skills("codex"), ["demo".to_string()]);
        assert_eq!(state.detected_rules, vec!["CLAUDE.md".to_string()]);
        assert_eq!(state.pending_plan.as_ref().unwrap().plan_id, "p1");
    });
}

#[gpui_kit::test]
fn save_sync_copy_check_and_retry_buttons_call_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let copy = CopyRecord {
        project_name: "alpha".into(),
        relative_path: ".agents/skills".into(),
        skill_name: "demo".into(),
        state: CopyStateTag::Stale,
        detail: None,
    };
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        agent_skills: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
        deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
        dirty: true,
        copy_records: vec![copy.clone()],
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    let bridge = Rc::new(RecordingBridge::default());
    *bridge.save_count.borrow_mut() = 3;
    bridge.retry_records.borrow_mut().push(copy.clone());
    bridge.copies.borrow_mut().insert(
        "alpha".into(),
        CopyStatusSnapshot {
            project: project("alpha", "/w/alpha"),
            agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
            deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
            copies: vec![copy],
            rules: vec![],
        },
    );
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proj-save-sync", cx);
    })
    .unwrap();
    assert!(
        bridge
            .calls()
            .contains(&"save_and_sync:/w/alpha".to_string())
    );
    cx.update(|cx| {
        let state = view.read(cx).state();
        assert!(!state.dirty);
        assert!(!state.status_is_error);
        assert!(state.status_message.is_some());
    });

    let before_check = bridge
        .calls()
        .iter()
        .filter(|c| c.starts_with("copy_status:"))
        .count();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("project-copy-check", cx);
    })
    .unwrap();
    let after_check = bridge
        .calls()
        .iter()
        .filter(|c| c.starts_with("copy_status:"))
        .count();
    assert!(after_check > before_check);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("project-copy-retry", cx);
    })
    .unwrap();
    assert!(bridge.calls().contains(&"retry_copies:alpha".to_string()));
}

#[gpui_kit::test]
fn pending_plan_approve_button_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        pending_plan: Some(pending_plan()),
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    let bridge = Rc::new(RecordingBridge::default());
    *bridge.pending.borrow_mut() = Some(pending_plan());
    *bridge.approval.borrow_mut() = Some(ProjectPlanApprovalRecord {
        plan_id: "p1".into(),
        plan_hash: "h1".into(),
        source: ss_gui_kit::pages::projects::model::PlanApprovalSource::Skillstar,
        recorded_at: "2026-01-01T00:00:00+00:00".into(),
    });
    view.update(cx, |page, _| page.set_bridge(bridge.clone()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("project-plan-approve").visible());
        window.click("project-plan-approve", cx);
    })
    .unwrap();

    assert!(
        bridge.calls().contains(&"approve:p1:h1".to_string()),
        "{:?}",
        bridge.calls()
    );
    cx.update(|cx| {
        let state = view.read(cx).state();
        let plan = state.pending_plan.as_ref().unwrap();
        assert!(plan.approved);
        assert_eq!(
            plan.approval_source,
            Some(ss_gui_kit::pages::projects::model::PlanApprovalSource::Skillstar)
        );
        assert!(!state.plan_approving);
        assert!(state.plan_error.is_none());
    });
}
