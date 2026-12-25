//! 下拉菜单的键盘焦点（[`super::dropdown`] / [`super::menu_at`]）：触发器在菜单开着和
//! 关着时是同一个节点，菜单开着时 Tab 从触发器走进菜单项，焦点进了弹层又收起，回到
//! 它自己的触发器上——同一轮里排在前面、没开着的别的菜单不会把焦点接走。
//! 右键菜单（[`super::point_menu_at`]）开在按下的那一点上，出窗收进窗里。
//! 设置页上的同一条（代理类型菜单）见 `pages::settings::tests::keyboard`。

use std::sync::Arc;

use nsh_core::prelude::*;
use nsh_core::PressEvent;
use nsh_engine::Root;

use super::{Anchor, dropdown, menu_at, point_menu_at};

/// 等一件事发生 / 消失的上限。
const GONE: std::time::Duration = std::time::Duration::from_secs(5);
use crate::{
    page::Cx,
    test_support::{
        self, Steps, WithSteps,
        geom::{near, rect},
    },
};

/// 三个按钮夹着两个下拉菜单，末尾一个挂在行上的右键菜单（卡片右键菜单的形状）。
/// `picked` 记按下菜单项的先后，`hits` 记按到哪个按钮。
#[derive(Default)]
struct Page {
    first: bool,
    second: bool,
    row: bool,
    /// 挂在「宿主行」上的右键菜单开着没有，开在哪一点；`row_hits` 记宿主行里那个按钮被按
    /// 了几下。
    hosted_menu: bool,
    hosted_at: Point<Points>,
    row_hits: usize,
    picked: Vec<&'static str>,
    hits: Vec<&'static str>,
}

#[component]
fn Menus(props: WithSteps<Page>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(Page::default());
    steps.listen(&page);
    test_support::window(move || page.view(page_menus))
}

fn button(id: &'static str, cx: &Cx<Page>) -> AnyElement {
    view()
        .test_id(id)
        .h(px(24.0))
        .w(px(120.0))
        .child(text(id))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.hits.push(id);
            cx.notify();
        }))
        .into_element()
}

/// 一行两项的菜单：选中记进 `picked`，菜单收起。
fn item(menu: &'static str, name: &'static str, cx: &Cx<Page>) -> AnyElement {
    view()
        .test_id(format!("{menu}-item-{name}").as_str())
        .h(px(20.0))
        .w(px(120.0))
        .child(text(name))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.picked.push(name);
            match menu {
                "first" => page.first = false,
                "second" => page.second = false,
                "hosted" => page.hosted_menu = false,
                _ => page.row = false,
            }
            cx.notify();
        }))
        .into_element()
}

/// 触发器开合页面里的菜单状态；弹层报「关」（Esc、点外面）时也摘掉它。
fn menu(id: &'static str, open: bool, cx: &Cx<Page>) -> AnyElement {
    let menu = open.then(|| {
        view()
            .test_id(format!("{id}-menu").as_str())
            .flex()
            .flex_col()
            .child(item(id, "a", cx))
            .child(item(id, "b", cx))
    });
    let toggle = if id == "first" {
        |page: &mut Page, cx: &Cx<Page>, _event: &PressEvent| {
            page.first = !page.first;
            cx.notify();
        }
    } else {
        |page: &mut Page, cx: &Cx<Page>, _event: &PressEvent| {
            page.second = !page.second;
            cx.notify();
        }
    };
    dropdown(
        view()
            .test_id(format!("{id}-trigger").as_str())
            .h(px(24.0))
            .w(px(120.0))
            .child(text(id))
            .on_press(cx.listener(toggle)),
        menu,
        false,
        cx,
        move |page| match id {
            "first" => page.first = false,
            _ => page.second = false,
        },
    )
}

fn page_menus(page: &Page, cx: &Cx<Page>) -> AnyElement {
    let row_menu = page.row.then(|| {
        view()
            .test_id("row-menu")
            .flex()
            .flex_col()
            .child(item("row", "a", cx))
            .child(item("row", "b", cx))
    });
    view()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(8.0))
        .child(button("lead", cx))
        .child(menu("first", page.first, cx))
        .child(button("between", cx))
        .child(menu("second", page.second, cx))
        .child(button("tail", cx))
        .child(menu_at(
            view()
                .test_id("row")
                .h(px(24.0))
                .w(px(120.0))
                .child(text("row"))
                .into_element(),
            row_menu,
            Anchor::TopRight,
            2.0,
            cx,
            |page: &mut Page| page.row = false,
        ))
        .child(hosted_row(page, cx))
        .into_element()
}

/// 一行里带着自己的按钮；菜单开着的时候右键菜单就挂在这一行上（账号卡的形状）、开在
/// `hosted_at` 那一点，关着的时候行照常直接挂着。
fn hosted_row(page: &Page, cx: &Cx<Page>) -> AnyElement {
    let row = view()
        .test_id("hosted-row")
        .h(px(24.0))
        .w(px(120.0))
        .flex()
        .items_center()
        .child(text("hosted"))
        .child(
            view()
                .test_id("hosted-button")
                .size(px(12.0))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.row_hits += 1;
                    cx.notify();
                })),
        )
        .into_element();
    if !page.hosted_menu {
        return row;
    }
    let menu = view()
        .test_id("hosted-menu")
        .flex()
        .flex_col()
        .child(item("hosted", "a", cx))
        .child(item("hosted", "b", cx))
        .into_element();
    point_menu_at(
        row,
        menu,
        page.hosted_at,
        cx,
        |page: &mut Page| page.hosted_menu = false,
    )
}

fn app() -> Result<(Arc<Steps<Page>>, nsh_testing::Headless), String> {
    let steps = Arc::new(Steps::new("step"));
    let steps_for_root = steps.clone();
    let mut app = test_support::desktop(Root::new::<Menus>(move || {
        WithSteps(steps_for_root.clone())
    }));
    app.wait_for("id:lead")?;
    Ok((steps, app))
}

fn picked(steps: &Arc<Steps<Page>>, app: &mut nsh_testing::Headless) -> Vec<&'static str> {
    steps.step(app, |page, _cx| page.picked.clone())
}

/// Tab 的停靠点顺序（引擎的树序，弹层内容排在它的触发器后面）：lead、first 的触发器、
/// （first 开着时它的两项）、between、second 的触发器、（second 开着时它的两项）、tail。
/// 从头 Tab 四下到 second 的触发器，Enter 翻开；Tab 两下到末项、回车选中：菜单收起，
/// 焦点回到 second 的触发器上（Enter 重开）——同一轮里排在前面、关着的 first 没接走。
#[test]
fn tab_walks_into_the_open_menu_and_the_pick_returns_to_its_trigger() -> Result<(), String> {
    let (steps, mut app) = app()?;
    for _ in 0..4 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    app.wait_for("id:second-menu")?;
    app.press_key("tab")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:second-menu", GONE)?;
    assert_eq!(picked(&steps, &mut app), vec!["b"], "enter on the last item picks it");
    steps.step(&mut app, |page, _cx| {
        assert!(!page.first, "the other menu stayed closed");
    });
    // 焦点在 second 的触发器上：Enter 重开它（不是 first，也不是别的按钮）。
    app.press_key("enter")?;
    app.wait_for("id:second-menu")?;
    assert_eq!(app.screen().count("id:first-menu")?, 0);
    steps.step(&mut app, |page, _cx| assert!(page.hits.is_empty(), "no button was pressed"));
    Ok(())
}

/// 焦点在菜单项上按 Esc：菜单收起，焦点回到它的触发器（Enter 重开）；
/// 再按一次 Enter 是按在触发器上：收起。
#[test]
fn escape_from_an_item_gives_the_focus_back_to_the_trigger() -> Result<(), String> {
    let (steps, mut app) = app()?;
    for _ in 0..2 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    app.wait_for("id:first-menu")?;
    app.press_key("tab")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:first-menu", GONE)?;
    assert!(picked(&steps, &mut app).is_empty(), "escape picks nothing");
    app.press_key("enter")?;
    app.wait_for("id:first-menu")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:first-menu", GONE)?;
    Ok(())
}

/// 鼠标点触发器开、再点一次关；行宿主的菜单（挂不上句柄的元素）照样开合。
#[test]
fn a_pointer_press_toggles_the_menu_and_a_row_hosted_menu_opens_and_closes() -> Result<(), String> {
    let (steps, mut app) = app()?;
    let _ = app.wait_for("id:lead");
    app.press("id:first-trigger")?;
    app.wait_for("id:first-menu")?;
    app.press("id:first-trigger")?;
    app.wait_for_gone("id:first-menu", GONE)?;
    steps.step(&mut app, |page, _cx| assert!(!page.first, "the second press closed it"));
    steps.step(&mut app, |page, _cx| {
        page.row = true;
        page.first = false;
    });
    app.wait_for("id:row-menu")?;
    app.press("id:row-item-a")?;
    app.wait_for_gone("id:row-menu", GONE)?;
    assert_eq!(picked(&steps, &mut app), vec!["a"]);
    Ok(())
}


/// 指针点开：按下触发器时它就接下键盘焦点（Kit 的按钮按下即得焦点），所以点开之后按 Tab
/// 走进的是菜单项、不是菜单后面的页面；Esc 之后焦点在触发器上，回车重开。
#[test]
fn a_pointer_press_gives_the_trigger_the_focus_so_tab_walks_into_the_menu() -> Result<(), String> {
    let (steps, mut app) = app()?;
    app.press("id:first-trigger")?;
    app.wait_for("id:first-menu")?;
    app.press_key("tab")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:first-menu", GONE)?;
    app.press_key("enter")?;
    app.wait_for("id:first-menu")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:first-menu", GONE)?;
    assert_eq!(picked(&steps, &mut app), vec!["a"], "Tab landed on the first item");
    steps.step(&mut app, |page, _cx| {
        assert!(page.hits.is_empty(), "Tab never reached the page behind the menu");
    });
    Ok(())
}

/// 右键菜单开在按下的那一点上：菜单的左上角就是那个点。按在行上别处的按钮（展开钮那类）
/// 既收菜单，那个按钮也照常按得到——收起推后一帧（收起会让行脱掉包装、行里的控件重来，
/// 按下那一刻收，松手就落空）。菜单里选中一项照旧收起。
#[test]
fn a_point_menu_opens_where_pressed_and_a_press_elsewhere_on_its_row_closes_it() -> Result<(), String> {
    let (steps, mut app) = app()?;
    steps.step(&mut app, |page, cx| {
        page.hosted_menu = true;
        page.hosted_at = point(Points(40.0), Points(60.0));
        cx.notify();
    });
    app.wait_for("id:hosted-menu")?;
    let menu = rect(&app, "id:hosted-menu");
    assert!(
        near(menu.x, 40.0) && near(menu.y, 60.0),
        "the menu's corner sits where the pointer pressed: {menu:?}"
    );
    app.press("id:hosted-button")?;
    app.wait_for_gone("id:hosted-menu", GONE)?;
    assert_eq!(
        steps.step(&mut app, |page, _cx| page.row_hits),
        1,
        "the press that closed the menu did not reach the row's button"
    );
    steps.step(&mut app, |page, cx| {
        page.hosted_menu = true;
        cx.notify();
    });
    app.wait_for("id:hosted-menu")?;
    app.press("id:hosted-item-a")?;
    app.wait_for_gone("id:hosted-menu", GONE)?;
    assert_eq!(picked(&steps, &mut app), vec!["a"]);
    assert_eq!(
        steps.step(&mut app, |page, _cx| page.row_hits),
        1,
        "picking an item also pressed the row's button"
    );
    Ok(())
}

/// 按在窗角上：菜单整个落在窗里，离窗沿至少 4（Kit 的 `snap_to_window_with_margin(4)`）。
/// 下沿放不下就翻到按下点的上方。
#[test]
fn a_point_menu_near_a_window_corner_stays_inside_it() -> Result<(), String> {
    let (steps, mut app) = app()?;
    let (width, height) = (test_support::WINDOW.width.0, test_support::WINDOW.height.0);
    steps.step(&mut app, move |page, cx| {
        page.hosted_menu = true;
        page.hosted_at = point(Points(width - 2.0), Points(height - 2.0));
        cx.notify();
    });
    app.wait_for("id:hosted-menu")?;
    let menu = rect(&app, "id:hosted-menu");
    assert!(menu.right() <= width - 4.0 + 0.5, "off the right edge: {menu:?}");
    assert!(menu.bottom() <= height - 4.0 + 0.5, "off the bottom edge: {menu:?}");
    assert!(menu.x >= 3.5 && menu.y >= 3.5, "off the top or left edge: {menu:?}");
    assert!(
        near(menu.right(), width - 4.0) || near(menu.bottom(), height - 4.0),
        "snapped against the corner it was pressed in: {menu:?}"
    );
    steps.step(&mut app, |page, _cx| assert!(page.hosted_menu, "the menu stays open"));
    Ok(())
}
