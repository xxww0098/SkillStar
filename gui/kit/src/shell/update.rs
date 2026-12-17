//! 「安装并重启」（D-138）：关于页或提示条上点了之后，先看有没有可取消的
//! 后台任务（有就和退出一样先问），再让域层校验并暂存更新、启动换包脚本，
//! 然后退出。换包脚本等这个进程退了才换、才拉起新版本。
use super::*;
use crate::{
    desktop_shell::restart_confirm_copy,
    dialog::Confirm,
    events::{ToastAction, ToastKind, ToastTone, publish_toast_request},
    pages::settings::bridge::product_version,
    single_instance::MainWindow,
};
use gpui_kit::component::WindowExt as _;
use ss_core::infra::release_update::InstallFailure;

/// 「正在准备」的提示条与失败原因共用它：原因在原位换上。
const NOTICE_KEY: &str = "app-update";

impl ShellView {
    /// 产品入口：跟上安装包的后台下载。这一段运行里下载完的那一次，提示条
    /// 上给「安装并重启」；之后不再提（关于页一直有）。
    pub(super) fn follow_update(&mut self, cx: &mut Context<Self>) {
        // 上一次「安装并重启」在退出之后才失败：应用已经被换包脚本拉回来
        // 了，先说一声为什么还是旧版本。
        if let Some(failure) = ss_core::infra::release_update::take_install_failure() {
            self.update_not_installed(&failure, cx);
        }
        let mut updates = ss_core::infra::release_update::subscribe();
        cx.spawn(async move |shell, cx| {
            loop {
                if updates.changed().await.is_err() {
                    return;
                }
                let state = updates.borrow_and_update().clone();
                let ss_core::infra::release_update::UpdateState::Ready { version, .. } = state
                else {
                    continue;
                };
                if shell.update(cx, |shell, cx| shell.update_downloaded(version, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// 换包脚本在应用退出后没能换成：原应用被拉回来了，安装包还在，所以
    /// 提示条上照旧能再试一次。
    fn update_not_installed(&mut self, failure: &InstallFailure, cx: &mut Context<Self>) {
        let message = match failure {
            InstallFailure::Refused { .. } => {
                i18n::t(self.locale, "settings.updateNotInstalledRefused").to_owned()
            }
            InstallFailure::Failed { detail } => {
                i18n::tf(self.locale, "settings.updateNotInstalled", &[("error", detail)])
            }
        };
        let shell = cx.weak_entity();
        publish_toast_request(ToastRequest {
            tone: ToastTone::Error,
            message,
            replace_key: Some(NOTICE_KEY.into()),
            pinned: true,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
            action: Some(ToastAction {
                label: i18n::t(self.locale, "settings.updateInstall").to_owned(),
                run: Rc::new(move |cx| {
                    if let Some(shell) = shell.upgrade() {
                        shell.update(cx, |shell, cx| shell.request_update_restart(cx));
                    }
                }),
            }),
        });
    }

    fn update_downloaded(&mut self, version: String, cx: &mut Context<Self>) {
        let shell = cx.weak_entity();
        publish_toast_request(ToastRequest {
            tone: ToastTone::Info,
            message: i18n::tf(
                self.locale,
                "settings.updateReadyToast",
                &[("version", &version)],
            ),
            replace_key: Some(NOTICE_KEY.into()),
            pinned: false,
            ttl_ms: None,
            kind: Some(ToastKind::Action),
            pending: None,
            undo: false,
            action: Some(ToastAction {
                label: i18n::t(self.locale, "settings.updateInstall").to_owned(),
                run: Rc::new(move |cx| {
                    if let Some(shell) = shell.upgrade() {
                        shell.update(cx, |shell, cx| shell.request_update_restart(cx));
                    }
                }),
            }),
        });
    }

    /// 关于页「安装并重启」与提示条上的同一个动作。
    pub(crate) fn request_update_restart(&mut self, cx: &mut Context<Self>) {
        if self.updating {
            return;
        }
        self.dismiss_quota(cx);
        if self.cancellable_jobs(cx).is_empty() {
            self.install_update_and_quit(cx);
            return;
        }
        let Some(main) = cx.try_global::<MainWindow>().map(|m| m.0) else {
            return;
        };
        let shell = cx.weak_entity();
        cx.defer(move |cx| {
            // 弹窗要主窗口：事件派发时它可能正被借用，和退出确认一样延后一帧。
            if let Err(err) = main.update(cx, |_, window, cx| {
                if let Some(shell) = shell.upgrade() {
                    shell.update(cx, |shell, cx| shell.confirm_update_restart(window, cx));
                }
            }) {
                eprintln!("Show update restart confirmation: {err}");
            }
        });
    }

    fn confirm_update_restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let jobs = self.cancellable_jobs(cx);
        if jobs.is_empty() {
            self.install_update_and_quit(cx);
            return;
        }
        cx.activate(true);
        window.activate_window();
        if window.has_active_dialog(cx) {
            return;
        }
        let copy = restart_confirm_copy(&jobs, self.locale.tag());
        self.quit_prompt = Some(
            Confirm {
                title: copy.title,
                body: copy.body,
                ok: copy.ok_text,
            }
            .show(self.locale, self.mode, window, cx, Self::cancel_and_update),
        );
    }

    fn cancel_and_update(&mut self, cx: &mut Context<Self>) {
        self.quit_prompt = None;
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
        self.install_update_and_quit(cx);
    }

    /// 暂存更新并退出。域层返回时换包脚本已经在等这个进程；准备要一两秒，
    /// 期间提示条上说一声，失败就把原因换上。
    fn install_update_and_quit(&mut self, cx: &mut Context<Self>) {
        if self.updating {
            return;
        }
        let Some(worker) = self
            .settings_page
            .as_ref()
            .and_then(|page| page.read(cx).bridge.clone())
            .and_then(|bridge| bridge.worker())
        else {
            // 没有设置桥（单测、或页面已释放）：没有可安装的东西。
            return;
        };
        self.updating = true;
        publish_toast_request(ToastRequest {
            tone: ToastTone::Info,
            message: i18n::t(self.locale, "settings.updatePreparing").to_owned(),
            replace_key: Some(NOTICE_KEY.into()),
            pinned: false,
            ttl_ms: None,
            kind: Some(ToastKind::Progress),
            pending: Some(true),
            undo: false,
            action: None,
        });
        let current = product_version();
        crate::domain_task::run(
            cx,
            move || worker.prepare_update_restart(&current),
            |shell, result, cx| match result {
                Ok(()) => cx.quit(),
                Err(reason) => shell.update_failed(reason, cx),
            },
        );
    }

    fn update_failed(&mut self, reason: String, cx: &mut Context<Self>) {
        self.updating = false;
        publish_toast_request(ToastRequest {
            tone: ToastTone::Error,
            message: format!(
                "{}: {reason}",
                i18n::t(self.locale, "settings.updateInstall")
            ),
            replace_key: Some(NOTICE_KEY.into()),
            pinned: true,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
            action: None,
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    // 显式导入，不用 `use super::*`：通配会把 GPUI 自己的 `test` 宏带进来，
    // `#[gpui_kit::test]` 展开出的 `#[test]` 就落到它身上，无限递归。
    use crate::events::{ToastRequest, subscribe_notify};
    use crate::single_instance::MainWindow;
    use gpui_kit::base::Root;
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle};
    use ss_core::infra::release_update::InstallFailure;
    use std::rc::Rc;

    use super::ShellView;

    fn mount(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<ShellView>) {
        cx.update(gpui_kit::init);
        let shell = cx.new(|cx| {
            let shell = ShellView::new(cx);
            super::super::menu::install(cx);
            shell
        });
        let win = cx.add_window(|w, cx| {
            cx.set_global(MainWindow(w.window_handle()));
            Root::new(shell.clone(), w, cx)
        });
        (win, shell)
    }

    /// 通知条上出现的一条：正文、操作的字、是否钉住。
    type Notice = (String, Option<String>, bool);

    /// 记下这期间通知条上出现的每一条；返回的闭包停止记录。
    fn record_notices() -> (Rc<std::cell::RefCell<Vec<Notice>>>, impl FnOnce()) {
        let seen: Rc<std::cell::RefCell<Vec<Notice>>> = Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = seen.clone();
        let id = subscribe_notify(Rc::new(move |request: &ToastRequest| {
            let label = request.action.as_ref().map(|action| action.label.clone());
            sink.borrow_mut().push((request.message.clone(), label, request.pinned));
        }));
        (seen, move || crate::events::unsubscribe_notify(id))
    }

    /// 下载完的那一次：提示条上给「安装并重启」。
    #[gpui_kit::test]
    fn a_downloaded_update_offers_install_on_the_notice_band(cx: &mut TestAppContext) {
        let (_win, shell) = mount(cx);
        let (seen, stop) = record_notices();
        shell.update(cx, |shell, cx| shell.update_downloaded("0.3.1".into(), cx));
        stop();

        let seen = seen.borrow();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].0, "新版本 0.3.1 已下载");
        assert_eq!(seen[0].1.as_deref(), Some("安装并重启"));
    }

    /// 没有设置桥就没有可安装的东西：不弹窗、不开始。
    #[gpui_kit::test]
    fn restart_without_a_settings_bridge_does_nothing(cx: &mut TestAppContext) {
        let (win, shell) = mount(cx);
        let dialog_shown = cx.update_window(win.into(), |_, w, cx| {
            shell.update(cx, |shell, cx| shell.request_update_restart(cx));
            w.render_frame(cx);
            w.has_active_dialog(cx)
        });
        assert!(!dialog_shown.unwrap());
        let updating = cx.update(|cx| shell.read(cx).updating);
        assert!(!updating);
    }

    /// 换包脚本在退出后失败：下次启动说为什么，并且还能再试。
    #[gpui_kit::test]
    fn a_failed_swap_is_reported_on_the_next_start(cx: &mut TestAppContext) {
        let (_win, shell) = mount(cx);
        let (seen, stop) = record_notices();
        shell.update(cx, |shell, cx| {
            shell.update_not_installed(
                &InstallFailure::Refused {
                    detail: "mv: rename a to b: Operation not permitted".into(),
                },
                cx,
            );
            shell.update_not_installed(
                &InstallFailure::Failed {
                    detail: "the installer exited with code 1".into(),
                },
                cx,
            );
        });
        stop();

        let seen = seen.borrow();
        assert_eq!(seen.len(), 2);
        assert_eq!(
            seen[0].0,
            "新版本没有装上：系统不允许 SkillStar 替换自己。请在系统询问时点「允许」（或稍后到「系统设置 › 隐私与安全性」里放开），然后再试一次。"
        );
        assert_eq!(seen[0].1.as_deref(), Some("安装并重启"));
        assert!(seen[0].2);
        assert_eq!(
            seen[1].0,
            "新版本没有装上：the installer exited with code 1。可以再试一次，或从发布页下载安装包。"
        );
        assert_eq!(seen[1].1.as_deref(), Some("安装并重启"));
    }
}
