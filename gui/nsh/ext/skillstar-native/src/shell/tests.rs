//! 壳的无头测试：页面常驻不重置、换页、弹窗层与拖动区、任务卡、退出确认、按键路由、
//! 菜单快捷键在壳重画之后还活着、语言和偏好的同步、窗口控件让位的几何。
//!
//! 夹具是两个假页面（[`Host`]）加一个可选的假设置页：它们照 [`PageHost`] 回答壳，把自己
//! 渲染了几次、被问了什么键经 [`LOG`] 报给测试线程；壳上的动作（关窗、退出、发事件）由
//! 假页面里的按钮触发。

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use nsh_base::input;
use nsh_core::{desktop::CloseReason, geometry::Points, prelude::*};

use super::{PageSlot, Shell, host::Modal, host::PageHost};
use crate::{
    caption,
    desktop_shell::Job,
    events::ShellEvent,
    gui_prefs::GuiPrefs,
    i18n::Locale,
    nav::PageId,
    page::Cx,
    test_support::{Post, desktop, self},
};

static LOG: Post<String> = Post::new();

fn say(what: impl Into<String>) {
    LOG.send(what.into());
}

/// 此刻已经报上来的全部消息（留一小会儿，让引擎把最后一帧的消息送出来）。
fn heard(log: &Receiver<String>) -> Vec<String> {
    std::thread::sleep(Duration::from_millis(90));
    let mut all = Vec::new();
    while let Ok(line) = log.try_recv() {
        all.push(line);
    }
    all
}

/// 这些测试共用一个 [`LOG`]：一次只跑一个。挂着会往 [`LOG`] 报的假页面（[`Harness`] 一族）的
/// 用例都要拿，读不读日志都一样——不拿的话它头一帧报的那几条会落进同时在跑、正读日志的那条
/// 用例里（Windows 运行器上每条起得慢，撞得上）。
fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 一直读到 `until` 那条出现（最多五秒），返回读到的全部消息。
fn heard_until(log: &Receiver<String>, until: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut all = Vec::new();
    loop {
        all.extend(heard(log));
        if all.iter().any(|line| until(line)) {
            return Ok(all);
        }
        if Instant::now() > deadline {
            return Err(format!("never heard it; heard {all:?}"));
        }
    }
}

fn count(heard: &[String], line: &str) -> usize {
    heard.iter().filter(|heard| heard.as_str() == line).count()
}

/// 等到 `check` 成立（最多五秒）。
pub(super) fn wait_until(what: &str, mut check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if check()? {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err(format!("{what}: never happened"));
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// 在屏上、没被藏起来。
pub(super) fn shown(app: &nsh_testing::Headless, selector: &str) -> Result<bool, String> {
    Ok(app
        .screen()
        .layout(selector)?
        .is_some_and(|layout| !layout.hidden && layout.bounds.size.width.0 > 0.0))
}

/// 在屏上的那块地方；不在屏上是错的。
fn bounds(
    app: &nsh_testing::Headless,
    selector: &str,
) -> Result<nsh_core::geometry::Bounds<Points>, String> {
    Ok(app
        .screen()
        .layout(selector)?
        .ok_or_else(|| format!("{selector} is not on screen"))?
        .bounds)
}

fn width(app: &nsh_testing::Headless, selector: &str) -> Result<f32, String> {
    Ok(bounds(app, selector)?.size.width.0)
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.05
}

/// 一个假页面：一个输入框、几个按钮，和它对壳的回答。
#[derive(Default)]
struct Fake {
    name: &'static str,
    query: String,
    modal: Modal,
    menu_open: bool,
    jobs: Vec<Job>,
    renders: Rc<Cell<u32>>,
}

/// 壳的句柄在壳建好之后才补进来（页面先于壳存在）。
pub(super) type ShellSlot = Rc<RefCell<Option<Cx<Shell>>>>;

struct Host {
    page: Cx<Fake>,
    shell: ShellSlot,
}

impl Host {
    fn new(name: &'static str, shell: &ShellSlot) -> Self {
        Self {
            page: Cx::live(Fake {
                name,
                ..Fake::default()
            }),
            shell: shell.clone(),
        }
    }
}

/// 假页面上一个按钮：按下时在页面上跑 `act`。
fn page_button(
    id: String,
    cx: &Cx<Fake>,
    act: impl Fn(&mut Fake, &Cx<Fake>) + Clone + 'static,
) -> AnyElement {
    view()
        .test_id(&id)
        .px(px(8.0))
        .py(px(2.0))
        .border_1()
        .child(text(id))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| act(page, cx)))
        .into_element()
}

/// 假页面上一个按钮：按下时在壳上跑 `act`。
pub(super) fn shell_button(id: &'static str, shell: &ShellSlot, act: fn(&mut Shell, &Cx<Shell>)) -> AnyElement {
    let shell = shell.clone();
    view()
        .test_id(id)
        .px(px(8.0))
        .py(px(2.0))
        .border_1()
        .child(text(id))
        .on_press(move |_event: &PressEvent| {
            if let Some(shell) = shell.borrow().clone() {
                shell.with(act);
            }
        })
        .into_element()
}

impl PageHost for Host {
    fn view(&self) -> AnyElement {
        let shell = self.shell.clone();
        self.page.view(move |page, cx| {
            page.renders.set(page.renders.get() + 1);
            say(format!("{}:render", page.name));
            let theme = if crate::theme::mode().get().is_light() {
                "light"
            } else {
                "dark"
            };
            view()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(text(format!("{}-theme-{theme}", page.name)))
                .child(
                    input()
                        .test_id(&format!("{}-input", page.name))
                        .value(page.query.clone())
                        .on_change(cx.listener(|page, cx, text: &str| {
                            say(format!("{}:change:{}", page.name, text));
                            page.query = text.to_owned();
                            cx.notify();
                        })),
                )
                .child(
                    view()
                        .flex()
                        .gap(px(4.0))
                        .child(page_button(format!("{}-menu", page.name), cx, |page, cx| {
                            page.menu_open = true;
                            cx.notify();
                        }))
                        .child(page_button(format!("{}-modal", page.name), cx, |page, cx| {
                            page.modal = Modal::Window;
                            cx.notify();
                        }))
                        .child(page_button(format!("{}-pane", page.name), cx, |page, cx| {
                            page.modal = Modal::Pane;
                            cx.notify();
                        }))
                        .child(page_button(format!("{}-job", page.name), cx, |page, cx| {
                            page.jobs.push(Job {
                                id: "import".into(),
                                title: "Importing skills".into(),
                                cancellable: true,
                                ..Job::default()
                            });
                            cx.notify();
                        }))
                        .child(page_button(format!("{}-emit", page.name), cx, |_page, cx| {
                            // 页面的监听器里发事件：此刻页面被独占着，壳只能先收下、回头再处理。
                            cx.emit(ShellEvent::SelectPage(PageId::Marketplace));
                        }))
                        .child(page_button(format!("{}-import", page.name), cx, |_page, cx| {
                            // 市场页的「导入」：带着来源请技能页打开导入弹窗。
                            cx.emit(ShellEvent::RequestImportSource(
                                crate::events::ImportSourceRequest {
                                    input: "npx skills add owner/repo".into(),
                                    auto_scan: false,
                                },
                            ));
                        }))
                        .child(page_button(format!("{}-prefs", page.name), cx, |_page, cx| {
                            // 设置页存了偏好之后的那条事件：语言换成英文。
                            cx.emit(ShellEvent::PrefsChanged(GuiPrefs {
                                language: "en".to_string(),
                                ..GuiPrefs::default()
                            }));
                        }))
                        .child(page_button(format!("{}-toast", page.name), cx, |_page, _cx| {
                            // 页面往通知通道里发一条提示（引擎线程上，和产品里一样）。
                            crate::events::toast("from channel", crate::events::ToastTone::Info);
                        })),
                )
                .child(
                    view()
                        .flex()
                        .gap(px(4.0))
                        .child(shell_button(
                            "close-window",
                            &shell,
                            |shell, cx| shell.close_pressed(CloseReason::CloseButton, cx),
                        ))
                        .child(shell_button("quit", &shell, |shell, cx| shell.quit_requested(cx)))
                        // 把主窗带回屏上的落点、拨「Dock 图标」开关（`shell::show_main` 认的是
                        // 产品入口那个壳，测试里直接调它调的那一步）。
                        .child(shell_button("reveal-window", &shell, |shell, _cx| {
                            shell.reveal_main()
                        }))
                        .child(shell_button("dock-switch", &shell, |shell, cx| {
                            shell.prefs.dock_icon = !shell.prefs.dock_icon;
                            cx.notify();
                        }))
                )
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.page.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        let name = self.page.read(|page| page.name);
        say(format!("{name}:locale:{}", locale.tag()));
    }

    fn modal(&self) -> Modal {
        self.page.read(|page| page.modal)
    }

    fn layer_view(&self) -> AnyElement {
        self.page.view(|page, cx| {
            let mode = crate::theme::mode().get();
            let inner = view()
                .test_id("page-layer")
                .absolute()
                .inset_0()
                .bg(crate::theme::Token::Card.color(mode))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.modal = Modal::None;
                    cx.notify();
                }))
                .child(text(format!("{}-layer", page.name)).p(px(20.0)))
                .into_element();
            match page.modal {
                Modal::None => None,
                Modal::Window => Some(inner),
                Modal::Pane => Some(super::workspace::pane_layer(inner).into_element()),
            }
        })
    }

    fn corner_cards(&self) -> Vec<AnyElement> {
        self.page.read(|page| {
            page.jobs
                .iter()
                .map(|job| {
                    view()
                        .test_id(&format!("{}-card", page.name))
                        .h(px(24.0))
                        .child(text(job.title.clone()))
                        .into_element()
                })
                .collect()
        })
    }

    fn jobs(&self) -> Vec<Job> {
        self.page.read(|page| page.jobs.clone())
    }

    fn cancel_jobs(&self) {
        self.page.update(|page| {
            page.jobs.clear();
            let name = page.name;
            say(format!("{name}:cancelled"));
        });
        self.page.notify();
    }

    fn will_exit(&self) {
        let name = self.page.read(|page| page.name);
        say(format!("{name}:will-exit"));
    }

    fn set_active(&self, active: bool) {
        let name = self.page.read(|page| page.name);
        say(format!("{name}:active:{active}"));
    }

    fn key(&self, key: &str, shift: bool) -> bool {
        let handled = self.page.update(|page| {
            let name = page.name;
            say(format!("{name}:key:{key}"));
            match (key, shift) {
                ("escape", false) if page.menu_open => {
                    page.menu_open = false;
                    true
                }
                ("escape", false) if page.modal != Modal::None => {
                    page.modal = Modal::None;
                    true
                }
                ("f", false) => {
                    say(format!("{name}:focus-search"));
                    true
                }
                ("u", true) => {
                    say(format!("{name}:toggle-quota"));
                    true
                }
                _ => false,
            }
        });
        if handled {
            self.page.notify();
        }
        handled
    }
}

/// 假设置页：开始时开着一个小菜单（Esc 先收它）。
#[derive(Default)]
struct Settings {
    submenu_open: bool,
    query: String,
}

struct SettingsHost(Cx<Settings>);

impl PageHost for SettingsHost {
    fn view(&self) -> AnyElement {
        self.0.view(|page, cx| {
            view()
                .flex()
                .flex_col()
                .p(px(20.0))
                .child(text("settings-page"))
                .child(
                    input()
                        .test_id("settings-input")
                        .value(page.query.clone())
                        .on_change(cx.listener(|page, cx, text: &str| {
                            page.query = text.to_owned();
                            cx.notify();
                        })),
                )
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        say(format!("settings:locale:{}", locale.tag()));
    }

    fn prefs_changed(&self, prefs: &GuiPrefs) {
        say(format!("settings:prefs:{}", prefs.language));
    }

    fn set_active(&self, active: bool) {
        say(format!("settings:active:{active}"));
    }

    fn key(&self, key: &str, _shift: bool) -> bool {
        if key == "escape" && self.0.read(|page| page.submenu_open) {
            self.0.update(|page| page.submenu_open = false);
            self.0.notify();
            say("settings:submenu-closed");
            return true;
        }
        false
    }

    fn focus_search(&self) {
        say("settings:focus-search");
    }

    fn show_about(&self) {
        say("settings:about");
    }
}

pub(super) fn english() -> GuiPrefs {
    GuiPrefs {
        language: "en".to_string(),
        ..GuiPrefs::default()
    }
}

/// 在引擎线程上（组件体里）建壳：两个假页面、可选的假设置页；关窗留在后台和退出换成
/// 往 [`LOG`] 报一声。
fn build(prefs: GuiPrefs, insets: Option<nsh_core::geometry::Edges<Points>>, settings: bool) -> Cx<Shell> {
    caption::override_for_tests(insets);
    let slot: ShellSlot = Rc::default();
    let pages = vec![
        PageSlot {
            id: PageId::MySkills,
            host: Rc::new(Host::new("skills", &slot)),
        },
        PageSlot {
            id: PageId::Marketplace,
            host: Rc::new(Host::new("market", &slot)),
        },
    ];
    let settings = settings.then(|| {
        Rc::new(SettingsHost(Cx::live(Settings {
            submenu_open: true,
            ..Settings::default()
        }))) as Rc<dyn PageHost>
    });
    let shell = Cx::live(Shell::new(prefs, pages, settings, None));
    *slot.borrow_mut() = Some(shell.clone());
    shell.update(|shell| {
        shell.on_stow(Rc::new(|| say("stow")));
        shell.on_exit(Rc::new(|| say("exit")));
        shell.on_policy(Rc::new(|policy| say(format!("policy:{policy:?}"))));
    });
    shell
}

/// 把壳的元素树挂进无头主窗（产品入口是 [`super::Shell::tree`] 的同一个调用）。
pub(super) fn mount(shell: &Cx<Shell>) -> nsh_core::element::desktop::Window {
    let shell = shell.clone();
    test_support::window(move || shell.read(|page| Shell::tree(page, &shell)))
}

#[component]
fn Harness() -> impl IntoElement {
    let shell = build(english(), None, false);
    shell.with(Shell::wire);
    mount(&shell)
}

#[component]
fn SettingsHarness() -> impl IntoElement {
    let shell = build(english(), None, true);
    shell.with(Shell::wire);
    mount(&shell)
}

#[component]
fn ChineseHarness() -> impl IntoElement {
    let shell = build(GuiPrefs::default(), None, false);
    shell.with(Shell::wire);
    mount(&shell)
}

#[component]
fn BackgroundHarness() -> impl IntoElement {
    let prefs = GuiPrefs {
        background_run: true,
        ..english()
    };
    let shell = build(prefs, None, false);
    shell.with(Shell::wire);
    mount(&shell)
}

#[component]
fn InsetHarness() -> impl IntoElement {
    let insets = nsh_core::geometry::Edges {
        top: Points(36.0),
        left: Points(72.0),
        right: Points(0.0),
        bottom: Points(0.0),
    };
    let shell = build(english(), Some(insets), false);
    shell.with(Shell::wire);
    mount(&shell)
}

/// 页面常驻：非当前页只是藏起来；切走再切回，输入框还是原来那个、里面的字还在（一轮里
/// 连着打的几个字都在）；壳自己重画（收起侧栏、换页）不带着重画页面。
#[test]
fn pages_stay_mounted_while_the_shell_repaints_around_them() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    assert!(shown(&app, "id:page-container-my_skills")?);
    assert!(
        !shown(&app, "id:page-container-marketplace")?,
        "the other page is hidden"
    );
    let skills = app.screen().id("id:skills-input").map_err(|error| error.to_string())?;
    app.type_text("id:skills-input", "ab")?;
    app.press("id:nav-market")?;
    wait_until("the marketplace page shows", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    assert!(!shown(&app, "id:page-container-my_skills")?);
    app.type_text("id:market-input", "cd")?;
    // 从这里起只让壳自己重画：收起、再展开侧栏，再换回原来那一页。
    let switched = heard(&log);
    let wide = width(&app, "id:page-container-marketplace")?;
    app.press("id:sidebar-collapse")?;
    wait_until("the sidebar collapses", || {
        Ok(width(&app, "id:page-container-marketplace")? > wide + 100.0)
    })?;
    app.press("id:sidebar-collapse")?;
    wait_until("the sidebar expands", || {
        Ok(near(width(&app, "id:page-container-marketplace")?, wide))
    })?;
    assert_eq!(count(&switched, "skills:active:false"), 1, "{switched:?}");
    assert_eq!(count(&switched, "market:active:true"), 1, "{switched:?}");
    app.press("id:nav-skills")?;
    wait_until("the skills page shows again", || {
        shown(&app, "id:page-container-my_skills")
    })?;
    let heard = heard(&log);
    assert_eq!(
        count(&heard, "skills:render"),
        0,
        "the shell repainted (collapse, expand, switch pages) without re-rendering the skills page: {heard:?}"
    );
    assert_eq!(
        count(&heard, "market:render"),
        0,
        "nor the marketplace page: {heard:?}"
    );
    assert_eq!(
        app.screen().id("id:skills-input").map_err(|error| error.to_string())?,
        skills,
        "the input is the same node it was"
    );
    assert_eq!(
        app.screen().input_text("id:skills-input").map_err(|error| error.to_string())?,
        Some("ab")
    );
    assert_eq!(count(&heard, "skills:active:true"), 1, "{heard:?}");
    assert_eq!(count(&heard, "market:active:false"), 1, "{heard:?}");
    Ok(())
}

/// 语言变了要同步到每一页：页面的 `locale` 是各页自己留的副本，壳换了语言得逐页告诉它
/// （只同步设置页和通知带的话，页面停在默认的中文）；没变就不重复同步。
#[test]
fn a_language_change_reaches_every_page() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<ChineseHarness>());
    app.wait_for("id:skills-input")?;
    let first = heard(&log);
    assert_eq!(count(&first, "skills:locale:zh-CN"), 1, "{first:?}");
    assert_eq!(count(&first, "market:locale:zh-CN"), 1, "{first:?}");
    app.press("id:skills-prefs")?;
    let changed = heard_until(&log, |line| line == "market:locale:en")?;
    assert_eq!(count(&changed, "skills:locale:en"), 1, "{changed:?}");
    assert_eq!(count(&changed, "market:locale:en"), 1, "{changed:?}");
    // 之后壳自己重画（收起侧栏）不再同步。
    let wide = width(&app, "id:page-container-my_skills")?;
    app.press("id:sidebar-collapse")?;
    wait_until("the sidebar collapses", || {
        Ok(width(&app, "id:page-container-my_skills")? > wide + 100.0)
    })?;
    let rest = heard(&log);
    assert!(
        !rest.iter().any(|line| line.ends_with(":locale:en")),
        "an unchanged language is not synced again: {rest:?}"
    );
    Ok(())
}

/// 页面在它的监听器里发给壳的事件，壳回头（渲染开头）才处理：换页照常发生，不会撞上
/// 页面正被监听器独占。
#[test]
fn an_event_sent_from_inside_a_page_listener_is_handled_afterwards() -> Result<(), String> {
    let _serial = one_at_a_time();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    app.press("id:skills-emit")?;
    wait_until("the shell switches to the marketplace page", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    Ok(())
}

/// 别的页面请求「带着来源打开导入」（市场页的导入按钮）：弹窗归技能页自己开，「换到
/// 技能页」归壳（Kit 的 `RequestImportSource` → `set_current_page(MySkills)`）。
#[test]
fn an_import_request_switches_to_the_skills_page() -> Result<(), String> {
    let _serial = one_at_a_time();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    app.press("id:nav-market")?;
    wait_until("the shell switches to the marketplace page", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    app.press("id:market-import")?;
    wait_until("the import request switches back to the skills page", || {
        shown(&app, "id:page-container-my_skills")
    })?;
    Ok(())
}

/// 视图菜单的快捷键走应用菜单：菜单项的回调在壳反复重画之后还活着；输入框聚焦时 ⌘B
/// 让给输入框；Esc 和 ⌘F 交给当前页。
#[test]
fn menu_shortcuts_survive_the_shell_repainting() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    app.press_keys(&["mod+2"])?;
    wait_until("⌘2 opens the marketplace page", || {
        shown(&app, "id:page-container-marketplace")
    })?;
    // 壳重画几轮（菜单跟着延迟重设）。
    for _ in 0..2 {
        app.press("id:sidebar-collapse")?;
        std::thread::sleep(Duration::from_millis(60));
    }
    app.press_keys(&["mod+1"])?;
    wait_until("⌘1 comes back to the skills page", || {
        shown(&app, "id:page-container-my_skills")
    })?;
    let wide = width(&app, "id:page-container-my_skills")?;
    app.press_keys(&["mod+b"])?;
    wait_until("⌘B collapses the sidebar", || {
        Ok(width(&app, "id:page-container-my_skills")? > wide + 100.0)
    })?;
    let collapsed = width(&app, "id:page-container-my_skills")?;
    app.type_text("id:skills-input", "x")?;
    std::thread::sleep(Duration::from_millis(120));
    app.press_keys(&["mod+b"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        near(width(&app, "id:page-container-my_skills")?, collapsed),
        "⌘B stays the input's while the input has the focus"
    );
    app.wait_for("text:skills-theme-dark")?;
    app.press_keys(&["mod+shift+l"])?;
    app.wait_for("text:skills-theme-light")?;
    app.press("id:skills-menu")?;
    app.press_keys(&["mod+f"])?;
    wait_until("⌘F reaches the current page", || {
        Ok(count(&heard(&log), "skills:focus-search") == 1)
    })?;
    app.press_keys(&["mod+shift+u"])?;
    wait_until("⌘⇧U reaches the page's quota toggle", || {
        Ok(count(&heard(&log), "skills:toggle-quota") == 1)
    })?;
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the page's menu", || {
        Ok(count(&heard(&log), "skills:key:escape") >= 1)
    })?;
    Ok(())
}

/// 压住整窗的页内弹窗：层挂在壳根上、窗口拖动区让位、导航键不在弹窗背后换页；Esc 交给页面收，收完都回来。只盖面板的那一层裁到面板里，侧栏照常留着。（通知带那一层让不让位要带真通知带才看得出，在通知带的测试里。）
#[test]
fn a_window_modal_takes_over_the_root_until_the_page_closes_it() -> Result<(), String> {
    let _serial = one_at_a_time();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    assert!(shown(&app, "id:shell-top-drag")?);
    app.press("id:skills-modal")?;
    app.wait_for("id:page-layer")?;
    assert!(!shown(&app, "id:shell-top-drag")?, "no drag strips under a modal");
    app.press_keys(&["mod+2"])?;
    std::thread::sleep(Duration::from_millis(120));
    assert!(
        shown(&app, "id:page-container-my_skills")?,
        "navigation keys do nothing behind a modal"
    );
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the modal", || Ok(!shown(&app, "id:page-layer")?))?;
    assert!(shown(&app, "id:shell-top-drag")?);

    app.press("id:skills-pane")?;
    app.wait_for("id:page-layer")?;
    let pane = bounds(&app, "id:page-layer")?;
    assert!(near(pane.origin.x.0, 196.0), "{:?}", pane);
    assert!(near(pane.origin.y.0, 8.0), "{:?}", pane);
    assert!(near(pane.size.width.0, 1082.0), "{:?}", pane);
    assert!(shown(&app, "id:shell-top-drag")?, "the sidebar stays draggable");
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the pane modal", || Ok(!shown(&app, "id:page-layer")?))?;
    Ok(())
}

/// 页面的任务卡落在右上角的任务卡栏里；有能取消的任务时退出先问：取消之后再退照旧先问，
/// 确认了才中断任务、退出。
#[test]
fn corner_cards_show_and_quitting_with_running_jobs_asks_first() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:skills-input")?;
    assert!(!shown(&app, "id:job-band")?);
    app.press("id:skills-job")?;
    app.wait_for("id:skills-card")?;
    let card = bounds(&app, "id:skills-card")?;
    let band = bounds(&app, "id:job-band")?;
    assert!(near(band.origin.x.0, 1286.0 - 8.0 - 12.0 - 320.0), "{:?}", band);
    assert!(near(card.origin.x.0, band.origin.x.0), "{:?}", card);
    assert!(near(band.origin.y.0, 8.0 + 40.0 + 12.0), "{:?}", band);

    app.press("id:quit")?;
    app.wait_for("id:confirm")?;
    app.wait_for("text:/Cancel active task and quit/")?;
    assert!(!heard(&log).iter().any(|line| line == "exit"));
    app.press("id:confirm-cancel")?;
    wait_until("the card closes", || Ok(!shown(&app, "id:confirm")?))?;
    std::thread::sleep(Duration::from_millis(90));
    app.press("id:quit")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    let exit = heard_until(&log, |line| line == "exit")?;
    // 先中断各页的任务，再退出。
    let left_at = exit
        .iter()
        .position(|line| line == "exit")
        .ok_or_else(|| format!("no exit in {exit:?}"))?;
    assert_eq!(count(&exit, "skills:cancelled"), 1, "{exit:?}");
    assert!(
        exit[..left_at].contains(&"skills:cancelled".to_string()),
        "the page was told to cancel its job before the app left: {exit:?}"
    );
    // 退出之前各页先收掉手里该收的东西（账号页在这里取消还在进行的授权登录）。
    let tidied_at = exit
        .iter()
        .position(|line| line == "skills:will-exit")
        .ok_or_else(|| format!("no will-exit in {exit:?}"))?;
    assert!(
        tidied_at < left_at,
        "pages tidy up before the app leaves: {exit:?}"
    );
    wait_until("the card is gone", || Ok(!shown(&app, "id:confirm")?))?;
    Ok(())
}

/// 开了「关窗后留在后台」：关窗只把主窗收起来，任务再多也不问；应用菜单的退出照旧先问。
#[test]
fn closing_the_window_only_stows_it_while_background_run_is_on() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<BackgroundHarness>());
    app.wait_for("id:skills-input")?;
    app.press("id:skills-job")?;
    app.wait_for("id:skills-card")?;
    app.press("id:close-window")?;
    assert_eq!(
        Post::next_matching(&log, "the stow", |line| line == "stow"),
        "stow"
    );
    assert!(!heard(&log).iter().any(|line| line == "exit"));
    assert!(!shown(&app, "id:confirm")?);
    app.press("id:quit")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    assert_eq!(Post::next_matching(&log, "the exit", |line| line == "exit"), "exit");
    Ok(())
}

/// macOS 的 Dock 图标跟着主窗走：后台运行下关窗收起主窗，开关开着就把图标收走（切到
/// `Accessory`）；把主窗带回屏上先放回去。开关关着时两头都不动策略，拨开关才动。
#[test]
fn the_dock_icon_follows_the_main_window() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<BackgroundHarness>());
    app.wait_for("id:skills-input")?;
    let _ = heard(&log);
    // 开关开着、开着后台运行：关窗收起主窗并摘掉图标。
    app.press("id:close-window")?;
    let lines = heard_until(&log, |line| line == "policy:Accessory")?;
    assert_eq!(lines, vec!["stow", "policy:Accessory"]);
    assert!(!heard(&log).iter().any(|line| line == "exit"));
    // 再关一次没有新动作（主窗已经收着）；带回主窗放回图标。
    app.press("id:close-window")?;
    assert_eq!(heard_until(&log, |line| line == "stow")?, vec!["stow"]);
    app.press("id:reveal-window")?;
    assert_eq!(heard_until(&log, |line| line == "policy:Regular")?, vec!["policy:Regular"]);
    // 带回之后又带一次：没有新动作。
    app.press("id:reveal-window")?;
    assert!(heard(&log).is_empty());
    // 拨开关：关掉立刻摘掉，开回来立刻放回。
    app.press("id:dock-switch")?;
    assert_eq!(heard_until(&log, |line| line == "policy:Accessory")?, vec!["policy:Accessory"]);
    // 开关关着时关窗：照常收起主窗，但不碰图标。
    app.press("id:close-window")?;
    assert_eq!(heard_until(&log, |line| line == "stow")?, vec!["stow"]);
    app.press("id:reveal-window")?;
    assert!(heard(&log).is_empty());
    app.press("id:dock-switch")?;
    assert_eq!(heard_until(&log, |line| line == "policy:Regular")?, vec!["policy:Regular"]);
    Ok(())
}

/// 设置弹窗：打开后设置页可见；设置页里还开着小菜单时 Esc 先收它；再按才关弹窗。⌘, 打开、
/// 关闭按钮和 ⌘⇧U 关；`/` 把焦点交给设置页的搜索。语言和偏好只在变了的时候同步一次。
#[test]
fn the_settings_overlay_opens_closes_and_lets_the_page_answer_escape_first() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<SettingsHarness>());
    app.wait_for("id:skills-input")?;
    let first = heard(&log);
    assert_eq!(count(&first, "settings:locale:en"), 1, "{first:?}");
    assert_eq!(count(&first, "settings:prefs:en"), 1, "{first:?}");
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    wait_until("the settings page shows", || shown(&app, "id:settings-input"))?;
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the settings page's own menu first", || {
        Ok(count(&heard(&log), "settings:submenu-closed") == 1)
    })?;
    assert!(shown(&app, "id:settings-dialog")?, "the overlay stays");
    app.press_keys(&["escape"])?;
    wait_until("the second Esc closes the overlay", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;

    app.press_keys(&["mod+,"])?;
    app.wait_for("id:settings-dialog")?;
    app.press_keys(&["/"])?;
    wait_until("`/` focuses the settings search", || {
        Ok(count(&heard(&log), "settings:focus-search") == 1)
    })?;
    app.press("id:settings-close")?;
    wait_until("the close button closes the overlay", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    app.press_keys(&["mod+,"])?;
    app.wait_for("id:settings-dialog")?;
    app.press_keys(&["mod+shift+u"])?;
    wait_until("⌘⇧U closes the overlay", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    let all = heard(&log);
    assert_eq!(count(&all, "settings:locale:en"), 0, "{all:?}");
    assert_eq!(count(&all, "settings:prefs:en"), 0, "{all:?}");
    Ok(())
}

/// 设置弹窗开着的时候键盘离不开它（Kit `settings_keeps_keyboard_focus_off_the_workspace`）：
/// Tab、Shift+Tab 来回走多少步，打字都落不到弹窗背后页面的输入框上，背后的按钮也没被按；
/// Esc 照旧关弹窗。nsh 里读不到「焦点在谁身上」，所以拿后果来钉。
#[test]
fn the_settings_dialog_keeps_the_keyboard_off_the_workspace() -> Result<(), String> {
    let _serial = one_at_a_time();
    let log = LOG.open();
    let mut app = desktop(nsh_engine::Root::of::<SettingsHarness>());
    app.wait_for("id:skills-input")?;
    app.press("id:sidebar-settings")?;
    app.wait_for("id:settings-dialog")?;
    wait_until("the settings page shows", || shown(&app, "id:settings-input"))?;
    let page_events = |lines: &[String]| {
        lines
            .iter()
            .filter(|line| line.starts_with("skills:") && !line.ends_with(":render"))
            .count()
    };
    // `heard` 把已有的报文都收走：之后数到的就是这一路键盘敲出来的。
    page_events(&heard(&log));
    for key in ["tab", "shift+tab"] {
        for _ in 0..14 {
            app.press_key(key)?;
            app.press_char("x")?;
        }
    }
    let typed = app
        .screen()
        .input_text("id:skills-input")
        .map(|value| value.unwrap_or("").is_empty())?;
    assert!(typed, "typing never reaches the page behind the overlay");
    assert_eq!(
        page_events(&heard(&log)),
        0,
        "no control of the page behind is pressed"
    );
    assert!(
        shown(&app, "id:settings-dialog")?,
        "the overlay stays"
    );
    app.press_keys(&["escape"])?;
    app.press_keys(&["escape"])?;
    wait_until("Esc closes the overlay", || {
        Ok(!shown(&app, "id:settings-dialog")?)
    })?;
    Ok(())
}

/// 窗口控件让位：macOS 的红绿灯在左上角时，侧栏顶上垫出一条车道（顶上的拖动区照常整条
/// 铺：红绿灯是系统画在内容之上的按钮，不经过这里）；四条拖动区贴着窗口边和侧栏两侧。无头引擎里没有窗口控件，这里摆一个。
#[test]
fn the_drag_strips_follow_the_window_controls() -> Result<(), String> {
    let _serial = one_at_a_time();
    let mut app = desktop(nsh_engine::Root::of::<InsetHarness>());
    app.wait_for("id:skills-input")?;
    let top = bounds(&app, "id:shell-top-drag")?;
    assert!(near(top.origin.x.0, 0.0) && near(top.origin.y.0, 0.0), "{:?}", top);
    assert!(near(top.size.width.0, 1286.0), "{:?}", top);
    assert!(near(top.size.height.0, 8.0), "{:?}", top);
    let lane = bounds(&app, "id:sidebar-top-drag")?;
    // 26.5 pt：引擎把量取整到整像素。
    assert!(
        near(lane.size.height.0, 27.0) || near(lane.size.height.0, 26.0),
        "{lane:?}"
    );
    let left = bounds(&app, "id:shell-left-drag")?;
    assert!(near(left.origin.x.0, 0.0) && near(left.origin.y.0, 8.0), "{:?}", left);
    assert!(near(left.size.height.0, 40.0 + 24.0), "{:?}", left);
    let rail = bounds(&app, "id:shell-rail-drag")?;
    assert!(near(rail.origin.x.0, 8.0 + 180.0), "{:?}", rail);
    let right = bounds(&app, "id:shell-right-drag")?;
    assert!(near(right.origin.x.0, 1286.0 - 8.0), "{:?}", right);
    Ok(())
}

/// `Shell::band_hidden`，不在本测试的范围。
mod band_yield {
    use super::*;
    use crate::{
        events::{ToastRequest, ToastTone},
        notice_band_view::NoticeBandView,
    };

    fn pinned_request() -> ToastRequest {
        ToastRequest {
            tone: ToastTone::Error,
            message: "band-pinned".into(),
            replace_key: None,
            pinned: true,
            action: None,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        }
    }

    /// 带真通知带的壳：钉住的通知在组件体里先显示出来（不会自己走），其余和
    /// [`Harness`] 一样。
    #[component]
    fn BandHarness() -> impl IntoElement {
        let band = Cx::live(NoticeBandView::new());
        band.with(|band, cx| band.display(&pinned_request(), cx));
        let slot: ShellSlot = Rc::default();
        let pages = vec![
            PageSlot {
                id: PageId::MySkills,
                host: Rc::new(Host::new("skills", &slot)),
            },
            PageSlot {
                id: PageId::Marketplace,
                host: Rc::new(Host::new("market", &slot)),
            },
        ];
        let shell = Cx::live(Shell::new(english(), pages, None, Some(band)));
        *slot.borrow_mut() = Some(shell.clone());
        shell.with(Shell::wire);
        mount(&shell)
    }

    /// 带一条空通知带的壳（提示经通知通道进来才出），其余和 [`BandHarness`] 一样。
    #[component]
    fn LiveBandHarness() -> impl IntoElement {
        let band = Cx::live(NoticeBandView::new());
        let slot: ShellSlot = Rc::default();
        let pages = vec![PageSlot {
            id: PageId::MySkills,
            host: Rc::new(Host::new("skills", &slot)),
        }];
        let shell = Cx::live(Shell::new(english(), pages, None, Some(band)));
        *slot.borrow_mut() = Some(shell.clone());
        shell.with(Shell::wire);
        mount(&shell)
    }

    /// 页面发到通知通道里的提示进得了壳：带子出来、第一行是那条提示。（Kit
    /// `shell_smoke::shell_receives_a_toast_from_the_notify_channel`）
    #[test]
    fn a_toast_from_the_notify_channel_shows_in_the_band() -> Result<(), String> {
        let _serial = one_at_a_time();
        let mut app = desktop(nsh_engine::Root::of::<LiveBandHarness>());
        app.wait_for("id:skills-toast")?;
        assert!(
            !shown(&app, "id:notice-band")?,
            "no band before anything is sent"
        );
        app.press("id:skills-toast")?;
        wait_until("the toast reaches the band", || {
            Ok(shown(&app, "id:notice-band")? && shown(&app, "id:notice-row-1")?)
        })?;
        app.wait_for("text:from channel")?;
        Ok(())
    }

    /// 被藏起来的读数：壳藏通知带是 `visibility:hidden`，无头引擎把这样的元素整个
    /// 从布局树里拿掉（`layout` 返回 `None`），所以「不在屏上」也算藏。
    fn obscured(app: &nsh_testing::Headless, selector: &str) -> Result<bool, String> {
        Ok(app
            .screen()
            .layout(selector)?
            .is_none_or(|layout| layout.hidden))
    }

    /// 带真通知带和设置页的壳：通知带先显示一条钉住的通知。
    #[component]
    fn BandSettingsHarness() -> impl IntoElement {
        let band = Cx::live(NoticeBandView::new());
        band.with(|band, cx| band.display(&pinned_request(), cx));
        let pages = vec![PageSlot {
            id: PageId::MySkills,
            host: Rc::new(Host::new("skills", &Rc::default())),
        }];
        let settings = Rc::new(SettingsHost(Cx::live(Settings {
            submenu_open: false,
            ..Settings::default()
        }))) as Rc<dyn PageHost>;
        let shell = Cx::live(Shell::new(english(), pages, Some(settings), Some(band)));
        shell.with(Shell::wire);
        mount(&shell)
    }

    /// 设置弹窗开着时通知带照常出、画在弹窗之上（和 Kit 一致）：工作区里那一份让位，弹窗里
    /// 那一份在屏上；弹窗关掉后工作区那一份回来。
    #[test]
    fn the_notice_band_stays_on_top_of_the_settings_dialog() -> Result<(), String> {
        let _serial = one_at_a_time();
        let mut app = desktop(nsh_engine::Root::of::<BandSettingsHarness>());
        app.wait_for("text:band-pinned")?;
        let at_home = bounds(&app, "id:notice-band")?;
        app.press("id:sidebar-settings")?;
        app.wait_for("id:settings-dialog")?;
        // 弹窗里那一份：宿主在弹窗建出来之后才挂得上，等它上屏。
        wait_until("the band shows above the settings dialog", || {
            Ok(shown(&app, "id:notice-band-above-host")? && shown(&app, "id:notice-band")?)
        })?;
        app.wait_for("text:band-pinned")?;
        // 屏上只有弹窗里那一份（工作区那份让位），位置和工作区里那一份一模一样。
        assert_eq!(
            app.screen().count("id:notice-band")?,
            1,
            "the workspace copy gives way"
        );
        let above = bounds(&app, "id:notice-band")?;
        assert_eq!(above.origin, at_home.origin, "{above:?} vs {at_home:?}");
        assert_eq!(above.size, at_home.size, "{above:?} vs {at_home:?}");
        app.press("id:settings-close")?;
        wait_until("the settings dialog closes", || {
            Ok(!shown(&app, "id:settings-dialog")? && !shown(&app, "id:notice-band-above-host")?)
        })?;
        wait_until("the workspace band comes back", || shown(&app, "id:notice-band"))?;
        Ok(())
    }

    /// 某页报了压住整窗的弹窗：通知带让位（元素被藏起来）；Esc 收掉弹窗后恢复可见、
    /// 文字还在画。
    #[test]
    fn the_notice_band_hides_while_a_window_modal_is_open_and_comes_back() -> Result<(), String> {
        let _serial = one_at_a_time();
        let mut app = desktop(nsh_engine::Root::of::<BandHarness>());
        app.wait_for("text:band-pinned")?;
        assert!(
            !obscured(&app, "id:notice-band")?,
            "the band starts visible"
        );
        app.press("id:skills-modal")?;
        wait_until("the band hides under the modal", || obscured(&app, "id:notice-band"))?;
        app.press_keys(&["escape"])?;
        wait_until("the band comes back after the modal closes", || {
            Ok(!obscured(&app, "id:notice-band")?)
        })?;
        app.wait_for("text:band-pinned")?;
        Ok(())
    }
}
