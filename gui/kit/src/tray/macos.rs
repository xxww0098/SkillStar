//! AppKit menu-bar placement, non-activating presentation and outside mouse presses.
use super::*;
use crate::pages::accounts::{
    quota_popover::{
        PopoverRect, QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W, compute_tray_popover_origin,
    },
    tray_popover_state::tray_popover_presentation_takes_focus,
};
use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSScreen, NSWindow,
};
use objc2_foundation::{NSPoint, NSRect};
use std::{cell::Cell, ptr::NonNull, rc::Rc, time::Instant};

pub(super) fn takes_focus() -> bool {
    let front = MainThreadMarker::new().is_some_and(|mtm| {
        let app = NSApplication::sharedApplication(mtm);
        app.isActive() && app.keyWindow().is_some()
    });
    tray_popover_presentation_takes_focus("macos", front)
}

/// 置前面的准备。应用被隐藏时（后台运行或 ⌘H），置前会让系统取消隐藏并带回隐藏时在屏
/// 的主窗：先把主窗摘出名单。返回收起额度窗后要不要把应用再藏回去。
pub(super) fn prepare_presentation(cx: &mut App) -> bool {
    crate::background::stash_hidden_main_window(cx)
}

/// 额度窗收起后的收尾：应用是因为这次展开才被系统取消隐藏的，稍后藏回去。
pub(super) fn restore_hidden(needed: bool, cx: &mut App) {
    if needed {
        crate::background::hide_app_after_popover(cx);
    }
}

pub(super) struct Position {
    top_left: NSPoint,
    status: Option<Retained<NSWindow>>,
    pub bottom: bool,
}

// AppKit 的屏幕坐标向上递增。直接使用图标所在屏的逻辑点，避免再按主窗口的缩放率换算。
fn rect(frame: NSRect) -> PopoverRect {
    PopoverRect {
        x: frame.origin.x as f32,
        y: -(frame.origin.y + frame.size.height) as f32,
        width: frame.size.width as f32,
        height: frame.size.height as f32,
    }
}

pub(super) fn position(icon: Option<&TrayIcon>, _: &App) -> Position {
    let mtm = MainThreadMarker::new();
    let status = mtm.and_then(|mtm| icon?.ns_status_item()?.button(mtm)?.window());
    let area = status
        .as_ref()
        .and_then(|w| w.screen())
        .or_else(|| mtm.and_then(NSScreen::mainScreen));
    let origin = compute_tray_popover_origin(
        status
            .as_ref()
            .map(|w| rect(w.frame()))
            .filter(|r| r.width > 0. && r.height > 0.),
        area.map(|s| rect(s.visibleFrame())),
        Some(QUOTA_POPOVER_W),
        Some(QUOTA_POPOVER_MAX_H),
        "macos",
    );
    Position {
        top_left: NSPoint::new(origin.x.into(), -f64::from(origin.y)),
        status,
        bottom: false,
    }
}

pub(super) struct Panel(Retained<NSWindow>);

impl Panel {
    pub(super) fn get(window: &Window) -> anyhow::Result<Self> {
        Ok(Self(crate::background::native_window(window).ok_or_else(|| {
            anyhow::anyhow!("No AppKit window for quota popover")
        })?))
    }

    pub(super) fn show(&self, at: &Position, focus: bool) -> anyhow::Result<()> {
        self.0.setHidesOnDeactivate(false);
        self.0.setFrameTopLeftPoint(at.top_left);
        if focus {
            self.0.makeKeyAndOrderFront(None);
        } else {
            self.0.orderFrontRegardless();
        }
        Ok(())
    }

    pub(super) fn hide(&self) {
        self.0.orderOut(None);
    }

    pub(super) fn watch(
        &self,
        at: &Position,
        pressed: Rc<Cell<Option<Instant>>>,
    ) -> (Monitors, mpsc::UnboundedReceiver<()>) {
        let (send, events) = mpsc::unbounded();
        let panel = self.0.clone();
        let status = at.status.clone();
        let observe = Rc::new(move |event: &NSEvent, local: bool| {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let target = local.then(|| event.window(mtm)).flatten();
            let mouse = NSEvent::mouseLocation();
            let aimed = target
                .as_ref()
                .map(|w| w.convertPointToScreen(event.locationInWindow()));
            let hits = |window: &NSWindow| {
                target
                    .as_ref()
                    .is_some_and(|other| std::ptr::eq(&**other, window))
                    || inside(window.frame(), mouse)
                    || aimed.is_some_and(|p| inside(window.frame(), p))
            };
            if hits(&panel) {
                pressed.set(Some(Instant::now()));
                return;
            }
            let primary = event.r#type() == NSEventType::LeftMouseDown
                && !event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Control);
            let on_status = status.as_ref().is_some_and(|window| hits(window));
            // NSPopUpMenuWindowLevel。系统右键菜单拥有自己的跟踪循环。
            let menu = target.as_ref().is_some_and(|w| w.level() >= 101);
            if dismisses(primary, on_status, menu) {
                // 视图可能已关闭。只传递外点信号，不保留事件或位置。
                send.unbounded_send(()).ok();
            }
        });
        let mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        let other = observe.clone();
        let global = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: 事件由 AppKit 持有，在当前监听回调期间有效。
            other(unsafe { event.as_ref() }, false);
        });
        let local = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: 只在回调期间读取 AppKit 借出的事件，并原样交还指针。
            observe(unsafe { event.as_ref() }, true);
            event.as_ptr()
        });
        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
        // SAFETY: 本地监听不拦截、释放或替换原事件。监听句柄由主线程任务独占。
        let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
        if global.is_none() || local.is_none() {
            eprintln!("Quota popover mouse monitor unavailable");
        }
        (Monitors([global, local]), events)
    }
}

fn inside(rect: NSRect, p: NSPoint) -> bool {
    rect.size.width > 0.
        && rect.size.height > 0.
        && (rect.origin.x..=rect.origin.x + rect.size.width).contains(&p.x)
        && (rect.origin.y..=rect.origin.y + rect.size.height).contains(&p.y)
}

fn dismisses(primary: bool, on_status: bool, menu: bool) -> bool {
    if on_status { !primary } else { !menu }
}

pub(super) struct Monitors([Option<Retained<AnyObject>>; 2]);
impl Drop for Monitors {
    fn drop(&mut self) {
        for token in self.0.iter().flatten() {
            // SAFETY: 主线程上的呈现任务结束后，在事件回调之外逐一注销本次注册的句柄。
            unsafe { NSEvent::removeMonitor(token) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NSPoint, NSRect, compute_tray_popover_origin, dismisses, inside, rect};
    use objc2_foundation::NSSize;

    #[test]
    fn status_item_owns_primary_clicks_and_menus_own_their_tracking_loop() {
        assert!(!dismisses(true, true, false));
        assert!(dismisses(false, true, false));
        assert!(!dismisses(true, false, true));
        assert!(!dismisses(false, false, true));
        assert!(dismisses(true, false, false));
        assert!(dismisses(false, false, false));
    }

    #[test]
    fn screen_above_and_left_uses_the_status_items_logical_coordinates() {
        let screen = NSRect::new(NSPoint::new(-1440., 900.), NSSize::new(1440., 865.));
        let icon = NSRect::new(NSPoint::new(-76., 1765.), NSSize::new(24., 24.));
        let point = compute_tray_popover_origin(
            Some(rect(icon)),
            Some(rect(screen)),
            Some(340.),
            Some(468.),
            "macos",
        );
        assert_eq!((point.x, point.y), (-348., -1759.));
        assert!(inside(
            screen,
            NSPoint::new(point.x.into(), -f64::from(point.y))
        ));
        assert!(inside(icon, NSPoint::new(-76., 1765.)));
        assert!(!inside(icon, NSPoint::new(-76., 1764.)));
        assert!(!inside(NSRect::default(), NSPoint::default()));
    }
}
