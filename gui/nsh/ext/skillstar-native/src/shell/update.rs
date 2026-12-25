//! 「安装并重启」（D-138）：关于页或提示条上点了之后，先看有没有可取消的
//! 后台任务（有就和退出一样先问），再让域层校验并暂存更新、启动换包脚本，
//! 然后退出。换包脚本等这个进程退了才换、才拉起新版本。
//!
//! 暂存更新的事由设置页给（[`super::PageHost::update_installer`]）：更新通道归它管。

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{
    events::{ShellEvent, ToastAction, ToastKind, ToastRequest, ToastTone, publish_toast_request},
    i18n,
    page::Cx,
    shell::{Shell, host::cancellable_jobs, quit::Interrupt, startup},
};

/// 「正在准备」的提示条与失败原因共用它：原因在原位换上。
const NOTICE_KEY: &str = "app-update";

impl Shell {
    /// 产品入口：跟上安装包的后台下载。这一段运行里下载完的那一次，提示条
    /// 上给「安装并重启」；之后不再提（关于页一直有）。
    pub(super) fn follow_update(&mut self, cx: &Cx<Self>) {
        // 上一次「安装并重启」在退出之后才失败：应用已经被换包脚本拉回来
        // 了，先说一声为什么还是旧版本。
        if let Some(failure) = ss_core::infra::release_update::take_install_failure() {
            self.update_not_installed(&failure);
        }
        let mut updates = ss_core::infra::release_update::subscribe();
        cx.spawn_with(move |cx| async move {
            loop {
                if updates.changed().await.is_err() {
                    return;
                }
                let state = updates.borrow_and_update().clone();
                let ss_core::infra::release_update::UpdateState::Ready { version, .. } = state
                else {
                    continue;
                };
                cx.with(|shell, _cx| shell.update_downloaded(version));
            }
        });
    }

    /// 换包脚本在应用退出后没能换成：原应用被拉回来了，安装包还在，所以
    /// 提示条上照旧能再试一次。
    fn update_not_installed(&mut self, failure: &ss_core::infra::release_update::InstallFailure) {
        let message = match failure {
            ss_core::infra::release_update::InstallFailure::Refused { .. } => {
                i18n::t(self.locale, "settings.updateNotInstalledRefused").to_owned()
            }
            ss_core::infra::release_update::InstallFailure::Failed { detail } => {
                i18n::tf(self.locale, "settings.updateNotInstalled", &[("error", detail)])
            }
        };
        let action = self.install_action();
        publish_toast_request(ToastRequest {
            tone: ToastTone::Error,
            message,
            replace_key: Some(NOTICE_KEY.into()),
            pinned: true,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
            action: Some(action),
        });
    }

    fn update_downloaded(&mut self, version: String) {
        let action = self.install_action();
        publish_toast_request(ToastRequest {
            tone: ToastTone::Info,
            message: i18n::tf(self.locale, "settings.updateReadyToast", &[("version", &version)]),
            replace_key: Some(NOTICE_KEY.into()),
            pinned: false,
            ttl_ms: None,
            kind: Some(ToastKind::Action),
            pending: None,
            undo: false,
            action: Some(action),
        });
    }

    /// 提示条上「安装并重启」那个动作：走事件，壳在渲染开头处理（通知带的监听器里
    /// 不碰壳）。
    fn install_action(&self) -> ToastAction {
        ToastAction {
            label: i18n::t(self.locale, "settings.updateInstall").to_owned(),
            run: Rc::new(|| {
                crate::events::publish_shell_event(ShellEvent::RestartForUpdate);
            }),
        }
    }

    /// 关于页「安装并重启」与提示条上的同一个动作。
    pub(crate) fn request_update_restart(&mut self, cx: &Cx<Self>) {
        if self.updating {
            return;
        }
        for page in &self.pages {
            page.host.dismiss_popovers();
        }
        if cancellable_jobs(&self.pages).is_empty() {
            self.install_update_and_quit(cx);
            return;
        }
        self.allow_quit(Interrupt::Restart, cx);
    }

    /// 暂存更新并退出。域层返回时换包脚本已经在等这个进程；准备要一两秒，
    /// 期间提示条上说一声，失败就把原因换上。
    pub(super) fn install_update_and_quit(&mut self, cx: &Cx<Self>) {
        if self.updating {
            return;
        }
        let Some(installer) = self
            .settings
            .as_ref()
            .and_then(|settings| settings.update_installer())
        else {
            // 没有更新通道（单测、或者设置页没登记）：没有可安装的东西。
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
        let current = startup::product_version();
        let job = blocking(move || installer.prepare_restart(current));
        cx.spawn_with(move |cx| async move {
            let result = match job.await {
                Ok(result) => result,
                Err(error) => Err(error.to_string()),
            };
            cx.with(|shell, _cx| match result {
                Ok(()) => shell.exit(),
                Err(reason) => shell.update_failed(reason),
            });
        });
    }

    fn update_failed(&mut self, reason: String) {
        self.updating = false;
        publish_toast_request(ToastRequest {
            tone: ToastTone::Error,
            message: format!("{}: {reason}", i18n::t(self.locale, "settings.updateInstall")),
            replace_key: Some(NOTICE_KEY.into()),
            pinned: true,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
            action: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::Shell;
    use crate::{
        events::{ShellEvent, ToastRequest, subscribe_notify, unsubscribe_notify},
        i18n::Locale,
        page::Cx,
        shell::PageSlot,
    };

    #[derive(Default)]
    struct Notice {
        message: String,
        action: Option<String>,
        pinned: bool,
    }

    /// 记下这期间通知条上出现的每一条；返回的闭包停止记录。
    fn record_notices(seen: Rc<std::cell::RefCell<Vec<Notice>>>) -> impl FnOnce() {
        let id = subscribe_notify(Rc::new(move |request: &ToastRequest| {
            seen.borrow_mut().push(Notice {
                message: request.message.clone(),
                action: request.action.as_ref().map(|action| action.label.clone()),
                pinned: request.pinned,
            });
        }));
        move || unsubscribe_notify(id)
    }

    fn shell() -> Cx<Shell> {
        Cx::detached(Shell::new(
            crate::gui_prefs::GuiPrefs::default(),
            Vec::<PageSlot>::new(),
            None,
            None,
        ))
    }

    fn set_english(shell: &Cx<Shell>) {
        shell.update(|shell| shell.locale = Locale::En);
    }

    /// 下载完的那一次：提示条上给「安装并重启」。
    #[test]
    fn a_downloaded_update_offers_install_on_the_notice_band() {
        let shell = shell();
        set_english(&shell);
        let seen: Rc<std::cell::RefCell<Vec<Notice>>> = Rc::default();
        let stop = record_notices(seen.clone());
        shell.with(|shell, _cx| shell.update_downloaded("0.3.1".into()));
        stop();

        let seen = seen.borrow();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].message, "Version 0.3.1 is downloaded");
        assert_eq!(seen[0].action.as_deref(), Some("Install and restart"));
    }

    /// 换包脚本在退出后失败：下次启动说为什么，并且还能再试。
    #[test]
    fn a_failed_swap_is_reported_on_the_next_start() {
        use ss_core::infra::release_update::InstallFailure;
        let shell = shell();
        set_english(&shell);
        let seen: Rc<std::cell::RefCell<Vec<Notice>>> = Rc::default();
        let stop = record_notices(seen.clone());
        shell.update(|shell| {
            shell.update_not_installed(&InstallFailure::Refused {
                detail: "mv: rename a to b: Operation not permitted".into(),
            });
            shell.update_not_installed(&InstallFailure::Failed {
                detail: "the installer exited with code 1".into(),
            });
        });
        stop();

        let seen = seen.borrow();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].pinned, "the failure stays until it is answered");
        assert_eq!(seen[0].action.as_deref(), Some("Install and restart"));
        assert_eq!(seen[1].action.as_deref(), Some("Install and restart"));
        assert!(seen[1].message.contains("the installer exited with code 1"));
    }

    /// 没有更新通道就没有可安装的东西：不开始、不提示。
    #[test]
    fn restart_without_an_update_channel_does_nothing() {
        let shell = shell();
        shell.with(|shell, cx| {
            shell.request_update_restart(cx);
            assert!(!shell.updating);
        });
    }

    /// 提示条上的动作走事件：通知带的监听器里不碰壳，壳在渲染开头处理。
    /// 通知带的动作按钮：点下去要跑的那一下。
    type Actions = Rc<std::cell::RefCell<Vec<Rc<dyn Fn()>>>>;

    #[test]
    fn the_install_action_publishes_a_shell_event() {
        let seen: Rc<std::cell::RefCell<Option<ShellEvent>>> = Rc::default();
        let watcher = seen.clone();
        let event_id = crate::events::subscribe_shell_event(Rc::new(move |event: &ShellEvent| {
            *watcher.borrow_mut() = Some(event.clone());
        }));
        let actions: Actions = Rc::default();
        let sink = actions.clone();
        let notice_id = subscribe_notify(Rc::new(move |request: &ToastRequest| {
            if let Some(action) = &request.action {
                sink.borrow_mut().push(action.run.clone());
            }
        }));
        let shell = shell();
        set_english(&shell);
        shell.with(|shell, _cx| shell.update_downloaded("0.3.1".into()));
        unsubscribe_notify(notice_id);

        let actions = actions.borrow();
        assert_eq!(actions.len(), 1);
        assert!(
            seen.borrow().is_none(),
            "nothing runs until the action is pressed"
        );
        actions[0]();
        crate::events::unsubscribe_shell_event(event_id);
        assert!(matches!(*seen.borrow(), Some(ShellEvent::RestartForUpdate)));
    }
}
