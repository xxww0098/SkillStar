//! 抓握拖动的无头用例：行容器（[`super::scroll_body`]）加 [`super::draggable`] 拼成的最小列表。
//! 按下点的换算（行容器在页面上的位置由鼠标移动报上来）见
//! `a_press_deep_inside_a_header_only_card_never_starts_a_drag`；账号页网格上的同一条见
//! `pages::accounts::tests::wiring`。

use std::sync::Arc;

use nsh_engine::Root;
use nsh_core::{
    geometry::{point, px},
    platform::{ColorScheme, Os},
    prelude::*,
};

use super::{DragRow, List, ReorderDemo, draggable, gallery_demo, scroll_body};
use crate::{
    drag_order,
    page::Cx,
    test_support::{self, Steps, WithSteps, desktop, open},
    theme::Token,
};

/// 夹具：五行等高的智能体侧栏，行高 36 pt，手柄贴左缘。行的点击是
/// 「选中」，顺序和选中都显示成一行文本。
#[derive(Default)]
struct Page {
    order: Vec<&'static str>,
    selected: Option<&'static str>,
}

#[component]
fn Harness() -> impl IntoElement {
    let page = Cx::live(Page {
        order: vec!["alpha", "bravo", "charlie", "delta", "echo"],
        selected: None,
    });
    // 夹具没有壳：Esc 照壳的 `menu_key` 那一句接到取消拖动上（`shell/workspace.rs`）。
    let escape_cx = page.clone();
    on_key_with(
        "escape",
        KeyOptions {
            when: nsh_core::keymap::When::Always,
            ..KeyOptions::default()
        },
        move |_key: &str| {
            escape_cx.with(|_page, cx| {
                if super::cancel_drag() {
                    cx.notify();
                }
            });
        },
    );
    test_support::window(move || page.view(rail))
}

fn rail(page: &Page, cx: &Cx<Page>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let rows = page
        .order
        .iter()
        .map(|&id| {
            // 行内点击照常生效：起拖前按住不动、松手，选中照常发生。
            let row = view()
                .key(id.to_string())
                .test_id(format!("row-{id}").as_str())
                .flex()
                .items_center()
                .h(px(36.))
                .px(px(14.))
                .bg(Token::Card.color(mode))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.selected = Some(id);
                    cx.notify();
                }))
                .child(text(id).test_id(format!("label-{id}").as_str()))
                // 行底边上的一小块：按在它上面、第一下就挪出这一行（行高 36，它占 32–36）。
                .child(
                    view()
                        .absolute()
                        .bottom_0()
                        .left(px(60.))
                        .w(px(40.))
                        .h(px(4.))
                        .test_id(format!("edge-{id}").as_str()),
                );
            draggable(
                row,
                DragRow {
                    list: List::Agents,
                    rows: "rows",
                    grip: &format!("grip-{id}"),
                    id,
                    title: id.to_string(),
                },
                mode,
                cx,
                move |page, from, to, cx| {
                    // 落位语义：from 落到 to 的槽位（不是对调）。
                    let position = |page: &Page, id: &str| {
                        page.order.iter().position(|v| *v == id)
                    };
                    if let (Some(a), Some(b)) = (position(page, from), position(page, to)) {
                        page.order = drag_order::move_item(&page.order, a as i32, b as i32);
                    }
                    cx.notify();
                },
            )
        })
        .collect::<Vec<_>>();
    view()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w(px(200.))
        .p(px(8.))
        .child(text(format!("order:{}", page.order.join("-"))).test_id("order"))
        .child(
            text(format!("selected:{}", page.selected.unwrap_or("none")))
                .test_id("selected"),
        )
        .child(scroll_body(rows, "rows"))
        .into_element()
}

/// 按下手柄拖过第二行再松手：顺序变了（alpha 落到 bravo 的槽位）。
#[test]
fn dragging_a_grip_past_the_second_row_reorders_on_release() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    // 手柄中心在 alpha 行内，往下 40 pt 越过 36 pt 的 bravo。
    app.drag(
        "id:grip-alpha",
        point(px(0.), px(40.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait_for("text:order:bravo-alpha-charlie-delta-echo")?;
    // 松手之后手柄亮在被拖的那一行上（指针此刻就在它上面），拖过的那一行不亮。
    let opacity = |app: &nsh_testing::Headless, selector: &str| -> Result<f32, String> {
        Ok(app
            .screen()
            .view_style(selector)?
            .ok_or_else(|| format!("{selector} is not on screen"))?
            .opacity)
    };
    wait_until("the dropped row keeps its grip", || {
        Ok(opacity(&app, "id:grip-alpha")? == 1.0 && opacity(&app, "id:grip-bravo")? == 0.0)
    })?;
    Ok(())
}

/// 等到 `check` 成立（最多五秒）。
fn wait_until(what: &str, mut check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if check()? {
            return Ok(());
        }
        if std::time::Instant::now() > deadline {
            return Err(format!("{what}: never happened"));
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// 跟手时按 Esc：这一次拖动取消——落点线收掉，行回原位；之后手指松手也不提交
/// （Kit 拖动起手时挂的 Esc 截获：`cancel_drag` + 停掉拖动）。
#[test]
fn escape_while_dragging_cancels_and_the_later_release_commits_nothing() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    app.drag_and_hold(
        "id:grip-alpha",
        point(px(0.), px(40.)),
        nsh_testing::DragOptions::default(),
    )?;
    // 手指还按着：拖动在跟手，落点线画出来了。
    app.wait_for("id:drag-hint")?;
    app.press_key("escape")?;
    // 这一下 Esc 取消拖动：落点线收掉，不再跟手。
    wait_until("escape takes the drop line away", || {
        Ok(!app.screen().matches("id:drag-hint")?)
    })?;
    // 手指这才抬起：什么都不提交，顺序照旧。
    app.drop_held()?;
    app.wait(std::time::Duration::from_millis(400))?;
    assert_eq!(
        app.screen()
            .count("text:order:bravo-alpha-charlie-delta-echo")?,
        0,
        "the release after escape committed the reorder"
    );
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    Ok(())
}

/// 只是点一下手柄：顺序不动，行内点击照常生效（手柄本身不接按压，
/// press 落在它的可按压祖先——行——上）。
#[test]
fn pressing_a_grip_without_moving_keeps_the_order() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    app.press("id:grip-alpha")?;
    app.wait_for("text:selected:alpha")?;
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    Ok(())
}

/// 起拖前横移超过 16 pt：手势作废，松手不调序。
#[test]
fn a_horizontal_shove_past_the_fail_offset_gives_up() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    app.drag(
        "id:grip-alpha",
        point(px(40.), px(0.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    Ok(())
}

/// Tab 聚焦手柄后按 Alt+↓ 调序，连按两次各走一格（每个方向键都从
/// 当前布局重新起手）。元素的按键通知只有 Linux 的无头引擎分发
/// （macOS 的原生输入自己接键），所以这条用 Linux 环境；真机再核对。
#[test]
fn alt_down_moves_the_focused_row_down_one_slot_per_press() -> Result<(), String> {
    let _serial = serial();
    let environment = nsh_engine::Environment {
        os: Os::Linux,
        color_scheme: ColorScheme::Dark,
        ..nsh_engine::Environment::default()
    };
    let mut app = open(
        nsh_engine::Root::of::<Harness>(),
        test_support::WINDOW,
        environment,
    );
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    // 树序的停靠点：row-alpha、grip-alpha。
    app.press_key("tab")?;
    app.press_key("tab")?;
    app.press_key("alt+down")?;
    app.wait_for("text:order:bravo-alpha-charlie-delta-echo")?;
    app.press_key("alt+down")?;
    app.wait_for("text:order:bravo-charlie-alpha-delta-echo")?;
    Ok(())
}

/// 夹具：两张高卡的网格（一列），只认卡片头（顶上 34 pt）起拖。卡的下半身是一个离卡顶
/// 60 pt 的子视图（`body-<id>`，40 pt 高）——按在它上面时，应答器事件里的 `location` 是
/// 相对它自己的（中心是 20，看着像落在卡片头里）。
#[derive(Default)]
struct Cards {
    order: Vec<&'static str>,
}

#[component]
fn CardsHarness() -> impl IntoElement {
    let page = Cx::live(Cards {
        order: vec!["alpha", "bravo"],
    });
    test_support::window(move || page.view(cards))
}

fn cards(page: &Cards, cx: &Cx<Cards>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let rows = page
        .order
        .iter()
        .map(|&id| {
            let card = view()
                .key(id.to_string())
                .test_id(format!("card-{id}").as_str())
                .flex()
                .flex_col()
                .w(px(240.))
                .h(px(160.))
                .bg(Token::Card.color(mode))
                .child(view().h(px(34.)).child(text(id)))
                .child(
                    view()
                        .test_id(format!("body-{id}").as_str())
                        .mt(px(26.))
                        .ml(px(20.))
                        .h(px(40.))
                        .w(px(200.))
                        .bg(Token::Border.color(mode)),
                );
            draggable(
                card,
                DragRow {
                    list: List::Grid("cards".into(), 1),
                    rows: "rows",
                    grip: &format!("grip-{id}"),
                    id,
                    title: id.to_string(),
                },
                mode,
                cx,
                move |page, from, to, cx| {
                    let position = |page: &Cards, id: &str| {
                        page.order.iter().position(|v| *v == id)
                    };
                    if let (Some(a), Some(b)) = (position(page, from), position(page, to)) {
                        page.order = drag_order::move_item(&page.order, a as i32, b as i32);
                    }
                    cx.notify();
                },
            )
        })
        .collect::<Vec<_>>();
    view()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w(px(280.))
        .p(px(8.))
        .child(text(format!("order:{}", page.order.join("-"))).test_id("order"))
        .child(scroll_body(rows, "rows"))
        .into_element()
}

/// 等一轮重画之后，顺序那一行就是 `expected`。
fn settled_order(app: &mut nsh_testing::Headless, expected: &str) -> Result<(), String> {
    app.wait(std::time::Duration::from_millis(120))?;
    let text = format!("order:{expected}");
    assert!(
        app.screen().texts().iter().any(|shown| *shown == text),
        "the order should read `{text}`, got {:?}",
        app.screen().texts()
    );
    Ok(())
}

/// 只认卡片头的网格：按在卡片深处（离卡顶 60 pt 的子视图上）往下拖过下一张，不起拖。
/// 应答器事件里的 `location` 是相对按下去的那个视图的（这里是 20，看着像在卡片头里）：
/// 按下点要按行容器在页面上的位置换算，那个位置是鼠标挪上容器时报的。对照：手柄上
/// 同一个位移就调序。
#[test]
fn a_press_deep_inside_a_header_only_card_never_starts_a_drag() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<CardsHarness>());
    app.wait_for("text:order:alpha-bravo")?;
    app.hover("id:body-alpha")?;
    app.drag(
        "id:body-alpha",
        point(px(0.), px(180.)),
        nsh_testing::DragOptions::default(),
    )?;
    settled_order(&mut app, "alpha-bravo")?;
    app.drag(
        "id:grip-alpha",
        point(px(0.), px(180.)),
        nsh_testing::DragOptions::default(),
    )?;
    settled_order(&mut app, "bravo-alpha")?;
    Ok(())
}

/// 夹具：同一屏上两个行容器——左边窄矮的一栏（agent 栏的样子），右边又宽又高的一列
/// （账号列表的样子）。左栏可以多出一行。
#[derive(Default)]
struct Two {
    left: Vec<&'static str>,
    right: Vec<&'static str>,
}

#[component]
fn TwoHarness(props: WithSteps<Two>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(Two {
        left: vec!["l0", "l1", "l2"],
        right: vec!["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7"],
    });
    steps.listen(&page);
    test_support::window(move || page.view(two))
}

fn column(
    ids: &[&'static str],
    list: &List,
    key: &'static str,
    id: &'static str,
    cx: &Cx<Two>,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let rows = ids
        .iter()
        .map(|&name| {
            let row = view()
                .key(name.to_string())
                .test_id(format!("row-{key}-{name}").as_str())
                .flex()
                .items_center()
                .h(px(36.))
                .px(px(14.))
                .bg(Token::Card.color(mode))
                .child(text(format!("{key}:{name}")));
            draggable(
                row,
                DragRow {
                    list: list.clone(),
                    rows: id,
                    grip: &format!("grip-{key}-{name}"),
                    id: name,
                    title: name.to_string(),
                },
                mode,
                cx,
                move |page, from, to, cx| {
                    let rows = if key == "left" { &mut page.left } else { &mut page.right };
                    if let (Some(a), Some(b)) = (
                        rows.iter().position(|v| *v == from),
                        rows.iter().position(|v| *v == to),
                    ) {
                        *rows = drag_order::move_item(rows, a as i32, b as i32);
                    }
                    cx.notify();
                },
            )
        })
        .collect::<Vec<_>>();
    view()
        .w(px(if key == "left" { 200. } else { 400. }))
        .h(px(if key == "left" { 144. } else { 600. }))
        .flex()
        .flex_col()
        .child(scroll_body(rows, id))
        .into_element()
}

fn two(page: &Two, cx: &Cx<Two>) -> AnyElement {
    view()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(40.))
        .p(px(8.))
        .child(text(format!("right:{}", page.right.join("-"))).test_id("right"))
        .child(column(&page.left, &List::Agents, "left", "left-rows", cx))
        .child(column(&page.right, &List::Accounts("codex".into()), "right", "right-rows", cx))
        .into_element()
}

/// 同一屏上两个行容器：左栏后来又布局过（多了一行），右列里的拖动照样以自己的框为界。
/// 裁剪框是被拖的那一行声明的容器，不是最近布局过的那一个——按老办法，左栏一重新布局，
/// 右列拖到左栏的高度以下就落不下去。
#[test]
fn a_drag_keeps_its_own_clip_when_another_container_laid_out_last() -> Result<(), String> {
    let _serial = serial();
    let steps = Arc::new(Steps::new("step"));
    let steps_for_root = steps.clone();
    let mut app = desktop(Root::new::<TwoHarness>(move || WithSteps(steps_for_root.clone())));
    app.wait_for("id:grip-right-r0")?;
    app.wait_for("text:right:r0-r1-r2-r3-r4-r5-r6-r7")?;
    // 左栏多出一行：它重新布局，成了最近布局过的那个行容器。
    steps.step(&mut app, |page, _cx| page.left.push("l3"));
    app.wait_for("id:row-left-l3")?;
    app.drag(
        "id:grip-right-r0",
        point(px(0.), px(216.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait_for("text:right:r1-r2-r3-r4-r5-r6-r0-r7")?;
    Ok(())
}

/// 画廊演示件画得出来，而且那一列真的能拖着调序。
#[test]
fn the_gallery_demo_paints_a_reorderable_list() -> Result<(), String> {
    let _serial = serial();
    #[component]
    fn DemoHarness() -> impl IntoElement {
        // 演示件的顺序状态由页面持有（组件体里建一次）。gallery_demo
        // 挂在窗口内容的入口层（和 page.view 并排的那一层），不嵌在
        // 渲染函数里——嵌进去页面每轮重画行节点整个重来，拖到一半
        // 应答器就没了。
        let page = Cx::live(());
        let demo = page.child(ReorderDemo::default());
        test_support::window(move || {
            view()
                .flex()
                .flex_col()
                .child(gallery_demo(&demo))
                .into_element()
        })
    }

    let mut app = desktop(nsh_engine::Root::of::<DemoHarness>());
    app.wait_for("text:demo:Mercury-Venus-Earth-Mars-Jupiter")?;
    // 镜像列表按「越过收拢后槽位中心」定位落点：收拢后第二行的中心
    // 在 18 pt，40 pt 已越过它、还没到第三行。
    app.drag(
        "id:demo-grip-Mercury",
        point(px(0.), px(40.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait_for("text:demo:Venus-Mercury-Earth-Mars-Jupiter")?;
    Ok(())
}

/// 这一组的夹具用同一套行名（alpha、bravo…）和同一个列表（[`List::Agents`]），而 pose 的记录是
/// 进程级的（[`super::POSE_LOG`]）：一条在读记录的时候，别的别同时拖同一个夹具——排着来。
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 排到这一组的前面（测试结束才放）。
fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 取走目前记下的 pose，只留这个列表的：记录是进程级的，别的用例同时在拖也不串进来。
fn take_poses(list: &List) -> Vec<super::LoggedPose> {
    let list = list.clone();
    super::POSE_LOG
        .lock()
        .map(|mut log| {
            let (mine, rest): (Vec<_>, Vec<_>) =
                std::mem::take(&mut *log).into_iter().partition(|pose| pose.list == list);
            *log = rest;
            mine
        })
        .unwrap_or_default()
}

/// 系统开了「减少动态效果」（夹具开关 `SS_NSH_TEST_REDUCE_MOTION`）：行不跟手、松手直接就位，
/// 没有位移可量。
fn reduced() -> bool {
    crate::test_support::reduce_motion()
}

/// 浮起的行只横移 Kit 的那一下（贴着抓握点另一侧、最多 96 pt）、竖向跟手——不多平移一个行框。
/// 2026-12-22 真机上：渲染时读到的行框是空的（每次渲染新建的行元素还没布局），被拖的行多平移了
/// 行框中心那么多，宽行整行飞出窗口右边。
#[test]
fn the_dragged_row_lifts_beside_the_hand_from_its_real_frame() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    take_poses(&List::Agents);
    app.drag_and_hold(
        "id:grip-alpha",
        point(px(0.), px(80.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait(std::time::Duration::from_millis(400))?;
    let poses = take_poses(&List::Agents);
    if reduced() {
        assert!(poses.is_empty(), "under reduce motion rows stay put mid-drag: {poses:?}");
        app.drop_held()?;
        app.wait_for("text:order:bravo-charlie-alpha-delta-echo")?;
        return Ok(());
    }
    let lifted = poses
        .iter()
        .rfind(|pose| pose.id == "alpha" && pose.dragging)
        .ok_or_else(|| format!("alpha never asked for its pose: {poses:?}"))?;
    let (x, y, w, h) = (
        lifted.area.origin.x.0,
        lifted.area.origin.y.0,
        lifted.area.size.width.0,
        lifted.area.size.height.0,
    );
    assert_eq!(
        (x, y, w, h),
        (0., 0., 184., 36.),
        "the pose must be asked with the row's real frame: {lifted:?}"
    );
    assert!(!lifted.relayouting, "nothing was committed mid-drag: {lifted:?}");
    // 行宽 184 → 横移 184 × 0.23 ≈ 42；弹簧已落定（400 ms）。手往下挪了 80。
    let dx = lifted.center.x.0 - (x + w / 2.);
    let dy = lifted.center.y.0 - (y + h / 2.);
    assert!(
        (dx - 42.3).abs() < 1.5 && (dy - 80.).abs() < 1.5,
        "the lifted row must sit beside the hand, not a frame further: dx={dx:.1} dy={dy:.1}"
    );
    assert!(
        (0.85..=0.95).contains(&lifted.scale),
        "the lifted row shrinks to 0.9: {}",
        lifted.scale
    );
    app.drop_held()?;
    Ok(())
}

/// 落位：行从松手那一刻画着的位置滑到新槽位，中途不跳。顺序一提交、新布局还没量的那一帧
/// 用的框必须已经是新槽位的（按新顺序重排出来的），不然行会先跳到「新位置 + 旧位移」再滑回来。
#[test]
fn rows_glide_from_where_they_were_released_to_their_new_slots() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    take_poses(&List::Agents);
    app.drag_and_hold(
        "id:grip-alpha",
        point(px(0.), px(80.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait(std::time::Duration::from_millis(400))?;
    if reduced() {
        // 减少动态效果：松手直接就位，不滑。
        app.drop_held()?;
        app.wait_for("text:order:bravo-charlie-alpha-delta-echo")?;
        app.wait(std::time::Duration::from_millis(200))?;
        assert!(
            take_poses(&List::Agents).is_empty(),
            "under reduce motion rows land in place without a glide"
        );
        return Ok(());
    }
    // 松手前各行画着的中心：让位的行此刻已经挪开了（腾位置 + 一点回弹的过冲）。
    let released: std::collections::HashMap<String, (f32, f32)> = take_poses(&List::Agents)
        .into_iter()
        .filter(|pose| pose.dragging)
        .map(|pose| (pose.id.clone(), (pose.center.x.0, pose.center.y.0)))
        .collect();
    app.drop_held()?;
    app.wait_for("text:order:bravo-charlie-alpha-delta-echo")?;
    app.wait(std::time::Duration::from_millis(600))?;
    let poses = take_poses(&List::Agents);
    assert!(
        poses.iter().any(|pose| pose.relayouting),
        "the first landing frame comes before the new layout is measured: {poses:?}"
    );
    // 行高 36、不留缝：各槽中心在 18、54、90、126、162。alpha 落到第三个槽。
    for (id, to) in [
        ("alpha", (92., 90.)),
        ("bravo", (92., 18.)),
        ("charlie", (92., 54.)),
        ("delta", (92., 126.)),
        ("echo", (92., 162.)),
    ] {
        let path: Vec<&super::LoggedPose> = poses
            .iter()
            .filter(|pose| pose.id == id && !pose.dragging)
            .collect();
        assert!(!path.is_empty(), "{id} never landed: {poses:?}");
        let first = path[0];
        let from = released
            .get(id)
            .copied()
            .unwrap_or_else(|| panic!("{id} was never drawn mid-drag: {released:?}"));
        assert!(
            (first.center.x.0 - from.0).abs() < 8. && (first.center.y.0 - from.1).abs() < 8.,
            "{id} must start the glide where it was drawn at release ({:.1}, {:.1}): {:?}",
            from.0,
            from.1,
            first
        );
        // 每一帧用的框都是这一行在新布局里的槽位——新布局还没量的那一帧也一样。
        for pose in &path {
            assert_eq!(
                (pose.area.origin.y.0, pose.area.size.height.0),
                (to.1 - 18., 36.),
                "{id}'s frame must be its new slot's on every landing frame: {pose:?}"
            );
        }
        let last = *path
            .last()
            .ok_or_else(|| format!("{id} has no landing pose"))?;
        assert!(
            (last.center.x.0 - to.0).abs() < 0.5 && (last.center.y.0 - to.1).abs() < 0.5,
            "{id} must end at its new slot centre ({:.1}, {:.1}): {last:?}",
            to.0,
            to.1
        );
        // 一路朝终点走，不来回跳。
        let mut previous = first.center;
        for pose in path.iter().skip(1) {
            let step = (pose.center.x.0 - previous.x.0, pose.center.y.0 - previous.y.0);
            let toward = ((to.0 - previous.x.0).signum(), (to.1 - previous.y.0).signum());
            assert!(
                step.0 * toward.0 >= -0.5 && step.1 * toward.1 >= -0.5,
                "{id} jumps backwards mid-glide: {step:?} from ({:.1}, {:.1}): {path:?}",
                previous.x.0,
                previous.y.0
            );
            previous = pose.center;
        }
    }
    Ok(())
}

/// 浮起的行从头到尾都浮起：跟手期间和落位滑行的每一帧都带着「浮起」（投影，画在兄弟之上——
/// Kit 的浮影在最上层），别的行任何时候都不带。2026-12-22 无头真机连拍：行按树的先后画，
/// 排在前面的被拖的卡从后面几行的底下穿过，落位时还被让开的卡盖着。
#[test]
fn the_dragged_row_stays_floating_until_it_lands_and_no_other_row_floats() -> Result<(), String> {
    let _serial = serial();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("text:order:alpha-bravo-charlie-delta-echo")?;
    take_poses(&List::Agents);
    app.drag_and_hold(
        "id:grip-alpha",
        point(px(0.), px(80.)),
        nsh_testing::DragOptions::default(),
    )?;
    app.wait(std::time::Duration::from_millis(400))?;
    let poses = take_poses(&List::Agents);
    if reduced() {
        // 减少动态效果：行不跟手、松手直接就位，没有浮起可量。
        assert!(poses.is_empty(), "under reduce motion rows stay put mid-drag: {poses:?}");
        app.drop_held()?;
        return Ok(());
    }
    only_the_source_floats(&poses, "alpha", "mid-drag");
    app.drop_held()?;
    app.wait_for("text:order:bravo-charlie-alpha-delta-echo")?;
    app.wait(std::time::Duration::from_millis(600))?;
    let poses = take_poses(&List::Agents);
    only_the_source_floats(&poses, "alpha", "while landing");
    Ok(())
}

/// `poses` 里被拖的 `source` 每一条都浮起，别的行的每一条都不浮起。
fn only_the_source_floats(poses: &[super::LoggedPose], source: &str, when: &str) {
    let mine: Vec<&super::LoggedPose> = poses.iter().filter(|pose| pose.id == source).collect();
    assert!(
        !mine.is_empty(),
        "{source} never asked for its pose {when}: {poses:?}"
    );
    assert!(
        mine.iter().all(|pose| pose.floating),
        "{source} must float on every frame {when}: {mine:?}"
    );
    let others: Vec<&super::LoggedPose> = poses
        .iter()
        .filter(|pose| pose.id != source && pose.floating)
        .collect();
    assert!(
        others.is_empty(),
        "only the dragged row floats {when}: {others:?}"
    );
}

/// [`super::slots_for`] 读的是每一行最近一次布局报来的框，不是槽自己的框：指针一下跳出被按的
/// 行时整页当场重建，新一代的槽还没布局（框是零），读进去落点就错。同一行几代并存只留一条；
/// 从没布局过的行不算数。
#[test]
fn slots_come_from_the_last_layout_not_from_slots_not_laid_out_yet() {
    use super::{Item, MOUNTED, Slot, area_laid_out, slots_for};
    use nsh_core::geometry::{Bounds, size};
    use std::{cell::Cell, rc::Rc};

    let owner = usize::MAX - 1;
    let item = |id: &str| Item {
        owner,
        list: List::Agents,
        id: id.to_owned(),
    };
    let frame = |top: f32| Bounds::new(point(px(0.), px(top)), size(px(200.), px(36.)));
    let mut keep = Vec::new();
    let mut mount = |item: Item| {
        // 新一代的行：挂上了，还没布局。
        let slot = Rc::new(Slot {
            item,
            area: Cell::default(),
            rows: "rows".to_owned(),
        });
        MOUNTED.with(|mounted| mounted.borrow_mut().push(Rc::downgrade(&slot)));
        keep.push(slot);
    };
    for (id, top) in [("alpha", 0.), ("bravo", 40.)] {
        area_laid_out(&item(id), frame(top));
        mount(item(id));
        mount(item(id));
    }
    mount(item("charlie"));

    let slots = slots_for(owner, &List::Agents);
    assert_eq!(
        slots,
        vec![
            ("alpha".to_owned(), frame(0.)),
            ("bravo".to_owned(), frame(40.))
        ],
        "one slot per row, each with the frame its last layout reported"
    );
}
