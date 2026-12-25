//! 画出来的东西：注册表读回来前后的列表和详情、检索、项目弹窗、agent 开关和分配。

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use nsh_testing::Headless;

use super::{bare, install, open, seed};
use crate::{
    pages::projects::{
        ProjectsPage,
        bridge::SkillsListSnapshot,
        fake_bridge::FakeBridge,
        model::{AgentProfileRecord, ProjectEntry, RegistrySnapshot},
    },
    test_support::Steps,
};

/// 等一样东西消失最多给这么久。
const GONE: Duration = Duration::from_secs(5);

fn entry(name: &str, path: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.into(),
        path: path.into(),
        created_at: String::new(),
    }
}

/// 两个项目，一个带项目技能的 agent（codex）：项目里已经放着 demo，库里还有 extra 可分。
fn registry() -> RegistrySnapshot {
    RegistrySnapshot {
        projects: vec![entry("alpha", "/alpha"), entry("beta", "/beta")],
        profiles: vec![AgentProfileRecord {
            id: "codex".into(),
            display_name: "Codex".into(),
            icon: None,
            project_skills_rel: ".codex/skills".into(),
            has_project_skills: true,
            enabled: true,
        }],
        hub_skills: vec!["demo".into(), "extra".into()],
    }
}

/// 打开页面，装上带两个项目的假桥（还没激活：注册表没读）。
fn page() -> (Arc<Steps<ProjectsPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let bridge = FakeBridge {
        registry: registry(),
        skills: SkillsListSnapshot {
            agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
            deploy_modes: BTreeMap::new(),
        },
        ..Default::default()
    };
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    (steps, app)
}

/// 激活页面，等注册表读回来、第一个项目选上、副本检查结束。
fn opened() -> Result<(Arc<Steps<ProjectsPage>>, Headless), String> {
    let (steps, mut app) = page();
    app.wait_for("id:projects-rail-skeleton")?;
    steps.step(&mut app, |page, cx| page.set_page_active(true, cx));
    settled(&steps, &mut app);
    Ok((steps, app))
}

fn settled(steps: &Steps<ProjectsPage>, app: &mut Headless) {
    steps.until(app, "the registry is loaded and the first project selected", |page| {
        (page.state().ready && page.state().selected.is_some() && !page.state().copy_loading)
            .then_some(())
    });
}

fn count(app: &Headless, selector: &str) -> usize {
    app.screen()
        .count(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
}

/// 注册表读回来之前：列表是骨架，右半边是「选一个项目」的提示。
#[test]
fn before_the_registry_loads_the_rail_is_a_skeleton_and_the_detail_a_hint() -> Result<(), String> {
    let (_steps, mut app) = page();
    app.wait_for("id:projects-rail-skeleton")?;
    app.wait_for("id:proj-skel-5")?;
    app.wait_for("id:projects-select-hint")?;
    app.wait_for("id:projects-search-editor")?;
    app.wait_for("id:projects-register-btn")?;
    app.wait_for("id:projects-count")?;
    assert_eq!(count(&app, "id:project-card-0"), 0);
    Ok(())
}

/// 一个项目都没注册：列表里说还没注册过，右半边还是「选一个项目」的提示。
#[test]
fn an_empty_registry_shows_the_empty_rail() -> Result<(), String> {
    let (steps, mut app) = bare();
    seed(&steps, &mut app, |page| page.state.ready = true);
    app.wait_for("id:projects-rail-empty")?;
    app.wait_for("id:projects-select-hint")?;
    assert_eq!(count(&app, "id:project-card-0"), 0);
    assert!(app.screen().layout("id:projects-rail-skeleton")?.is_none());
    Ok(())
}

/// 第一次打开页面才读注册表：读回来列表和详情一起出，第一个项目选上，agent 那一行在。
#[test]
fn opening_the_page_loads_the_registry_and_shows_the_projects() -> Result<(), String> {
    let (steps, mut app) = opened()?;
    app.wait_for("id:project-card-0")?;
    app.wait_for("id:project-card-1")?;
    app.wait_for("id:projects-detail-name")?;
    app.wait_for("id:agent-top-codex")?;
    app.wait_for("id:switch-codex")?;
    app.wait_for("id:projects-agents-card")?;
    app.wait_for("id:projects-deploy-mode-card")?;
    app.wait_for("id:projects-rules-card")?;
    assert!(app.screen().shows("AGENTS.md"), "detected rules are listed");
    assert!(app.screen().layout("id:projects-rail-skeleton")?.is_none());
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state().selected.as_ref().map(|entry| entry.name.as_str()),
            Some("alpha")
        );
        assert_eq!(page.state().assigned_skills("codex"), ["demo"]);
    });

    // 点第二张卡：详情换过去，列表还在。
    app.press("id:project-card-1")?;
    steps.until(&mut app, "the second project is selected", |page| {
        (page
            .state()
            .selected
            .as_ref()
            .is_some_and(|entry| entry.name == "beta")
            && !page.state().copy_loading)
            .then_some(())
    });
    app.wait_for("id:project-card-0")?;
    Ok(())
}

/// 检索词筛掉全部项目时列表说「没有匹配的」；清空按钮把列表找回来。
#[test]
fn the_search_filters_the_rail_and_the_clear_button_brings_it_back() -> Result<(), String> {
    let (_steps, mut app) = opened()?;
    app.wait_for("id:project-card-1")?;
    // 一个字一步：每一步都让整页重画。
    app.type_text("id:projects-search-editor", "z")?;
    app.wait_for("id:projects-rail-empty")?;
    app.wait_for_gone("id:project-card-0", GONE)?;
    assert_eq!(count(&app, "id:project-card-1"), 0);
    app.wait_for("id:projects-search-clear")?;
    app.press("id:projects-search-clear")?;
    app.wait_for("id:project-card-0")?;
    app.wait_for("id:project-card-1")?;
    assert!(app.screen().layout("id:projects-rail-empty")?.is_none());
    Ok(())
}

/// 注册项目：空路径报错留在弹窗里；填了路径才关弹窗，路径落到项目上。
#[test]
fn registering_a_project_needs_a_path_and_then_lands_it() -> Result<(), String> {
    let (steps, mut app) = opened()?;
    app.press("id:projects-register-btn")?;
    app.wait_for("id:dialog-confirm-card")?;
    app.wait_for("id:projects-path-input")?;
    app.wait_for("id:projects-pick-folder")?;
    app.press("id:dialog-confirm-ok")?;
    app.wait_for("id:projects-register-error")?;
    app.type_text("id:project-path-editor", "/gamma")?;
    app.press("id:dialog-confirm-ok")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.until(&mut app, "the new project is activated", |page| {
        (!page.state().busy && !page.state().copy_loading).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        let state = page.state();
        // 假桥把注册下来的项目都叫 alpha：同名的那一个换了路径。
        assert_eq!(state.projects.len(), 2);
        assert_eq!(state.projects[0].path, "/gamma");
    });
    app.wait_for("id:projects-detail-name")?;
    assert!(app.screen().shows("/gamma"));
    Ok(())
}

/// Esc 和「取消」都收得掉弹窗，项目不动。
#[test]
fn escape_and_cancel_close_the_dialog_without_changing_anything() -> Result<(), String> {
    let (steps, mut app) = opened()?;
    app.press("id:proj-remove")?;
    app.wait_for("id:dialog-confirm-card")?;
    app.wait_for("id:dialog-confirm-cancel")?;
    app.wait_for("id:dialog-confirm-body")?;
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;

    app.press("id:projects-register-btn")?;
    app.wait_for("id:dialog-confirm-card")?;
    app.press_keys(&["escape"])?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state().projects.len(), 2);
        assert!(!page.state().busy);
    });
    Ok(())
}

/// 移除项目要确认；确认了才从列表里去掉。
#[test]
fn removing_a_project_asks_first() -> Result<(), String> {
    let (steps, mut app) = opened()?;
    app.press("id:proj-remove")?;
    app.wait_for("id:dialog-confirm-card")?;
    app.wait_for("id:dialog-confirm-ok")?;
    app.press("id:dialog-confirm-ok")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    app.wait_for_gone("id:project-card-1", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state().projects.len(), 1);
    });
    Ok(())
}

/// agent 行上的开关只开关、不折叠这一行；关着的 agent 展开了也没有分配区；开着的时候能从
/// 库里加技能，保存之后「未保存」的徽章收掉。
#[test]
fn the_agent_switch_toggles_without_expanding_and_assignments_save() -> Result<(), String> {
    let (steps, mut app) = opened()?;
    app.wait_for("id:switch-codex")?;
    // 激活的时候第一个启用的 agent 是展开的：分配区在。
    app.wait_for("id:agent-detail-codex")?;

    app.press("id:switch-codex")?;
    steps.step(&mut app, |page, _cx| {
        assert!(!page.state().is_agent_enabled("codex"));
        assert!(page.state().dirty);
        assert!(
            !page.state().is_agent_expanded("codex"),
            "the switch does not expand the row it sits on"
        );
    });
    app.wait_for("id:projects-unsaved-badge")?;
    app.wait_for_gone("id:agent-detail-codex", GONE)?;

    app.press("id:agent-top-codex")?;
    steps.step(&mut app, |page, _cx| assert!(page.state().is_agent_expanded("codex")));
    assert_eq!(count(&app, "id:agent-detail-codex"), 0, "a switched-off agent has no assignments");

    app.press("id:switch-codex")?;
    app.wait_for("id:agent-detail-codex")?;
    // 行里的部署方式按钮在行头里面：按了只切方式，不折叠这一行。
    steps.step(&mut app, |page, _cx| assert!(!page.state().is_copy_mode(".codex/skills")));
    app.press("id:mode-toggle-codex")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state().is_copy_mode(".codex/skills"), "the mode toggle switches the mode");
        assert!(page.state().is_agent_expanded("codex"), "the mode toggle does not fold the row");
    });
    // 关掉的时候原来的分配跟着撤了：库里 demo、extra 都还能加。
    app.wait_for("id:add-chip-codex-demo")?;
    app.wait_for("id:add-chip-codex-extra")?;
    app.press("id:add-chip-codex-extra")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state().assigned_skills("codex"), ["extra"]);
        assert!(page.state().is_agent_expanded("codex"), "adding a skill keeps it expanded");
    });
    app.wait_for("id:rem-btn-codex-extra")?;

    app.press("id:proj-save-sync")?;
    steps.until(&mut app, "the assignment is saved", |page| {
        (!page.state().dirty && !page.state().busy).then_some(())
    });
    app.wait_for_gone("id:projects-unsaved-badge", GONE)?;
    app.wait_for("id:projects-status")?;
    Ok(())
}
