//! Projects 页视图的无头测试：卡片渲染 + 选中。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::projects::bridge::{ProjectsBridge, SaveAndSyncResult, SkillsListSnapshot};
use ss_gui_kit::pages::projects::model::{
    AgentProfileRecord, CopyRecord, CopyStateTag, PendingPlanOperation, PendingProjectSkillPlan,
    PlanAction, ProjectEntry,
};
use ss_gui_kit::pages::projects::model::{CopyStatusSnapshot, DeployMode, RegistrySnapshot};
use ss_gui_kit::pages::projects::state::ProjectsState;
use ss_gui_kit::pages::projects::view::ProjectsPage;

fn project(name: &str, path: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.into(),
        path: path.into(),
        created_at: String::new(),
    }
}

#[gpui_kit::test]
fn projects_page_lists_and_selects_project_cards(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![
            project(&"a".repeat(70), &"/w/alpha".repeat(15)),
            project("beta", "/w/beta"),
        ],
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("project-card-0").visible());
        assert!(window.find("project-card-1").visible());
        let card = window.find("project-card-0").bounds();
        let name = window.find("proj-name-0").bounds();
        let path = window.find("proj-path-0").bounds();
        assert_eq!(card.size.height, px(38.));
        assert_eq!(
            window.find("project-card-1").bounds().top() - card.bottom(),
            px(4.)
        );
        assert!(name.right() <= path.left() && path.right() <= card.right());
        assert!(path.size.width > px(60.));
        assert!((name.top() - path.top()).abs() <= px(2.));
        window.click("project-card-1", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.state().selected.as_ref().unwrap().name, "beta");
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-detail-scroll").visible());
        let legend = window.find("projects-deploy-mode-card").bounds();
        let rules = window.find("projects-rules-card").bounds();
        assert_eq!(legend.size.height, px(72.));
        assert_eq!(rules.top() - legend.bottom(), px(16.));
        assert_eq!(rules.size.height, px(66.));
        assert!(window.find("proj-save-sync").visible());
        assert_eq!(window.find("project-card-1").bounds().size.height, px(38.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn projects_page_renders_the_pending_plan_section(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        pending_plan: Some(PendingProjectSkillPlan {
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
        }),
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("project-pending-plan").visible());
        assert!(window.find("project-plan-op-demo").visible());
        let approve = window.find("project-plan-approve").bounds();
        let card = window.find("project-pending-plan").bounds();
        assert_eq!(approve.size.height, px(28.));
        assert_eq!(approve.top() - card.top(), px(15.));
        assert_eq!(card.right() - approve.right(), px(15.));
        assert!(approve.bottom() < window.find("project-plan-root").bounds().top());
    })
    .unwrap();
}

#[gpui_kit::test]
fn projects_page_agent_item_switches_and_expands(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let profile = AgentProfileRecord {
        id: "codex".into(),
        display_name: "Codex".into(),
        icon: None,
        project_skills_rel: ".agents/skills".into(),
        has_project_skills: true,
        enabled: true,
    };
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        profiles: vec![profile],
        hub_skills: vec!["demo".into()],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("agent-top-codex").visible());
        window.click("switch-codex", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let state = view.read(cx).state();
        assert!(state.is_agent_enabled("codex"));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("agent-detail-codex").visible());
        window.click("mode-toggle-codex", cx);
        window.render_frame(cx);
        assert!(window.find("agent-detail-codex").visible());
        assert!(view.read(cx).state().is_copy_mode(".agents/skills"));
        window.click("agent-top-codex", cx);
        window.render_frame(cx);
        assert!(window.try_find("agent-detail-codex").is_none());
        window.click("agent-top-codex", cx);
    })
    .unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("agent-detail-codex").visible());
        assert!(window.find("add-chip-codex-demo").visible());
        window.click("add-chip-codex-demo", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state().assigned_skills("codex"),
            ["demo".to_string()]
        );
    });
}

#[gpui_kit::test]
fn projects_page_shows_the_empty_rail_when_there_are_no_projects(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        ready: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-rail-empty").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn projects_page_register_button_opens_the_path_dialog(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("projects-register-btn", cx);
    })
    .unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("dialog-confirm-card").visible());
        assert_eq!(
            window.find("dialog-confirm-card").bounds().size.width,
            px(420.0)
        );
        assert!(window.find("projects-path-input").visible());
        let left = window.find("dialog-confirm-cancel").bounds();
        let right = window.find("dialog-confirm-ok").bounds();
        let card = window.find("dialog-confirm-card").bounds();
        assert_eq!(left.size, size(px(88.), px(28.)));
        assert_eq!(left.size, right.size);
        assert_eq!(left.left() - card.left(), card.right() - right.right());
        window.click("dialog-confirm-ok", cx);
    })
    .unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-register-error").visible());
        window.click("dialog-confirm-cancel", cx);
    })
    .unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("dialog-confirm-card").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).path_dialog.is_none());
    });
}

#[gpui_kit::test]
fn projects_page_detail_buttons_open_remove_and_change_path_dialogs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("proj-change-path").visible());
        assert!(window.find("proj-remove").visible());
        window.click("proj-remove", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).remove_dialog.as_ref().unwrap().name, "alpha");
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("dialog-confirm-card").visible());
        assert!(window.find("dialog-confirm-title").visible());
        assert!(window.find("dialog-confirm-body").visible());
        window.click("dialog-confirm-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).remove_dialog.is_none());
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proj-change-path", cx);
    })
    .unwrap();

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("dialog-confirm-card").visible());
        assert!(window.find("project-change-path-input").visible());
        window.click("dialog-confirm-cancel", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn projects_page_copy_row_forget_opens_confirm(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        copy_records: vec![CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state: CopyStateTag::Stale,
            detail: None,
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("project-copy-check").visible());
        assert!(window.find("project-copy-retry").visible());
        assert!(window.find("project-copy-row-agents-skills-demo").visible());
        assert!(
            window
                .find("project-copy-forget-agents-skills-demo")
                .visible()
        );
        window.click("project-copy-forget-agents-skills-demo", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).forget_confirm.as_ref().unwrap().skill_name,
            "demo"
        );
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("dialog-confirm-card").visible());
        assert!(window.find("dialog-confirm-title").visible());
        assert!(window.find("dialog-confirm-body").visible());
        window.click("dialog-confirm-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).forget_confirm.is_none());
    });
}

struct RegisterFlowBridge;

impl ProjectsBridge for RegisterFlowBridge {
    fn registry(&self) -> Result<RegistrySnapshot, String> {
        Ok(RegistrySnapshot::default())
    }

    fn skills_list(&self, _project: &str) -> Result<SkillsListSnapshot, String> {
        Ok(SkillsListSnapshot::default())
    }

    fn copy_status(&self, _project: &str) -> Result<CopyStatusSnapshot, String> {
        Err("unused".into())
    }

    fn save_and_sync(
        &self,
        _path: &str,
        _agents: &BTreeMap<String, Vec<String>>,
        _deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String> {
        Ok(SaveAndSyncResult::default())
    }

    fn retry_copies(&self, _project: &str) -> Result<Vec<CopyRecord>, String> {
        Ok(vec![])
    }

    fn forget_copy(&self, _project: &str, _rel: &str, _skill: &str) -> Result<(), String> {
        Ok(())
    }

    fn register(&self, path: &str) -> Result<ProjectEntry, String> {
        Ok(ProjectEntry {
            name: "beta".into(),
            path: path.into(),
            created_at: String::new(),
        })
    }

    fn update_path(&self, _name: &str, _path: &str) -> Result<(), String> {
        Ok(())
    }

    fn remove(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
}

#[gpui_kit::test]
fn projects_page_path_dialog_ok_commits_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update(|cx| {
        let bridge: Rc<dyn ProjectsBridge> = Rc::new(RegisterFlowBridge);
        view.update(cx, |page, _| page.set_bridge(bridge));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("projects-register-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.path_dialog.as_mut().unwrap().input = "/w/beta".into();
        });
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("dialog-confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.path_dialog.is_none());
        assert!(
            page.state()
                .projects
                .iter()
                .any(|entry| entry.name == "beta")
        );
    });
}

#[gpui_kit::test]
fn projects_page_remove_dialog_ok_commits_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update(|cx| {
        let bridge: Rc<dyn ProjectsBridge> = Rc::new(RegisterFlowBridge);
        view.update(cx, |page, _| page.set_bridge(bridge));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proj-remove", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("dialog-confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.remove_dialog.is_none());
        assert!(page.state().projects.is_empty());
        assert!(page.state().selected.is_none());
    });
}

#[gpui_kit::test]
fn projects_page_forget_confirm_ok_calls_forget_copy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        copy_records: vec![CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state: CopyStateTag::Stale,
            detail: None,
        }],
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update(|cx| {
        let bridge: Rc<dyn ProjectsBridge> = Rc::new(RegisterFlowBridge);
        view.update(cx, |page, _| page.set_bridge(bridge));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("project-copy-forget-agents-skills-demo", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("dialog-confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let page = view.read(cx);
        assert!(page.forget_confirm.is_none());
        assert!(page.state().status_message.is_some());
    });
}

#[gpui_kit::test]
fn projects_page_change_path_dialog_ok_commits_through_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        projects: vec![project("alpha", "/w/alpha")],
        selected: Some(project("alpha", "/w/alpha")),
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update(|cx| {
        let bridge: Rc<dyn ProjectsBridge> = Rc::new(RegisterFlowBridge);
        view.update(cx, |page, _| page.set_bridge(bridge));
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proj-change-path", cx);
    })
    .unwrap();
    cx.update(|cx| {
        view.update(cx, |page, _| {
            let dialog = page.path_dialog.as_mut().unwrap();
            assert_eq!(dialog.input, "/w/alpha");
            dialog.input = "/w/alpha2".into();
        });
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("dialog-confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).path_dialog.is_none());
    });
}

#[gpui_kit::test]
fn projects_page_rail_skeleton_matches_project_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        ready: false,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-rail-skeleton").visible());
        assert!(window.find("proj-skel-0-name").visible());
        assert!(window.find("proj-skel-0-path").visible());
        assert!(window.find("proj-skel-5-path").visible());
        assert!(window.try_find("proj-skel-6").is_none());
        assert_eq!(window.find("proj-skel-0").bounds().size.height, px(58.0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_actions_respect_current_records_missing_paths_and_edits(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        selected: Some(project("alpha", "/w/alpha")),
        ready: true,
        dirty: true,
        copy_records: [
            ("ok", CopyStateTag::Current),
            ("stale", CopyStateTag::ProjectMissing),
        ]
        .into_iter()
        .map(|(skill, state)| CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: skill.into(),
            state,
            detail: None,
        })
        .collect(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("project-save-first").visible());
        assert!(window.find("project-path-missing").visible());
        assert!(
            window
                .try_find("project-copy-forget-agents-skills-ok")
                .is_none()
        );
        assert!(window.find("proj-save-sync").visible());
        let scroll = window.find("projects-detail-scroll").bounds();
        let footer = window.find("projects-detail-footer").bounds();
        assert!(scroll.origin.y + scroll.size.height <= footer.origin.y);
        for id in [
            "proj-change-path",
            "proj-remove",
            "project-copy-forget-agents-skills-stale",
        ] {
            window.click(id, cx);
            window.render_frame(cx);
            assert!(window.try_find("projects-dialog-layer").is_none());
        }
    })
    .unwrap();
    page.update(cx, |p, cx| {
        p.state_mut().dirty = false;
        cx.notify();
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("proj-change-path", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("projects-pick-folder").bounds().origin.y,
            window.find("project-change-path-input").bounds().origin.y
        );
        window.click("dialog-confirm-cancel", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn large_project_rail_scrolls_and_resets_on_filter_without_changing_selection(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let projects: Vec<_> = (0..1000)
        .map(|i| {
            project(
                &format!("project-{i:03}-{}", "客户端".repeat(12)),
                &format!("/work/{i:03}/{}", "deep/".repeat(32)),
            )
        })
        .collect();
    let last = projects[999].clone();
    let first = projects[0].clone();
    let state = ProjectsState {
        projects,
        ready: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(764.), px(545.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("project-card-0").visible());
        assert!(w.try_find("project-card-999").is_none());
        w.scroll(
            "projects-rail-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-90000.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("project-card-999").visible());
        assert!(w.try_find("project-card-1").is_none());
        w.click("project-card-999", cx);
    })
    .unwrap();
    view.update(cx, |p, cx| {
        assert_eq!(p.state().selected.as_ref(), Some(&last));
        p.state_mut().search_query = "PROJECT-0".into();
        cx.notify();
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("projects-count").label(), Some("100"));
        assert_eq!(w.find("proj-name-0").label(), Some(first.name.as_str()));
        assert_eq!(w.find("proj-path-0").label(), Some(first.path.as_str()));
        assert_eq!(
            w.find("projects-detail-name").label(),
            Some(last.name.as_str())
        );
        assert_eq!(
            w.find("projects-detail-path").label(),
            Some(last.path.as_str())
        );
        let actions = w.find("projects-detail-actions").bounds();
        assert!(w.find("projects-detail-path").bounds().right() <= actions.left());
        assert!(
            w.find("proj-change-path").visible()
                && w.find("proj-remove").bounds().right() <= px(764.)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn narrow_detail_keeps_agent_label_path_and_switch_separate(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = ProjectsState {
        selected: Some(project("web", "/w/web")),
        profiles: vec![AgentProfileRecord {
            id: "claude".into(),
            display_name: "Claude Code".into(),
            icon: None,
            project_skills_rel: ".claude/skills".into(),
            has_project_skills: true,
            enabled: true,
        }],
        agent_skills: BTreeMap::from([("claude".into(), vec!["one".into(), "two".into()])]),
        deploy_modes: BTreeMap::from([(".claude/skills".into(), DeployMode::Copy)]),
        ready: true,
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(756.), px(584.))), |_, cx| {
        cx.new(|_| ProjectsPage::new(state))
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let name = w.find("project-agent-name-claude");
        let path = w.find("project-agent-path-claude");
        let mode = w.find("mode-toggle-claude").bounds();
        let toggle = w.find("switch-claude").bounds();
        assert_eq!(name.label(), Some("Claude Code"));
        assert_eq!(path.label(), Some(".claude/skills"));
        assert!(name.bounds().right() < path.bounds().left());
        assert!(path.bounds().right() < mode.left());
        assert!(mode.right() < toggle.left() && toggle.right() <= px(756.));
    })
    .unwrap();
}
