//! 页面模型的测试：`notify` 之后重画、任务回来时不撞车、监听器里起的任务归页面、
//! 整页重画不丢输入框和滚动位置。

use super::*;
use crate::{
    events::ShellEvent,
    test_support::{Post, desktop, self},
};
use nsh_base::input;
use nsh_core::geometry::{Points, px};
use std::{cell::Cell, rc::Rc, time::Duration};

mod siblings;

#[derive(Default, PartialEq, Debug)]
struct Page {
    count: u32,
    query: String,
}

impl Page {
    fn bump(&mut self, cx: &Cx<Self>) {
        self.count += 1;
        cx.notify();
    }
}

/// 不进界面的页面照常改状态；`notify` 没有信号可跳，也不出错。
#[test]
fn a_detached_page_runs_its_logic_without_an_engine() {
    let cx = Cx::detached(Page::default());
    cx.update(|page| page.bump(&cx.clone()));
    cx.update(|page| page.bump(&cx.clone()));
    assert_eq!(cx.read(|page| page.count), 2);
}

/// 夹具：一个页面、它的子状态（对话框）、往壳发事件的按钮、主题开关和一个
/// 输入框，挂进无头引擎。引擎线程上量到的东西经 [`PAINTED`]、[`SHELL_EVENTS`]
/// 交给测试线程。
static PAINTED: Post<String> = Post::new();
static SHELL_EVENTS: Post<&'static str> = Post::new();

#[derive(Default)]
struct Dialog {
    open: bool,
    query: String,
}

#[derive(Default)]
struct Probe {
    painted: Rc<Cell<u32>>,
}

/// 一个带输入框的子状态：挂在页面视图外面（和它并排），看它在页面重画时留不留得住。
#[derive(Default)]
struct Panel {
    query: String,
}

static DONE: Post<&'static str> = Post::new();
// 和 `DONE` 分开：两个测试并行跑，同一个通道的发送端会被后开的那个换掉。
static INSIDE: Post<&'static str> = Post::new();
static RAW: Post<&'static str> = Post::new();

#[component]
fn Counter() -> impl IntoElement {
    let page = Cx::live(Page { count: 0, query: String::new() });
    let dialog = page.child(Dialog::default());
    let probe = page.child(Probe {
        painted: Rc::new(Cell::new(0)),
    });
    let panel = page.child(Panel::default());
    let _id = events::subscribe_shell_event(Rc::new(|event: &ShellEvent| {
        SHELL_EVENTS.send(match event {
            ShellEvent::GroupsChanged => "GroupsChanged",
            _ => "other",
        });
    }));
    test_support::window(move || counter_view(&page, &dialog, &probe, &panel))
}

fn counter_view(
    page: &Cx<Page>,
    dialog: &Cx<Dialog>,
    probe: &Cx<Probe>,
    panel: &Cx<Panel>,
) -> AnyElement {
    let dialog = dialog.clone();
    let probe = probe.clone();
    view()
        .size_full()
        .child(page_body(page, &dialog, &probe))
        .child(panel_input(panel))
        .into_element()
}

/// 子状态的视图挂在页面视图外面：页面重画不带着它重来。
fn panel_input(panel: &Cx<Panel>) -> AnyElement {
    panel.view(|panel, cx| {
        input()
            .test_id("panel-input")
            .value(panel.query.clone())
            .on_change(cx.listener(|panel, cx, text: &str| {
                panel.query = text.to_owned();
                cx.notify();
            }))
    })
}

fn page_body(page: &Cx<Page>, dialog: &Cx<Dialog>, probe: &Cx<Probe>) -> AnyElement {
    let dialog = dialog.clone();
    let probe = probe.clone();
    page.view(move |page, cx| {
        // 渲染函数每次重跑：里面的监听器要拿的东西先克隆一份再 `move` 进去。
        let dialog = dialog.clone();
        view()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(text(format!("count:{}", page.count)).test_id("count"))
            .child(dialog.view(|dialog, cx| {
                view()
                    .flex()
                    .flex_col()
                    .child(text(if dialog.open { "open" } else { "closed" }).test_id("dialog"))
                    .child(
                        input()
                            .test_id("dialog-input")
                            .value(dialog.query.clone())
                            .on_change(cx.listener(|dialog, cx, text: &str| {
                                dialog.query = text.to_owned();
                                cx.notify();
                            })),
                    )
            }))
            .child(probe.view(move |probe, _| {
                let mode = theme::mode().get();
                let painted = probe.painted.get() + 1;
                probe.painted.set(painted);
                PAINTED.send(format!("{mode:?}#{painted}"));
                text(format!("{mode:?}")).test_id("mode")
            }))
            .child(
                input()
                    .test_id("query")
                    .value(page.query.clone())
                    .on_change(cx.listener(|this, cx, text: &str| {
                        this.query = text.to_owned();
                        cx.notify();
                    })),
            )
            .child(text(format!("len:{}", page.query.len())).test_id("len"))
            .child(
                crate::chrome::scroller()
                    .test_id("scroller")
                    .h(px(60.0))
                    .child((0..40).map(|at| text(format!("row {at}")).h(px(20.0))).collect::<Vec<_>>())
                    .child(text("row 40").h(px(20.0)).test_id("row-40")),
            )
            .child(
                view()
                    .test_id("bump")
                    .px_2()
                    .py_1()
                    .child(text("bump"))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| page.bump(cx))),
            )
            .child(
                view()
                    .test_id("start")
                    .px_2()
                    .py_1()
                    .child(text("start"))
                    .on_press(cx.listener(|_page, cx, _event: &PressEvent| {
                        // 监听器里起一个任务，紧接着让页面重画：任务不能跟着这一轮渲染被清。
                        cx.spawn_with(|cx| async move {
                            timer(Duration::from_millis(250)).await;
                            cx.update(|page| page.count += 1);
                            cx.notify();
                            DONE.send("done");
                        });
                        cx.notify();
                    })),
            )
            .child(
                view()
                    .test_id("start-raw")
                    .px_2()
                    .py_1()
                    .child(text("start-raw"))
                    // 不是监听器的原生按压处理器（确认卡的「确定」就是这个形状）：处理器里
                    // 借着页面起任务，紧接着让页面重画。
                    .on_press({
                        let cx = cx.clone();
                        move |_event: &PressEvent| {
                            cx.with(|_page, cx| {
                                cx.spawn_with(|cx| async move {
                                    timer(Duration::from_millis(250)).await;
                                    cx.update(|page| page.count += 1);
                                    cx.notify();
                                    RAW.send("raw");
                                });
                            });
                            cx.notify();
                        }
                    }),
            )
            .child(
                view()
                    .test_id("start-inside")
                    .px_2()
                    .py_1()
                    .child(text("start-inside"))
                    .on_press(cx.listener(|_page, cx, _event: &PressEvent| {
                        // 任务回来时在 update 里 notify（domain_task::run 的回调就是这个形状）。
                        cx.spawn_with(|cx| async move {
                            timer(Duration::from_millis(250)).await;
                            cx.update(|page| page.bump(&cx));
                            INSIDE.send("inside");
                        });
                    })),
            )
            .child(
                view()
                    .test_id("open-dialog")
                    .px_2()
                    .py_1()
                    .child(text("dialog"))
                    .on_press(cx.listener(move |_page, _cx, _event: &PressEvent| {
                        dialog.update(|dialog| dialog.open = true);
                        dialog.notify();
                    })),
            )
            .child(
                view()
                    .test_id("emit")
                    .px_2()
                    .py_1()
                    .child(text("emit"))
                    .on_press(cx.listener(|_page, cx, _event: &PressEvent| {
                        cx.emit(ShellEvent::GroupsChanged);
                    })),
            )
            .child(
                view()
                    .test_id("flip-theme")
                    .px_2()
                    .py_1()
                    .child(text("theme"))
                    .on_press(move || {
                        theme::mode().update(|mode| *mode = mode.toggled());
                    }),
            )
            .child(text("").test_id("tail").flex_1())
    })
}

/// 界面上的页面：监听器改了状态、`notify` 之后，画出来的文字跟着变；子状态的
/// `notify` 让带着它的页面重画；`emit` 走到壳的订阅那里；主题模式切换也重画。
#[test]
fn a_live_page_repaints_after_notify_and_forwards_shell_events() -> Result<(), String> {
    let painted = PAINTED.open();
    let shell_events = SHELL_EVENTS.open();
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("text:count:0")?;
    app.wait_for("text:closed")?;
    app.press("id:bump")?;
    app.wait_for("text:count:1")?;
    app.press("id:bump")?;
    app.wait_for("text:count:2")?;
    app.press("id:open-dialog")?;
    app.wait_for("text:open")?;
    // 页面改了四次（初始、两次 bump、子状态 notify）：每次都带着子状态的视图重跑。
    let before = Post::next(&painted, "the first paint");
    assert!(before.starts_with("Current#"), "{before}");
    app.press("id:emit")?;
    assert_eq!(Post::next(&shell_events, "the shell event"), "GroupsChanged");
    app.press("id:flip-theme")?;
    app.wait_for("text:Paper")?;
    // 通道里还排着前面几次重画：一直读到主题模式换成 Paper 之后的那一次。
    let after = Post::next_matching(&painted, "a paint in Paper", |paint| paint.starts_with("Paper#"));
    assert!(after.starts_with("Paper#"), "{after}");
    Ok(())
}

/// Kit 形状的渲染函数：拿 `&mut P`，在里头同步子状态（带「变了才改」的判断，
/// 和壳的 render 一样）；子状态跟着画出来。
#[test]
fn a_render_that_mutates_the_page_syncs_its_children() -> Result<(), String> {
    struct Shell {
        presses: u32,
        page: Cx<Dialog>,
    }

    #[component]
    fn Syncer() -> impl IntoElement {
        let shell = Cx::live(Shell {
            presses: 0,
            page: Cx::detached(Dialog::default()),
        });
        test_support::window(move || {
            shell.view_mut(|shell, cx| {
                // 同步：子状态「该开而没开」时才改。改了就 `notify`，页面再画一遍
                // （在渲染里写自己读的失效信号，引擎会再跑一轮，所以必须有这个判断）。
                let should_open = shell.presses >= 2;
                if shell.page.read(|dialog| dialog.open) != should_open {
                    shell.page.update(|dialog| dialog.open = should_open);
                    cx.notify();
                }
                view()
                    .flex()
                    .flex_col()
                    .child(text(format!("presses:{}", shell.presses)).test_id("presses"))
                    .child(text(if shell.page.read(|dialog| dialog.open) { "open" } else { "closed" }).test_id("dialog"))
                    .child(
                        view()
                            .test_id("press")
                            .px_2()
                            .py_1()
                            .child(text("press"))
                            .on_press(cx.listener(|shell, cx, _event: &PressEvent| {
                                shell.presses += 1;
                                cx.notify();
                            })),
                    )
            })
        })
    }

    let mut app = desktop(nsh_engine::Root::of::<Syncer>());
    app.wait_for("text:presses:0")?;
    app.wait_for("text:closed")?;
    app.press("id:press")?;
    app.wait_for("text:presses:1")?;
    app.wait_for("text:closed")?;
    app.press("id:press")?;
    app.wait_for("text:presses:2")?;
    app.wait_for("text:open")?;
    Ok(())
}

fn y(app: &nsh_testing::Headless, selector: &str) -> f32 {
    app.screen()
        .layout(selector)
        .expect("the selector parses")
        .unwrap_or_else(|| panic!("{selector} is on screen"))
        .bounds
        .origin
        .y
        .0
}

/// 整页重画不会把页面「重置」：nsh 的核心按位置和类型把新元素对回旧节点，所以
/// 输入框还是原来那个（节点号、里面的字、键盘焦点都在），滚动位置也不丢。
/// 页面模型靠这一点才站得住，nsh 升级时这条红了要先查这里。
#[test]
fn a_whole_page_rerender_keeps_the_input_and_the_scroll_position() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:query")?;
    let query = app.screen().id("id:query").map_err(|error| error.to_string())?;
    let top = y(&app, "id:row-40");
    app.scroll("id:scroller", Points(100.0))?;
    assert_eq!(y(&app, "id:row-40"), top - 100.0);
    // 打第一个字就触发整页重画（on_change → notify）。
    app.type_text("id:query", "a")?;
    app.wait_for("text:len:1")?;
    assert_eq!(app.screen().id("id:query").map_err(|error| error.to_string())?, query);
    assert_eq!(y(&app, "id:row-40"), top - 100.0, "the scroll offset survives");
    // 焦点还在输入框里：走焦点的按键接着写进去。
    app.press_keys(&["b"])?;
    app.wait_for("text:len:2")?;
    assert_eq!(
        app.screen().input_text("id:query").map_err(|error| error.to_string())?,
        Some("ab")
    );
    // 和输入无关的改动（按一下按钮）重画后，输入框和滚动位置照旧。
    app.press("id:bump")?;
    app.wait_for("text:count:1")?;
    assert_eq!(y(&app, "id:row-40"), top - 100.0);
    assert_eq!(
        app.screen().input_text("id:query").map_err(|error| error.to_string())?,
        Some("ab")
    );
    Ok(())
}

fn node_id(app: &nsh_testing::Headless, selector: &str) -> Result<u32, String> {
    app.screen().id(selector).map_err(|error| error.to_string())
}

/// 同一轮里连着来的几个按键都落进输入框。每个键都让整页重画一轮，上一轮的监听器要
/// 活到新一轮提交，第二个键才有人接（见 [`super::repaint`]）。
#[test]
fn keystrokes_arriving_in_one_turn_all_land_though_each_repaints_the_page() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:query")?;
    app.type_text("id:query", "abcd")?;
    app.wait_for("text:len:4")?;
    assert_eq!(
        app.screen().input_text("id:query").map_err(|error| error.to_string())?,
        Some("abcd")
    );
    app.type_text("id:query", "ef")?;
    app.wait_for("text:len:6")?;
    // 并排挂着的子状态视图里的输入框连着打也照样。
    app.type_text("id:panel-input", "gh")?;
    assert_eq!(
        app.screen()
            .input_text("id:panel-input")
            .map_err(|error| error.to_string())?,
        Some("gh")
    );
    Ok(())
}

/// 监听器里起的任务归页面：监听器自己让页面重画、之后页面又重画几轮，任务照常跑完。
#[test]
fn a_task_started_from_a_listener_outlives_the_page_repainting() -> Result<(), String> {
    let done = DONE.open();
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:start")?;
    app.press("id:start")?;
    for _ in 0..3 {
        app.press("id:bump")?;
    }
    app.wait_for("text:count:3")?;
    assert_eq!(
        Post::next_matching(&done, "the task", |word| *word == "done"),
        "done"
    );
    app.wait_for("text:count:4")?;
    Ok(())
}

/// 不经监听器起的任务也归页面：原生按压处理器里（确认卡的「确定」经 `cx.update` 跑
/// `commit`）起的任务，不跟着处理器所在的那一轮渲染被清。任务若挂在那一轮的 owner 下，
/// 处理器一返回、页面一重画它就被丢掉——删除卡组按了「确定」什么都没发生，就是这么来的。
#[test]
fn a_task_started_outside_a_listener_belongs_to_the_page_too() -> Result<(), String> {
    let done = RAW.open();
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:start-raw")?;
    app.press("id:start-raw")?;
    assert_eq!(Post::next(&done, "the task"), "raw");
    app.wait_for("text:count:1")?;
    Ok(())
}

/// 后台任务回来时在 `update` 里 `notify`（`domain_task::run` 的回调就是这个形状）：
/// 重画等这一次返回、页面放开以后才跑。任务是引擎直接轮询的，外面没有更新轮，没有
/// [`Cx::holding`] 那一层的话这里第一个 `notify` 就让视图当场重跑、再借一次页面。
#[test]
fn a_task_notifying_inside_update_repaints_once_the_page_is_released() -> Result<(), String> {
    let done = INSIDE.open();
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:start-inside")?;
    app.press("id:start-inside")?;
    assert_eq!(Post::next(&done, "the task"), "inside");
    app.wait_for("text:count:1")?;
    Ok(())
}

/// 页面重画时，页面自己的输入框和并排挂着的子状态视图的输入框都还是原来那个节点
/// （字、焦点都在）；套在页面渲染函数里的子状态视图则跟着页面重来——所以带输入框、
/// 带滚动位置的子状态要并排挂（[`crate::shell::PageHost::view`]、`layer_view`），
/// 别套在别的渲染函数里。
#[test]
fn a_child_view_nested_in_a_render_is_remade_with_it_but_a_sibling_stays() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Counter>());
    app.wait_for("id:dialog-input")?;
    let query = node_id(&app, "id:query")?;
    let panel = node_id(&app, "id:panel-input")?;
    let nested = node_id(&app, "id:dialog-input")?;
    app.press("id:bump")?;
    app.wait_for("text:count:1")?;
    assert_eq!(node_id(&app, "id:query")?, query);
    assert_eq!(node_id(&app, "id:panel-input")?, panel);
    assert_ne!(
        node_id(&app, "id:dialog-input")?,
        nested,
        "a child view nested in the page's render is remade with it"
    );
    // 并排挂着的那个：连着打字不丢。
    app.type_text("id:panel-input", "xy")?;
    assert_eq!(
        app.screen()
            .input_text("id:panel-input")
            .map_err(|error| error.to_string())?,
        Some("xy")
    );
    Ok(())
}

    #[derive(Default)]
    struct Rows {
        items: Vec<String>,
        pressed: Vec<String>,
    }

    #[component]
    fn Listed() -> impl IntoElement {
        let page = Cx::live(Rows {
            items: (0..200).map(|at| format!("row {at}")).collect(),
            pressed: Vec::new(),
        });
        test_support::window(move || rows_view(&page))
    }

    /// 一列行，行的 `test id` 是 `{prefix}-{下标}`，按一下记进页面的 `pressed`。
    ///
    /// 格子的内容只建一次：格子回收去显示别的行时引擎只重跑读了 `at.index()` 的绑定，
    /// 所以整行包在 `dynamic` 里、下标在里面读（在闭包里直接取 `at.index()` 的行滚过
    /// 一屏之后内容就停在最初那一行）。
    fn rows(prefix: &'static str, items: Rc<Vec<String>>, cx: &Cx<Rows>) -> List {
        // 行闭包要活过这次渲染：句柄先克隆一份再 move 进去。
        let cx = cx.clone();
        list(items.len(), move |at: Position| {
            let items = items.clone();
            let cx = cx.clone();
            dynamic(move || {
                let index = at.index();
                view()
                    .test_id(&format!("{prefix}-{index}"))
                    .h(px(20.0))
                    .px_2()
                    .child(text(items[index].clone()))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        page.pressed.push(format!("{prefix}-{index}"));
                        cx.notify();
                    }))
            })
        })
        .estimated_item_size(px(20.0))
    }

    /// 同一列行摆两次：`list` 自己当滚动容器，和放进外层 `crate::chrome::scroller()`；外面两个按钮改数据。
    fn rows_view(page: &Cx<Rows>) -> AnyElement {
        page.view(|page, cx| {
            let items = Rc::new(page.items.clone());
            view()
                .flex()
                .flex_col()
                .child(
                    view()
                        .test_id("rewrite")
                        .px_2()
                        .py_1()
                        .child(text("rewrite"))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.items[10] = "changed".to_owned();
                            cx.notify();
                        })),
                )
                .child(
                    view()
                        .test_id("truncate")
                        .px_2()
                        .py_1()
                        .child(text("truncate"))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.items.truncate(5);
                            cx.notify();
                        })),
                )
                .child(rows("own", items.clone(), cx).test_id("own-host").h(px(120.0)))
                .child(
                    crate::chrome::scroller()
                        .test_id("nested-host")
                        .h(px(120.0))
                        .child(rows("nested", items, cx).viewport(ListViewport::Parent)),
                )
                .child(
                    text(format!("pressed:{}", page.pressed.join(","))).test_id("pressed"),
                )
                .into_element()
        })
    }

    /// 渲染函数里的 `list(count, |at| row)`，两种摆法一个样：只搭视口附近的行；页面每重画
    /// 一轮它跟着重搭，行读的是页面此刻的数据；滚动位置和行上的监听器过了重画还在。
    #[test]
    fn a_list_in_a_page_view_follows_the_page_and_keeps_its_scroll() -> Result<(), String> {
        let mut app = desktop(nsh_engine::Root::of::<Listed>());
        app.wait_for("text:row 0")?;
        let mut pressed = Vec::new();
        for (host, prefix) in [("own-host", "own"), ("nested-host", "nested")] {
            assert!(
                app.screen().layout(&format!("id:{prefix}-100"))?.is_none(),
                "{host}: rows far from the viewport are not built"
            );
            app.scroll(&format!("id:{host}"), Points(200.0))?;
            let before = y(&app, &format!("id:{prefix}-10"));
            app.press(&format!("id:{prefix}-10"))?;
            pressed.push(format!("{prefix}-10"));
            app.wait_for(&format!("text:pressed:{}", pressed.join(",")))?;
            assert_eq!(
                y(&app, &format!("id:{prefix}-10")),
                before,
                "{host}: the scroll offset survives the repaint"
            );
            app.press(&format!("id:{prefix}-11"))?;
            pressed.push(format!("{prefix}-11"));
            app.wait_for(&format!("text:pressed:{}", pressed.join(",")))?;
            // 回收来的格子跟着换行：滚过一屏之后，窗口里新来的 16 行是它自己的内容，按一下
            // 记的也是 16；被回收走的头几行不再挂在树上。
            app.wait_for(&format!("id:{prefix}-16"))?;
            assert!(
                app.screen().layout(&format!("id:{prefix}-0"))?.is_none(),
                "{host}: a recycled cell no longer answers to the row it showed first"
            );
            app.press(&format!("id:{prefix}-16"))?;
            pressed.push(format!("{prefix}-16"));
            app.wait_for(&format!("text:pressed:{}", pressed.join(",")))?;
        }
        // 行按页面此刻的数据重搭。
        app.press("id:rewrite")?;
        app.wait_for("text:changed")?;
        // 行数跟着变。
        app.press("id:truncate")?;
        app.wait_for_gone("id:own-10", Duration::from_secs(5))?;
        app.wait_for_gone("id:nested-10", Duration::from_secs(5))?;
        assert!(app.screen().layout("id:own-4")?.is_some(), "the first rows stay");
        assert!(app.screen().layout("id:nested-4")?.is_some(), "the first rows stay");
        Ok(())
    }
