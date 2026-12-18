//! macOS 上的后台常驻：从隐藏态弹额度窗时不带回主窗，以及 Dock 图标（激活策略）。
//!
//! 后台运行关主窗用的是应用级隐藏（`NSApp.hide`）：系统把焦点还给上一个应用，⌘Tab 不列。
//! 但隐藏是应用级的：之后只要把本应用的任何一扇窗口置前——哪怕是不激活的
//! `orderFrontRegardless`——系统就取消隐藏，把隐藏时在屏的窗口全部带回。所以从隐藏态
//! 弹额度窗分三步：置前前先把主窗 `orderOut` 摘出带回名单（[`stash_hidden_main_window`]），
//! 再置前额度窗（系统取消隐藏，焦点不动），收起后隔一小会儿把应用藏回去
//! （[`hide_app_after_popover`]）。
//!
//! Dock 图标跟着主窗走。隐藏本身不动 Dock 图标（macOS 27 上连变暗都没有），所以关主窗
//! 藏起应用之后另切到 `Accessory`（[`stow_dock_icon`]，标记是全局的 [`StowedDockIcon`]）；
//! 「Dock 图标」开关关着时从头就是 `Accessory`（[`starts_without_dock_icon`]），没有图标可摘。
//! 把主窗带回屏上的动作都先放回图标（[`reveal_stowed_main`]）。用 ⌘H 手动隐藏不算收起：
//! 图标留着，用户点它就能取消隐藏。

use gpui_kit::*;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSView, NSWindow};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Duration;

use crate::pages::settings::bridge::load_gui_prefs;
use crate::single_instance::MainWindow;

/// GPUI 窗口背后的 `NSWindow`。无头测试里没有 AppKit 窗口，视图也可能已经脱离窗口。
pub(crate) fn native_window(window: &Window) -> Option<Retained<NSWindow>> {
    let RawWindowHandle::AppKit(raw) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: 调用期间 GPUI 持有这个有效的 NSView；`window()` 返回独立保留的 NSWindow。
    let view = unsafe { raw.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

/// 额度窗收起到把应用藏回去之间留的时间，够「显示主窗」那一步把主窗带回屏上。
const POPOVER_REHIDE_DELAY: Duration = Duration::from_millis(400);

/// 藏起整个应用。后台运行下关主窗，与收起一次从隐藏态弹出的额度窗，共用这一下。
pub(crate) fn hide_app(cx: &mut App) {
    // GPUI 测试平台的 `hide` 是 `unimplemented!()`；无头测试里也没有应用可藏。
    #[cfg(not(test))]
    cx.hide();
    #[cfg(test)]
    let _ = cx;
}

/// 主窗此刻在不在屏上。主窗已释放、拿不到 AppKit 窗口，都按不在屏上算。
fn main_window_is_shown(cx: &mut App) -> bool {
    let Some(main) = cx.try_global::<MainWindow>().map(|main| main.0) else {
        return false;
    };
    matches!(
        main.update(cx, |_, window, _| {
            native_window(window).is_some_and(|native| native.isVisible())
        }),
        Ok(true)
    )
}

fn app_is_active() -> bool {
    MainThreadMarker::new()
        .is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
}

/// 从隐藏态弹出的额度窗收起了：应用是那一次置前被系统取消隐藏的，稍后藏回后台。
///
/// 不能当场藏：从额度窗跳进工作台（显示主窗、打开账号页、带任务的退出确认）都是先收
/// 额度窗、下一步才把主窗带回屏上，而紧跟在 `NSApp.hide` 后面的激活会被系统吃掉——主窗
/// 回来了，键盘却还在别的应用里。所以隔一会儿再看：主窗已经回到屏上，或用户已经切到
/// 本应用，就不藏。
pub(crate) fn hide_app_after_popover(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(POPOVER_REHIDE_DELAY).await;
        cx.update(|cx| {
            if !main_window_is_shown(cx) && !app_is_active() {
                hide_app(cx);
            }
        });
    })
    .detach();
}

/// 应用正被隐藏时，置前别的窗口会让系统取消隐藏并带回隐藏时在屏的主窗：先把主窗摘出名单。
/// 返回应用当时是否处于隐藏态——是的话，额度窗收起后要把应用再藏回去。
pub(crate) fn stash_hidden_main_window(cx: &mut App) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    if !NSApplication::sharedApplication(mtm).isHidden() {
        return false;
    }
    let Some(main) = cx.try_global::<MainWindow>().map(|main| main.0) else {
        return true;
    };
    // 主窗可能正在释放；那时也没有窗口可带回。
    if let Ok(Some(native)) = main.update(cx, |_, window, _| native_window(window)) {
        native.orderOut(None);
    }
    true
}

/// 启动时要不要 Dock 图标。返回值交给 `Application::with_windowing`：GPUI 把「启动即
/// `Accessory`」叫 Headless，在 macOS 上它只改激活策略、不动窗口绘制。策略要赶在主窗打开
/// 之前定下，Dock 里才不会先闪一下图标。
pub(crate) fn starts_without_dock_icon() -> bool {
    !load_gui_prefs().dock_icon
}

/// Dock 图标开关：关 = 一直 `Accessory`，主窗在屏上也不进 Dock 与 ⌘Tab。回到 `Regular`
/// 后要自己激活一次，否则菜单栏要等应用下次被激活才回来。
pub(crate) fn set_dock_icon(visible: bool, cx: &mut App) {
    if visible {
        bring_back_dock_icon(cx);
        cx.activate(true);
    } else {
        cx.set_activation_policy(ActivationPolicy::Accessory);
    }
}

/// 切回 `Regular`。Dock 到这时才新建图标格，而裸可执行文件（`./dev.sh`、`cargo run`）的
/// 图标格不认启动时设的应用图标，是通用的 exec 图：再设一次。在应用包里那一步不做。
fn bring_back_dock_icon(cx: &mut App) {
    cx.set_activation_policy(ActivationPolicy::Regular);
    crate::app_icon::install();
}

/// 主窗收在后台期间摘掉的 Dock 图标。全局里有它，就是「按开关本该有图标、此刻却没有」。
#[derive(Default)]
pub(crate) struct StowedDockIcon;

impl Global for StowedDockIcon {}

/// Dock 图标此刻是不是因为主窗收在后台而被摘掉了。
pub(crate) fn dock_icon_stowed(cx: &App) -> bool {
    cx.has_global::<StowedDockIcon>()
}

/// 后台运行下主窗收起之后：切到 `Accessory`，不占 Dock 与 ⌘Tab。调用方保证「Dock 图标」
/// 开关开着——关着时本来就是 `Accessory`，放回时会放错。
pub(crate) fn stow_dock_icon(cx: &mut App) {
    cx.set_activation_policy(ActivationPolicy::Accessory);
    cx.set_global(StowedDockIcon);
}

/// 把摘掉的图标放回去。不激活：激活交给紧随其后的那一步。
pub(crate) fn unstow_dock_icon(cx: &mut App) {
    if cx.has_global::<StowedDockIcon>() {
        cx.remove_global::<StowedDockIcon>();
        bring_back_dock_icon(cx);
    }
}

/// 主窗要被带回屏上（再次启动、托盘菜单、额度窗里跳进工作台）：先放回图标，再让托盘重新
/// 决定菜单栏图标留不留——额度入口关着时，Dock 图标又能当入口了。
pub(crate) fn reveal_stowed_main(cx: &mut App) {
    if !dock_icon_stowed(cx) {
        return;
    }
    unstow_dock_icon(cx);
    let Some(main) = cx.try_global::<MainWindow>().map(|main| main.0) else {
        return;
    };
    // GPUI Kit 的 `open_window` 把内容再包一层 `base::Root`：窗口的根是 `Root`，壳在它里面，
    // 按 `ShellView` 找根视图找不到。再次启动的唤回也可能赶在主窗正在释放的时候。
    let shell = main.update(cx, |_, window, cx| {
        window
            .root::<gpui_kit::base::Root>()
            .flatten()
            .and_then(|root| {
                root.read(cx)
                    .view()
                    .clone()
                    .downcast::<crate::shell::ShellView>()
                    .ok()
            })
    });
    if let Ok(Some(shell)) = shell {
        shell.update(cx, |shell, cx| shell.sync_tray(cx));
    }
}

#[cfg(test)]
mod tests {
    use super::{dock_icon_stowed, stow_dock_icon, unstow_dock_icon};
    use gpui_kit::TestAppContext;

    // GPUI 的测试平台不实现激活策略，这里只钉住标记的进出。
    #[gpui_kit::test]
    fn stowing_marks_the_dock_icon_until_the_main_window_is_revealed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert!(!dock_icon_stowed(cx));
            unstow_dock_icon(cx);
            assert!(!dock_icon_stowed(cx));
            stow_dock_icon(cx);
            assert!(dock_icon_stowed(cx));
            unstow_dock_icon(cx);
            assert!(!dock_icon_stowed(cx));
        });
    }
}
