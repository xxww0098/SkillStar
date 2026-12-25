//! 量出来的东西：项目卡、骨架行、弹窗卡片、待批准的计划卡、窄窗口里的详情和长列表。
//! 迁自原 Kit 的集成测试 `projects_page.rs` 里量几何的那几条。页面不装桥
//! （状态由测试直接写）：没有桥，点卡片只是选中，不去读。

use nsh_core::prelude::*;
use nsh_engine::{Points, Size};
use nsh_testing::Headless;

use super::{bare, seed};
use crate::{
    pages::projects::model::{
        AgentProfileRecord, DeployMode, PendingPlanOperation, PendingProjectSkillPlan, PlanAction,
        ProjectEntry,
    },
    test_support::geom::{label, near, rect, settled_rect, visible},
};
use std::collections::BTreeMap;

fn entry(name: &str, path: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.into(),
        path: path.into(),
        created_at: String::new(),
    }
}

/// 等一个视图上的字变成 `wanted`（最多五秒）。
fn wait_for_label(app: &mut Headless, selector: &str, wanted: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let shown = label(app, selector);
        if shown == wanted {
            return Ok(());
        }
        if std::time::Instant::now() > deadline {
            return Err(format!("{selector} never came to read {wanted:?}; it reads {shown:?}"));
        }
        app.wait(std::time::Duration::from_millis(16))?;
    }
}

/// 窗口改成 `width` × `height`。
fn resize(app: &mut Headless, width: f32, height: f32) -> Result<(), String> {
    app.set_viewport(Size::new(Points(width), Points(height)))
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

/// 卡片 38 高、隔 4；名字在路径左边、同一行，长名字长路径都收在卡片里。选中之后详情里
/// 部署图例 72 高、隔 16 是 66 高的规则卡，保存按钮在。
#[test]
fn cards_are_38_high_4_apart_and_the_detail_stacks_its_two_legend_cards() -> Result<(), String> {
    let (steps, mut app) = bare();
    seed(&steps, &mut app, |page| {
        page.state.projects = vec![
            entry(&"a".repeat(70), &"/w/alpha".repeat(15)),
            entry("beta", "/w/beta"),
        ];
        page.state.ready = true;
    });
    app.wait_for("id:project-card-1")?;
    let card = rect(&app, "id:project-card-0");
    let name = rect(&app, "id:proj-name-0");
    let path = rect(&app, "id:proj-path-0");
    assert!(near(card.h, 38.0), "card {card:?}");
    let second = rect(&app, "id:project-card-1");
    assert!(near(second.y - card.bottom(), 4.0), "card {card:?} second {second:?}");
    assert!(
        name.right() <= path.x && path.right() <= card.right(),
        "name {name:?} path {path:?} card {card:?}"
    );
    assert!(path.w > 60.0, "path {path:?}");
    assert!(
        (name.y - path.y).abs() <= 2.0,
        "name {name:?} path {path:?}"
    );

    app.press("id:project-card-1")?;
    app.wait_for("id:projects-detail-scroll")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state().selected.as_ref().map(|entry| entry.name.as_str()),
            Some("beta")
        );
    });
    let legend = rect(&app, "id:projects-deploy-mode-card");
    let rules = rect(&app, "id:projects-rules-card");
    assert!(near(legend.h, 72.0), "legend {legend:?}");
    assert!(near(rules.y - legend.bottom(), 16.0), "legend {legend:?} rules {rules:?}");
    assert!(near(rules.h, 66.0), "rules {rules:?}");
    app.wait_for("id:proj-save-sync")?;
    assert!(near(rect(&app, "id:project-card-1").h, 38.0));
    Ok(())
}

/// 待批准的计划卡：「批准」28 高，离卡片上沿和右沿各 15，整块在项目根路径那一行上面。
#[test]
fn the_pending_plan_card_keeps_approve_in_its_header() -> Result<(), String> {
    let (steps, mut app) = bare();
    seed(&steps, &mut app, |page| {
        page.state.projects = vec![entry("alpha", "/w/alpha")];
        page.state.selected = Some(entry("alpha", "/w/alpha"));
        page.state.pending_plan = Some(pending_plan());
        page.state.ready = true;
    });
    app.wait_for("id:project-plan-op-demo")?;
    let card = rect(&app, "id:project-pending-plan");
    let approve = rect(&app, "id:project-plan-approve");
    assert!(near(approve.h, 28.0), "approve {approve:?}");
    assert!(near(approve.y - card.y, 15.0), "approve {approve:?} card {card:?}");
    assert!(near(card.right() - approve.right(), 15.0), "approve {approve:?} card {card:?}");
    let root = rect(&app, "id:project-plan-root");
    assert!(approve.bottom() < root.y, "approve {approve:?} root {root:?}");
    Ok(())
}

/// 注册弹窗：卡片 420 宽，「取消」「确定」一样大、离卡片左右两边一样远；空路径按「确定」
/// 报错留在弹窗里，「取消」收掉。
#[test]
fn the_register_dialog_is_420_wide_with_paired_buttons() -> Result<(), String> {
    let (steps, mut app) = bare();
    seed(&steps, &mut app, |page| page.state.ready = true);
    app.press("id:projects-register-btn")?;
    app.wait_for("id:projects-path-input")?;
    let card = settled_rect(&mut app, "id:dialog-confirm-card");
    let cancel = rect(&app, "id:dialog-confirm-cancel");
    let ok = rect(&app, "id:dialog-confirm-ok");
    assert!(near(card.w, 420.0), "card {card:?}");
    assert!(near(cancel.w, 88.0) && near(cancel.h, 28.0), "cancel {cancel:?}");
    assert!(near(ok.w, 88.0) && near(ok.h, 28.0), "ok {ok:?}");
    assert!(
        near(cancel.x - card.x, card.right() - ok.right()),
        "card {card:?} cancel {cancel:?} ok {ok:?}"
    );

    app.press("id:dialog-confirm-ok")?;
    app.wait_for("id:projects-register-error")?;
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", std::time::Duration::from_secs(5))?;
    steps.step(&mut app, |page, _cx| assert!(page.path_dialog.is_none()));
    Ok(())
}

/// 注册表还没读回来：骨架六行，每行 58 高，行里一条名字一条路径。
#[test]
fn the_skeleton_has_six_rows_58_high() -> Result<(), String> {
    let (_steps, mut app) = bare();
    app.wait_for("id:projects-rail-skeleton")?;
    app.wait_for("id:proj-skel-5-path")?;
    assert_eq!(app.screen().count("id:proj-skel-6").unwrap_or(0), 0);
    assert!(near(rect(&app, "id:proj-skel-0").h, 58.0));
    Ok(())
}

/// 窄窗口里的 agent 行：名字、路径、部署方式、开关从左到右各占各的，开关收在窗口里。
#[test]
fn a_narrow_detail_keeps_the_agent_label_path_and_switch_apart() -> Result<(), String> {
    let (steps, mut app) = bare();
    seed(&steps, &mut app, |page| {
        page.state.selected = Some(entry("web", "/w/web"));
        page.state.profiles = vec![AgentProfileRecord {
            id: "claude".into(),
            display_name: "Claude Code".into(),
            icon: None,
            project_skills_rel: ".claude/skills".into(),
            has_project_skills: true,
            enabled: true,
        }];
        page.state.agent_skills =
            BTreeMap::from([("claude".to_string(), vec!["one".to_string(), "two".to_string()])]);
        page.state.deploy_modes =
            BTreeMap::from([(".claude/skills".to_string(), DeployMode::Copy)]);
        page.state.ready = true;
    });
    resize(&mut app, 756.0, 584.0)?;
    app.wait_for("id:switch-claude")?;
    assert_eq!(label(&app, "id:project-agent-name-claude"), "Claude Code");
    assert_eq!(label(&app, "id:project-agent-path-claude"), ".claude/skills");
    let name = rect(&app, "id:project-agent-name-claude");
    let path = rect(&app, "id:project-agent-path-claude");
    let mode = rect(&app, "id:mode-toggle-claude");
    let toggle = rect(&app, "id:switch-claude");
    assert!(name.right() < path.x, "name {name:?} path {path:?}");
    assert!(path.right() < mode.x, "path {path:?} mode {mode:?}");
    assert!(mode.right() < toggle.x, "mode {mode:?} toggle {toggle:?}");
    assert!(toggle.right() <= 756.0, "toggle {toggle:?}");
    Ok(())
}

/// 一千个项目的列表：滚到底最后一张在、第二张不在；检索词把列表筛回顶上，计数跟着变，
/// 选中的项目不换，详情头的路径不给右侧的按钮让位出窗口。
#[test]
fn a_long_rail_scrolls_and_filtering_brings_it_back_to_the_top() -> Result<(), String> {
    let (steps, mut app) = bare();
    let projects: Vec<ProjectEntry> = (0..1000)
        .map(|index| {
            entry(
                &format!("project-{index:03}-{}", "客户端".repeat(12)),
                &format!("/work/{index:03}/{}", "deep/".repeat(32)),
            )
        })
        .collect();
    let last = projects[999].clone();
    let first = projects[0].clone();
    seed(&steps, &mut app, move |page| {
        page.state.projects = projects;
        page.state.ready = true;
    });
    resize(&mut app, 764.0, 545.0)?;
    app.wait_for("id:project-card-0")?;
    assert!(visible(&app, "id:project-card-0") && !visible(&app, "id:project-card-999"));

    // 滚轮一路滚到底：最后一张进来，最前面的那些滚出去了。
    app.wheel("id:projects-rail-scroll", point(Points(0.0), Points(90_000.0)))?;
    app.wait_for("id:project-card-999")?;
    assert!(visible(&app, "id:project-card-999"));
    assert!(!visible(&app, "id:project-card-1"), "the list scrolled past its second card");
    app.press("id:project-card-999")?;
    let chosen = last.clone();
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(page.state().selected.as_ref(), Some(&chosen));
    });

    // 在检索框里打字（大小写不论）：列表跟着筛、回到顶上，选中的项目不换。列表是虚拟的，
    // 回到顶上以后最前面那几行要再搭一轮才在：等它。
    app.type_text("id:projects-search-editor", "PROJECT-0")?;
    wait_for_label(&mut app, "id:projects-count", "100")?;
    app.wait_for("id:project-card-0")?;
    assert!(visible(&app, "id:project-card-0") && visible(&app, "id:project-card-1"));
    assert!(!visible(&app, "id:project-card-30"), "the filtered list is back at its top");
    assert_eq!(label(&app, "id:proj-name-0"), first.name);
    assert_eq!(label(&app, "id:proj-path-0"), first.path);
    assert_eq!(label(&app, "id:projects-detail-name"), last.name);
    assert_eq!(label(&app, "id:projects-detail-path"), last.path);
    let path = rect(&app, "id:projects-detail-path");
    let actions = rect(&app, "id:projects-detail-actions");
    assert!(path.right() <= actions.x, "path {path:?} actions {actions:?}");
    app.wait_for("id:proj-change-path")?;
    assert!(rect(&app, "id:proj-remove").right() <= 764.0);
    Ok(())
}


/// 整页跳（2026-12-23 前台看出来：第一次滚动就是整页跳时列表列空过一帧）。这里钉引擎这一侧：
/// 跳 60 格的量（1554 pt，正好 37 张），落下的那一帧起行就在。真机上空的那一帧不在这条路上——
/// macOS 是平台先滚、行等偏移上报后一轮才绑，单次滚动超过一屏的预挂范围（视口外加一屏）才看得见，
/// Kit 的 `uniform_list` 每帧按偏移现画没有这一下（手册 §7）。
#[test]
fn a_full_page_jump_as_the_first_scroll_shows_rows_the_frame_it_lands() -> Result<(), String> {
    let (steps, mut app) = bare();
    let projects: Vec<ProjectEntry> = (0..60)
        .map(|index| entry(&format!("project-{index:03}"), &format!("/work/{index:03}")))
        .collect();
    seed(&steps, &mut app, move |page| {
        page.state.projects = projects;
        page.state.ready = true;
    });
    resize(&mut app, 764.0, 545.0)?;
    app.wait_for("id:project-card-0")?;
    let rows_in_view = |app: &Headless| -> Vec<usize> {
        (0..60)
            .filter(|index| visible(app, &format!("id:proj-name-{index}")))
            .collect()
    };
    assert_eq!(rows_in_view(&app), (0..=10).collect::<Vec<_>>());
    app.wheel("id:projects-rail-scroll", point(Points(0.0), Points(37.0 * 42.0)))?;
    for frame in 0..3 {
        app.next_frame(std::time::Duration::from_millis(200))?;
        assert_eq!(
            rows_in_view(&app),
            (37..=47).collect::<Vec<_>>(),
            "frame {frame}: the rows the jump lands on"
        );
    }
    Ok(())
}
