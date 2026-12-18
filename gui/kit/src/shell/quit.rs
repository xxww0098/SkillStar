//! Main-window close and explicit Quit share a single cancellable-task prompt.
use super::*;
use crate::{
    desktop_shell::{Job, quit_confirm_copy},
    dialog::Confirm,
    single_instance::MainWindow,
};
use gpui_kit::component::WindowExt as _;

impl ShellView {
    pub(crate) fn dismiss_quota(&self, cx: &mut Context<Self>) {
        if let Some(page) = &self.accounts_page
            && page.read(cx).quota_popover_open
        {
            page.update(cx, |page, cx| page.close_quota_popover(cx));
        }
    }

    pub(super) fn cancellable_jobs(&self, cx: &App) -> Vec<Job> {
        [
            self.my_skills_page
                .as_ref()
                .and_then(|p| p.read(cx).import_job()),
            self.accounts_page
                .as_ref()
                .and_then(|p| p.read(cx).refresh_job()),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub(super) fn sync_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.quit_prompt
            && self.cancellable_jobs(cx).is_empty()
        {
            self.quit_prompt = None;
            window.close_dialog_by_id(id, cx);
        }
    }

    pub(crate) fn should_close_main(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.dismiss_quota(cx);
        if self.background_run(cx) {
            // 应用级隐藏会把焦点还给上一个应用。从隐藏态弹额度窗时主窗不被带回，
            // 由托盘在置前前处理（`Tray::present`）。macOS 另把 Dock 图标收走。
            #[cfg(target_os = "macos")]
            self.stow_main_window(cx);
            #[cfg(not(target_os = "macos"))]
            window.minimize_window();
            return false;
        }
        self.allow_quit(window, cx)
    }

    pub(crate) fn request_quit(&mut self, cx: &mut Context<Self>) {
        self.dismiss_quota(cx);
        if self.cancellable_jobs(cx).is_empty() {
            cx.quit();
            return;
        }
        let Some(main) = cx.try_global::<MainWindow>().map(|m| m.0) else {
            return;
        };
        let shell = cx.weak_entity();
        cx.defer(move |cx| {
            // App-menu events can be dispatched while the main window is borrowed.
            if let Err(err) = main.update(cx, |_, window, cx| {
                if let Some(shell) = shell.upgrade() {
                    shell.update(cx, |shell, cx| shell.allow_quit(window, cx));
                }
            }) {
                eprintln!("Show quit confirmation: {err}");
            }
        });
    }

    fn allow_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let jobs = self.cancellable_jobs(cx);
        if jobs.is_empty() {
            return true;
        }
        // 确认框要主窗：主窗若是收在后台，先带回来，Dock 图标一并放回。
        #[cfg(target_os = "macos")]
        self.reveal_main(cx);
        cx.activate(true);
        window.activate_window();
        if window.has_active_dialog(cx) {
            return false;
        }
        let copy = quit_confirm_copy(&jobs, self.locale.tag());
        self.quit_prompt = Some(
            Confirm {
                title: copy.title,
                body: copy.body,
                ok: copy.ok_text,
            }
            .show(self.locale, self.mode, window, cx, Self::cancel_and_quit),
        );
        false
    }

    fn cancel_and_quit(&mut self, cx: &mut Context<Self>) {
        self.quit_prompt = None;
        if self.cancellable_jobs(cx).is_empty() {
            return;
        }
        if let Some(page) = &self.my_skills_page
            && page.read(cx).import_job().is_some()
        {
            page.update(cx, MySkillsPage::close_import);
        }
        if let Some(page) = &self.accounts_page
            && page.read(cx).refresh_job().is_some()
        {
            page.update(cx, AccountsPage::cancel_refresh);
        }
        cx.quit();
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountsPage, MainWindow, MySkillsPage, ShellView};
    use crate::pages::my_skills::import_modal_state::Phase;
    use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, component::WindowExt};
    use gpui_kit::{base::Root, test::TestWindowExt as _};

    fn mount(
        cx: &mut TestAppContext,
    ) -> (WindowHandle<Root>, Entity<ShellView>, Entity<MySkillsPage>) {
        cx.update(gpui_kit::init);
        let shell = cx.new(|cx| {
            let shell = ShellView::new(cx);
            super::super::menu::install(cx);
            shell
        });
        let skills = cx.update(|cx| shell.read(cx).my_skills_page.clone().expect("skills"));
        cx.update(|cx| {
            skills.update(cx, |p, cx| {
                p.import_modal = Some(Phase::Scanning);
                p.import_flow.parked = true;
                cx.notify();
            })
        });
        let win = cx.add_window(|w, cx| {
            cx.set_global(MainWindow(w.window_handle()));
            Root::new(shell.clone(), w, cx)
        });
        (win, shell, skills)
    }

    #[gpui_kit::test]
    fn repeat_close_and_finished_import_leave_workspace_running(cx: &mut TestAppContext) {
        let (win, shell, skills) = mount(cx);
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            for _ in 0..2 {
                assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
                w.render_frame(cx);
            }
            assert_eq!(
                w.find("confirm-title").label(),
                Some("取消进行中的任务并退出？")
            );
            w.click("confirm-cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(skills.read(cx).import_flow.parked);
            assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            skills.update(cx, |p, cx| {
                p.import_modal = Some(Phase::Select);
                p.import_flow.parked = false;
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(shell.update(cx, |s, cx| s.should_close_main(w, cx)));
            assert_eq!(skills.read(cx).import_modal, Some(Phase::Select));
        })
        .expect("window");
    }

    #[gpui_kit::test]
    fn explicit_quit_confirms_even_with_background_mode(cx: &mut TestAppContext) {
        let (win, shell, skills) = mount(cx);
        cx.update_window(win.into(), |_, w, cx| {
            let prefs = shell.read(cx).settings_page.clone().expect("prefs");
            prefs.update(cx, |p, cx| {
                p.state.prefs.background_run = true;
                cx.notify();
            });
            shell.update(cx, |s, cx| {
                s.accounts_page
                    .as_ref()
                    .expect("accounts")
                    .update(cx, AccountsPage::open_quota_popover);
                assert!(s.background_run(cx));
            });
            assert!(!w.has_active_dialog(cx));
        })
        .expect("window");
        cx.dispatch_action(win.into(), super::super::menu::Quit);
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(
                !shell
                    .read(cx)
                    .accounts_page
                    .as_ref()
                    .expect("accounts")
                    .read(cx)
                    .quota_popover_open
            );
            w.click("confirm-ok", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(skills.read(cx).import_modal.is_none());
        })
        .expect("window");
    }

    // 只有 macOS 走应用级隐藏；别的平台关窗是最小化，GPUI 的测试窗口没实现
    // `minimize`，那条路无头验不了。
    #[cfg(target_os = "macos")]
    #[gpui_kit::test]
    fn background_run_close_hides_instead_of_quitting(cx: &mut TestAppContext) {
        let (win, shell, skills) = mount(cx);
        cx.update_window(win.into(), |_, w, cx| {
            let prefs = shell.read(cx).settings_page.clone().expect("prefs");
            prefs.update(cx, |p, cx| {
                p.state.prefs.background_run = true;
                cx.notify();
            });
            w.render_frame(cx);
            // 导入还在进行也只藏到后台：后台运行下关窗不问退出。
            assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(skills.read(cx).import_modal.is_some());
            // 收到后台就不再占 Dock：图标摘掉了，托盘按「没有 Dock 图标」重算入口。
            assert!(crate::background::dock_icon_stowed(cx));
        })
        .expect("window");
        assert_eq!(cx.update(|cx| cx.windows().len()), 1);
    }

    // 摘掉的 Dock 图标跟着主窗走：主窗回来就放回，应用级的入口（再次启动、Dock 点击走
    // `focus_main`）和壳这一侧的入口（带任务的退出确认）都一样。「Dock 图标」开关关着时
    // 本来就没有图标，不算摘。
    #[cfg(target_os = "macos")]
    #[gpui_kit::test]
    fn stowed_dock_icon_comes_back_with_the_main_window(cx: &mut TestAppContext) {
        let (win, shell, _) = mount(cx);
        let stowed = |cx: &mut TestAppContext| {
            cx.update(|cx| crate::background::dock_icon_stowed(cx))
        };
        cx.update_window(win.into(), |_, w, cx| {
            let prefs = shell.read(cx).settings_page.clone().expect("prefs");
            prefs.update(cx, |p, cx| {
                p.state.prefs.background_run = true;
                cx.notify();
            });
            assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
        })
        .expect("window");
        assert!(stowed(cx));
        // 窗口的根是 GPUI Kit 的 `base::Root`，壳包在里面：应用级入口也得找得到它。
        cx.update(crate::single_instance::focus_main);
        assert!(!stowed(cx));
        cx.update_window(win.into(), |_, w, cx| {
            // 再关一次照样摘；壳这一侧的入口放回去。
            assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
            assert!(crate::background::dock_icon_stowed(cx));
            shell.update(cx, |s, cx| s.reveal_main(cx));
            assert!(!crate::background::dock_icon_stowed(cx));
            let prefs = shell.read(cx).settings_page.clone().expect("prefs");
            prefs.update(cx, |p, cx| {
                p.state.prefs.dock_icon = false;
                cx.notify();
            });
            assert!(!shell.update(cx, |s, cx| s.should_close_main(w, cx)));
            assert!(!crate::background::dock_icon_stowed(cx));
        })
        .expect("window");
    }
}
