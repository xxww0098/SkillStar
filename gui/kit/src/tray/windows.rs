//! Position in the taskbar monitor's own DPI, including taskbars above the desktop.
use super::*;
use crate::pages::accounts::quota_popover::{
    PopoverRect, QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W, compute_tray_popover_origin,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            HWND_TOPMOST, SW_HIDE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow,
        },
    },
};

pub(super) fn takes_focus() -> bool {
    true
}

/// 置前面的准备。Windows 上收起主窗只是最小化，置前额度窗不会把它带回来。
pub(super) fn prepare_presentation(_: &mut App) -> bool {
    false
}

/// 没有应用级隐藏，也就没有要藏回去的东西。
pub(super) fn restore_hidden(_: bool, _: &mut App) {}

pub(super) struct Position {
    x: f32,
    y: f32,
    scale: f32,
    pub bottom: bool,
}

fn monitor(icon: &RECT) -> anyhow::Result<(PopoverRect, f32)> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut x = 0;
    let mut y = 0;
    // SAFETY: 有效的物理像素矩形，系统提供显示器句柄，输出缓冲区在调用期间独占。
    unsafe {
        let screen = MonitorFromRect(icon, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &mut info).ok()?;
        GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y)?;
    }
    anyhow::ensure!(x > 0, "Invalid monitor DPI");
    let scale = x as f32 / 96.;
    let r = info.rcWork;
    Ok((
        PopoverRect {
            x: r.left as f32 / scale,
            y: r.top as f32 / scale,
            width: (r.right - r.left) as f32 / scale,
            height: (r.bottom - r.top) as f32 / scale,
        },
        scale,
    ))
}

pub(super) fn position(icon: Option<&TrayIcon>, cx: &App) -> Position {
    let icon = icon
        .and_then(TrayIcon::rect)
        .filter(|r| r.size.width > 0 && r.size.height > 0 && r.size.height < 256);
    let r = icon.map(|r| RECT {
        left: r.position.x.round() as i32,
        top: r.position.y.round() as i32,
        right: (r.position.x + f64::from(r.size.width)).round() as i32,
        bottom: (r.position.y + f64::from(r.size.height)).round() as i32,
    });
    let (area, scale) = match monitor(&r.unwrap_or_default()) {
        Ok((bounds, scale)) => (Some(bounds), scale),
        Err(error) => {
            eprintln!("Locate tray monitor: {error}");
            (
                cx.primary_display().map(|d| {
                    let b = d.visible_bounds();
                    PopoverRect {
                        x: b.origin.x.into(),
                        y: b.origin.y.into(),
                        width: b.size.width.into(),
                        height: b.size.height.into(),
                    }
                }),
                1.,
            )
        }
    };
    let icon = r.map(|r| PopoverRect {
        x: r.left as f32 / scale,
        y: r.top as f32 / scale,
        width: (r.right - r.left) as f32 / scale,
        height: (r.bottom - r.top) as f32 / scale,
    });
    let origin = compute_tray_popover_origin(
        icon,
        area,
        Some(QUOTA_POPOVER_W),
        Some(QUOTA_POPOVER_MAX_H),
        "windows",
    );
    Position {
        x: origin.x,
        y: origin.y,
        scale,
        bottom: icon.is_some_and(|r| origin.y < r.y),
    }
}

pub(super) struct Panel {
    hwnd: HWND,
    height: f32,
}
impl Panel {
    pub(super) fn get(window: &Window) -> anyhow::Result<Self> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)?.as_raw()
        else {
            anyhow::bail!("No Win32 handle for quota window");
        };
        Ok(Self {
            hwnd: HWND(handle.hwnd.get() as *mut _),
            height: window.viewport_size().height.into(),
        })
    }

    pub(super) fn show(&self, at: &Position, _focus: bool) -> anyhow::Result<()> {
        let y = if at.bottom {
            at.y + QUOTA_POPOVER_MAX_H - self.height
        } else {
            at.y
        };
        let physical = |logical: f32| (logical * at.scale).round() as i32;
        // SAFETY: HWND 来自主线程上刚借用的弹窗，显隐期间没有让出控制权。
        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                physical(at.x),
                physical(y),
                physical(QUOTA_POPOVER_W),
                physical(self.height),
                SWP_SHOWWINDOW,
            )?;
            // Windows 可按前台锁定策略拒绝夺取焦点，保留已经显示的面板。
            if !SetForegroundWindow(self.hwnd).as_bool() {
                eprintln!("Quota popup stayed in the background");
            }
        }
        Ok(())
    }

    pub(super) fn hide(&self) {
        // SAFETY: 同一线程同步隐藏刚取得的 HWND。返回值只表示此前是否可见。
        let _was_visible = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}
