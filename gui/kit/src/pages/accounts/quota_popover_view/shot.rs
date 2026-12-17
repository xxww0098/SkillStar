//! Render only masked groups. A fixed-size backing window also works when
//! the list is taller than the display or the GPU's maximum texture size.
use super::*;
use image::{GenericImage, RgbaImage};
use std::io::Cursor;

impl QuotaPopoverView {
    pub(super) fn share(&mut self, window: AnyWindowHandle, cx: &mut Context<Self>) {
        if self.sharing || self.share_picker_open || self.groups().is_empty() {
            return;
        }
        self.sharing = true;
        self.notice = None;
        self.share_copied = false;
        let capture = self.capture_frame(cx);
        self.share_feedback = None;
        self.share_request = Some(cx.spawn(async move |panel, cx| {
            let encoded = match capture.await {
                Ok(pixels) => {
                    cx.background_executor()
                        .spawn(async move {
                            let mut buffer = Cursor::new(Vec::new());
                            pixels.write_to(&mut buffer, image::ImageFormat::Png)?;
                            Ok(buffer.into_inner())
                        })
                        .await
                }
                Err(error) => Err(error),
            };
            let bytes = match encoded {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!("Failed to capture quota panel: {error}");
                    // No feedback target remains when the panel was already removed.
                    panel
                        .update(cx, |view, cx| {
                            view.sharing = false;
                            view.begin_feedback(false, cx);
                        })
                        .ok();
                    return;
                }
            };
            let image = Image::from_bytes(ImageFormat::Png, bytes);
            if panel
                .update(cx, |view, cx| {
                    view.sharing = false;
                    view.share_picker_open = cfg!(target_os = "macos");
                    cx.write_to_clipboard(ClipboardItem::new_image(&image));
                    view.begin_feedback(true, cx);
                })
                .is_err()
            {
                return;
            }
            #[cfg(target_os = "macos")]
            {
                let result = super::share_macos::present(window, &image.bytes, cx).await;
                // The owner drops the request when the popover is explicitly dismissed.
                panel
                    .update(cx, |view, cx| {
                        view.share_picker_open = false;
                        match result {
                            Ok(()) => cx.emit(Intent::ShareDismissed),
                            Err(error) => eprintln!("Failed to open quota sharing menu: {error}"),
                        }
                        cx.notify();
                    })
                    .ok();
            }
            #[cfg(not(target_os = "macos"))]
            let _ = window;
        }));
        cx.notify();
    }

    fn begin_feedback(&mut self, copied: bool, cx: &mut Context<Self>) {
        let key = if copied {
            "quotaPopover.shareCopied"
        } else {
            "quotaPopover.shareFailed"
        };
        self.show_feedback(key, copied, !copied, cx);
    }

    pub(in crate::pages::accounts) fn show_feedback(
        &mut self,
        key: &'static str,
        copied: bool,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        use crate::quota_long_shot::{COPIED_MS, NOTICE_MS};
        use std::time::Duration;
        self.share_copied = copied;
        self.notice_error = error;
        self.notice = Some(t(self.locale, key).to_owned());
        self.share_feedback = Some(cx.spawn(async move |panel, cx| {
            let mut remaining = NOTICE_MS;
            if copied {
                cx.background_executor()
                    .timer(Duration::from_millis(COPIED_MS))
                    .await;
                if panel
                    .update(cx, |view, cx| {
                        view.share_copied = false;
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                remaining = remaining.saturating_sub(COPIED_MS);
            }
            cx.background_executor()
                .timer(Duration::from_millis(remaining))
                .await;
            // The popover may have been released while the message was visible.
            panel
                .update(cx, |view, cx| {
                    view.notice = None;
                    cx.notify();
                })
                .ok();
        }));
        cx.notify();
    }

    fn capture_frame(&self, cx: &mut App) -> Task<anyhow::Result<RgbaImage>> {
        let capture = Self {
            capturing: true,
            locale: self.locale,
            mode: self.mode,
            expanded: self.expanded.clone(),
            state: AccountsState {
                privacy_mode: true,
                accounts: self.state.accounts.clone(),
                agents: self.state.agents.clone(),
                live: self.state.live.clone(),
                account_order: self.state.account_order.clone(),
                ..Default::default()
            },
            ..Default::default()
        };
        let request = open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(super::super::quota_popover::QUOTA_POPOVER_W), px(768.)),
                ))),
                focus: false,
                show: false,
                titlebar: None,
                kind: WindowKind::PopUp,
                is_resizable: false,
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| capture),
        );
        cx.spawn(async move |cx| {
            let (handle, panel) = request.await?;
            handle.update(cx, |_, window, cx| {
                let result = draw_pages(panel, window, cx);
                window.remove_window();
                result
            })?
        })
    }
}

fn draw_pages(
    panel: Entity<QuotaPopoverView>,
    window: &mut Window,
    cx: &mut App,
) -> anyhow::Result<RgbaImage> {
    window.draw(cx).clear(cx);
    let scale = window.scale_factor();
    let height = (panel.read(cx).capture_height.get() * scale).ceil() as u32;
    let width = (f32::from(window.viewport_size().width) * scale).round() as u32;
    anyhow::ensure!(
        height > 0 && width > 0 && u64::from(width) * u64::from(height) <= 32_000_000,
        "Invalid quota image size {width}x{height}"
    );
    let mut image = RgbaImage::new(width, height);
    let mut y = 0;
    while y < height {
        if y != 0 {
            panel.update(cx, |view, cx| {
                view.capture_offset = y as f32 / scale;
                cx.notify();
            });
            window.draw(cx).clear(cx);
        }
        let tile = window.render_to_image()?;
        let rows = tile.height().min(height - y);
        anyhow::ensure!(
            rows > 0 && tile.width() >= width,
            "Empty or incomplete quota frame"
        );
        let slice = image::imageops::crop_imm(&tile, 0, 0, width, rows);
        image.copy_from(&*slice, 0, y)?;
        y += rows;
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::QuotaPopoverView;
    use crate::quota_long_shot::{COPIED_MS, NOTICE_MS};
    use gpui_kit::{AppContext, TestAppContext};
    use std::time::Duration;

    #[gpui_kit::test]
    fn copy_check_and_notice_expire_independently_without_accessing_the_clipboard(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let panel = cx.new(|_| QuotaPopoverView::default());
        panel.update(cx, |view, cx| view.begin_feedback(true, cx));
        cx.run_until_parked();
        cx.executor()
            .advance_clock(Duration::from_millis(COPIED_MS - 1));
        cx.run_until_parked();
        cx.update(|cx| assert!(panel.read(cx).share_copied));
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(!panel.read(cx).share_copied);
            assert!(panel.read(cx).notice.is_some());
        });
        cx.executor()
            .advance_clock(Duration::from_millis(NOTICE_MS - COPIED_MS));
        cx.run_until_parked();
        cx.update(|cx| assert!(panel.read(cx).notice.is_none()));
    }
}
