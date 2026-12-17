use super::super::quota_popover::{QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W};
use super::*;

impl QuotaPopoverView {
    pub(super) fn menu_height(&self) -> f32 {
        let height = self.panel_height.get();
        // 底栏及外框 35，菜单两侧内边距和边框 14，顶部留 5。
        if height > 0. {
            (height - 54.).clamp(32., 248.)
        } else {
            248.
        }
    }

    pub(super) fn fit_panel(&self, panel: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let height = self.panel_height.clone();
        let menu = self.auto_refresh_open;
        let entity = cx.entity_id();
        let native = self.fit_window;
        let bottom = self.anchor_bottom;
        // 面板按内容排版，不受上一帧窗口高度约束，展开备选时才能重新长高。
        div()
            .flex()
            .flex_col()
            .w(px(QUOTA_POPOVER_W))
            .on_children_prepainted(move |children, window, _| {
                let Some(panel) = children.first() else {
                    return;
                };
                let h = f32::from(panel.size.height).ceil().min(QUOTA_POPOVER_MAX_H);
                let changed = height.replace(h) != h;
                if h <= 0. || !changed && !native {
                    return;
                }
                let resize = native && (f32::from(window.viewport_size().height) - h).abs() >= 1.;
                if resize || menu && changed {
                    let measured = height.clone();
                    window.on_next_frame(move |window, cx| {
                        if measured.get() != h {
                            return;
                        }
                        if resize {
                            resize_panel(window, h, bottom, cx);
                        }
                        if menu {
                            cx.notify(entity);
                        }
                    });
                }
            })
            .child(panel)
            .into_any_element()
    }

    pub(super) fn empty(&self, cx: &Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let locale = self.locale;
        div()
            .id("quota-popover-empty")
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .px(px(20.))
            .py(px(26.))
            .child(
                div()
                    .size(px(36.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::icons::icon("users", 16., Token::FgMuted.color(mode))),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(locale, "quotaPopover.emptyTitle")),
            )
            .child(
                div()
                    .id("quota-popover-empty-hint")
                    .text_center()
                    .w_full()
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(Token::FgMuted.color(mode))
                    .child(t(locale, "quotaPopover.emptyHint"))
                    .test_support(),
            )
            .child(
                div()
                    .id("quota-popover-empty-cta")
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Intent::Workbench)))
                    .mt(px(4.))
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .bg(Token::Accent.color(mode))
                    .text_color(Token::OnAccent.color(mode))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(locale, "quotaPopover.emptyAction"))
                    .test_support(),
            )
            .test_support()
    }
}

fn resize_panel(window: &mut Window, height: f32, _bottom: bool, _cx: &mut App) {
    let size = size(px(QUOTA_POPOVER_W), px(height));
    #[cfg(target_os = "windows")]
    if _bottom {
        use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
        use windows::Win32::{
            Foundation::{HWND, RECT},
            UI::WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
        };
        // SetWindowPos 同步派发窗口消息，先和 GPUI 自己的 resize 一样释放更新借用。
        window
            .spawn(_cx, async move |cx| {
                let Ok(Some((raw, delta))) = cx.update(|w, _| {
                    let handle = w.window_handle().ok()?;
                    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
                        return None;
                    };
                    let delta = ((height - f32::from(w.viewport_size().height)) * w.scale_factor())
                        .round() as i32;
                    Some((raw, delta))
                }) else {
                    return;
                };
                if delta == 0 {
                    return;
                }
                let hwnd = HWND(raw.hwnd.get() as *mut _);
                let mut rect = RECT::default();
                // SAFETY: HWND 来自当前线程的存活窗口，取出后未挂起，rect 在整个调用期间有效。
                let result = unsafe {
                    GetWindowRect(hwnd, &mut rect).and_then(|_| {
                        SetWindowPos(
                            hwnd,
                            None,
                            rect.left,
                            rect.top - delta,
                            rect.right - rect.left,
                            rect.bottom - rect.top + delta,
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        )
                    })
                };
                if let Err(error) = result {
                    eprintln!("tray window resize: {error}");
                    // 关闭窗口后无需重试。
                    cx.update(|window, _| window.resize(size)).ok();
                }
            })
            .detach();
        return;
    }
    window.resize(size);
}

impl QuotaPopoverView {
    pub(super) fn feedback(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let mode = self.mode;
        let locale = self.locale;
        let mut strips = Vec::new();
        let strip = |id: &'static str, text: String, error: bool, icon: &'static str| {
            let (ink, edge, bg) = if error {
                (Token::DangerFg, Token::DangerBorder, Token::DangerBg)
            } else {
                (Token::AccentFg, Token::AccentSoftEdge, Token::AccentSoft)
            };
            div()
                .id(id)
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .mx(px(8.))
                .mt(px(6.))
                .mb(px(2.))
                .px(px(8.))
                .py(px(5.))
                .rounded(px(8.))
                .border_1()
                .border_color(edge.color(mode))
                .bg(bg.color(mode))
                .text_color(ink.color(mode))
                .text_size(px(10.))
                .line_height(px(15.))
                .child(crate::icons::icon(icon, 12., ink.color(mode)))
                .child(
                    div()
                        .id(format!("{id}-text"))
                        .flex_1()
                        .min_w(px(0.))
                        .line_clamp(2)
                        .child(text)
                        .test_support(),
                )
        };
        let button = |id: &'static str, key: &'static str, icon: &'static str, ink: Token| {
            let label = t(locale, key);
            div()
                .id(id)
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .rounded(px(5.))
                .cursor_pointer()
                .aria_label(label)
                .tooltip(crate::chrome::tip(label))
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(crate::icons::icon(
                    icon,
                    if icon == "refresh" { 11. } else { 12. },
                    ink.color(mode),
                ))
        };
        let banner = self.state.banner.as_ref();
        if let Some(text) = banner
            .map(|b| &b.text)
            .or(self.state.error.as_ref())
            .filter(|s| !s.is_empty())
        {
            let mut row = strip("quota-popover-error", text.clone(), true, "alertTriangle");
            if banner
                .and_then(|b| b.retry_id.as_ref())
                .is_some_and(|id| !id.is_empty())
            {
                row = row.child(
                    button(
                        "quota-popover-error-retry",
                        "quotaPopover.retry",
                        "refresh",
                        Token::DangerFg,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.quota_retry_error(cx)))
                    .test_support(),
                );
            }
            strips.push(
                row.child(
                    button(
                        "quota-popover-error-close",
                        "quotaPopover.dismissError",
                        "x",
                        Token::DangerFg,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.state.dismiss_error();
                        if view.mounted {
                            cx.emit(Intent::DismissError);
                        }
                        cx.notify();
                    }))
                    .test_support(),
                )
                .test_support()
                .into_any_element(),
            );
        }
        if let Some(client) = self.restart_client.as_deref() {
            let busy = self.restart_account.is_some() && self.restart_account == self.state.busy_id;
            let label = t(locale, "accountsPage.restartClient");
            let mut action = div()
                .id("quota-popover-restart-button")
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(22.))
                .px(px(8.))
                .rounded(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .aria_label(label);
            action = if busy {
                action.child(crate::icons::spin(
                    "quota-restart-spin".into(),
                    "refresh",
                    12.,
                    Token::AccentFg.color(mode),
                    cx,
                ))
            } else {
                action
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                    .child(label)
                    .on_click(cx.listener(|view, _, _, cx| view.quota_restart_client(cx)))
            };
            strips.push(
                strip(
                    "quota-popover-restart",
                    tf(locale, "accountsPage.restartHint", &[("client", client)]),
                    false,
                    "refresh",
                )
                .py(px(4.))
                .pr(px(4.))
                .child(action.test_support())
                .child(
                    button(
                        "quota-popover-restart-close",
                        "common.close",
                        "x",
                        Token::AccentFg,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        if view.mounted {
                            cx.emit(Intent::DismissRestart);
                        } else {
                            view.restart_client = None;
                            view.restart_account = None;
                        }
                        cx.notify();
                    }))
                    .test_support(),
                )
                .test_support()
                .into_any_element(),
            );
        }
        if let Some(notice) = &self.notice {
            strips.push(
                strip(
                    "quota-popover-notice",
                    notice.clone(),
                    self.notice_error,
                    if self.notice_error {
                        "alertTriangle"
                    } else {
                        "checkCircle"
                    },
                )
                .test_support()
                .into_any_element(),
            );
        }
        strips
    }
}
