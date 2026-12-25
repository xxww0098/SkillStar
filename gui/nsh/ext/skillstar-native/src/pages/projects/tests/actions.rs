//! 详情里的按钮和它们打给桥的调用：移除 / 更改路径 / 忘掉副本三个弹窗开了怎么收、确认了
//! 打桥；有没保存的改动时这些按钮不接点击。从 Kit 的集成测试
//! 原 Kit `projects_page.rs` 里走桥的那几条搬来。页面不激活（不去读注册表），
//! 状态由测试直接写。

use std::{sync::Arc, time::Duration};

use nsh_engine::{Points, Size};
use nsh_testing::Headless;

use super::{ProjectsPage, bridged, count_calls, heard, seed};
use crate::{
    pages::projects::{
        fake_bridge::FakeBridge,
        model::{CopyRecord, CopyStateTag, ProjectEntry},
    },
    test_support::{
        Steps,
        geom::{rect, takes_presses},
    },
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

fn copy(skill: &str, state: CopyStateTag) -> CopyRecord {
    CopyRecord {
        project_name: "alpha".into(),
        relative_path: ".agents/skills".into(),
        skill_name: skill.into(),
        state,
        detail: None,
    }
}

/// 选了 alpha 的页面，装上 `bridge`；`dirty` 是有没有没保存的改动。
fn alpha(bridge: FakeBridge, copies: Vec<CopyRecord>, dirty: bool) -> (Arc<Steps<ProjectsPage>>, Headless) {
    let (steps, mut app) = bridged(bridge);
    seed(&steps, &mut app, move |page| {
        page.state.projects = vec![entry("alpha", "/w/alpha")];
        page.state.selected = Some(entry("alpha", "/w/alpha"));
        page.state.copy_records = copies;
        page.state.dirty = dirty;
        page.state.ready = true;
    });
    (steps, app)
}

fn count(app: &Headless, selector: &str) -> usize {
    app.screen()
        .count(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
}

fn shown(app: &Headless, selector: &str) -> bool {
    app.screen()
        .layout(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
        .is_some_and(|layout| !layout.hidden)
}

/// 详情头的「移除项目」「更改路径」各开各的弹窗，「取消」都收得掉，项目不动。
#[test]
fn the_detail_buttons_open_the_remove_and_change_path_dialogs() -> Result<(), String> {
    let (steps, mut app) = alpha(FakeBridge::default(), vec![], false);
    app.wait_for("id:proj-change-path")?;
    app.wait_for("id:proj-remove")?;

    app.press("id:proj-remove")?;
    app.wait_for("id:dialog-confirm-title")?;
    app.wait_for("id:dialog-confirm-body")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.remove_dialog.as_ref().map(|dialog| dialog.name.as_str()),
            Some("alpha")
        );
    });
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.step(&mut app, |page, _cx| assert!(page.remove_dialog.is_none()));

    app.press("id:proj-change-path")?;
    app.wait_for("id:project-change-path-input")?;
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.path_dialog.is_none());
        assert_eq!(page.state().projects.len(), 1);
    });
    Ok(())
}

/// 「移除项目」确认了才打桥；回来列表空了、选中项清掉、不忙。
#[test]
fn removing_through_the_dialog_clears_the_list_and_the_selection() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let calls = bridge.calls.clone();
    let (steps, mut app) = alpha(bridge, vec![], false);
    app.press("id:proj-remove")?;
    app.wait_for("id:dialog-confirm-ok")?;
    app.press("id:dialog-confirm-ok")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.until(&mut app, "the bridge was asked to remove the project", {
        let calls = calls.clone();
        move |_| heard(&calls, "remove:alpha").then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(page.remove_dialog.is_none());
        assert!(page.state().projects.is_empty());
        assert!(page.state().selected.is_none());
        assert!(!page.state().busy);
    });
    app.wait_for_gone("id:projects-detail-name", GONE)?;
    Ok(())
}

/// 「更改路径」的弹窗预填现在的路径；改了按「确定」才打桥，弹窗收掉。
#[test]
fn changing_the_path_commits_through_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let calls = bridge.calls.clone();
    let (steps, mut app) = alpha(bridge, vec![], false);
    app.press("id:proj-change-path")?;
    app.wait_for("id:project-change-path-input")?;
    steps.step(&mut app, |page, cx| {
        let dialog = page.path_dialog.as_mut().expect("the change-path dialog is open");
        assert_eq!(dialog.input, "/w/alpha");
        dialog.input = "/w/alpha2".into();
        cx.notify();
    });
    app.press("id:dialog-confirm-ok")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.until(&mut app, "the bridge was asked to move the project", {
        let calls = calls.clone();
        move |_| heard(&calls, "update_path:alpha:/w/alpha2").then_some(())
    });
    steps.until(&mut app, "the page is idle again", |page| {
        (!page.state().busy && !page.state().copy_loading).then_some(())
    });
    steps.step(&mut app, |page, _cx| assert!(page.path_dialog.is_none()));
    Ok(())
}

/// 副本行的「忘记」先问一句；「取消」什么都不做，「确定」才打桥，回来状态条留着。
#[test]
fn forgetting_a_copy_asks_first_and_then_calls_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let calls = bridge.calls.clone();
    let (steps, mut app) = alpha(bridge, vec![copy("demo", CopyStateTag::Stale)], false);
    app.wait_for("id:project-copy-check")?;
    app.wait_for("id:project-copy-retry")?;
    app.wait_for("id:project-copy-row-agents-skills-demo")?;
    app.wait_for("id:project-copy-forget-agents-skills-demo")?;

    app.press("id:project-copy-forget-agents-skills-demo")?;
    app.wait_for("id:dialog-confirm-title")?;
    app.wait_for("id:dialog-confirm-body")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.forget_confirm.as_ref().map(|confirm| confirm.skill_name.as_str()),
            Some("demo")
        );
    });
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.step(&mut app, |page, _cx| assert!(page.forget_confirm.is_none()));
    assert_eq!(count_calls(&calls, "forget_copy:"), 0);

    app.press("id:project-copy-forget-agents-skills-demo")?;
    app.wait_for("id:dialog-confirm-ok")?;
    app.press("id:dialog-confirm-ok")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    steps.until(&mut app, "the bridge was asked to forget the copy", {
        let calls = calls.clone();
        move |_| heard(&calls, "forget_copy:alpha:.agents/skills:demo").then_some(())
    });
    steps.until(&mut app, "the page is idle again", |page| {
        (!page.state().busy && !page.state().copy_loading).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(page.forget_confirm.is_none());
        assert!(page.state().status_message.is_some());
        assert!(!page.state().status_is_error);
    });
    Ok(())
}

/// 有没保存的改动：副本卡提醒先保存，报「项目路径不在」；最新的副本没有「忘记」；这些
/// 按钮都不接点击。保存了以后「更改路径」开得了，「选文件夹」和路径输入框同一行。
#[test]
fn copy_actions_wait_for_unsaved_edits_and_follow_the_records() -> Result<(), String> {
    let (steps, mut app) = alpha(
        FakeBridge::default(),
        vec![
            copy("ok", CopyStateTag::Current),
            copy("stale", CopyStateTag::ProjectMissing),
        ],
        true,
    );
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    app.wait_for("id:project-save-first")?;
    app.wait_for("id:project-path-missing")?;
    assert_eq!(count(&app, "id:project-copy-forget-agents-skills-ok"), 0);
    app.wait_for("id:proj-save-sync")?;
    let scroll = rect(&app, "id:projects-detail-scroll");
    let footer = rect(&app, "id:projects-detail-footer");
    assert!(scroll.bottom() <= footer.y + 0.6, "scroll {scroll:?} footer {footer:?}");

    for id in [
        "id:proj-change-path",
        "id:proj-remove",
        "id:project-copy-forget-agents-skills-stale",
    ] {
        assert!(
            !takes_presses(&app, id),
            "{id} must not take presses while the edits are unsaved"
        );
        assert!(!shown(&app, "id:dialog-confirm-card"), "{id} opened a dialog");
    }

    steps.step(&mut app, |page, cx| {
        page.state.dirty = false;
        cx.notify();
    });
    app.press("id:proj-change-path")?;
    app.wait_for("id:projects-pick-folder")?;
    let pick = rect(&app, "id:projects-pick-folder");
    let input = rect(&app, "id:project-change-path-input");
    assert!(
        (pick.y - input.y).abs() <= 1.0,
        "pick {pick:?} input {input:?}"
    );
    app.press("id:dialog-confirm-cancel")?;
    app.wait_for_gone("id:dialog-confirm-card", GONE)?;
    Ok(())
}
