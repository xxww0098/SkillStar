//! 页面和桥的接线：点卡片、按「保存并同步」「检查副本」「重试副本」「批准」这些按钮，
//! 桥收到对应的调用、回来的结果落在页面上。从 Kit 的集成测试
//! 原 Kit `projects_wiring.rs` 搬来：那边直接点窗口，这边走无头驱动。

use std::collections::BTreeMap;

use super::{bridged, count_calls, heard};
use crate::pages::projects::{
    bridge::SkillsListSnapshot,
    fake_bridge::FakeBridge,
    model::{
        CopyRecord, CopyStateTag, DeployMode, PendingPlanOperation, PendingProjectSkillPlan,
        PlanAction, PlanApprovalSource, ProjectEntry,
    },
};

fn entry(name: &str, path: &str) -> ProjectEntry {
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

fn stale_copy() -> CopyRecord {
    CopyRecord {
        project_name: "alpha".into(),
        relative_path: ".agents/skills".into(),
        skill_name: "demo".into(),
        state: CopyStateTag::Stale,
        detail: None,
    }
}

/// 技能库变了（别的页面装了 / 卸了技能，`SkillsChanged`）：候选技能跟着重读（Kit 的壳
/// 在壳事件里调 `refresh_candidates`，nsh 归页面自己订阅）。
#[test]
fn a_skills_change_rereads_the_candidate_skills() {
    let bridge = FakeBridge {
        registry: crate::pages::projects::model::RegistrySnapshot {
            projects: vec![entry("alpha", "/w/alpha"), entry("beta", "/w/beta")],
            ..Default::default()
        },
        ..Default::default()
    };
    let calls = bridge.calls.clone();
    let (steps, mut app) = bridged(bridge);
    steps.step(&mut app, |page, cx| page.set_page_active(true, cx));
    // 激活：读注册表 → 选中第一项 → 读它的技能表。到这里注册表已经读完，不会再自己读。
    let asked = calls.clone();
    steps.until(&mut app, "the first project's skills are asked for", move |_| {
        heard(&asked, "skills_list:alpha").then_some(())
    });
    let first = count_calls(&calls, "registry");
    assert!(first >= 1, "activation read the registry: {first}");
    steps.step(&mut app, |_page, cx| {
        crate::pages::projects::host::subscribe_shell_events(cx)
    });
    // 订阅方当场进页面：发布排到这一步的更新轮之后。
    steps.step(&mut app, |_page, cx| {
        let cx = cx.clone();
        cx.spawn_with(move |_| async move {
            crate::events::publish_shell_event(crate::events::ShellEvent::SkillsChanged);
        });
    });
    let again = calls.clone();
    steps.until(&mut app, "the candidates were reread", move |_| {
        (count_calls(&again, "registry") > first).then_some(())
    });
}

/// 点一张项目卡：技能表、副本状态、待批准的计划都经桥读回来，落在页面上。
#[test]
fn clicking_a_project_card_loads_skills_copies_and_the_plan_through_the_bridge(
) -> Result<(), String> {
    let mut bridge = FakeBridge {
        registry: crate::pages::projects::model::RegistrySnapshot {
            projects: vec![entry("alpha", "/w/alpha"), entry("beta", "/w/beta")],
            ..Default::default()
        },
        rules: vec!["CLAUDE.md".into()],
        copies: vec![CopyRecord {
            state: CopyStateTag::Current,
            ..stale_copy()
        }],
        ..Default::default()
    };
    // 技能表和副本状态报的是同一组分配：真桥两边读的都是项目里现成的那份。
    bridge.skills = SkillsListSnapshot {
        agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
        deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
    };
    *bridge.plan.lock().unwrap() = Some(pending_plan());
    let calls = bridge.calls.clone();
    let (steps, mut app) = bridged(bridge);
    // `steps.step` 经 `Cx::update` 改状态，不自动重画：改完像页面代码一样 `notify`。
    steps.step(&mut app, |page, cx| {
        let state = page.state_mut();
        state.projects = vec![entry("alpha", "/w/alpha"), entry("beta", "/w/beta")];
        state.ready = true;
        cx.notify();
    });

    app.press("id:project-card-0")?;
    steps.until(
        &mut app,
        "the first project is selected and its skills, copies and plan came back",
        |page| {
            (
                page.state().selected.as_ref().is_some_and(|entry| entry.name == "alpha")
                    && !page.state().copy_loading
                    && page.state().pending_plan.is_some()
            )
                .then_some(())
        },
    );
    steps.step(&mut app, move |page, _cx| {
        for expected in ["skills_list:alpha", "copy_status:alpha", "pending:/w/alpha"] {
            assert!(heard(&calls, expected), "{expected} was not asked for");
        }
        let state = page.state();
        assert_eq!(state.selected.as_ref().unwrap().name, "alpha");
        assert_eq!(state.assigned_skills("codex"), ["demo".to_string()]);
        assert_eq!(state.detected_rules, ["CLAUDE.md".to_string()]);
        assert_eq!(state.pending_plan.as_ref().unwrap().plan_id, "p1");
    });
    Ok(())
}

/// 「保存并同步」打桥并清掉脏标记；「检查副本」再读一次副本状态；「重试副本」打桥。
#[test]
fn save_sync_copy_check_and_retry_buttons_call_the_bridge() -> Result<(), String> {
    let copy = stale_copy();
    let bridge = FakeBridge {
        registry: crate::pages::projects::model::RegistrySnapshot {
            projects: vec![entry("alpha", "/w/alpha")],
            ..Default::default()
        },
        skills: SkillsListSnapshot {
            agents: BTreeMap::from([("codex".to_string(), vec!["demo".to_string()])]),
            deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
        },
        copies: vec![copy.clone()],
        save_count: Some(3),
        retry_records: vec![copy.clone()],
        ..Default::default()
    };
    let calls = bridge.calls.clone();
    let (steps, mut app) = bridged(bridge);
    steps.step(&mut app, move |page, cx| {
        let state = page.state_mut();
        state.projects = vec![entry("alpha", "/w/alpha")];
        state.selected = Some(entry("alpha", "/w/alpha"));
        state
            .agent_skills
            .insert("codex".to_string(), vec!["demo".to_string()]);
        state
            .deploy_modes
            .insert(".agents/skills".to_string(), DeployMode::Copy);
        state.dirty = true;
        state.copy_records = vec![copy];
        state.ready = true;
        cx.notify();
    });

    app.press("id:proj-save-sync")?;
    steps.until(&mut app, "the save came back", |page| {
        (!page.state().busy && !page.state().dirty).then_some(())
    });
    steps.step(&mut app, {
        let calls = calls.clone();
        move |page, _cx| {
            assert!(heard(&calls, "save_and_sync:/w/alpha"));
            let state = page.state();
            assert!(!state.status_is_error);
            assert!(state.status_message.is_some());
        }
    });

    // 保存之后页面自己查过一次副本；再按「检查副本」，桥又被问一次。
    let before = count_calls(&calls, "copy_status:");
    app.press("id:project-copy-check")?;
    steps.until(&mut app, "the copy check asked the bridge again", {
        let calls = calls.clone();
        move |page| {
            (!page.state().copy_loading && count_calls(&calls, "copy_status:") > before)
                .then_some(())
        }
    });

    app.press("id:project-copy-retry")?;
    steps.until(&mut app, "the retry came back", {
        let calls = calls.clone();
        move |page| {
            (!page.state().busy && heard(&calls, "retry_copies:alpha")).then_some(())
        }
    });
    Ok(())
}

/// 待批准的计划上有「批准」：按了打桥，回来计划标成已批准、错误清空、不再显示在批准中。
#[test]
fn the_plan_approve_button_calls_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge {
        registry: crate::pages::projects::model::RegistrySnapshot {
            projects: vec![entry("alpha", "/w/alpha")],
            ..Default::default()
        },
        ..Default::default()
    };
    *bridge.plan.lock().unwrap() = Some(pending_plan());
    let calls = bridge.calls.clone();
    let (steps, mut app) = bridged(bridge);
    steps.step(&mut app, |page, cx| {
        let state = page.state_mut();
        state.projects = vec![entry("alpha", "/w/alpha")];
        state.selected = Some(entry("alpha", "/w/alpha"));
        state.pending_plan = Some(pending_plan());
        state.ready = true;
        cx.notify();
    });

    app.wait_for("id:project-plan-approve")?;
    app.press("id:project-plan-approve")?;
    steps.until(&mut app, "the approval came back", |page| {
        (!page.state().plan_approving && page.state().pending_plan.as_ref().is_some_and(|plan| plan.approved))
            .then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert!(heard(&calls, "approve:p1:h1"));
        let state = page.state();
        let plan = state.pending_plan.as_ref().unwrap();
        assert_eq!(plan.approval_source, Some(PlanApprovalSource::Skillstar));
        assert!(state.plan_error.is_none());
    });
    Ok(())
}
