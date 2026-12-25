//! 两扇窗的声明、句柄，和只在根上做一次的应用级接线（[`mount`]）：主窗
//! （[`main_window`]）、托盘额度速览窗（[`quota_window`]，窗本身在 [`super::quota`]）。
//!
//! 壳的状态（[`super::Shell`]）在父模块；这里只管窗口元素长什么样、句柄存在哪，和「产品
//! 入口那一个壳」登记在哪。路径留在父模块上（`crate::shell::mount`、`crate::shell::show_main`
//! ……），调用方照旧。

use std::cell::RefCell;

use nsh_core::{
    desktop::{CloseReason, TitleBarOptions, TitleBarStyle, WindowAttributes},
    element::desktop::{Window, WindowRef, current_window, on_reopen, window},
    geometry::{Point, px, size},
    prelude::*,
};

use super::Shell;
use crate::{
    gui_prefs::GuiPrefs,
    layout,
    nav::{PageId, ShellState},
    notice_band_view::NoticeBandView,
    page::Cx,
    single_instance,
    startup,
    theme,
};

thread_local! {
    /// 主窗的句柄：在主窗内容里取到后存下（出了内容闭包 `current_window` 就找不到它了）。
    static MAIN: RefCell<Option<WindowRef>> = const { RefCell::new(None) };
    /// 产品入口那一个壳：菜单、退出、托盘的回调经它找到壳。
    static SHELL: RefCell<Option<Cx<Shell>>> = const { RefCell::new(None) };
}

/// 根组件一进来做的应用级接线，只做一次：主题模式按盘上的偏好定、建壳、盯再次启动的
/// 唤醒标记、接 Dock 重开。
pub fn mount() {
    let prefs = startup::startup_prefs();
    theme::mode().set(theme_mode(&prefs));
    if let Some(request) = startup::reopen_request() {
        single_instance::listen(request.to_path_buf());
    }
    on_reopen(single_instance::focus_main);
    let band = Cx::live(NoticeBandView::new());
    // 账号页读回快照后要不要马上补刷：托盘额度入口开着，或启动就落在账号页（Kit 壳的判定）。
    let warmup_accounts =
        prefs.tray_quota_enabled || ShellState::default().current_page == PageId::Accounts;
    let mut shell = Shell::new(
        prefs,
        crate::pages::hosts(warmup_accounts),
        crate::pages::settings(),
        Some(band),
    );
    // 产品入口：偏好改动落盘、更新通道跟上。
    shell.product = true;
    let shell = Cx::live(shell);
    shell.with(Shell::wire);
    SHELL.with(|slot| *slot.borrow_mut() = Some(shell.clone()));
    // 调试 / 截屏专用（Kit 壳的 `SKILLSTAR_UI_PAGE=quota_popover`）：启动就把托盘额度速览窗开出来。
    #[cfg(debug_assertions)]
    if std::env::var("SKILLSTAR_UI_PAGE").as_deref() == Ok("quota_popover") {
        super::quota::open_quota_window_at_start(&shell);
    }
}

/// 测试夹具用：把壳登记成「产品入口那一个」（[`shell`]）。托盘和速览窗的回调经它找到壳；
/// 夹具不跑 [`mount`]（那会装上真桥、读真的数据目录），得自己登记。
#[cfg(test)]
pub(super) fn adopt(shell: Cx<Shell>) {
    SHELL.with(|slot| *slot.borrow_mut() = Some(shell));
}

/// `gui_prefs.json` 的画布字段对应的主题模式。
pub fn theme_mode(prefs: &GuiPrefs) -> theme::ThemeMode {
    if prefs.is_paper() {
        theme::ThemeMode::Paper
    } else {
        theme::ThemeMode::Current
    }
}

/// 产品入口那一个壳；还没 [`mount`] 时是 `None`。
pub(crate) fn shell() -> Option<Cx<Shell>> {
    SHELL.with(|slot| slot.borrow().clone())
}

/// 主窗：默认 1286×800（`layout::WINDOW_W` / `WINDOW_H`），最小 960×600。
///
/// 标题栏藏起、窗口按钮留给系统（macOS 的红绿灯、Windows 的标题栏按钮），壳自己让出
/// 它们占的地方（[`crate::caption`]）。关窗先问壳：留在后台的设置下关窗只是收起，有任务在跑
/// 先确认（[`Shell::close_pressed`]）。
pub fn main_window() -> Window {
    let shell = shell();
    let content_shell = shell.clone();
    crate::startup::place_at_debug(
        window()
            .id("main")
            .title("SkillStar")
            .default_size(main_default_size())
            .attributes(main_attributes())
            .on_close_press(move |reason: CloseReason| {
                if let Some(shell) = &shell {
                    shell.with(|shell, cx| shell.close_pressed(reason, cx));
                }
            })
            .content(move || {
                remember(current_window());
                match content_shell.clone() {
                    Some(handle) => handle.read(|shell| Shell::tree(shell, &handle)),
                    None => view().into_element(),
                }
            }),
    )
}

/// 主窗打开时的大小（`layout::WINDOW_W` × `WINDOW_H`：默认窗口里 pane 正好一行卡）。建窗元素
/// 的 `default_size` 写进去读不回来，所以放在这里，建窗和 `tests_entry` 读同一处。
pub(super) fn main_default_size() -> nsh_core::geometry::Size<nsh_core::geometry::Points> {
    size(px(layout::WINDOW_W), px(layout::WINDOW_H))
}

/// 托盘额度速览窗（[`super::quota`]）：和主窗一起由根组件声明。还没 [`mount`]、或有速览窗的那一页
/// 没报大小的时候是一块空的（不开窗）。
pub fn quota_window() -> AnyElement {
    shell()
        .and_then(|shell| shell.read(Shell::quota_page_with_size))
        .map(|(host, size)| super::quota::window(host, size).into_element())
        .unwrap_or_else(|| view().into_element())
}

pub(super) fn main_attributes() -> WindowAttributes {
    // 这几个结构体在 nsh 里都是 `non_exhaustive`：从默认值起逐字段赋。
    let mut title_bar = TitleBarOptions::default();
    title_bar.style = TitleBarStyle::Hidden;
    title_bar.controls_offset = Some(Point::new(px(12.0), px(12.0)));
    let mut attributes = WindowAttributes::default();
    attributes.title_bar = Some(title_bar);
    attributes.min_size = Some(Some(size(px(layout::WINDOW_MIN_W), px(layout::WINDOW_MIN_H))));
    // 关窗先交给壳：后台运行下关窗只是收起。
    attributes.close_on_press = Some(false);
    attributes
}

fn remember(handle: WindowRef) {
    MAIN.with(|main| *main.borrow_mut() = Some(handle));
}

/// 主窗的句柄：建出来之后才有。
pub(crate) fn main_handle() -> Option<WindowRef> {
    MAIN.with(|main| main.borrow().clone())
}

/// 把主窗带回屏上并激活（再次启动、Dock 点击的落点：那时候手上没有壳）：先让壳把收起期间
/// 摘掉的 Dock 图标放回去，再把主窗摆到前台。手上有壳的（托盘菜单、应用菜单的命令、退出
/// 确认卡）正借着壳，不能再经 [`shell`] 借一次（重入会撞上 `RefCell already borrowed`）：它们
/// 自己调 [`Shell::reveal_main`]，再调 [`show_main_window`]。
pub fn show_main() {
    if let Some(shell) = shell() {
        shell.with(|shell, _cx| shell.reveal_main());
    }
    show_main_window();
}

/// 把主窗摆到前台：只动窗，不碰壳。主窗还没建出来时什么都不做。
pub(crate) fn show_main_window() {
    if let Some(handle) = main_handle() {
        handle.show();
        handle.focus();
    }
}
