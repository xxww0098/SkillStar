//! 侧栏 agent 栏的用例（Kit 的 `accounts_rail`，对账基线）：行上的名称与账号数、选中框滑到
//! 当前行、点行换 agent、收起只剩图标、抓握拖动与键盘调序。收起在壳里由侧栏的开关决定
//! （`shell/tests_pages.rs` 的收起用例），这里直接给 [`rail`] 传 `collapsed`。

use std::sync::Arc;

use nsh_core::geometry::{point, px};
use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::Root;

use super::super::{
    fake_bridge,
    rail::{self, account_counts},
    state::AccountsState,
    types::{AccountView, AgentRow},
    view::AccountsPage,
};
use nsh_testing::DragOptions;
use super::{StepsRef, fixture, read};
use crate::{
    page::Cx,
    test_support::{
        self, Steps, WithSteps,
        geom::{label, near, rect},
    },
};

fn agent(id: &str, name: &str) -> AgentRow {
    AgentRow {
        id: id.to_string(),
        display_name: name.to_string(),
        ..Default::default()
    }
}

fn account(id: &str, agent_id: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: agent_id.to_string(),
        display_name: format!("user-{id}@example.org"),
        ..Default::default()
    }
}

/// 三家供应商的名册：Codex 两个账号，Claude、Grok 各一个。
fn three_providers() -> AccountsState {
    let mut state = fake_bridge::base_state();
    state.agents = vec![agent("codex", "Codex"), agent("claude", "Claude"), agent("grok", "Grok")];
    state.accounts = vec![
        account("a", "codex"),
        account("b", "codex"),
        account("c", "claude"),
        account("d", "grok"),
    ];
    state
}

/// 照壳的侧栏放一栏 agent 栏（滚动容器 `sidebar-accounts-slot` 里是行容器）。`COLLAPSED`
/// 选收起的那一个组件。
fn only_rail(page: &AccountsPage, cx: &Cx<AccountsPage>, collapsed: bool, width: f32) -> AnyElement {
    let counts = account_counts(&page.state.accounts);
    view()
        .size_full()
        .flex()
        .child(
            crate::chrome::scroller()
                .test_id("sidebar-accounts-slot")
                .w(px(width))
                .h_full()
                .min_h(px(0.0))
                .child(rail::rail(
                    &page.state.agents,
                    page.state.selected.as_deref(),
                    &counts,
                    collapsed,
                    cx,
                )),
        )
        .into_element()
}

#[component]
fn Rail(props: WithSteps<AccountsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(AccountsPage::default());
    steps.listen(&page);
    test_support::window(move || page.view(|page, cx| only_rail(page, cx, false, 164.0)))
}

#[component]
fn RailCollapsed(props: WithSteps<AccountsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(AccountsPage::default());
    steps.listen(&page);
    test_support::window(move || page.view(|page, cx| only_rail(page, cx, true, 56.0)))
}

/// 只开着 agent 栏的窗口（Linux 环境：元素的按键通知只有 Linux 的无头引擎分发），装好三家
/// 供应商、选中 Codex。
fn rail_window(root: impl FnOnce(StepsRef) -> Root) -> (StepsRef, nsh_testing::Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = test_support::open(
        root(steps.clone()),
        test_support::WINDOW,
        nsh_engine::Environment {
            os: Os::Linux,
            ..test_support::desktop_environment()
        },
    );
    steps.step(&mut app, |page, _cx| page.state = three_providers());
    (steps, app)
}

fn order(steps: &StepsRef, app: &mut nsh_testing::Headless) -> Vec<String> {
    read(steps, app, |page| {
        page.state
            .agents
            .iter()
            .map(|row| row.id.clone())
            .collect()
    })
}

fn selected(steps: &StepsRef, app: &mut nsh_testing::Headless) -> Option<String> {
    read(steps, app, |page| page.state.selected.clone())
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

/// 等名册的顺序变成 `expected`（落位动画走完才提交，最多五秒）。
fn settles_to(steps: &StepsRef, app: &mut nsh_testing::Headless, expected: &[&str]) -> Result<(), String> {
    let deadline = std::time::Instant::now() + super::GONE;
    loop {
        let seen = order(steps, app);
        if seen == ids(expected) {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!("the order never became {expected:?}: {seen:?}"));
        }
        app.wait(std::time::Duration::from_millis(16))?;
    }
}

/// 一栏的行：图标、名称、账号数、手柄、滑动选中框都在；Codex 两个账号、Claude 一个；点一行
/// 选中它，选中框滑过去（Kit 的 accounts_rail_view_rows_click_select）。
#[test]
fn rail_rows_show_the_name_and_count_and_click_selects() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    fixture::seed_state(&steps, &mut app, three_providers())?;
    for id in [
        "accounts-rail",
        "accounts-rail-box",
        "rail-codex",
        "rail-icon-codex",
        "rail-name-codex",
        "rail-count-codex",
        "rail-name-grok",
        "rail-count-grok",
    ] {
        app.wait_for(&format!("id:{id}"))?;
    }
    assert_eq!(app.screen().count("id:rail-grip-codex")?, 1, "the grip is on the row");
    assert_eq!(label(&app, "id:rail-name-codex"), "Codex");
    assert_eq!(label(&app, "id:rail-count-codex"), "2");
    assert_eq!(label(&app, "id:rail-name-claude"), "Claude");
    assert_eq!(label(&app, "id:rail-count-claude"), "1");
    // 选中框和选中的那一行一样宽、一样高。它滑到哪一行靠位移，无头引擎的布局读不到位移
    // （槽位的算法在 `rail::tests`，滑动的样子在移植手册 §5）。
    let box_at = rect(&app, "id:accounts-rail-box");
    let codex = rect(&app, "id:rail-codex");
    assert!(
        near(box_at.x, codex.x) && near(box_at.w, codex.w) && near(box_at.h, codex.h),
        "the box does not cover the selected row: {box_at:?} vs {codex:?}"
    );
    let count_w = rect(&app, "id:rail-count-codex").w;
    assert!(count_w > 0.0 && count_w < 24.0, "the count is a short numeral: {count_w}");

    app.press("id:rail-claude")?;
    assert_eq!(selected(&steps, &mut app), Some("claude".to_string()));
    // 换了 agent 框还在（滑到第二行）。
    app.wait(std::time::Duration::from_millis(64))?;
    assert_eq!(app.screen().count("id:accounts-rail-box")?, 1);
    Ok(())
}

/// 收起：每行只剩图标（18 pt，在行里居中），名称和账号数不画（Kit 的
/// accounts_rail_view_collapsed_hides_name_and_count）。
#[test]
fn a_collapsed_rail_shows_only_the_icons() -> Result<(), String> {
    let steps = Arc::new(Steps::new("step"));
    let steps_for_root = steps.clone();
    let mut app = test_support::desktop(Root::new::<RailCollapsed>(move || {
        WithSteps(steps_for_root.clone())
    }));
    steps.step(&mut app, |page, _cx| page.state = three_providers());
    app.wait_for("id:rail-codex")?;
    app.wait_for("id:rail-icon-codex")?;
    let icon = rect(&app, "id:rail-icon-codex");
    let row = rect(&app, "id:rail-codex");
    assert!(near(icon.w, 18.0) && near(icon.h, 18.0), "the icon is not 18 pt: {icon:?}");
    assert!(
        near(icon.x + icon.w / 2.0, row.x + row.w / 2.0)
            && near(icon.y + icon.h / 2.0, row.y + row.h / 2.0),
        "the icon is not centred in the row: {icon:?} in {row:?}"
    );
    assert_eq!(app.screen().count("id:rail-name-codex")?, 0);
    assert_eq!(app.screen().count("id:rail-count-codex")?, 0);
    assert_eq!(app.screen().count("id:rail-name-claude")?, 0);
    // 收起时点图标照样换 agent。
    app.press("id:rail-grok")?;
    assert_eq!(selected(&steps, &mut app), Some("grok".to_string()));
    Ok(())
}

/// 抓握手柄拖动调序：按住不动只是选中，顺序不动；起拖前横移过头作废；往下拖过两行（行距
/// 36），Codex 落到第三（Kit 的 rail_tracks_press_threshold_axis_cancellation_and_half_stride
/// 的拖动半边；Esc 取消见 `chrome::reorder::tests::escape_while_dragging_cancels_…`）。
#[test]
fn rail_grips_drag_to_reorder_and_a_press_alone_selects() -> Result<(), String> {
    let (steps, mut app) = rail_window(|steps| {
        Root::new::<Rail>(move || WithSteps(steps.clone()))
    });
    app.wait_for("id:rail-codex")?;
    steps.step(&mut app, |page, _cx| page.state.selected = Some("claude".to_string()));
    app.wait(std::time::Duration::from_millis(32))?;
    app.press("id:rail-grip-codex")?;
    assert_eq!(selected(&steps, &mut app), Some("codex".to_string()));
    assert_eq!(order(&steps, &mut app), ids(&["codex", "claude", "grok"]));
    app.drag(
        "id:rail-grip-codex",
        point(px(40.0), px(0.0)),
        DragOptions::default(),
    )?;
    assert_eq!(
        order(&steps, &mut app),
        ids(&["codex", "claude", "grok"]),
        "a horizontal shove must give up"
    );
    app.drag(
        "id:rail-grip-codex",
        point(px(0.0), px(72.0)),
        DragOptions::default(),
    )?;
    settles_to(&steps, &mut app, &["claude", "grok", "codex"])?;
    Ok(())
}

/// Tab 聚焦手柄后按 Alt+↓ / ↑ 调序，每个方向键走一格（Kit 的
/// grip_reorders_by_keyboard；减少动态效果下拖动只画落点线的半边由整套用例的减少动态效果
/// 那一遍覆盖）。
#[test]
fn alt_arrows_move_the_focused_rail_row_one_slot_per_press() -> Result<(), String> {
    let (steps, mut app) = rail_window(|steps| {
        Root::new::<Rail>(move || WithSteps(steps.clone()))
    });
    app.wait_for("id:rail-codex")?;
    // 树序的停靠点：rail-codex、rail-grip-codex。
    app.press_key("tab")?;
    app.press_key("tab")?;
    app.press_key("alt+down")?;
    settles_to(&steps, &mut app, &["claude", "codex", "grok"])?;
    // 下一次按键从重画后的布局起手：等 Codex 的行挪到第二行再按。
    wait_row_y(&mut app, "id:rail-codex", 36.0)?;
    app.press_key("alt+down")?;
    settles_to(&steps, &mut app, &["claude", "grok", "codex"])?;
    wait_row_y(&mut app, "id:rail-codex", 72.0)?;
    app.press_key("alt+up")?;
    settles_to(&steps, &mut app, &["claude", "codex", "grok"])?;
    Ok(())
}

/// 等一行在布局里落到 `y`（落位的弹簧是位移，不进布局）。
fn wait_row_y(app: &mut nsh_testing::Headless, row: &str, y: f32) -> Result<(), String> {
    let deadline = std::time::Instant::now() + super::GONE;
    loop {
        let seen = rect(app, row).y;
        if near(seen, y) {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!("{row} never reached y={y}: {seen}"));
        }
        app.wait(std::time::Duration::from_millis(16))?;
    }
}
