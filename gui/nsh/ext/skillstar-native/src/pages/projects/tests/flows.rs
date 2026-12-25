//! 页面流程：保存、点选、激活时后台任务的来回，和页面里留下的编辑。
//!
//! 三条都对着同一件事：域里的读写在后台线程上跑，回来的时候只认自己那一代的结果，用户在
//! 这中间做的改动不能被冲掉。

use std::sync::{Arc, Mutex};

use super::{install, open};
use crate::{
    pages::projects::{
        bridge::ProjectsBridge,
        fake_bridge::{FakeBridge, Gate, ReadHook},
        model::{PendingProjectSkillPlan, ProjectEntry},
    },
    test_support::Steps,
};

fn heard(calls: &Arc<Mutex<Vec<String>>>, name: &str) -> bool {
    calls.lock().unwrap().iter().any(|heard| heard == name)
}

/// 保存一完就放开保存锁：副本检查还在后台跑的时候，用户接着改的分配留得住。
#[test]
fn save_unlocks_before_copy_probe_and_keeps_later_edits() {
    for failed in [false, true] {
        let steps = Arc::new(Steps::new("step"));
        let mut app = open(&steps);
        let (probe, release) = Gate::new();
        let on_copy: ReadHook = Arc::new(move |_| probe.wait());
        let mut bridge = FakeBridge {
            save_error: failed.then(|| "save failed".to_owned()),
            on_copy: Some(on_copy),
            ..Default::default()
        };
        steps.step(&mut app, move |page, cx| {
            let entry = bridge.register("/alpha").unwrap();
            bridge.registry.projects.push(entry.clone());
            install(page, bridge);
            page.state_mut().selected = Some(entry);
            page.state_mut().toggle_agent("codex");
            page.state_mut().add_skill_to_agent("codex", "original");
            page.save_project(cx);
            assert!(page.state().busy);
        });
        steps.until(&mut app, "the save lock is released while the copy probe runs", |page| {
            (page.state().copy_loading && !page.state().busy).then_some(())
        });
        steps.step(&mut app, move |page, _cx| {
            assert_eq!(page.state().dirty, failed);
            assert_eq!(page.state().status_is_error, failed);
            assert!(page.state().status_message.is_some());
            page.state_mut().add_skill_to_agent("codex", "later");
        });
        release.send(()).unwrap();
        steps.until(&mut app, "the copy probe finished", |page| {
            (!page.state().copy_loading).then_some(())
        });
        steps.step(&mut app, |page, _cx| {
            let state = page.state();
            assert!(state.dirty);
            assert_eq!(state.assigned_skills("codex"), ["original", "later"]);
            assert_eq!(state.detected_rules, ["AGENTS.md"]);
        });
    }
}

/// 连着点两个项目只认最后一个：前一个的技能表、后一个的计划晚回来都不改页面；读取不占
/// 保存锁，挂着的时候照常能改分配。
#[test]
fn latest_selection_wins_while_first_list_and_second_plan_are_pending() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);

    let calls = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = calls.clone();
    let (list, release_list) = Gate::new();
    let (plan, release_plan) = Gate::new();
    let on_read: ReadHook = Arc::new(move |name| {
        log.lock().unwrap().push(name.to_owned());
        match name {
            "alpha" => list.wait(),
            "/beta" => plan.wait(),
            _ => return,
        }
        log.lock().unwrap().push(format!("finished {name}"));
    });
    let mut bridge = FakeBridge {
        on_read: Some(on_read),
        ..Default::default()
    };
    let quiet = calls.clone();
    steps.step(&mut app, move |page, cx| {
        let beta = ProjectEntry {
            name: "beta".into(),
            path: "/beta".into(),
            created_at: String::new(),
        };
        bridge.registry.projects = vec![bridge.register("/alpha").unwrap(), beta];
        install(page, bridge);
        page.set_page_active(false, cx);
        assert!(quiet.lock().unwrap().is_empty());
        page.set_page_active(true, cx);
        page.set_page_active(false, cx);
        page.set_page_active(true, cx);
    });
    let asked = calls.clone();
    steps.until(&mut app, "the first project's skills are asked for", move |_| {
        heard(&asked, "alpha").then_some(())
    });
    let beta = steps.step(&mut app, |page, cx| {
        assert!(page.state().ready && !page.state().busy);
        page.set_page_active(false, cx);
        page.set_page_active(true, cx);
        let beta = page.state().projects[1].clone();
        page.choose_project(&beta, cx);
        beta
    });
    let answered = calls.clone();
    steps.until(
        &mut app,
        "the second project is selected and its copies checked",
        move |page| {
            (heard(&answered, "/beta") && page.state().detected_rules == ["AGENTS.md"]).then_some(())
        },
    );
    steps.step(&mut app, {
        let beta = beta.clone();
        move |page, _cx| {
            assert_eq!(page.state().selected.as_ref(), Some(&beta));
            assert!(!page.state().busy && !page.state().copy_loading);
            page.state_mut().toggle_agent("codex");
            page.state_mut().add_skill_to_agent("codex", "draft");
        }
    });
    release_list.send(()).unwrap();
    let first_back = calls.clone();
    steps.until(&mut app, "the first project's skills came back", move |_| {
        heard(&first_back, "finished alpha").then_some(())
    });
    release_plan.send(()).unwrap();
    let plan_back = calls.clone();
    steps.until(&mut app, "the second project's plan came back", move |_| {
        heard(&plan_back, "finished /beta").then_some(())
    });
    let calls = calls.clone();
    steps.step(&mut app, move |page, _cx| {
        let state = page.state();
        assert_eq!(state.selected.as_ref(), Some(&beta));
        assert_eq!(state.assigned_skills("codex"), ["draft"]);
        assert!(state.dirty);
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "registry",
                "alpha",
                "beta",
                "/beta",
                "finished alpha",
                "finished /beta"
            ]
        );
    });
}

/// 离开又回到页面：计划重新读，期间做的分配留着；后台批准计划的来回也不冲掉批准期间
/// 的新改动，批两次只算一次。
#[test]
fn activation_refreshes_plans_and_preserves_edits_across_background_approval() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let mut bridge = FakeBridge::default();
    let first = bridge.register("/alpha").unwrap();
    bridge.registry.projects.push(first.clone());
    let plan = bridge.plan.clone();
    let approvals = bridge.approvals.clone();
    steps.step(&mut app, move |page, cx| {
        let registry = bridge.registry.clone();
        install(page, bridge);
        page.state_mut().apply_registry_snapshot(registry);
        page.set_page_active(true, cx);
    });
    steps.until(&mut app, "the first project is selected and its copies checked", |page| {
        (page.state().selected.is_some() && !page.state().copy_loading).then_some(())
    });
    steps.step(&mut app, move |page, cx| {
        assert_eq!(page.state().selected.as_ref(), Some(&first));
        assert!(page.state().pending_plan.is_none());
        page.state_mut().toggle_agent("codex");
        page.state_mut().add_skill_to_agent("codex", "draft");
        page.set_page_active(false, cx);
        *plan.lock().unwrap() = Some(PendingProjectSkillPlan {
            plan_id: "plan".into(),
            plan_hash: "hash".into(),
            canonical_root: first.path.clone(),
            is_registered: true,
            owner: "user".into(),
            affected_agents: vec![],
            operations: vec![],
            expires_at: String::new(),
            approved: false,
            approval_source: None,
        });
        page.state_mut().detected_rules.clear();
        page.set_page_active(true, cx);
    });
    steps.until(&mut app, "the plan is read on coming back", |page| {
        (page.state().pending_plan.is_some() && !page.state().copy_loading).then_some(())
    });
    steps.step(&mut app, |page, cx| {
        assert_eq!(page.state().detected_rules, ["AGENTS.md"]);
        assert_eq!(page.state().assigned_skills("codex"), ["draft"]);
        page.approve_plan(cx);
        page.approve_plan(cx);
        assert!(page.state().plan_approving);
        page.state_mut().add_skill_to_agent("codex", "second");
    });
    steps.until(&mut app, "the approval came back", |page| {
        (!page.state().plan_approving
            && page
                .state()
                .pending_plan
                .as_ref()
                .is_some_and(|plan| plan.owner == "refreshed"))
            .then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state().pending_plan.as_ref().is_some_and(|plan| plan.approved));
        assert_eq!(page.state().assigned_skills("codex"), ["draft", "second"]);
        assert!(page.state().dirty);
        assert_eq!(*approvals.lock().unwrap(), 1);
    });
}
