//! Mirror the workspace job board even when a sheet hides the corner cards.
use super::*;
use crate::desktop_shell::{WindowProgress, compute_window_progress};

#[derive(Default)]
pub(super) struct Indicator {
    last: Option<WindowProgress>,
    #[cfg(target_os = "macos")]
    bar: Option<objc2::rc::Retained<objc2_app_kit::NSProgressIndicator>>,
}

impl ShellView {
    fn window_progress(&self, cx: &App) -> Option<WindowProgress> {
        // Only account refresh currently publishes a fraction. Simultaneous
        // unmeasured jobs must not dilute it.
        compute_window_progress(&self.cancellable_jobs(cx)).or_else(|| {
            let busy = self
                .my_skills_page
                .as_ref()
                .is_some_and(|p| p.read(cx).reinstall_slow)
                || self
                    .skill_cards_page
                    .as_ref()
                    .is_some_and(|p| p.read(cx).has_parked_imports())
                || self
                    .market_jobs
                    .as_ref()
                    .is_some_and(|jobs| jobs.read(cx).has_slow_job());
            busy.then_some(WindowProgress::Indeterminate)
        })
    }

    pub(super) fn sync_window_progress(&mut self, window: &Window, cx: &App) {
        let next = self.window_progress(cx);
        if next == self.progress.last {
            return;
        }
        self.progress.last = next;
        if let Err(error) = self.progress.display(window, next) {
            eprintln!("Desktop progress: {error}");
        }
    }
}

#[cfg(target_os = "macos")]
impl Indicator {
    fn display(
        &mut self,
        _window: &Window,
        progress: Option<WindowProgress>,
    ) -> anyhow::Result<()> {
        use objc2::{MainThreadMarker, MainThreadOnly};
        use objc2_app_kit::{
            NSApplication, NSImageScaling, NSImageView, NSProgressIndicator,
            NSProgressIndicatorStyle,
        };
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("Dock updates require the main thread"))?;
        let app = NSApplication::sharedApplication(mtm);
        let tile = app.dockTile();
        if let Some(progress) = progress {
            let bar = self.bar.get_or_insert_with(|| {
                let size = tile.size();
                let icon = NSImageView::initWithFrame(
                    NSImageView::alloc(mtm),
                    NSRect::new(NSPoint::new(0., 0.), size),
                );
                icon.setImage(app.applicationIconImage().as_deref());
                icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                let frame = NSRect::new(
                    NSPoint::new(size.width * 0.10, size.height * 0.06),
                    NSSize::new(size.width * 0.80, size.height * 0.14),
                );
                let bar =
                    NSProgressIndicator::initWithFrame(NSProgressIndicator::alloc(mtm), frame);
                bar.setStyle(NSProgressIndicatorStyle::Bar);
                bar.setMinValue(0.);
                bar.setMaxValue(1.);
                icon.addSubview(&bar);
                tile.setContentView(Some(&icon));
                bar
            });
            bar.setIndeterminate(progress == WindowProgress::Indeterminate);
            if let WindowProgress::Normal { value } = progress {
                bar.setDoubleValue(value);
            }
        } else {
            tile.setContentView(None);
            self.bar = None;
        }
        tile.display();
        Ok(())
    }
}

#[cfg(target_os = "windows")]
impl Indicator {
    fn display(&mut self, window: &Window, progress: Option<WindowProgress>) -> anyhow::Result<()> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::{
            Foundation::HWND,
            System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            UI::Shell::{
                ITaskbarList3, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TaskbarList,
            },
        };
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)?.as_raw()
        else {
            anyhow::bail!("Expected a Win32 window");
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        // SAFETY: GPUI initializes OLE on this thread. The main window owns
        // the live HWND throughout these calls and no COM pointer escapes.
        unsafe {
            let taskbar: ITaskbarList3 =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            taskbar.HrInit()?;
            match progress {
                None => taskbar.SetProgressState(hwnd, TBPF_NOPROGRESS)?,
                Some(WindowProgress::Indeterminate) => {
                    taskbar.SetProgressState(hwnd, TBPF_INDETERMINATE)?
                }
                Some(WindowProgress::Normal { value }) => {
                    taskbar.SetProgressState(hwnd, TBPF_NORMAL)?;
                    taskbar.SetProgressValue(hwnd, (value * 1000.).round() as u64, 1000)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ShellView, WindowProgress};
    use crate::pages::my_skills::import_modal_state::Phase;
    use gpui_kit::{AppContext, TestAppContext};

    #[gpui_kit::test]
    fn progress_outlives_cancelled_import_if_non_cancellable_work_remains(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let shell = cx.new(ShellView::new);
        shell.update(cx, |shell, cx| {
            let page = shell.my_skills_page.clone().expect("skills");
            assert!(shell.window_progress(cx).is_none());
            page.update(cx, |p, _| {
                p.import_flow.parked = true;
                p.import_modal = Some(Phase::Installing);
            });
            assert_eq!(
                shell.window_progress(cx),
                Some(WindowProgress::Indeterminate)
            );
            page.update(cx, |p, cx| {
                p.close_import(cx);
                p.reinstall_slow = true;
            });
            assert!(shell.cancellable_jobs(cx).is_empty());
            assert_eq!(
                shell.window_progress(cx),
                Some(WindowProgress::Indeterminate)
            );
            page.update(cx, |p, _| p.reinstall_slow = false);
            assert!(shell.window_progress(cx).is_none());
        });
    }
}
