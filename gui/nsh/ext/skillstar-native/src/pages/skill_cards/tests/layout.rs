//! 量出来的东西：骨架屏、详情抽屉、卡片上的 agent 轨道、列表视图，和三种弹窗卡片的大小。
//! 迁自原 Kit 的集成测试 `skill_cards_page.rs`、`skill_cards_create_group.rs`、
//! `skill_cards_deck_import.rs`、`skill_cards_share_sheet.rs` 里量几何的那几条搬来。

use std::sync::{Arc, Mutex};

use nsh_core::prelude::*;
use nsh_engine::{Points, Size};
use nsh_testing::Headless;

use super::{StepsRef, activate, count, gate_first, opened, page_with};
use crate::{
    layout::SKILL_CARD_H,
    pages::skill_cards::{
        fake_bridge::{FakeBridge, Gate, agent, deck, skill_row},
    },
    test_support::{
        Steps,
        geom::{near, rect, settled_rect, visible},
    },
};

/// 一张卡组、`agents` 个 agent 的页面（已激活，卡画出来了）。
fn with_rail(agents: usize) -> Result<(StepsRef, Headless), String> {
    let mut bridge = FakeBridge::with_decks(vec![deck("alpha", "Alpha", &["demo"], &[])]);
    bridge.snapshot = Arc::new(Mutex::new(crate::pages::skill_cards::deck_query::DeckSnapshot {
        decks: vec![deck("alpha", "Alpha", &["demo"], &[])],
        installed_skills: vec!["demo".into()],
        agents: (0..agents)
            .map(|at| agent(&format!("p{at}"), &format!("Agent {at}")))
            .collect(),
    }));
    let (steps, mut app, _bridge) = page_with(bridge);
    activate(&steps, &mut app)?;
    app.wait_for("id:deck-card-alpha")?;
    Ok((steps, app))
}

/// 快照读着没回来的时候，骨架屏六张卡和真卡一个大小；读回来之后至少留一会儿再收。
#[test]
fn the_loading_skeleton_is_six_card_sized_blocks() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let mut app = super::open(&steps);
    let (gate, release) = Gate::new();
    let (on_read, snapshot_asked) = gate_first("snapshot", gate);
    let bridge = FakeBridge {
        on_read: Some(on_read),
        ..Default::default()
    };
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| super::install(page, bridge)
    });
    steps.step(&mut app, |page, cx| page.set_active(true, cx));
    let asked = snapshot_asked.clone();
    steps.until(&mut app, "the snapshot is asked for", move |_| {
        asked.load(std::sync::atomic::Ordering::SeqCst)
            .then_some(())
    });
    // 骨架屏的门按真实时间走（连续激活满 `APPEAR_MS` 才亮）。
    assert_eq!(count(&app, "id:deck-skeleton"), 0, "no skeleton at once");
    std::thread::sleep(std::time::Duration::from_millis(
        crate::delayed_flag::APPEAR_MS + 80,
    ));
    app.wait_for("id:deck-skeleton")?;
    let block = rect(&app, "id:deck-skel-0");
    assert!(near(block.w, crate::layout::SKILL_CARD_W), "{block:?}");
    assert!(near(block.h, SKILL_CARD_H), "{block:?}");
    for id in [
        "id:deck-skel-0-title",
        "id:deck-skel-0-line",
        "id:deck-skel-0-meta",
        "id:deck-skel-5-title",
    ] {
        assert!(visible(&app, id), "{id} is on screen");
    }
    assert_eq!(count(&app, "id:deck-skel-6"), 0, "six blocks, not seven");

    // 读回来：骨架至少留 `HOLD_MS` 再让位给卡片。
    release.send(()).expect("the gate was still waiting");
    steps.until(&mut app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });
    assert!(
        visible(&app, "id:deck-skeleton"),
        "the skeleton holds for a moment after the data lands"
    );
    std::thread::sleep(std::time::Duration::from_millis(
        crate::delayed_flag::HOLD_MS + 80,
    ));
    app.wait_for_gone("id:deck-skeleton", super::GONE)?;
    Ok(())
}

/// 详情抽屉 328 宽，挨着看板；成员行前面是「已装 / 缺」的标记；正文滚不到底下的操作条里。
#[test]
fn the_drawer_is_328_wide_and_marks_installed_and_missing_members() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state_mut().decks[0].skills = vec!["demo".into(), "gone".into()];
        page.state_mut().selected_deck_id = Some("alpha".into());
    });
    app.wait_for("id:deck-detail-drawer")?;
    let drawer = settled_rect(&mut app, "id:deck-detail-drawer");
    assert!(near(drawer.w, 328.0), "{drawer:?}");
    // 抽屉贴着面板右缘：去掉面板 1 pt 的描边和轨道 12 pt 的内边距。
    let pane = rect(&app, "id:decks-content");
    assert!(near(drawer.right(), pane.right() - 13.0), "{drawer:?} {pane:?}");
    for id in [
        "id:deck-member-demo",
        "id:deck-member-checkCircle-demo",
        "id:deck-member-gone",
        "id:deck-member-alertTriangle-gone",
    ] {
        assert!(visible(&app, id), "{id} is on screen");
    }
    let body = rect(&app, "id:deck-detail-scroll");
    let footer = rect(&app, "id:deck-drawer-edit");
    assert!(
        body.bottom() <= footer.y + 0.6,
        "the member list ends above the actions: {body:?} {footer:?}"
    );
    Ok(())
}

/// 一张卡都没有：空态（图标、标题、「创建第一个卡组」），点它开新建卡组。
#[test]
fn an_empty_registry_shows_the_empty_state() -> Result<(), String> {
    let (steps, mut app, _bridge) = page_with(FakeBridge::default());
    activate(&steps, &mut app)?;
    for id in [
        "id:deck-empty",
        "id:deck-empty-icon",
        "id:deck-empty-title",
        "id:deck-empty-desc",
        "id:deck-empty-create",
    ] {
        assert!(visible(&app, id), "{id} is on screen");
    }
    assert_eq!(count(&app, "id:deck-grid"), 0, "no board without decks");
    app.press("id:deck-empty-create")?;
    app.wait_for("id:pack-dialog")?;
    Ok(())
}

/// 卡上的 agent 轨道放不下：两头出箭头，按箭头按步滚，到头夹住；滚出来的槽位点了只翻
/// 链接，不把卡翻开。
#[test]
fn a_full_agent_rail_scrolls_and_a_scrolled_in_slot_toggles_without_opening_the_deck()
-> Result<(), String> {
    let (steps, mut app) = with_rail(10)?;
    app.wait_for("id:deck-rail-alpha-next")?;
    app.wait_for("id:deck-rail-alpha-prev")?;
    let start = rect(&app, "id:deck-rail-alpha-p0").x;
    app.press("id:deck-rail-alpha-next")?;
    app.wait(std::time::Duration::from_millis(400))?;
    app.press("id:deck-rail-alpha-next")?;
    app.wait(std::time::Duration::from_millis(400))?;
    let last = rect(&app, "id:deck-rail-alpha-p9").x;
    // 两个槽位之间 34 pt（28 的槽 + 6 的缝）：到头时 p9 比 p0 靠左 9 × 34 − 102。
    assert!(near(last - start, 204.0), "p0 at {start}, p9 at {last}");

    app.press("id:deck-rail-alpha-p9")?;
    steps.until(&mut app, "the rail toggle settles", |page| {
        page.state().link_pending.is_empty().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            super::deck_links(page, "alpha"),
            ["p9".to_string()],
            "tapping the slot links that agent"
        );
        assert!(
            page.state().selected_deck_id.is_none(),
            "tapping the slot does not open the deck"
        );
    });

    app.press("id:deck-rail-alpha-prev")?;
    app.wait(std::time::Duration::from_millis(400))?;
    let back = rect(&app, "id:deck-rail-alpha-p1").x;
    assert!(near(back, start), "p1 at {back}, p0 started at {start}");
    Ok(())
}

/// 检索词筛过的看板只搭得下的行；网格滚到底，最后一行在屏上、滚走的行把格子让出来；
/// 切到列表视图从头开始、筛选留着，一行竖排三张、之间 8 pt；列表滚到底也换行。
#[test]
fn the_list_view_keeps_the_filter_and_stacks_the_cards_8_apart() -> Result<(), String> {
    let bridge = FakeBridge {
        snapshot: Arc::new(Mutex::new(crate::pages::skill_cards::deck_query::DeckSnapshot {
            decks: (0..300)
                .map(|at| deck(&at.to_string(), if at % 2 == 0 { "Hidden" } else { "Found" }, &[], &[]))
                .collect(),
            installed_skills: Vec::new(),
            agents: Vec::new(),
        })),
        ..Default::default()
    };
    let (steps, mut app, _bridge) = page_with(bridge);
    app.set_viewport(Size::new(Points(1082.0), Points(784.0)))?;
    activate(&steps, &mut app)?;
    app.type_text("id:deck-search-editor", "Found")?;
    steps.until(&mut app, "half the decks match", |page| {
        (page.state().matching_decks().count() == 150).then_some(())
    });
    app.wait_for("id:deck-card-1")?;
    assert_eq!(count(&app, "id:deck-card-0"), 0, "hidden decks are not built");
    assert_eq!(count(&app, "id:deck-card-299"), 0, "rows far from the viewport are not built");

    // 网格滚到底：格子被回收去显示最后几行，内容跟着换（下标在 `dynamic` 里读）。
    app.wheel("id:deck-board-scroll", point(Points(0.0), Points(40000.0)))?;
    app.wait_for("id:deck-card-299")?;
    assert!(visible(&app, "id:deck-card-299"), "the end of the grid is reachable");
    assert_eq!(count(&app, "id:deck-card-1"), 0, "the cells that showed the first row moved on");
    let last = rect(&app, "id:deck-card-299");
    let scroller = rect(&app, "id:deck-board-scroll");
    assert!(
        last.bottom() <= scroller.bottom() + 0.6,
        "the last row sits inside the board: {last:?} {scroller:?}"
    );

    // 切到列表视图：从头开始，筛选留着。
    app.press("id:deck-view-list")?;
    app.wait(std::time::Duration::from_millis(200))?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state().view_list);
        assert_eq!(page.state().matching_decks().count(), 150, "the filter stays");
    });
    let first = rect(&app, "id:deck-card-1");
    assert_eq!(count(&app, "id:deck-card-0"), 0);
    let third = rect(&app, "id:deck-card-3");
    assert!(
        near(third.y - first.bottom(), 8.0),
        "list rows are 8 pt apart: {first:?} {third:?}"
    );
    let fourth = rect(&app, "id:deck-card-7");
    assert!(
        near(fourth.y - first.y, 504.0),
        "three rows further is three cards and two gaps: {first:?} {fourth:?}"
    );

    app.wheel("id:deck-board-scroll", point(Points(0.0), Points(40000.0)))?;
    app.wait(std::time::Duration::from_millis(400))?;
    assert!(visible(&app, "id:deck-card-299"), "the end of the list is reachable");
    assert!(!visible(&app, "id:deck-card-1"), "the start scrolled away");
    Ok(())
}

/// 三种弹窗卡片的自然大小（Kit 的 `relative(..)` 是对着面板 / 窗口算的；nsh 里卡片外面
/// 的包装跟着卡片走，百分比算不到那一层，所以走 `chrome::modal_fit` / `chrome::pane_fit`）。
#[test]
fn the_dialog_cards_keep_their_natural_size() -> Result<(), String> {
    let (steps, mut app, _bridge) = opened()?;

    // 导入：512 宽，正文不用滚就放得下（不被压到自身高度的 85%）。
    app.press("id:deck-import-btn")?;
    app.wait_for("id:deck-import-card")?;
    let import = settled_rect(&mut app, "id:deck-import-card");
    assert!(near(import.w, 512.0), "{import:?}");
    assert!(visible(&app, "id:deck-import-pick-file"), "the last row is not cut off");
    let body = rect(&app, "id:deck-import-pick-file");
    assert!(near(body.bottom(), import.bottom() - 20.0), "{body:?} {import:?}");

    // 分享：460 宽，标题行不动。
    steps.step(&mut app, |page, cx| page.dismiss_dialog(cx));
    app.wait_for_gone("id:deck-import-card", super::GONE)?;
    steps.step(&mut app, |page, cx| page.open_share_for_deck("alpha", cx));
    app.wait_for("id:share-card")?;
    let share = settled_rect(&mut app, "id:share-card");
    assert!(near(share.w, 460.0), "{share:?}");
    assert!(visible(&app, "id:share-close"));

    // 新建卡组：512 宽，内容不多时正文不用滚。
    steps.step(&mut app, |page, cx| page.dismiss_dialog(cx));
    app.wait_for_gone("id:share-card", super::GONE)?;
    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    steps.until(&mut app, "the editor has its candidates", |page| {
        page.create_group
            .as_ref()
            .is_some_and(|state| state.all.len() == 2)
            .then_some(())
    });
    let pack = settled_rect(&mut app, "id:pack-dialog");
    assert!(near(pack.w, 512.0), "{pack:?}");
    app.press("id:pack-cancel")?;
    app.wait_for_gone("id:pack-dialog", super::GONE)?;
    Ok(())
}

/// 窗口收到最小（960 × 600）时新建卡组：候选表 120 行、已经选了 40 个，卡片收在面板的
/// 85% 里，正文滚，底下的「创建 / 取消」还在屏上，候选表的视口正好 160。
#[test]
fn a_long_picker_at_the_smallest_window_keeps_the_buttons_on_screen() -> Result<(), String> {
    let bridge = FakeBridge {
        snapshot: Arc::new(Mutex::new(crate::pages::skill_cards::deck_query::DeckSnapshot {
            decks: vec![deck("alpha", "Alpha", &["demo"], &[])],
            installed_skills: Vec::new(),
            agents: Vec::new(),
        })),
        rows: (0..120)
            .map(|at| skill_row(&format!("tool-{at:03}")))
            .collect(),
        ..Default::default()
    };
    let (steps, mut app, _bridge) = page_with(bridge);
    app.set_viewport(Size::new(Points(960.0), Points(600.0)))?;
    activate(&steps, &mut app)?;
    app.press("id:deck-new-btn")?;
    app.wait_for("id:pack-dialog")?;
    steps.until(&mut app, "the editor has its candidates", |page| {
        page.create_group
            .as_ref()
            .is_some_and(|state| state.all.len() == 120)
            .then_some(())
    });
    app.wait_for("id:pack-row-tool-001")?;
    let picker = rect(&app, "id:pack-picker-viewport");
    assert!(near(picker.h, 160.0), "{picker:?}");
    assert!(!visible(&app, "id:pack-row-tool-119"), "the long list is virtualized");

    steps.step(&mut app, |page, cx| {
        let state = page.create_group.as_mut().expect("the editor is open");
        state.members = (0..40).map(|at| format!("tool-{at:03}")).collect();
        state.commit_failed("boom");
        cx.notify();
    });
    app.wait_for("id:pack-error")?;
    let card = settled_rect(&mut app, "id:pack-dialog");
    // 面板那一层是窗口高去掉上下各一个 `SHELL_GAP`。
    let veil_h = 600.0 - 2.0 * crate::layout::SHELL_GAP;
    assert!(
        card.h <= veil_h * 0.85 + 0.6 && card.h > veil_h * 0.85 - 1.0,
        "the card caps at 85% of the pane layer: {card:?}"
    );
    assert!(card.y >= crate::layout::SHELL_GAP - 0.6, "{card:?}");
    assert!(visible(&app, "id:pack-create"), "create stays on screen");
    assert!(visible(&app, "id:pack-cancel"));
    assert!(
        near(rect(&app, "id:pack-create").y, rect(&app, "id:pack-cancel").y),
        "the buttons share a row"
    );
    assert!(visible(&app, "id:pack-title"), "the title stays on screen");
    Ok(())
}

/// 看板的行距：网格里上下两排卡之间是卡距 16（和左右一样），列表模式一行竖排三张、
/// 张与张之间都是 8——虚拟列表的行之间要自己给缝。
#[test]
fn grid_rows_are_16_apart_and_list_rows_8_apart() -> Result<(), String> {
    let bridge = FakeBridge {
        snapshot: Arc::new(Mutex::new(crate::pages::skill_cards::deck_query::DeckSnapshot {
            decks: (0..7)
                .map(|at| deck(&format!("d{at:02}"), "Deck", &["demo"], &[]))
                .collect(),
            installed_skills: vec!["demo".into()],
            agents: Vec::new(),
        })),
        ..Default::default()
    };
    let (steps, mut app, _bridge) = page_with(bridge);
    activate(&steps, &mut app)?;
    app.wait_for("id:deck-card-d00")?;
    app.wait_for("id:deck-card-d03")?;
    let first = rect(&app, "id:deck-card-d00");
    let next_row = rect(&app, "id:deck-card-d03");
    let next_column = rect(&app, "id:deck-card-d01");
    assert!(
        near(next_row.y - first.bottom(), crate::layout::CARD_GAP),
        "rows are a card gap apart: {first:?} {next_row:?}"
    );
    assert!(
        near(next_column.x - first.right(), crate::layout::CARD_GAP),
        "columns are a card gap apart: {first:?} {next_column:?}"
    );

    app.press("id:deck-view-list")?;
    app.wait(std::time::Duration::from_millis(300))?;
    for (above, below) in [("d00", "d01"), ("d02", "d03"), ("d03", "d04")] {
        let above = rect(&app, &format!("id:deck-card-{above}"));
        let below = rect(&app, &format!("id:deck-card-{below}"));
        assert!(
            near(below.y - above.bottom(), 8.0),
            "list cards are 8 pt apart across virtual rows: {above:?} {below:?}"
        );
    }
    Ok(())
}
