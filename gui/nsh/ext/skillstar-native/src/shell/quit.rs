//! 关窗和退出：后台运行下关窗只是收起；退出（关窗、应用菜单的「退出」、⌘Q）和
//! 「安装并重启」共用一张「中断进行中的任务」确认卡。
//!
//! 确认卡是 [`crate::dialog::Confirm`]（压在整窗之上）。任务都结束了、卡还开着的话，
//! 壳在渲染开头把它收掉（[`super::Shell::sync`]）。

use nsh_core::desktop::CloseReason;

use crate::{dialog, page::Cx, shell::Shell};

/// 要打断什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interrupt {
    /// 退出应用。
    Quit,
    /// 暂存更新后退出：换包脚本等这个进程退了才换、才拉起新版本。
    Restart,
}

impl Shell {
    /// 关窗（红绿灯、⌘W、标题栏按钮）：先收起浮层；开了「关窗后留在后台」就只收起
    /// 主窗，否则和退出走同一条路（有任务在跑先确认）。
    pub(crate) fn close_pressed(&mut self, _reason: CloseReason, cx: &Cx<Self>) {
        for page in &self.pages {
            page.host.dismiss_popovers();
        }
        if self.prefs.background_run {
            self.stow_main_window();
            return;
        }
        self.allow_quit(Interrupt::Quit, cx);
    }

    /// ⌘W（菜单的「关闭窗口」，Kit 的 `Close` 动作）：托盘的额度速览窗开着，键盘在它那儿——
    /// 收它；否则是主窗，走关窗（红绿灯那一条路，原因记成快捷键）。
    pub(crate) fn close_window(&mut self, cx: &Cx<Self>) {
        if self.quota.open {
            self.close_quota_window(cx);
            return;
        }
        self.close_pressed(CloseReason::Shortcut, cx);
    }

    /// 应用菜单的「退出」和 ⌘Q：不管有没有开后台运行都走退出。
    pub(crate) fn quit_requested(&mut self, cx: &Cx<Self>) {
        for page in &self.pages {
            page.host.dismiss_popovers();
        }
        self.allow_quit(Interrupt::Quit, cx);
    }

    /// 退出或重启之前：有能取消的任务就开确认卡（返回 `false`，等用户回答），没有就
    /// 直接做。重复的关窗、重复的点击不再开第二张。
    pub(crate) fn allow_quit(&mut self, interrupt: Interrupt, cx: &Cx<Self>) -> bool {
        let jobs = super::host::cancellable_jobs(&self.pages);
        if jobs.is_empty() {
            if interrupt == Interrupt::Quit {
                self.exit();
            }
            return true;
        }
        // 确认卡要主窗：主窗若是收在后台，先带回来（正借着壳，走不碰壳的那一半）。
        self.reveal_main();
        super::show_main_window();
        // 上一张卡已经被收掉了、壳还没来得及同步：先照实清掉，不然再也开不出下一张。
        if self.confirming.is_some() && !dialog::is_open() {
            self.confirming = None;
        }
        if self.confirming.is_some() {
            return false;
        }
        let copy = match interrupt {
            Interrupt::Quit => {
                crate::desktop_shell::quit_confirm_copy(&jobs, self.locale.tag())
            }
            Interrupt::Restart => {
                crate::desktop_shell::restart_confirm_copy(&jobs, self.locale.tag())
            }
        };
        self.confirming = Some(interrupt);
        dialog::Confirm {
            title: copy.title,
            body: copy.body,
            ok: copy.ok_text,
        }
        .show(cx, |shell, cx| shell.interrupt_confirmed(cx));
        false
    }

    /// 确认卡上按了「中止」：中断各页能取消的任务，然后退出（或接着暂存更新）。
    fn interrupt_confirmed(&mut self, cx: &Cx<Self>) {
        let Some(interrupt) = self.confirming.take() else {
            return;
        };
        for page in &self.pages {
            page.host.cancel_jobs();
        }
        match interrupt {
            Interrupt::Quit => self.exit(),
            Interrupt::Restart => self.install_update_and_quit(cx),
        }
    }
}
