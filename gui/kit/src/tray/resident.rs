//! A warm native window holds the shared quota view only while presented.
use super::*;
use crate::pages::accounts::{
    quota_popover::{QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W},
    quota_popover_view::QuotaPopoverView,
    tray_popover_state::{TrayBlurInput, tray_popover_blur_closes},
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Host {
    panel: Option<Entity<QuotaPopoverView>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.panel.clone())
    }
}

pub(crate) struct Resident {
    handle: AnyWindowHandle,
    host: Entity<Host>,
    presentation: Option<Task<()>>,
    pressed: Rc<Cell<Option<Instant>>>,
}

impl Resident {
    pub(super) fn prepare(cx: &mut Context<ShellView>) {
        let shell = cx.weak_entity();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                Point::default(),
                size(px(QUOTA_POPOVER_W), px(QUOTA_POPOVER_MAX_H)),
            ))),
            titlebar: None,
            kind: WindowKind::PopUp,
            focus: false,
            show: false,
            window_background: WindowBackgroundAppearance::Transparent,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        };
        let request = open_window(options, cx, move |window, cx| {
            let handle = window.window_handle();
            let close = shell.clone();
            window.on_window_should_close(cx, move |_, cx| {
                if let Some(shell) = close.upgrade() {
                    shell.update(cx, |s, cx| s.close_tray_window(handle, false, cx));
                    false
                } else {
                    true
                }
            });
            cx.new(|cx: &mut Context<Host>| {
                cx.observe_window_activation(window, move |host, win, cx| {
                    if host.panel.is_some()
                        && !win.is_window_active()
                        && let Some(shell) = shell.upgrade()
                    {
                        // 先结束 Host 的更新，再让壳解除挂载。
                        cx.defer(move |cx| {
                            shell.update(cx, |shell, cx| shell.close_tray_window(handle, true, cx))
                        });
                    }
                })
                .detach();
                Host::default()
            })
        });
        cx.spawn(async move |shell, cx| {
            let opened = request.await.map(|(handle, host)| Self {
                handle,
                host,
                presentation: None,
                pressed: Rc::default(),
            });
            if let Some(shell) = shell.upgrade() {
                shell.update(cx, |shell, cx| shell.tray_opened(opened, cx));
            } else if let Ok(window) = opened {
                cx.update(|cx| window.dispose(cx));
            }
        })
        .detach();
    }

    pub(super) fn matches(&self, handle: AnyWindowHandle) -> bool {
        self.handle.window_id() == handle.window_id()
    }

    pub(super) fn blur_closes(&self, took_focus: bool, cx: &App) -> bool {
        let panel = self.host.read(cx).panel.as_ref();
        let expanded = panel.and_then(|p| p.read(cx).last_expand);
        tray_popover_blur_closes(TrayBlurInput {
            focused: false,
            open: panel.is_some(),
            took_focus,
            expand_settled: expanded.is_none_or(|at| at.elapsed() > Duration::from_secs(1)),
            press_guards_blur: self
                .pressed
                .get()
                .is_some_and(|at| at.elapsed() < Duration::from_millis(400)),
        })
    }

    pub(super) fn show(
        &mut self,
        panel: Entity<QuotaPopoverView>,
        page: &Entity<AccountsPage>,
        icon: Option<&TrayIcon>,
        focus: bool,
        cx: &mut Context<ShellView>,
    ) {
        self.pressed.set(None);
        let position = native::position(icon, cx);
        panel.update(cx, |view, _| view.anchor_bottom = position.bottom);
        self.host.update(cx, |host, cx| {
            host.panel = Some(panel);
            cx.notify();
        });
        let owner = page.downgrade();
        let handle = self.handle;
        #[cfg(target_os = "macos")]
        let pressed = self.pressed.clone();
        self.presentation = Some(cx.spawn(async move |shell, cx| {
            // 让系统的窗口消息在 GPUI 更新结束后再进入事件循环。
            let result = handle
                .update(cx, |_, window, _| {
                    window.on_next_frame(move |_, cx| {
                        if let Some(page) = owner.upgrade()
                            && page.read(cx).native_quota
                        {
                            page.update(cx, |page, cx| page.resume_usage(cx));
                        }
                    });
                    window.refresh();
                    native::Panel::get(window)
                })
                .and_then(|result| result)
                .and_then(|panel| {
                    panel.show(&position, focus)?;
                    Ok(panel)
                });
            let _panel = match result {
                Ok(panel) => panel,
                Err(error) => {
                    // Shell 可能已退出。
                    shell
                        .update(cx, |shell, cx| {
                            shell.close_tray_window(handle, false, cx);
                            toast(error.to_string(), ToastTone::Error);
                        })
                        .ok();
                    return;
                }
            };
            #[cfg(target_os = "macos")]
            {
                let (_monitors, mut outside) = _panel.watch(&position, pressed);
                while outside.next().await.is_some() {
                    if shell
                        .update(cx, |shell, cx| shell.close_tray_window(handle, false, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }));
    }

    pub(super) fn hide(&mut self, cx: &mut App) {
        if self.host.read(cx).panel.is_none() {
            return;
        }
        self.presentation = None;
        self.host.update(cx, |host, cx| {
            host.panel = None;
            cx.notify();
        });
        let handle = self.handle;
        let host = self.host.downgrade();
        cx.spawn(async move |cx| {
            if cx.update(|cx| {
                host.upgrade()
                    .is_none_or(|host| host.read(cx).panel.is_some())
            }) {
                return;
            }
            // 窗口在关闭偏好或退出时可能已经销毁。
            if let Ok(result) = handle.update(cx, |_, window, _| native::Panel::get(window)) {
                match result {
                    Ok(panel) => panel.hide(),
                    Err(error) => eprintln!("Hide quota window: {error}"),
                }
            }
        })
        .detach();
    }

    pub(crate) fn dispose(self, cx: &mut App) {
        cx.defer(move |cx| {
            // 退出时平台可能先关闭了弹窗。
            self.handle.update(cx, |_, w, _| w.remove_window()).ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Cell, Host, Instant, Rc, Resident, ShellView, Tray, now};
    use gpui_kit::{AppContext, TestAppContext};

    #[gpui_kit::test]
    fn popup_guards_focus_loss_but_dismisses_real_outside_presses(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let shell = cx.new(ShellView::new);
        let page = cx.update(|cx| shell.read(cx).accounts_page().unwrap().clone());
        let panel = page.update(cx, |page, cx| {
            page.native_quota = true;
            page.open_quota_popover(cx);
            page.quota_popover.clone().unwrap()
        });
        let window = cx.add_window(|_, _| Host {
            panel: Some(panel.clone()),
        });
        let host = window.root(cx).unwrap();
        let foreign = cx.add_window(|_, _| Host::default());
        let handle = window.into();
        let pressed = Rc::new(Cell::new(None));
        let resident = Resident {
            handle,
            host: host.clone(),
            presentation: None,
            pressed: pressed.clone(),
        };
        cx.update(|cx| {
            assert!(!resident.blur_closes(false, cx));
            assert!(resident.blur_closes(true, cx));
            pressed.set(Some(Instant::now()));
            assert!(!resident.blur_closes(true, cx));
            pressed.set(None);
        });
        let mut tray = Tray {
            window: Some(resident),
            enabled: true,
            ..Default::default()
        };
        tray.state.toggle(false, now());
        tray.state.took_focus = true;
        panel.update(cx, |v, _| {
            v.expanded.insert("codex".into());
            v.last_expand = Some(Instant::now());
            v.auto_refresh_open = true;
        });
        shell.update(cx, |_, cx| {
            tray.close_requested(foreign.into(), false, &page, cx);
            tray.close_requested(handle, true, &page, cx);
            assert!(page.read(cx).native_quota);
            panel.update(cx, |v, _| v.share_picker_open = true);
            tray.close_requested(handle, false, &page, cx);
            assert!(page.read(cx).native_quota);
            panel.update(cx, |v, _| v.share_picker_open = false);
            tray.close_requested(handle, false, &page, cx);
            assert!(!tray.state.open && tray.state.warm);
            assert!(!page.read(cx).quota_popover_open);
            assert!(!panel.read(cx).auto_refresh_open);
            assert!(panel.read(cx).last_expand.is_none());
            assert!(panel.read(cx).expanded.contains("codex"));
            assert!(host.read(cx).panel.is_none());
            assert!(tray.state.last_blur_dismiss_at.is_some());
        });
        assert!(
            cx.windows()
                .iter()
                .any(|w| w.window_id() == handle.window_id())
        );
        cx.update(|cx| tray.window.take().unwrap().dispose(cx));
        assert!(
            !cx.windows()
                .iter()
                .any(|w| w.window_id() == handle.window_id())
        );
    }
}
