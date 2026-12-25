//! 面板动作转发给页面（挂载）或自己动手（托盘窗口）时用的一枚意图标记。
//! Kit 的 `Intent` + `quota_popover_mount.rs` 的订阅体；nsh 里「转发还是自己来」的
//! 判断收在 [`forward_or_local`] 一处。


use super::super::quota_popover_view::{PanelCx, QuotaPopoverPanel};

/// 面板意图。挂载时转发回账号页；托盘窗口里按面板自己的语义收场。
pub(crate) enum QuotaIntent {
    Reveal(String),
    OpenAgent(String),
    Reauth(String),
    Reset(String),
    Workbench,
    Privacy,
    RefreshAll,
    DismissError,
    DismissRestart,
    Restart(String),
    Add,
}

/// 挂载时转发动作回账号页（Kit 的 Intent 订阅体）；托盘窗口里按面板自己的语义收场。
/// 挂载时面板的事件在页面的借用里分发，直接 `page.with` 会撞重入（page.rs 的借用
/// 检查）——转发推迟到这一拍的任务里落（与 [`super::QuotaPopoverPanel::forward_to_page`]
/// 同一道口）。
pub(crate) fn forward_or_local(panel: &mut QuotaPopoverPanel, cx: &PanelCx, intent: QuotaIntent) {
    let Some(page) = panel.page.clone() else {
        forward_local(panel, cx, intent);
        cx.notify();
        return;
    };
    let masked = panel.state.privacy_mode;
    cx.spawn_with(move |_cx| async move {
        match intent {
            QuotaIntent::Privacy => {
                page.with(move |page, _cx| page.state.privacy_mode = masked);
                page.notify();
            }
            QuotaIntent::DismissError => {
                page.with(|page, _cx| page.state.dismiss_error());
                page.with(|page, cx| page.sync_quota(cx));
                page.notify();
            }
            QuotaIntent::DismissRestart => {
                page.with(|page, cx| page.dismiss_restart(cx));
                page.notify();
            }
            QuotaIntent::RefreshAll => {
                page.with(|page, cx| page.refresh_all_quotas(cx));
            }
            QuotaIntent::Restart(id) => {
                page.with(move |page, cx| page.restart_offered(&id, cx));
            }
            QuotaIntent::Reveal(ref id) | QuotaIntent::Reauth(ref id) | QuotaIntent::Reset(ref id) => {
                let kind = intent.clone_for_page();
                let id = id.clone();
                page.with(move |page, cx| {
                    page.close_quota_popover(cx);
                    let agent = page
                        .state
                        .accounts
                        .iter()
                        .find(|row| row.id == id)
                        .map(|row| row.agent.clone());
                    if let Some(agent) = agent {
                        page.state.select_agent(&agent, Some(&id));
                    }
                    match kind {
                        PageIntent::Reauth => page.run_reauth(&id, cx),
                        PageIntent::Reset => page.request_reset(&id, cx),
                        _ => {}
                    }
                });
                crate::events::publish_shell_event(crate::events::ShellEvent::SelectPage(
                    crate::nav::PageId::Accounts,
                ));
                crate::single_instance::focus_main();
            }
            QuotaIntent::OpenAgent(agent) => {
                page.with(move |page, cx| {
                    page.close_quota_popover(cx);
                    page.state.select_agent(&agent, None);
                });
                crate::events::publish_shell_event(crate::events::ShellEvent::SelectPage(
                    crate::nav::PageId::Accounts,
                ));
                crate::single_instance::focus_main();
            }
            QuotaIntent::Workbench | QuotaIntent::Add => {
                let add = matches!(intent, QuotaIntent::Add);
                page.with(move |page, cx| {
                    page.close_quota_popover(cx);
                    if add {
                        let target = page
                            .state
                            .selected
                            .clone()
                            .or_else(|| page.state.agents.first().map(|r| r.id.clone()));
                        page.open_add(target.as_deref());
                    }
                });
                crate::events::publish_shell_event(crate::events::ShellEvent::SelectPage(
                    crate::nav::PageId::Accounts,
                ));
                crate::single_instance::focus_main();
            }
        }
    });
    cx.notify();
}

/// 托盘窗口（没有页面）里的收场：按面板自己的语义来。
fn forward_local(panel: &mut QuotaPopoverPanel, cx: &PanelCx, intent: QuotaIntent) {
    match intent {
        QuotaIntent::DismissError => panel.state.dismiss_error(),
        QuotaIntent::DismissRestart => {
            panel.restart_client = None;
            panel.restart_account = None;
        }
        QuotaIntent::RefreshAll => {
            let ids: Vec<String> = panel.state.accounts.iter().map(|row| row.id.clone()).collect();
            for id in ids {
                panel.quota_refresh(&id, cx);
            }
        }
        QuotaIntent::Restart(id) => {
            panel.restart_account = Some(id);
            panel.quota_restart_client(cx);
        }
        QuotaIntent::Reveal(_) | QuotaIntent::Reauth(_) | QuotaIntent::Reset(_) => {
            panel.close_request(cx);
        }
        QuotaIntent::OpenAgent(_) | QuotaIntent::Workbench | QuotaIntent::Add => {
            panel.close_request(cx);
        }
        QuotaIntent::Privacy => {}
    }
}

/// 面板意图落回页面时的那几个直接动作。
enum PageIntent {
    Reauth,
    Reset,
    Other,
}

impl QuotaIntent {
    fn clone_for_page(&self) -> PageIntent {
        match self {
            QuotaIntent::Reauth(_) => PageIntent::Reauth,
            QuotaIntent::Reset(_) => PageIntent::Reset,
            _ => PageIntent::Other,
        }
    }
}
