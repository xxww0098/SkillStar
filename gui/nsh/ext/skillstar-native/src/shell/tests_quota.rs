//! 托盘额度速览窗带着**真页面**的无头测试（账号页装着假桥，[`crate::pages::accounts::tests`]）：
//! 点托盘图标开出一扇贴在图标下面的窗，里面是账号页的额度面板；Esc、⌘⇧U、再点一下图标收
//! 它；点到主窗上它失焦收起，收起后一小会儿内的点击不认；关窗键先问壳。额度入口关着的
//! 时候 ⌘⇧U 退回页内的浮层、图标只是个入口。状态机自己的用例在 [`super::quota`]。

use std::{cell::Cell, rc::Rc, time::Duration};

use nsh_core::{
    PressEvent,
    geometry::{Bounds, Points, px},
    prelude::*,
};
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{
    PageHost, PageSlot, Shell,
    quota::{self, QUOTA_WINDOW_ID},
    tests::{ShellSlot, english, mount, shell_button, shown, wait_until},
};
use crate::{caption, gui_prefs::GuiPrefs, nav::PageId, page::Cx, pages::accounts, test_support};

/// 等一样东西出现、消失最多给这么久。
const GONE: Duration = Duration::from_secs(5);

/// 图标在屏幕右上角（macOS 的菜单栏）：贴着顶边的 24×24。
fn tray_icon() -> Bounds<Points> {
    Bounds::new(point(px(1800.0), px(0.0)), size(px(24.0), px(24.0)))
}

// 壳的时钟（失焦冷却按它算）。测试线程摸不到引擎线程上的 `Rc`，所以记在线程局部里、由
// 页面上的一个按钮拨：冷却走没走由测试说了算，不看真过了多久。
thread_local! {
    static NOW: Cell<u64> = const { Cell::new(1_000) };
}

fn now() -> u64 {
    NOW.with(Cell::get)
}

/// 一个只接点击的按钮。
fn plain_button(id: &'static str) -> AnyElement {
    view()
        .test_id(id)
        .px(px(8.0))
        .py(px(2.0))
        .border_1()
        .child(text(id))
        .on_press(|_event: &PressEvent| {})
        .into_element()
}

/// 技能页那一位置放一个假页面：几个按钮直接在壳上动（托盘点了一下、全局快捷键、⌘⇧U），
/// 一个只接点击的按钮（把键盘交回主窗），一个拨钟的按钮。
struct SkillsHost {
    shell: ShellSlot,
}

impl PageHost for SkillsHost {
    fn view(&self) -> AnyElement {
        let shell = &self.shell;
        view()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(20.0))
            .child(shell_button("tray-click", shell, |shell, cx| {
                shell.tray_clicked(Some(tray_icon()), cx)
            }))
            .child(shell_button("shortcut", shell, |shell, cx| {
                shell.quota_shortcut(cx)
            }))
            .child(shell_button("menu-quotas", shell, |shell, cx| {
                shell.toggle_quota(cx)
            }))
            .child(plain_button("noop"))
            .child(
                view()
                    .test_id("clock-advance")
                    .px(px(8.0))
                    .py(px(2.0))
                    .border_1()
                    .child(text("clock-advance"))
                    .on_press(|_event: &PressEvent| NOW.with(|now| now.set(now.get() + 10_000))),
            )
            .into_element()
    }
}

/// 在引擎线程上建壳：额度入口按 `quotas`，技能页那一位置是假页面，账号页装着假桥。登记成
/// 产品入口那一个（速览窗的回调经它找到壳），时钟换成 [`now`]。
fn build(quotas: bool) -> Cx<Shell> {
    caption::override_for_tests(None);
    let slot: ShellSlot = Rc::default();
    let pages = vec![
        PageSlot {
            id: PageId::MySkills,
            host: Rc::new(SkillsHost {
                shell: slot.clone(),
            }),
        },
        PageSlot {
            id: PageId::Accounts,
            host: accounts::tests::fake_host(),
        },
    ];
    let shell = Cx::live(Shell::new(
        GuiPrefs {
            tray_quota_enabled: quotas,
            ..english()
        },
        pages,
        None,
        None,
    ));
    *slot.borrow_mut() = Some(shell.clone());
    shell.update(|shell| shell.on_clock(Rc::new(now)));
    shell.with(Shell::wire);
    super::adopt(shell.clone());
    shell
}

/// 产品入口的根（[`crate::App`]）：主窗 + 速览窗，两扇都挂在根的树里。账号页报不出速览窗的
/// 大小时和产品入口一样挂一块空的（用例等不到窗开会自己红）。
fn windows(shell: &Cx<Shell>) -> AnyElement {
    let quota = match shell.read(Shell::quota_page_with_size) {
        Some((host, size)) => quota::window(host, size).into_element(),
        None => view().into_element(),
    };
    view()
        .flex()
        .flex_col()
        .child(mount(shell))
        .child(quota)
        .into_element()
}

#[component]
fn QuotaHarness() -> impl IntoElement {
    let shell = build(true);
    windows(&shell)
}

#[component]
fn NoEntryHarness() -> impl IntoElement {
    let shell = build(false);
    windows(&shell)
}

/// 产品入口带着调试口的根（[`quota::open_quota_window_at_start`]）：建好壳就挂上，没有人点任何东西。
#[cfg(debug_assertions)]
#[component]
fn StartHookHarness() -> impl IntoElement {
    let shell = build(true);
    quota::open_quota_window_at_start(&shell);
    windows(&shell)
}

#[cfg(debug_assertions)]
#[component]
fn StartHookWithoutEntryHarness() -> impl IntoElement {
    let shell = build(false);
    quota::open_quota_window_at_start(&shell);
    windows(&shell)
}

fn open(root: Root) -> Result<Headless, String> {
    let mut app = test_support::desktop(root);
    app.wait_for("id:tray-click")?;
    Ok(app)
}

/// 速览窗此刻在不在屏上。
fn window_open(app: &mut Headless) -> Result<bool, String> {
    Ok(app
        .window_state(QUOTA_WINDOW_ID)?
        .is_some_and(|state| state.visible))
}

/// 等速览窗开 / 收。
fn wait_window(what: &str, app: &mut Headless, open: bool) -> Result<(), String> {
    wait_until(what, || Ok(window_open(app)? == open))
}

/// 点图标开速览窗，等它上屏。
fn open_window(app: &mut Headless) -> Result<(), String> {
    app.press("id:tray-click")?;
    wait_window("the quota window opens", app, true)
}

/// 挂在壳里的账号页，工具栏不给「额度速览」入口（Kit 只在没有壳的独立视图里给：壳里走
/// 托盘图标和 ⌘⇧U，速览窗是独立的一扇窗；独立挂的页面照旧有，账号页自己的用例都按它）。
#[test]
fn in_the_shell_the_accounts_toolbar_leaves_the_quota_entry_to_the_tray() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    app.press("id:mode-accounts")?;
    wait_until("the accounts page shows", || {
        shown(&app, "id:page-container-accounts")
    })?;
    app.wait_for("id:acct-toolbar-privacy")?;
    assert_eq!(
        app.screen().count("id:acct-quota-popover-trigger")?,
        0,
        "the toolbar leaves the quota entry to the tray and the shortcut"
    );
    Ok(())
}

/// 点图标：窗开在图标下面——右缘离屏幕右边 8（图标在右上角，窗往左让进来），顶边在图标
/// 下方 6；里面是账号页的面板，主窗上不再画页内的那层浮层。
#[test]
fn a_tray_click_opens_the_window_under_the_menu_bar_icon() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    assert_eq!(app.window_ids()?, vec!["main".to_string()]);
    assert!(!window_open(&mut app)?);
    open_window(&mut app)?;
    assert_eq!(
        app.window_ids()?,
        vec!["main".to_string(), QUOTA_WINDOW_ID.to_string()],
        "the quota window is the app's second window"
    );
    let state = app
        .window_state(QUOTA_WINDOW_ID)?
        .ok_or("the quota window is not open")?;
    assert_eq!(state.bounds.origin, point(px(1572.0), px(30.0)));
    assert_eq!(state.bounds.size.width, px(340.0));
    assert!(state.focused, "the window takes the keyboard");
    app.wait_for("id:quota-popover-panel")?;
    // 面板的坐标是窗自己的（原点在窗的左上角）：它撑满这扇窗的宽，高度不超过上限。
    let panel = app
        .screen()
        .layout("id:quota-popover-panel")?
        .ok_or("the quota panel is not on screen")?
        .bounds;
    assert_eq!(panel.origin, point(px(0.0), px(0.0)));
    assert_eq!(panel.size.width, px(340.0));
    assert!(panel.size.height <= px(468.0), "the panel fits the window: {panel:?}");
    assert!(
        !shown(&app, "id:quota-popover-layer")?,
        "no in-page layer while the native window shows the panel"
    );
    Ok(())
}

/// 全局快捷键没有图标的位置可依：窗落在主屏的右上角（离顶、离右各 8）。
#[test]
fn the_global_shortcut_opens_the_window_at_the_top_right_of_the_primary_display() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    app.press("id:shortcut")?;
    wait_window("the quota window opens", &mut app, true)?;
    let state = app
        .window_state(QUOTA_WINDOW_ID)?
        .ok_or("the quota window is not open")?;
    assert_eq!(state.bounds.origin, point(px(1572.0), px(8.0)));
    Ok(())
}

/// 调试口（Kit 壳的 `SKILLSTAR_UI_PAGE=quota_popover`）：建好壳之后不用谁点，主窗画过第一帧
/// 速览窗就自己开出来，落位同全局快捷键（没有图标的位置可依）。
#[cfg(debug_assertions)]
#[test]
fn the_start_up_hook_opens_the_quota_window_by_itself() -> Result<(), String> {
    let mut app = open(Root::of::<StartHookHarness>())?;
    wait_window("the quota window opens on its own", &mut app, true)?;
    let state = app
        .window_state(QUOTA_WINDOW_ID)?
        .ok_or("the quota window is not open")?;
    assert_eq!(state.bounds.origin, point(px(1572.0), px(8.0)));
    Ok(())
}

/// 额度入口关着的时候调试口什么都不做（Kit 里没有托盘图标，`tray_requested` 同样不动）。
#[cfg(debug_assertions)]
#[test]
fn the_start_up_hook_does_nothing_without_the_quota_entry() -> Result<(), String> {
    let mut app = open(Root::of::<StartHookWithoutEntryHarness>())?;
    app.wait(Duration::from_millis(300))?;
    assert!(
        !window_open(&mut app)?,
        "no quota window without the quota entry"
    );
    assert_eq!(app.window_ids()?, vec!["main".to_string()]);
    Ok(())
}

/// 开着的时候键盘在窗里：Esc 收它（应用层的 Esc 处理器先接到，见 `quota`）；再点图标开
/// 回来，⌘⇧U 收、再按开；点一下图标收。
#[test]
fn escape_the_shortcut_and_the_next_click_close_the_window() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    open_window(&mut app)?;
    app.press_key("escape")?;
    wait_window("Esc closes the window", &mut app, false)?;
    open_window(&mut app)?;
    app.press_keys(&["mod+shift+u"])?;
    wait_window("⌘⇧U closes it", &mut app, false)?;
    app.press_keys(&["mod+shift+u"])?;
    wait_window("⌘⇧U opens it again", &mut app, true)?;
    app.press("id:tray-click")?;
    wait_window("the next click closes it", &mut app, false)?;
    assert_eq!(app.window_ids()?, vec!["main".to_string()]);
    Ok(())
}

/// 应用菜单的命令在「产品入口那一个壳」登记着的时候照常落到壳上：⌘B 收起侧栏。（回调借着
/// 壳，带回主窗的那一步不能再借一次——以前这里会撞上重入，命令落空。）
#[test]
fn application_menu_commands_reach_the_registered_shell() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    app.wait_for("id:page-container-my_skills")?;
    let wide = app
        .screen()
        .layout("id:page-container-my_skills")?
        .ok_or("the skills page is not on screen")?
        .bounds
        .size
        .width;
    app.press_keys(&["mod+b"])?;
    wait_until("⌘B collapses the sidebar", || {
        let width = app
            .screen()
            .layout("id:page-container-my_skills")?
            .ok_or("the skills page is not on screen")?
            .bounds
            .size
            .width;
        Ok(width.0 > wide.0 + 100.0)
    })?;
    Ok(())
}

/// 点到主窗上：速览窗失焦，平台收了它、壳跟着落回「关着」；刚收起的这一小会儿里再点图标不
/// 认（同一下点击常把刚藏掉的窗又拉起来），过了冷却再点才开。
#[test]
fn pressing_the_main_window_blurs_the_window_and_the_guard_follows() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    open_window(&mut app)?;
    app.press("id:noop")?;
    wait_window(
        "the window closes as the main window takes the focus",
        &mut app,
        false,
    )?;
    app.press("id:tray-click")?;
    app.wait(Duration::from_millis(120))?;
    assert!(
        !window_open(&mut app)?,
        "a click within the blur guard is ignored"
    );
    app.press("id:clock-advance")?;
    open_window(&mut app)?;
    Ok(())
}

/// 关窗键（⌘W）先问壳：`close_on_press(false)` 让平台只报不收，壳点头才收；收了以后下一次
/// 点击是开（壳那份「开着」跟着落回去了）。
#[test]
fn the_close_key_reaches_the_shell_and_closes_the_window() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    open_window(&mut app)?;
    app.press_window_close(QUOTA_WINDOW_ID)?;
    wait_window("the close key closes it", &mut app, false)?;
    open_window(&mut app)?;
    Ok(())
}

/// 菜单的「关闭窗口」（⌘W）收得了速览窗：它不是平台的 `Close` 角色（`performClose:` 在没有关闭钮
/// 的弹出窗上只响一声，2026-12-22 真机），是壳自己分的——速览窗开着就收它，主窗不动。
#[test]
fn the_close_key_closes_the_quota_window() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    open_window(&mut app)?;
    app.press_keys(&["mod+w"])?;
    wait_window("⌘W closes the quota window", &mut app, false)?;
    assert_eq!(app.window_ids()?, vec!["main".to_string()], "the main window stays");
    Ok(())
}

/// 在账号页上按 ⌘⇧U：走托盘那扇窗，页面自己不再画页内的那层浮层。
#[test]
fn on_the_accounts_page_the_shortcut_opens_the_window_not_the_in_page_layer() -> Result<(), String> {
    let mut app = open(Root::of::<QuotaHarness>())?;
    app.press("id:mode-accounts")?;
    wait_until("the accounts page shows", || {
        shown(&app, "id:page-container-accounts")
    })?;
    app.press_keys(&["mod+shift+u"])?;
    wait_window("the quota window opens", &mut app, true)?;
    app.wait_for("id:quota-popover-panel")?;
    assert!(
        !shown(&app, "id:quota-popover-layer")?,
        "the page does not draw its own layer while the window shows"
    );
    Ok(())
}

/// 额度入口关着：⌘⇧U 退回页内的浮层（账号页不在前，也盖在整个工作区上，遮罩接走点击），
/// 不开窗；点遮罩收掉；图标只是个入口。
#[test]
fn without_the_quota_entry_the_shortcut_falls_back_to_the_in_page_popover() -> Result<(), String> {
    let mut app = open(Root::of::<NoEntryHarness>())?;
    app.press("id:menu-quotas")?;
    app.wait_for("id:quota-popover-layer")?;
    assert!(shown(&app, "id:quota-popover-panel")?);
    assert_eq!(app.window_ids()?, vec!["main".to_string()], "no native window");
    assert!(
        app.press("id:menu-quotas").is_err(),
        "the layer covers the page under it"
    );
    // 遮罩的左上角（面板居中，压不到这里）。
    app.press_at("id:quota-popover-scrim", point(px(20.0), px(20.0)))?;
    app.wait_for_gone("id:quota-popover-layer", GONE)?;
    app.press("id:tray-click")?;
    app.wait(Duration::from_millis(120))?;
    assert_eq!(
        app.window_ids()?,
        vec!["main".to_string()],
        "the icon is only a way back in"
    );
    assert!(!shown(&app, "id:quota-popover-layer")?);
    Ok(())
}
