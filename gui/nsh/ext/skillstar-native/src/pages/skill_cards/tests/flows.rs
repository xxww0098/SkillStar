//! 页面流程：快照的激活门与代际、toggle 的乐观回滚、行操作的排他、导入的相位机，
//! 分享的代际票，和编辑器的代际门。
//!
//! 都对着同一件事：域里的读写在后台线程上跑，回来的时候只认自己那一代的结果，用户在这
//! 中间做的改动不能被冲掉。

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use super::{calls, counting_hook, deck_links, gate_first, install, open};
use crate::{
    pages::skill_cards::{
        deck_import_state::DeckImportPhase,
        fake_bridge::{FakeBridge, Gate, deck, skill_row},
        view::{jobs::RowAction, transfer},
    },
    test_support::Steps,
};

/// 技能库变了（别的页面装了 / 卸了技能，`SkillsChanged`）：卡组页重读快照——卡上的
/// 「装在哪」跟着变（Kit 的壳在壳事件里调 `reload_snapshot`，nsh 归页面自己订阅）。
#[test]
fn a_skills_change_rereads_the_snapshot() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let mut fake = bridge();
    fake.on_read = Some(counting_hook(&log));
    steps.step(&mut app, move |page, _cx| install(page, fake));
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    let first_log = log.clone();
    steps.until(&mut app, "the snapshot is read on activation", move |_| {
        (calls(&first_log, "snapshot") >= 1).then_some(())
    });
    let first = calls(&log, "snapshot");
    steps.step(&mut app, |_page, cx| {
        crate::pages::skill_cards::host::subscribe_shell_events(cx)
    });
    // 订阅方当场进页面：发布排到这一步的更新轮之后。
    steps.step(&mut app, |_page, cx| {
        let cx = cx.clone();
        cx.spawn_with(move |_| async move {
            crate::events::publish_shell_event(crate::events::ShellEvent::SkillsChanged);
        });
    });
    let again = log.clone();
    steps.until(&mut app, "the snapshot was reread", move |_| {
        (calls(&again, "snapshot") > first).then_some(())
    });
}

/// 两张卡组：alpha 链着 codex，beta 没链。
fn bridge() -> FakeBridge {
    FakeBridge::with_decks(vec![
        deck("alpha", "Alpha", &["demo"], &["codex"]),
        deck("beta", "Beta", &["extra"], &[]),
    ])
}

/// 激活门 + 合并失效 + 只认最新代：挂起的读期间攒下的失效只补一次读；先回来的旧快照
/// 因为代已经换掉而被丢弃，页面只落到最后一次读的结果上。
#[test]
fn coalesced_reloads_read_twice_and_only_the_latest_snapshot_lands() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (gate, release) = Gate::new();
    let (on_read, snapshot_asked) = gate_first("snapshot", gate);
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let counter = counting_hook(&log);
    let mut bridge = bridge();
    bridge.on_read = Some(Arc::new(move |name| {
        on_read(name);
        counter(name);
    }));
    let handle = bridge.clone();
    steps.step(&mut app, move |page, _cx| install(page, bridge));

    // 页面没激活时不读；连着的激活只发一笔读。
    steps.step(&mut app, |page, cx| {
        page.set_active(false, cx);
        page.set_active(true, cx);
        page.set_active(true, cx);
    });
    let asked = snapshot_asked.clone();
    steps.until(&mut app, "the snapshot is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });

    // 读飞着的时候改共享快照，再攒两笔失效：都只记 dirty。
    steps.step(&mut app, {
        let handle = handle.clone();
        move |page, cx| {
            if let Some(deck) = handle
                .snapshot
                .lock()
                .expect("the fake snapshot locks")
                .decks
                .first_mut()
            {
                deck.name = "Alpha v2".into();
            }
            page.reload_snapshot(cx);
            page.reload_snapshot(cx);
        }
    });
    release
        .send(())
        .expect("the gate was still waiting for the first release");
    steps.until(&mut app, "the reload settles on the latest snapshot", |page| {
        page
            .state()
            .decks
            .first()
            .is_some_and(|deck| deck.name == "Alpha v2")
            .then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(
            calls(&log, "snapshot"),
            2,
            "two invalidations coalesce into one refetch"
        );
        assert_eq!(page.state().decks.len(), 2);
    });
}

/// 乐观 toggle：桥失败时回滚，成功时留下并补读；toggle 挂着的时代不补读。
#[test]
fn a_failed_toggle_rolls_back_and_a_successful_one_refetches_after() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (gate, release) = Gate::new();
    let (on_write, _toggle_asked) = gate_first("toggle", gate);
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let counter = counting_hook(&log);
    let mut bridge = bridge();
    *bridge.toggle_error.lock().expect("the fake errors lock") = Some("link failed".into());
    let counter2 = counter.clone();
    bridge.on_write = Some(Arc::new(move |name| {
        on_write(name);
        counter(name);
    }));
    bridge.on_read = Some(counter2);
    let mut handle = bridge.clone();
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });

    // 失败的 toggle：乐观置过去（alpha 本来链着 codex，先翻成没链），回包报错再滚回来。
    steps.step(&mut app, |page, cx| {
        page.toggle_deck_agent("alpha", "codex", cx);
    });
    steps.until(&mut app, "the optimistic toggle is pending", |page| {
        page
            .state()
            .link_pending
            .contains("alpha:codex")
            .then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(
            deck_links(page, "alpha").is_empty(),
            "the toggle flips optimistically"
        );
    });
    release
        .send(())
        .expect("the toggle gate was still waiting");
    steps.until(&mut app, "the failed toggle rolled back", |page| {
        (!page.state().link_pending.contains("alpha:codex")).then_some(())
    });
    let log_a = log.clone();
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(
            deck_links(page, "alpha"),
            ["codex".to_string()],
            "the failure rolls the toggle back"
        );
        assert_eq!(
            calls(&log_a, "snapshot"),
            2,
            "the failed toggle refetches once it settles (links_changed)"
        );
    });

    // 成功的 toggle：挂着的时代补读不发生（避免读到中间态），收尾一次补读。
    // 第二次 toggle 也用闸门卡住：假桥完成得太快，探针一步永远追不上在飞的相位。
    let (second_gate, release_second_toggle) = Gate::new();
    let (gate_write, _second_asked) = gate_first("toggle", second_gate);
    *handle.toggle_error.lock().expect("the fake errors lock") = None;
    handle.on_write = Some(gate_write);
    steps.step(&mut app, {
        let handle = handle.clone();
        move |page, cx| {
            super::reinstall(page, handle);
            page.toggle_deck_agent("beta", "codex", cx);
            page.reload_snapshot(cx);
        }
    });
    steps.until(&mut app, "the successful toggle is pending", |page| {
        page
            .state()
            .link_pending
            .contains("beta:codex")
            .then_some(())
    });
    let log_b = log.clone();
    steps.step(&mut app, move |_page, _cx| {
        assert_eq!(
            calls(&log_b, "snapshot"),
            2,
            "no refetch while the toggle is in flight"
        );
    });
    release_second_toggle
        .send(())
        .expect("the second toggle gate was still waiting");
    steps.until(&mut app, "the successful toggle settles and refetches", |page| {
        (!page.state().link_pending.contains("beta:codex")).then_some(())
    });
    let log_c = log.clone();
    steps.until(&mut app, "the post-toggle refetch lands", move |_page| {
        (calls(&log_c, "snapshot") >= 3).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(deck_links(page, "beta"), ["codex".to_string()]);
    });
}

/// 行操作门上排他：一行忙的时候别的行不动；删除选中的卡组会把抽屉收掉并补读快照。
#[test]
fn row_jobs_are_exclusive_and_a_delete_clears_the_selection() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (gate, release) = Gate::new();
    let (on_write, _delete_asked) = gate_first("delete", gate);
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let counter = counting_hook(&log);
    let mut bridge = bridge();
    let counter2 = counter.clone();
    bridge.on_write = Some(Arc::new(move |name| {
        on_write(name);
        counter(name);
    }));
    bridge.on_read = Some(counter2);
    let (deletes, duplicates) = (bridge.deletes.clone(), bridge.duplicates.clone());
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    steps.step(&mut app, |page, cx| {
        page.set_active(true, cx);
        page.state_mut().selected_deck_id = Some("alpha".into());
    });
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });

    steps.step(&mut app, |page, cx| {
        page.run_row("alpha", RowAction::Delete, cx);
    });
    steps.until(&mut app, "the delete is in flight", |page| {
        page
            .state()
            .row_busy
            .as_deref()
            .is_some_and(|busy| busy == "alpha")
            .then_some(())
    });
    // 有行在忙的时候别的行操作不收。
    steps.step(&mut app, |page, cx| {
        page.run_row("alpha", RowAction::Duplicate, cx);
        page.run_row("beta", RowAction::LinkAll, cx);
    });
    release
        .send(())
        .expect("the delete gate was still waiting");
    steps.until(&mut app, "the delete settled", |page| {
        page.state().row_busy.is_none().then_some(())
    });
    steps.until(&mut app, "the post-delete refetch landed", |page| {
        page.state().selected_deck_id.is_none().then_some(())
    });
    let deletes = deletes.clone();
    steps.step(&mut app, move |_page, _cx| {
        assert_eq!(
            deletes
                .lock()
                .expect("the fake deletes lock")
                .as_slice(),
            &["alpha".to_string()][..],
            "the queued jobs were refused while the row was busy"
        );
        assert!(
            calls(&log, "snapshot") >= 2,
            "the delete refetches the snapshot"
        );
    });

    // 闲下来之后复制照常，完成后也补读。
    steps.step(&mut app, |page, cx| {
        page.run_row("beta", RowAction::Duplicate, cx);
    });
    steps.until(&mut app, "the duplicate settled and refetched", |page| {
        page.state().row_busy.is_none().then_some(())
    });
    steps.step(&mut app, move |_page, _cx| {
        assert_eq!(
            duplicates.lock().expect("the fake duplicates lock").as_slice(),
            &["beta".to_string()][..]
        );
    });
}

/// 导入的相位机：关掉安装中的弹窗把它停到后台，成功不抢回弹窗；装坏的一笔把错误留在
/// 弹窗里，重试回输入相位。
#[test]
fn an_import_parks_on_dismiss_and_a_failure_stays_in_the_dialog() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (gate, release) = Gate::new();
    let (on_write, install_asked) = gate_first("install", gate);
    let mut bridge = bridge();
    bridge.on_write = Some(on_write);
    let handle = bridge.clone();
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });

    steps.step(&mut app, |page, _cx| {
        page.open_import();
        assert!(transfer::import_visible(page));
        if let Some(state) = page.imports.visible.as_mut() {
            state.value = "nsh://share/alpha".into();
        }
    });
    steps.step(&mut app, |page, cx| page.submit_import(cx));
    let asked = install_asked.clone();
    steps.until(&mut app, "the install is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });
    steps.until(&mut app, "the dialog is installing", |page| {
        (page
            .imports
            .visible
            .as_ref()
            .is_some_and(|state| state.phase == DeckImportPhase::Installing))
        .then_some(())
    });
    // 关掉：作业停到后台（角卡），弹窗收起。
    steps.step(&mut app, |page, cx| {
        page.dismiss_dialog(cx);
        assert!(page.has_parked_imports());
        assert!(!transfer::import_visible(page));
        assert_eq!(page.import_jobs().len(), 1);
    });
    // 再开一笔新的，放行旧作业：成功不抢回弹窗，新的一笔还在输入相位。
    steps.step(&mut app, |page, _cx| {
        page.open_import();
        assert!(transfer::import_visible(page));
    });
    release
        .send(())
        .expect("the install gate was still waiting");
    steps.until(&mut app, "the parked import completed", |page| {
        page.import_jobs().is_empty().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        let state = page
            .imports
            .visible
            .as_ref()
            .expect("a fresh dialog stays open");
        assert_eq!(state.phase, DeckImportPhase::Input);
        assert!(
            state.value.is_empty(),
            "the fresh dialog does not inherit the old input"
        );
    });

    // 装坏的一笔：错误留在弹窗里，重试回输入相位、值保留。
    steps.step(&mut app, {
        let handle = handle.clone();
        move |page, _cx| {
            *handle.import_error.lock().expect("the fake errors lock") =
                Some("install failed".into());
            if let Some(state) = page.imports.visible.as_mut() {
                state.value = "nsh://share/beta".into();
            }
        }
    });
    steps.step(&mut app, |page, cx| page.submit_import(cx));
    steps.until(&mut app, "the failed import lands in the dialog", |page| {
        (page
            .imports
            .visible
            .as_ref()
            .is_some_and(|state| state.phase == DeckImportPhase::Failed))
        .then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        let state = page
            .imports
            .visible
            .as_ref()
            .expect("the failed dialog stays open");
        assert_eq!(state.error, "install failed");
        page.retry_import();
        let state = page
            .imports
            .visible
            .as_ref()
            .expect("retrying keeps the dialog open");
        assert_eq!(state.phase, DeckImportPhase::Input);
        assert_eq!(state.value, "nsh://share/beta");
    });
}

/// 分享码的代际票：先开的 alpha、后开的 beta，beta 的码先回来就先落上；alpha 的
/// 回包因为票过期被丢弃。
#[test]
fn the_share_sheet_only_accepts_the_latest_ticket() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (first_gate, release_first) = Gate::new();
    let (second_gate, release_second) = Gate::new();
    let share_calls = Arc::new(AtomicUsize::new(0));
    let hook_calls = share_calls.clone();
    let mut bridge = bridge();
    let hook = Arc::new(move |name: &str| {
        if name != "share" {
            return;
        }
        match hook_calls.fetch_add(1, Ordering::SeqCst) {
            0 => first_gate.wait(),
            _ => second_gate.wait(),
        }
    });
    bridge.on_read = Some(hook);
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });

    steps.step(&mut app, |page, cx| {
        page.open_share_for_deck("alpha", cx);
    });
    let asked = share_calls.clone();
    steps.until(&mut app, "the first share code is asked for", move |_| {
        (asked.load(Ordering::SeqCst) >= 1).then_some(())
    });
    steps.step(&mut app, |page, cx| {
        page.open_share_for_deck("beta", cx);
    });
    let asked = share_calls.clone();
    steps.until(&mut app, "the second share code is asked for", move |_| {
        (asked.load(Ordering::SeqCst) >= 2).then_some(())
    });
    // beta 的先回来：落上。
    release_second
        .send(())
        .expect("the second share gate was waiting");
    steps.until(&mut app, "the beta code landed", |page| {
        (page
            .share_state()
            .code_text()
            .is_some_and(|code| code.ends_with("#Beta")))
        .then_some(())
    });
    // alpha 的后回来：票过期，丢掉。
    release_first
        .send(())
        .expect("the first share gate was waiting");
    steps.step(&mut app, |page, _cx| {
        let code = page
            .share_state()
            .code_text()
            .expect("the beta code stays");
        assert!(code.ends_with("#Beta"), "the stale alpha code never lands");
        assert_eq!(
            page.share_state().open.as_ref().map(|deck| deck.name.as_str()),
            Some("Beta")
        );
    });
}

/// 编辑器的代际门：关掉弹窗使在飞的候选表失效；再开的一笔拿到自己的候选，提交只认
/// 能创建的那一笔。
#[test]
fn closing_the_editor_discards_its_pending_candidates_and_the_next_one_commits() {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    let (gate, release) = Gate::new();
    let (on_read, create_asked) = gate_first("create-read", gate);
    let mut bridge = bridge();
    bridge.rows = vec![skill_row("demo"), skill_row("extra")];
    bridge.on_read = Some(on_read);
    let commits = bridge.commits.clone();
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });

    steps.step(&mut app, |page, cx| {
        page.open_with_members(&["demo".to_string()], cx);
        assert!(page.create_group.is_some());
    });
    let asked = create_asked.clone();
    steps.until(&mut app, "the candidate list is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });
    // 关掉：代际换掉，在飞的候选回来也不落。
    steps.step(&mut app, |page, cx| {
        page.dismiss_dialog(cx);
        assert!(page.create_group.is_none());
    });
    release
        .send(())
        .expect("the create gate was still waiting");
    steps.step(&mut app, |page, _cx| {
        assert!(page.create_group.is_none());
    });

    // 再开：这一笔拿到自己的候选表，成员从 initialMembers 来。
    steps.step(&mut app, |page, cx| {
        page.open_with_members(&["demo".to_string()], cx);
    });
    steps.until(&mut app, "the fresh editor has its candidates", |page| {
        page
            .create_group
            .as_ref()
            .is_some_and(|state| state.all.len() == 2)
            .then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        let state = page.create_group.as_ref().expect("the editor is open");
        assert_eq!(state.members, ["demo".to_string()]);
        assert!(!state.create_enabled(), "a fresh draft has no name yet");
    });

    // 提交：载荷带着 trim 过的名字和成员，成功后弹窗收掉并补读快照。
    steps.step(&mut app, |page, cx| {
        if let Some(state) = page.create_group.as_mut() {
            state.name = "  Gamma  ".into();
        }
        page.submit_create_group(cx);
    });
    steps.until(&mut app, "the commit lands and the dialog closes", |page| {
        page.create_group.is_none().then_some(())
    });
    steps.step(&mut app, move |_page, _cx| {
        let commits = commits.lock().expect("the fake commits lock");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].name, "Gamma");
        assert_eq!(commits[0].members, ["demo".to_string()]);
    });
}
