//! 三种弹窗里的交互：新建卡组（报错行、表情格、长候选表的筛选 / 全选 / 摘掉成员、保存
//! 失败保留输入）、导入（检测到的分享码 / 仓库来源、放后台的角卡、坏分享码不出进程）、
//! 分享（分享码里不含的本机成员）。迁自原 Kit 的集成测试 `skill_cards_create_group.rs`、
//! `skill_cards_deck_import.rs`、`skill_cards_share_sheet.rs` 搬来。

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::Ordering,
    },
    time::Duration,
};

use nsh_engine::{Points, Size};
use nsh_testing::Headless;

use super::{
    GONE, StepsRef, activate, count, gate_first, opened, page_with, reinstall,
};
use crate::{
    events::{ImportSourceRequest, subscribe_request_import_source, unsubscribe_request_import_source},
    pages::skill_cards::{
        SkillCardsPage,
        create_group_logic::{EMOJI_OPTIONS, PICKER_VIEW_H},
        create_group_state::CreateGroupState,
        deck_import_state::{DeckImportPhase, ImportDone, SkippedEntry},
        fake_bridge::{FakeBridge, Gate, deck, skill_row},
    },
    test_support::{
        geom::{near, rect, takes_presses, visible},
    },
};

fn editor(page: &SkillCardsPage) -> &CreateGroupState {
    page.create_group
        .as_ref()
        .expect("the editor is open")
}

/// 打开页面并点开新建卡组，等候选表读回来。
fn open_editor(
    steps: &StepsRef,
    app: &mut Headless,
    rows: usize,
) -> Result<(), String> {
    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    steps.until(app, "the editor has its candidates", move |page| {
        (editor(page).all.len() == rows).then_some(())
    });
    Ok(())
}

/// 报错行在卡上；表情格跟着图标按钮开合，选一枚就收、图标换上。
#[test]
fn the_editor_shows_the_error_row_and_the_emoji_grid_opens_from_the_icon() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    open_editor(&steps, &mut app, 2)?;
    steps.step(&mut app, |page, cx| {
        page.create_group
            .as_mut()
            .expect("the editor is open")
            .commit_failed("boom");
        cx.notify();
    });
    app.wait_for("id:pack-error")?;
    assert!(app.screen().shows("boom"));
    assert_eq!(count(&app, "id:pack-icons"), 0, "the emoji grid starts closed");

    app.press("id:pack-icon")?;
    app.wait_for("id:pack-icons")?;
    app.wait_for("id:pack-emoji-0")?;
    app.press("id:pack-emoji-1")?;
    app.wait_for_gone("id:pack-icons", GONE)?;
    steps.step(&mut app, |page, _cx| {
        let state = editor(page);
        assert_eq!(state.icon, EMOJI_OPTIONS[1], "picking an emoji sets the icon");
        assert!(!state.emoji_open, "and closes the grid");
    });
    Ok(())
}

/// 候选表放不下时视口固定 160 高、只搭得下的行；筛选只留匹配的行，全选只选筛出来的；
/// pill 点一下摘掉成员；重名的卡组名出报错行、「创建」是死的。
#[test]
fn a_long_picker_filters_selects_the_matches_and_drops_pills() -> Result<(), String> {
    let bridge = FakeBridge {
        rows: (0..120)
            .map(|at| skill_row(&format!("tool-{at:03}")))
            .collect(),
        existing_names: vec!["Tools".to_string()],
        ..Default::default()
    };
    let (steps, mut app, _bridge) = page_with(bridge);
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    activate(&steps, &mut app)?;
    steps.step(&mut app, |page, cx| page.open_with_members(&["gone".to_string()], cx));
    app.wait_for("id:pack-dialog")?;
    steps.until(&mut app, "the editor has its candidates", |page| {
        (editor(page).all.len() == 120).then_some(())
    });
    app.type_text("id:pack-name-editor", "Tools")?;
    app.wait_for("id:pack-duplicate")?;
    app.wait_for("id:pack-pill-gone")?;
    let viewport = rect(&app, "id:pack-picker-viewport");
    assert!(near(viewport.h, PICKER_VIEW_H), "{viewport:?}");
    assert_eq!(
        count(&app, "id:pack-row-tool-119"),
        0,
        "rows past the viewport are not built"
    );
    assert!(visible(&app, "id:pack-create"), "create stays on screen");
    assert!(visible(&app, "id:pack-cancel"));
    assert!(near(
        rect(&app, "id:pack-create").y,
        rect(&app, "id:pack-cancel").y
    ));

    app.press("id:pack-row-tool-001")?;
    app.wait_for("id:pack-pill-tool-001")?;
    app.type_text("id:pack-filter-editor", "tool-119")?;
    steps.until(&mut app, "the filter lands", |page| {
        (editor(page).filter == "tool-119").then_some(())
    });
    app.wait_for("id:pack-row-tool-119")?;
    assert_eq!(count(&app, "id:pack-row-tool-001"), 0, "other rows are filtered out");
    app.press("id:pack-select-all")?;
    steps.until(&mut app, "every match is marked", |page| {
        editor(page).members.iter().any(|member| member == "tool-119").then_some(())
    });
    app.press("id:pack-pill-gone")?;
    steps.until(&mut app, "the pill is dropped", |page| {
        (!editor(page).members.iter().any(|member| member == "gone")).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        let state = editor(page);
        assert_eq!(state.members, ["tool-001".to_string(), "tool-119".to_string()]);
        assert!(state.duplicate(), "the name is taken");
        assert!(!state.create_enabled());
    });
    Ok(())
}

/// 候选表滚到底：落在屏上的是最后几行自己（格子的内容只建一次，回收去显示别的行时
/// 下标要在 `dynamic` 里读），按一下选中的也是那一行；勾完滚动位置还在。
#[test]
fn a_scrolled_picker_shows_the_row_it_lands_on() -> Result<(), String> {
    let bridge = FakeBridge {
        rows: (0..120)
            .map(|at| skill_row(&format!("tool-{at:03}")))
            .collect(),
        ..Default::default()
    };
    let (steps, mut app, _bridge) = page_with(bridge);
    activate(&steps, &mut app)?;
    open_editor(&steps, &mut app, 120)?;

    app.wheel(
        "id:pack-picker",
        nsh_engine::geometry::point(Points(0.0), Points(40000.0)),
    )?;
    app.wait_for("id:pack-row-tool-119")?;
    assert!(visible(&app, "id:pack-row-tool-119"), "the last row is on screen");
    // 滚出窗口的行不在屏上（多出来的那个格子是空格子：藏着、不接点击）。
    assert!(
        !visible(&app, "id:pack-row-tool-000"),
        "no cell still shows a row that scrolled out of the window"
    );
    let viewport = rect(&app, "id:pack-picker-viewport");
    let last = rect(&app, "id:pack-row-tool-119");
    assert!(
        last.bottom() <= viewport.bottom() + 0.6,
        "the last row sits inside the viewport: {last:?} {viewport:?}"
    );
    app.press("id:pack-row-tool-119")?;
    app.wait_for("id:pack-pill-tool-119")?;
    // 勾第一个成员时「已选成员」条冒出来：候选表不能被它顶得重建、滚回顶上。
    assert!(
        visible(&app, "id:pack-row-tool-119"),
        "the picker keeps its scroll when the pills strip appears"
    );
    steps.step(&mut app, |page, _cx| {
        assert_eq!(editor(page).members, ["tool-119".to_string()]);
    });
    Ok(())
}

/// 保存失败：提交在飞的时候「创建」不接点击，「取消」点了也不收弹窗（门在
/// `close_create_group`）；回包出错后输入都还在、报错行在卡上，弹窗不收；再保存成功才收。
#[test]
fn a_failed_save_keeps_the_draft() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let commits = bridge.commits.clone();
    *bridge.commit_error.lock().expect("the fake errors lock") = Some("write refused".into());
    let (gate, release) = Gate::new();
    let (on_write, commit_asked) = gate_first("commit", gate);
    let mut handle = bridge.clone();
    handle.on_write = Some(on_write);
    steps.step(&mut app, |page, _cx| reinstall(page, handle));
    open_editor(&steps, &mut app, 2)?;
    app.type_text("id:pack-name-editor", "  Draft  ")?;
    app.press("id:pack-row-demo")?;

    app.press("id:pack-create")?;
    let asked = commit_asked.clone();
    steps.until(&mut app, "the commit is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });
    steps.until(&mut app, "the save is in flight", |page| editor(page).busy.then_some(()));
    app.wait(Duration::from_millis(50))?;
    assert!(
        !takes_presses(&app, "id:pack-create"),
        "create takes no presses while the save is in flight"
    );
    app.press("id:pack-cancel")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.create_group.is_some(), "cancel does nothing while busy");
    });
    release.send(()).expect("the commit gate was still waiting");
    steps.until(&mut app, "the save settles", |page| {
        (!editor(page).busy && editor(page).error.is_some()).then_some(())
    });
    app.wait_for("id:pack-error")?;
    assert!(app.screen().shows("commit failed"), "the bridge's reason is on the card");
    assert!(takes_presses(&app, "id:pack-create"), "create hears presses again");
    steps.step(&mut app, move |page, _cx| {
        let state = editor(page);
        assert_eq!(state.name, "  Draft  ", "the name is typed back exactly");
        assert_eq!(state.members, ["demo".to_string()]);
        assert!(state.error.is_some());
        assert_eq!(
            commits.lock().expect("the fake commits lock").len(),
            1,
            "one commit per press"
        );
    });

    *bridge.commit_error.lock().expect("the fake errors lock") = None;
    app.press("id:pack-create")?;
    app.wait_for_gone("id:pack-dialog", GONE)?;
    Ok(())
}

/// 装得慢的导入可以放后台：弹窗收起，角落的角卡点回来还在装；装完进完成相位。
#[test]
fn a_slow_import_parks_to_a_corner_card_and_comes_back() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let (gate, release) = Gate::new();
    let (on_write, install_asked) = gate_first("install", gate);
    let mut handle = bridge.clone();
    handle.on_write = Some(on_write);
    steps.step(&mut app, |page, _cx| reinstall(page, handle));

    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    app.type_text("id:deck-import-editor", "nsh://share/alpha")?;
    app.press("id:deck-import-submit")?;
    let asked = install_asked.clone();
    steps.until(&mut app, "the install is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });
    app.wait_for("id:deck-import-progress")?;
    assert_eq!(count(&app, "id:deck-import-background"), 0, "not slow yet");
    // 装了十秒才提示「放后台」（`run_import` 里的定时器）：这里直接把慢标上。
    steps.step(&mut app, |page, cx| {
        if let Some(state) = page.imports.visible.as_mut() {
            state.slow = true;
        }
        cx.notify();
    });
    app.wait_for("id:deck-import-background")?;

    app.press("id:deck-import-background")?;
    app.wait_for_gone("id:deck-import-card", GONE)?;
    app.wait_for("id:deck-import-job")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.has_parked_imports());
        assert_eq!(page.import_jobs().len(), 1);
    });
    // 点角卡回到前台：还在装。
    app.press("id:deck-import-job")?;
    app.wait_for("id:deck-import-progress")?;
    release.send(()).expect("the install gate was still waiting");
    app.wait_for("id:deck-import-completed")?;
    app.wait_for_gone("id:deck-import-job", GONE)?;
    Ok(())
}

/// 装完的完成相位分列「已有 / 新装 / 跳过 / 重名」；「完成」收弹窗。
#[test]
fn the_completed_phase_lists_what_happened() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    steps.step(&mut app, |page, cx| {
        if let Some(state) = page.imports.visible.as_mut() {
            state.begin("running");
            state.finish(ImportDone {
                installed: vec!["a".into()],
                existing: vec!["b".into()],
                skipped: vec![SkippedEntry {
                    name: "c".into(),
                    reason: "missing".into(),
                }],
                name_taken: true,
                ..Default::default()
            });
        }
        cx.notify();
    });
    app.wait_for("id:deck-import-completed")?;
    for id in [
        "id:deck-installed",
        "id:deck-existing",
        "id:deck-skipped",
        "id:deck-name-taken",
        "id:deck-import-done",
    ] {
        assert!(visible(&app, id), "{id} is on screen");
    }
    app.press("id:deck-import-done")?;
    app.wait_for_gone("id:deck-import-card", GONE)?;
    Ok(())
}

/// 像分享码但解析不了的不出进程：卡上先说「检测到分享码」，提交后错误留在卡上，重试回
/// 输入相位、值保留。仓库来源（`owner/repo`、`npx skills add …`、仓库网址）交给技能页：
/// 跨页请求带着原输入和自动扫描，弹窗收起。
#[test]
fn bad_share_codes_stay_and_repo_sources_hand_off() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    let requests = Arc::new(Mutex::new(Vec::<ImportSourceRequest>::new()));
    // 总线是线程局部的：订阅要在页面的线程上做。
    let subscription = steps.step(&mut app, {
        let requests = requests.clone();
        move |_page, _cx| {
            subscribe_request_import_source(Rc::new(move |request: &ImportSourceRequest| {
                requests
                    .lock()
                    .expect("the requests lock")
                    .push(request.clone());
            }))
        }
    });

    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    const BAD: &str = "agd-abcdefghijklmnopqrstuvwxyz123456789";
    app.type_text("id:deck-import-editor", BAD)?;
    app.wait_for("id:deck-import-detected")?;
    app.press("id:deck-import-submit")?;
    app.wait_for("id:deck-import-error")?;
    assert!(
        app.screen().shows(&format!("not a share code: {BAD}")),
        "the parser's reason is on the card"
    );
    app.press("id:deck-import-retry")?;
    steps.step(&mut app, |page, _cx| {
        let state = page.imports.visible.as_ref().expect("the dialog stays open");
        assert_eq!(state.phase, DeckImportPhase::Input);
        assert_eq!(state.value, BAD, "retrying keeps what was typed");
    });

    for input in [
        "demo/tools",
        "npx skills add demo/tools --skill beta",
        "https://github.com/demo/tools",
    ] {
        steps.step(&mut app, move |page, cx| {
            page.open_import();
            if let Some(state) = page.imports.visible.as_mut() {
                state.value = input.into();
            }
            cx.notify();
        });
        app.wait_for("id:deck-import-card")?;
        app.wait_for("id:deck-import-repo-detected")?;
        app.press("id:deck-import-submit")?;
        app.wait_for_gone("id:deck-import-card", GONE)?;
    }
    steps.step(&mut app, move |_page, _cx| {
        unsubscribe_request_import_source(subscription);
        let requests = requests.lock().expect("the requests lock");
        let inputs: Vec<&str> = requests.iter().map(|request| request.input.as_str()).collect();
        assert_eq!(
            inputs,
            [
                "demo/tools",
                "npx skills add demo/tools --skill beta",
                "https://github.com/demo/tools",
            ]
        );
        assert!(requests.iter().all(|request| request.auto_scan));
    });
    Ok(())
}

/// 「检测到分享码」横幅在打满 31 个字时出现，它不能把输入框重建掉：nsh 的无键元素按
/// 「下一个同类旧元素」对位，横幅要是作为兄弟插在输入行前面，输入行会被顶到别的节点上
/// ——真机上焦点和光标跟着旧节点一起没了；无头夹具里，排在那一帧后面的变更事件都投给
/// 已销毁的旧节点，尾部字符丢掉（CI 的 linux/amd64 整套并行时丢过 2–5 个）。横幅前后、
/// 横幅在的时候接着打，输入框都是同一个节点，字都落进去。
#[test]
fn the_detection_banner_does_not_rebuild_the_editor() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    let before = app.screen().id("id:deck-import-editor")?;
    // 30 个字符还差一个才算分享码：横幅没出来。
    app.type_text("id:deck-import-editor", "agd-abcdefghijklmnopqrstuvwxyz")?;
    assert!(!app.screen().matches("id:deck-import-detected")?);
    assert_eq!(app.screen().id("id:deck-import-editor")?, before);
    app.type_text("id:deck-import-editor", "1")?;
    app.wait_for("id:deck-import-detected")?;
    assert_eq!(
        app.screen().id("id:deck-import-editor")?,
        before,
        "the banner does not rebuild the editor"
    );
    app.type_text("id:deck-import-editor", "23456789")?;
    assert_eq!(
        app.screen().id("id:deck-import-editor")?,
        before,
        "typing on under the banner keeps the editor too"
    );
    steps.step(&mut app, |page, _cx| {
        let value = page
            .imports
            .visible
            .as_ref()
            .map(|state| state.value.clone());
        assert_eq!(value.as_deref(), Some("agd-abcdefghijklmnopqrstuvwxyz123456789"));
    });
    Ok(())
}

/// 分享码只含可追溯的远程成员：卡上写出不含几个本机成员。
#[test]
fn the_share_sheet_says_how_many_local_members_the_code_leaves_out() -> Result<(), String> {
    let mut bridge = FakeBridge::with_decks(vec![deck("alpha", "Alpha", &["demo"], &[])]);
    bridge.share_local = 1;
    let (steps, mut app, _bridge) = page_with(bridge);
    activate(&steps, &mut app)?;
    app.press("id:deck-share-alpha")?;
    app.wait_for("id:share-card")?;
    app.wait_for("id:share-code-excluded")?;
    assert!(visible(&app, "id:share-code"));
    assert!(visible(&app, "id:share-export"));
    assert!(visible(&app, "id:share-close"));
    Ok(())
}
