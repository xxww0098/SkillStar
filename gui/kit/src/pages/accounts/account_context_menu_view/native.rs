//! 系统菜单同步跟踪鼠标。进入平台事件循环前须先释放 GPUI 的窗口借用。
use super::*;
use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use tray_icon::{
    dpi::LogicalPosition,
    menu::{CheckMenuItem, ContextMenu as _, Menu, MenuId, MenuItem, PredefinedMenuItem},
};

thread_local! {
    // 系统菜单及托盘共用进程唯一的 MenuEvent 回调。只按本次菜单生成的 ID 派发。
    static CHOICE: std::cell::Cell<Option<MenuId>> = const {std::cell::Cell::new(None)};
}

pub(crate) fn selected(id: MenuId) {
    CHOICE.set(Some(id));
}

struct Popup {
    menu: Menu,
    actions: Vec<(MenuId, AccountContextAction)>,
}

impl Popup {
    fn build(items: Vec<AccountContextMenuItem>) -> anyhow::Result<Self> {
        let menu = Menu::new();
        let mut actions = Vec::new();
        for entry in items {
            let Some(action) = entry.action else {
                menu.append(&PredefinedMenuItem::separator())?;
                continue;
            };
            if entry.checked {
                menu.append(&CheckMenuItem::new(entry.label, false, true, None))?;
            } else {
                let item = MenuItem::new(entry.label, !entry.disabled, None);
                menu.append(&item)?;
                if !entry.disabled {
                    actions.push((item.id().clone(), action));
                }
            }
        }
        Ok(Self { menu, actions })
    }

    fn show(&self, raw: RawWindowHandle, at: Point<Pixels>) -> Option<AccountContextAction> {
        let pos = LogicalPosition::new(f32::from(at.x), f32::from(at.y));
        CHOICE.set(None);
        match raw {
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(handle) => {
                // SAFETY: 主线程上从存活的 GPUI 窗口刚取得 NSView，直到同步弹出前未让出事件循环。
                unsafe {
                    self.menu
                        .show_context_menu_for_nsview(handle.ns_view.as_ptr(), Some(pos.into()))
                };
            }
            #[cfg(target_os = "windows")]
            RawWindowHandle::Win32(handle) => {
                // SAFETY: HWND 来自同一线程本次窗口更新，在弹出前没有挂起或排队。
                unsafe {
                    self.menu
                        .show_context_menu_for_hwnd(handle.hwnd.get(), Some(pos.into()))
                };
            }
            _ => return None,
        }
        let choice = CHOICE.take()?;
        self.actions
            .iter()
            .find(|(id, _)| *id == choice)
            .map(|(_, action)| *action)
    }
}

pub(super) fn popup<V: MenuHost>(
    items: Vec<AccountContextMenuItem>,
    account: &str,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> bool {
    if window.window_handle().is_err() {
        return false;
    }
    let popup = match Popup::build(items) {
        Ok(popup) => popup,
        Err(err) => {
            eprintln!("Account menu: {err}");
            return false;
        }
    };
    let id = account.to_owned();
    let view = cx.weak_entity();
    window
        .spawn(cx, async move |cx| {
            // 窗口可能在鼠标事件后、任务开始前关闭。
            let Ok(Some(handle)) =
                cx.update(|w, _| w.window_handle().ok().map(|handle| handle.as_raw()))
            else {
                return;
            };
            let Some(action) = popup.show(handle, at) else {
                return;
            };
            // 关闭窗口或切换页面后丢弃原目标的菜单事件。
            cx.update(|window, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |host, cx| host.choose(action, &id, window, cx));
                }
            })
            .ok();
        })
        .detach();
    true
}
