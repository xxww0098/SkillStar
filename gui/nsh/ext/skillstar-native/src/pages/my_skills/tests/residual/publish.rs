//! 发布链：预检填表提交到 done、预检失败与非法仓库名挡提交、提交失败保留表单等
//! 显式重试（Kit 的 `my_skills_publish_*` 用例）。

use std::sync::Arc;

use crate::{
    pages::my_skills::{
        filters::{SkillRecord, SkillType},
        
        state::MySkillsState,
    },
    test_support::Steps,
};

use super::super::{open_with_state, open_with_state_in};
use super::fixtures::*;

/// 抽屉的「发布」走完整链：预检填表、提交到 done、重开再提交带新的可见性
/// （Kit 的 `my_skills_publish_flow_wiring`）。
#[test]
fn publish_flow_wiring() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let state = MySkillsState {
        loading: false,
        selected_skill: Some("alpha".into()),
        skills: vec![SkillRecord {
            name: "alpha".into(),
            skill_type: SkillType::Local,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut app = open_with_state(&steps, state);
    let slots = Slots::default();
    install_residual(&steps, &mut app, slots.clone());
    app.wait_for("id:drawer-publish-btn")?;
    app.press("id:drawer-publish-btn")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.publish_open,
            page.publish_phase.clone(),
            page.publish_private,
            page.publish_ready_user.clone(),
            page.publish_repo_input.clone(),
            page.publish_desc.clone(),
        )
    });
    assert!(state.0);
    assert_eq!(state.1, "ready");
    assert!(state.2);
    assert_eq!(state.3, "alice");
    assert_eq!(state.4, "alpha-repo");
    assert_eq!(state.5, "desc");
    assert_eq!(lines(&slots.log), ["preflight:alpha".to_string()]);
    app.press("id:publish-submit")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.publish_phase.clone(),
            page.publish_source_folder.clone(),
            page.publish_done_url.clone(),
        )
    });
    assert_eq!(state.0, "done");
    assert_eq!(state.1, "skills/alpha");
    assert_eq!(state.2, "https://github.com/alice/alpha-repo");
    assert_eq!(
        lines(&slots.log).last(),
        Some(&"publish:alpha:alpha-repo:true:desc".to_string())
    );
    // 关掉收尾，重开：私有开关保持上一次的值，翻一下再提交。
    app.press("id:publish-done-close")?;
    app.press("id:drawer-publish-btn")?;
    app.press("id:publish-private-switch")?;
    let private = steps.step(&mut app, |page, _cx| page.publish_private);
    assert!(!private, "the switch flips off for the second publish");
    app.press("id:publish-submit")?;
    assert_eq!(
        lines(&slots.log).last(),
        Some(&"publish:alpha:alpha-repo:false:desc".to_string())
    );
    Ok(())
}

/// 预检失败落 error 相；仓库名非法时提交被挡在 ready 相并描红
/// （Kit 的 `my_skills_publish_invalid_repo_and_error_paths`）。
#[test]
fn publish_invalid_repo_and_error_paths() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_with_state(&steps, MySkillsState::default());
    let slots = Slots::default();
    set_slot(&slots.preflight, Err("boom".into()));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.publish_open = true;
        page.publish_phase = "checking".into();
        page.publish_skill_name = "alpha".into();
        cx.notify();
    });
    steps.step(&mut app, |page, cx| page.run_publish_preflight(cx));
    let state = steps.step(&mut app, |page, _cx| {
        (page.publish_phase.clone(), page.publish_error.clone())
    });
    assert_eq!(state.0, "error");
    assert!(state.1.contains("boom"), "{state:?}");

    steps.step(&mut app, |page, cx| {
        page.publish_phase = "ready".into();
        page.publish_repo_input = ".bad".into();
        cx.notify();
    });
    app.press("id:publish-submit")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.publish_phase.clone(),
            page.publish_repo_error.is_empty(),
        )
    });
    assert_eq!(state.0, "ready", "an invalid repo blocks the submit");
    assert!(!state.1, "the repo error is filled");
    app.wait_for("id:publish-repo-error")?;
    Ok(())
}

/// 提交失败保留已改的表单，「重试」回到 ready 相等用户再按
/// （Kit 的 `retry_failed_push_restores_edits_and_waits_for_explicit_submission`）。
#[test]
fn retry_failed_push_restores_edits_and_waits_for_submission() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let viewport = nsh_engine::Size::new(nsh_engine::Points(960.), nsh_engine::Points(600.));
    let mut app = open_with_state_in(&steps, MySkillsState::default(), viewport);
    let slots = Slots::default();
    set_slot(&slots.publish, Err("offline".into()));
    install_residual(&steps, &mut app, slots.clone());
    steps.step(&mut app, |page, cx| {
        page.run_open_publish("alpha", cx);
        page.publish_repo_input = "repo with spaces".into();
        page.publish_desc = "  updated description  ".into();
        page.publish_private = false;
        cx.notify();
    });
    app.wait_for("id:publish-repo-error")?;
    app.press("id:publish-submit")?;
    assert_eq!(lines(&slots.log), ["preflight:alpha".to_string()]);
    steps.step(&mut app, |page, cx| {
        page.publish_repo_input = "edited".into();
        cx.notify();
    });
    let screen = app.screen();
    assert_eq!(screen.count("id:publish-repo-error"), Ok(0));
    app.press("id:publish-submit")?;
    app.wait_for("id:publish-error-msg")?;
    app.press("id:publish-retry")?;
    app.wait_for("id:publish-phase-ready")?;
    let state = steps.step(&mut app, |page, _cx| {
        (
            page.publish_repo_input.clone(),
            page.publish_desc.clone(),
            page.publish_private,
        )
    });
    assert_eq!(state.0, "edited");
    assert_eq!(state.1, "  updated description  ");
    assert!(!state.2);
    assert_eq!(
        lines(&slots.log),
        [
            "preflight:alpha".to_string(),
            "publish:alpha:edited:false:updated description".to_string(),
        ]
    );
    Ok(())
}
