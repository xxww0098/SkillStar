//! Outside-click dismissal monitor for the macOS tray quota popover.
//!
//! When SkillStar is not frontmost, the quota popover (`<Window id="quota-popover">`,
//! backed by `NshPanel`) is shown via `WindowRef::show()` so AppKit does not activate
//! the entire application and raise the main window in front of other apps. Because a
//! non-activating or unfocused `NshPanel` does not receive `windowDidResignKey:` when
//! the user clicks another app, the desktop, the Dock, or blank menu-bar space, we arm
//! AppKit global + local mouse-down monitors only while the popover is open.

#[cfg(any(target_os = "macos", test))]
use std::sync::{
    Mutex, MutexGuard, OnceLock,
    atomic::{AtomicU64, Ordering},
};

#[cfg(any(target_os = "macos", test))]
use tokio::sync::oneshot;

/// AppKit `NSPopUpMenuWindowLevel` (101), used to recognize native popup menus
/// without coupling pure classification tests to AppKit types.
#[cfg(any(target_os = "macos", test))]
const POPUP_MENU_WINDOW_LEVEL: isize = 101;

/// How long a mouse-down inside the popover keeps a following blur from
/// counting as "the user left". A click on a non-activating panel makes it
/// key and then resigns in the same press; that blur is not an outside click.
#[cfg(any(target_os = "macos", test))]
const BLUR_GUARD_MS: u64 = 400;

#[cfg(any(target_os = "macos", test))]
fn blur_guarded(now_ms: u64, pressed_at_ms: u64) -> bool {
    pressed_at_ms != 0 && now_ms.saturating_sub(pressed_at_ms) < BLUR_GUARD_MS
}

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScreenPoint {
    x: f64,
    y: f64,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScreenRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowRole {
    PopoverPanel,
    StatusBarItem,
    PopupMenu,
    Other,
}

#[cfg(any(target_os = "macos", test))]
fn rect_contains(rect: ScreenRect, point: ScreenPoint) -> bool {
    rect.width > 0.0
        && rect.height > 0.0
        && point.x >= rect.x
        && point.x <= rect.x + rect.width
        && point.y >= rect.y
        && point.y <= rect.y + rect.height
}

#[cfg(any(target_os = "macos", test))]
fn classify_window(class_name: &str, level: isize) -> WindowRole {
    // objc may hand the class back with a prefix; the panel is still the panel.
    if class_name.contains("NshPanel") {
        return WindowRole::PopoverPanel;
    }
    if class_name.contains("StatusBar") {
        return WindowRole::StatusBarItem;
    }
    if level >= POPUP_MENU_WINDOW_LEVEL || class_name.contains("Menu") {
        return WindowRole::PopupMenu;
    }
    WindowRole::Other
}

/// Decide whether a mouse-down delivered to one of our own windows should dismiss
/// the quota popover.
///
/// Primary left-clicks on our status-bar icon are ignored here so `LeftMouseUp`
/// in `nsh-platform-macos` tray handling toggles the popover cleanly instead of
/// closing on mouse-down and reopening on mouse-up. Right-click / Ctrl+click on
/// the tray icon still dismisses the popover before the tray context menu opens.
#[cfg(any(target_os = "macos", test))]
fn should_dismiss_for_local_click(
    role: Option<WindowRole>,
    primary_left_click: bool,
    inside_popover: bool,
    inside_status_bar: bool,
) -> bool {
    if inside_popover {
        return false;
    }
    match role {
        Some(WindowRole::PopoverPanel | WindowRole::PopupMenu) => false,
        Some(WindowRole::StatusBarItem) => !primary_left_click,
        Some(WindowRole::Other) => true,
        None => !(primary_left_click && inside_status_bar),
    }
}

/// Decide whether a global mouse-down outside our active windows should dismiss
/// the quota popover.
#[cfg(any(target_os = "macos", test))]
fn should_dismiss_for_global_click(
    primary_left_click: bool,
    inside_popover: bool,
    inside_status_bar: bool,
) -> bool {
    if inside_popover {
        return false;
    }
    if primary_left_click && inside_status_bar {
        return false;
    }
    true
}

#[cfg(any(target_os = "macos", test))]
struct ActiveWatch {
    generation: u64,
    tx: oneshot::Sender<bool>,
}

/// How an armed outside-click watch ended. The oneshot payload stays `bool`
/// so [`wait_outside_click`] does not change.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchEnd {
    Dismissed,
    NotDismissed,
}

#[cfg(any(target_os = "macos", test))]
static NEXT_GEN: AtomicU64 = AtomicU64::new(1);

#[cfg(any(target_os = "macos", test))]
static WATCHER: OnceLock<Mutex<Option<ActiveWatch>>> = OnceLock::new();

#[cfg(any(target_os = "macos", test))]
fn watcher_slot() -> &'static Mutex<Option<ActiveWatch>> {
    WATCHER.get_or_init(|| Mutex::new(None))
}

#[cfg(any(target_os = "macos", test))]
fn lock_watcher() -> MutexGuard<'static, Option<ActiveWatch>> {
    watcher_slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(any(target_os = "macos", test))]
fn signal_watch(tx: oneshot::Sender<bool>, end: WatchEnd) {
    let dismissed = matches!(end, WatchEnd::Dismissed);
    if let Err(dismissed) = tx.send(dismissed) {
        eprintln!("popover outside-click watcher already dropped; ignored {dismissed}");
    }
}

#[cfg(any(target_os = "macos", test))]
fn arm() -> (u64, oneshot::Receiver<bool>) {
    let generation = NEXT_GEN.fetch_add(1, Ordering::SeqCst);
    let (tx, rx) = oneshot::channel();
    let prev = lock_watcher().replace(ActiveWatch { generation, tx });
    if let Some(prev) = prev {
        signal_watch(prev.tx, WatchEnd::NotDismissed);
    }
    (generation, rx)
}

#[cfg(any(target_os = "macos", test))]
fn finish(generation: u64, end: WatchEnd) -> bool {
    let taken = {
        let mut guard = lock_watcher();
        if guard
            .as_ref()
            .is_some_and(|active| active.generation == generation)
        {
            guard.take()
        } else {
            None
        }
    };
    if let Some(active) = taken {
        signal_watch(active.tx, end);
        true
    } else {
        false
    }
}

#[cfg(any(target_os = "macos", test))]
fn cancel() {
    let taken = lock_watcher().take();
    if let Some(active) = taken {
        signal_watch(active.tx, WatchEnd::NotDismissed);
    }
}

#[cfg(any(target_os = "macos", test))]
fn is_active(generation: u64) -> bool {
    lock_watcher()
        .as_ref()
        .is_some_and(|active| active.generation == generation)
}

/// Wait until a mouse-down occurs outside the tray quota popover on macOS, or
/// until cancelled by closing the popover.
///
/// Always resolves `false` off macOS or in headless environments without a
/// running AppKit application.
pub(crate) async fn wait_outside_click() -> bool {
    #[cfg(target_os = "macos")]
    {
        let (generation, rx) = arm();
        std::mem::drop(nsh_core::prelude::run_on_main_thread(move || {
            macos::install(generation);
        }));
        let dismissed = rx.await.unwrap_or(false);
        std::mem::drop(nsh_core::prelude::run_on_main_thread(move || {
            macos::uninstall_if_gen(generation);
        }));
        dismissed
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Whether a mouse-down inside the popover just happened, so a blur caused by
/// that same press must not dismiss it. False off macOS.
pub(crate) fn popover_press_guards_blur() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::press_guards_blur()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Cancel any pending outside-click watcher started by [`wait_outside_click`].
pub(crate) fn cancel_outside_click() {
    #[cfg(target_os = "macos")]
    {
        cancel();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;

    use block2::RcBlock;
    use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{
        NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSWindow,
    };
    use objc2_foundation::NSRect;

    use super::{
        ScreenPoint, ScreenRect, WatchEnd, WindowRole, classify_window, finish, is_active,
        rect_contains, should_dismiss_for_global_click, should_dismiss_for_local_click,
    };

    struct ActiveMonitors {
        generation: u64,
        global: Option<Retained<AnyObject>>,
        local: Option<Retained<AnyObject>>,
    }

    thread_local! {
        static MONITORS: RefCell<Option<ActiveMonitors>> = const { RefCell::new(None) };
    }

    static INSIDE_PRESS_AT_MS: AtomicU64 = AtomicU64::new(0);
    static CLOCK: OnceLock<Instant> = OnceLock::new();

    fn mono_ms() -> u64 {
        CLOCK
            .get_or_init(Instant::now)
            .elapsed()
            .as_millis()
            .min(u128::from(u64::MAX)) as u64
    }

    fn note_inside_press() {
        // `0` means "never". A press at the process start still has to count.
        INSIDE_PRESS_AT_MS.store(mono_ms().max(1), Ordering::Relaxed);
    }

    pub(super) fn press_guards_blur() -> bool {
        super::blur_guarded(mono_ms(), INSIDE_PRESS_AT_MS.load(Ordering::Relaxed))
            || pointer_inside()
    }

    /// Whether the pointer rests inside the popover now. A press makes a
    /// non-activating panel key and then resign it; a content change (an
    /// expanded card making the window taller) can resign it later than the
    /// press guard lasts. While the pointer is still on the panel, that
    /// focus loss is not the user leaving.
    fn pointer_inside() -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let app = NSApplication::sharedApplication(mtm);
        let at = NSEvent::mouseLocation();
        flags_for_points(&app, &[ScreenPoint { x: at.x, y: at.y }]).0
    }

    #[derive(Clone, Copy)]
    enum PopoverPress {
        Inside,
        Outside,
    }

    fn remember_panel_press(role: Option<WindowRole>, press: PopoverPress) {
        if matches!(press, PopoverPress::Inside) || matches!(role, Some(WindowRole::PopoverPanel)) {
            note_inside_press();
        }
    }

    /// Cursor position and, when the event already has a window, where the
    /// click landed in that window. The two disagree for some inactive-app
    /// and injected events; either one inside the panel is an inside click.
    fn click_points(event: &NSEvent, mtm: MainThreadMarker) -> Vec<ScreenPoint> {
        let loc = NSEvent::mouseLocation();
        let mut points = vec![ScreenPoint { x: loc.x, y: loc.y }];
        if let Some(window) = event.window(mtm) {
            let aimed = window.convertPointToScreen(event.locationInWindow());
            points.push(ScreenPoint {
                x: aimed.x,
                y: aimed.y,
            });
        }
        points
    }

    fn flags_for_points(app: &NSApplication, points: &[ScreenPoint]) -> (bool, bool) {
        let mut inside_popover = false;
        let mut inside_status_bar = false;
        for point in points {
            let (pop, bar) = window_hit_flags(app, *point);
            inside_popover |= pop;
            inside_status_bar |= bar;
        }
        (inside_popover, inside_status_bar)
    }

    fn remove_monitors(monitors: ActiveMonitors) {
        if let Some(global) = monitors.global {
            // `global` is the token from `addGlobalMonitorForEventsMatchingMask:handler:`.
            // SAFETY: removed on the AppKit main thread, never from inside a monitor callback.
            unsafe { NSEvent::removeMonitor(&global) };
        }
        if let Some(local) = monitors.local {
            // `local` is the token from `addLocalMonitorForEventsMatchingMask:handler:`.
            // SAFETY: removed on the AppKit main thread, never from inside a monitor callback.
            unsafe { NSEvent::removeMonitor(&local) };
        }
    }

    fn to_screen_rect(rect: NSRect) -> ScreenRect {
        ScreenRect {
            x: rect.origin.x,
            y: rect.origin.y,
            width: rect.size.width,
            height: rect.size.height,
        }
    }

    fn is_primary_left_click(event: &NSEvent) -> bool {
        event.r#type() == NSEventType::LeftMouseDown
            && !event
                .modifierFlags()
                .contains(NSEventModifierFlags::Control)
    }

    fn classify_ns_window(window: &NSWindow) -> WindowRole {
        let class_name = window.class().name().to_str().unwrap_or("");
        classify_window(class_name, window.level())
    }

    fn window_hit_flags(app: &NSApplication, point: ScreenPoint) -> (bool, bool) {
        let mut inside_popover = false;
        let mut inside_status_bar = false;
        let windows = app.windows();
        for idx in 0..windows.len() {
            let window = windows.objectAtIndex(idx);
            if !window.isVisible() {
                continue;
            }
            match classify_ns_window(&window) {
                WindowRole::PopoverPanel => {
                    if rect_contains(to_screen_rect(window.frame()), point) {
                        inside_popover = true;
                    }
                }
                WindowRole::StatusBarItem => {
                    if rect_contains(to_screen_rect(window.frame()), point) {
                        inside_status_bar = true;
                    }
                }
                WindowRole::PopupMenu | WindowRole::Other => {}
            }
        }
        (inside_popover, inside_status_bar)
    }

    pub(super) fn install(generation: u64) {
        let Some(mtm) = MainThreadMarker::new() else {
            finish(generation, WatchEnd::NotDismissed);
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        if !app.isRunning() {
            finish(generation, WatchEnd::NotDismissed);
            return;
        }
        if !is_active(generation) {
            return;
        }

        if let Some(prev) = MONITORS.with(|slot| slot.borrow_mut().take()) {
            remove_monitors(prev);
        }

        let mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;

        let global_block = RcBlock::new(move |event_ptr: NonNull<NSEvent>| {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            // SAFETY: AppKit delivers a valid `NSEvent` reference for the duration
            // of the global monitor callback.
            let event = unsafe { event_ptr.as_ref() };
            let primary_left = is_primary_left_click(event);
            let app = NSApplication::sharedApplication(mtm);
            let (inside_popover, inside_status_bar) =
                flags_for_points(&app, &click_points(event, mtm));
            remember_panel_press(
                None,
                if inside_popover {
                    PopoverPress::Inside
                } else {
                    PopoverPress::Outside
                },
            );
            if should_dismiss_for_global_click(primary_left, inside_popover, inside_status_bar) {
                // Never call `NSEvent::removeMonitor` inside the handler block itself;
                // completing the channel triggers uninstall on a subsequent main-thread hop.
                finish(generation, WatchEnd::Dismissed);
            }
        });

        let local_block = RcBlock::new(move |event_ptr: NonNull<NSEvent>| -> *mut NSEvent {
            if let Some(mtm) = MainThreadMarker::new() {
                // SAFETY: AppKit delivers a valid `NSEvent` reference for the duration
                // of the local monitor callback.
                let event = unsafe { event_ptr.as_ref() };
                let primary_left = is_primary_left_click(event);
                let role = event.window(mtm).map(|w| classify_ns_window(&w));
                let app = NSApplication::sharedApplication(mtm);
                let (inside_popover, inside_status_bar) =
                    flags_for_points(&app, &click_points(event, mtm));
                remember_panel_press(
                    role,
                    if inside_popover {
                        PopoverPress::Inside
                    } else {
                        PopoverPress::Outside
                    },
                );
                if should_dismiss_for_local_click(
                    role,
                    primary_left,
                    inside_popover,
                    inside_status_bar,
                ) {
                    finish(generation, WatchEnd::Dismissed);
                }
            }
            event_ptr.as_ptr()
        });

        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global_block);
        // `local_block` returns the original non-null `NSEvent` pointer unchanged.
        // SAFETY: the handler does not free or replace that event, and monitors are removed on the main thread outside callbacks.
        let local =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local_block) };

        if global.is_none() && local.is_none() {
            finish(generation, WatchEnd::NotDismissed);
            return;
        }

        MONITORS.with(|slot| {
            *slot.borrow_mut() = Some(ActiveMonitors {
                generation,
                global,
                local,
            });
        });
    }

    pub(super) fn uninstall_if_gen(generation: u64) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let taken = MONITORS.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if borrow
                .as_ref()
                .is_some_and(|active| active.generation == generation)
            {
                borrow.take()
            } else {
                None
            }
        });
        if let Some(monitors) = taken {
            remove_monitors(monitors);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_window_matches_panel_status_menu_and_other() {
        assert_eq!(classify_window("NshPanel", 25), WindowRole::PopoverPanel);
        assert_eq!(classify_window("_NshPanel", 25), WindowRole::PopoverPanel);
        assert_eq!(
            classify_window("NSStatusBarWindow", 25),
            WindowRole::StatusBarItem
        );
        assert_eq!(
            classify_window("NSCarbonMenuWindow", 101),
            WindowRole::PopupMenu
        );
        assert_eq!(classify_window("NSWindow", 101), WindowRole::PopupMenu);
        assert_eq!(
            classify_window("NSPopupMenuWindow", 25),
            WindowRole::PopupMenu
        );
        assert_eq!(classify_window("NshWindow", 0), WindowRole::Other);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn popup_menu_window_level_matches_appkit() {
        assert_eq!(
            POPUP_MENU_WINDOW_LEVEL,
            objc2_app_kit::NSPopUpMenuWindowLevel
        );
    }

    #[test]
    fn blur_guard_covers_the_press_and_then_expires() {
        assert!(!blur_guarded(1_000, 0));
        assert!(blur_guarded(1_000, 1_000));
        assert!(blur_guarded(1_000 + BLUR_GUARD_MS - 1, 1_000));
        assert!(!blur_guarded(1_000 + BLUR_GUARD_MS, 1_000));
    }

    #[test]
    fn rect_contains_handles_interior_edges_and_outside() {
        let rect = ScreenRect {
            x: 100.0,
            y: 200.0,
            width: 340.0,
            height: 468.0,
        };
        assert!(rect_contains(rect, ScreenPoint { x: 250.0, y: 400.0 }));
        assert!(rect_contains(rect, ScreenPoint { x: 100.0, y: 200.0 }));
        assert!(rect_contains(rect, ScreenPoint { x: 440.0, y: 668.0 }));
        assert!(!rect_contains(rect, ScreenPoint { x: 99.9, y: 400.0 }));
        assert!(!rect_contains(rect, ScreenPoint { x: 440.1, y: 400.0 }));
        assert!(!rect_contains(rect, ScreenPoint { x: 250.0, y: 199.9 }));
        assert!(!rect_contains(rect, ScreenPoint { x: 250.0, y: 668.1 }));
        assert!(!rect_contains(
            ScreenRect { width: 0.0, ..rect },
            ScreenPoint { x: 100.0, y: 200.0 }
        ));
    }

    #[test]
    fn local_click_rules_preserve_popover_menus_and_primary_tray_toggle() {
        // Clicks inside the popover panel or its popup context menu never dismiss.
        assert!(!should_dismiss_for_local_click(
            Some(WindowRole::PopoverPanel),
            true,
            true,
            false
        ));
        assert!(!should_dismiss_for_local_click(
            Some(WindowRole::PopupMenu),
            true,
            false,
            false
        ));
        assert!(!should_dismiss_for_local_click(
            Some(WindowRole::Other),
            true,
            true,
            false
        ));

        // StatusBar primary left-click delegates toggle to LeftMouseUp; right/ctrl-click dismisses.
        assert!(!should_dismiss_for_local_click(
            Some(WindowRole::StatusBarItem),
            true,
            false,
            true
        ));
        assert!(should_dismiss_for_local_click(
            Some(WindowRole::StatusBarItem),
            false,
            false,
            true
        ));

        // Clicking SkillStar's main window or another non-popover window dismisses.
        assert!(should_dismiss_for_local_click(
            Some(WindowRole::Other),
            true,
            false,
            false
        ));

        // Unknown window falls back to status-bar bounds exclusion only for primary left-click.
        assert!(!should_dismiss_for_local_click(None, true, false, true));
        assert!(should_dismiss_for_local_click(None, false, false, true));
        assert!(should_dismiss_for_local_click(None, true, false, false));
    }

    #[test]
    fn global_click_rules_dismiss_outside_except_popover_and_primary_tray_icon() {
        assert!(should_dismiss_for_global_click(true, false, false));
        assert!(should_dismiss_for_global_click(false, false, false));
        assert!(!should_dismiss_for_global_click(true, true, false));
        assert!(!should_dismiss_for_global_click(false, true, false));
        assert!(!should_dismiss_for_global_click(true, false, true));
        assert!(should_dismiss_for_global_click(false, false, true));
    }

    #[tokio::test]
    async fn watcher_arm_finish_cancel_and_generation_guard() {
        let (gen1, rx1) = arm();
        assert!(is_active(gen1));
        assert!(finish(gen1, WatchEnd::Dismissed));
        assert!(!is_active(gen1));
        assert!(
            !finish(gen1, WatchEnd::Dismissed),
            "finish is one-shot per generation"
        );
        assert!(rx1.await.expect("gen1 result"));

        let (gen2, rx2) = arm();
        cancel();
        assert!(!is_active(gen2));
        assert!(!rx2.await.expect("cancelled watcher resolves false"));

        let (gen3, rx3) = arm();
        let (gen4, rx4) = arm();
        assert!(!rx3.await.expect("superseded generation resolves false"));
        assert!(
            !finish(gen3, WatchEnd::Dismissed),
            "stale generation cannot finish gen4"
        );
        assert!(is_active(gen4));
        assert!(finish(gen4, WatchEnd::Dismissed));
        assert!(rx4.await.expect("gen4 resolves true"));
    }
}
