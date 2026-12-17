//! accounts 页的真实动作接线 —— 卡片的刷新 / 切换 / 签到 / 删除、批量动作与添加弹窗
//! 的提交都落到 [`AccountsBridge`]，不再只改本地 state。
//!
//! 页面只依赖 [`AccountsBridge`] trait（测试注入假桥）。没有注入桥时（旧骨架测试）
//! 保留原来的本地动作：刷新把 id 塞进 refreshing_ids、切换改 selected、批量删除本地 retain。

mod add;
mod refresh;
pub use refresh::RefreshBatch;
mod restart;
pub use restart::RestartPrompt;
pub(super) use restart::finish_restart;
use std::rc::Rc;

use gpui_kit::Context;

use crate::events::ToastTone;
use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::add_flow::{AddBusy, AddStep};
use crate::pages::accounts::bridge::AccountsBridge;
use crate::pages::accounts::check_in::{CheckInFace, check_in_face, check_in_line};
use crate::pages::accounts::display::{can_switch, login_line, mask_account_text};
use crate::pages::accounts::equality::{upsert_account_row, upsert_live_from_account};
use crate::pages::accounts::state::{BannerState, BatchBusy};
use crate::pages::accounts::types::{
    AccountView, CheckInOutcome, CredentialKind, StartLoginOptions,
};
use crate::pages::accounts::view::AccountsPage;

#[derive(Clone, Copy)]
enum CheckInAction {
    Claim,
    SetAuto(bool),
}

fn check_in_failure_text(locale: Locale, message: Option<&str>) -> String {
    let label = t(locale, "accountsPage.checkInFailed");
    let reason = message.unwrap_or("").trim();
    if reason.is_empty() {
        label.to_string()
    } else {
        format!("{label}: {reason}")
    }
}

impl AccountsPage {
    /// 注入账号页的动作桥（测试用假桥；产品入口由 `attach_accounts_bridge` 挂）。
    pub fn set_bridge(&mut self, bridge: Rc<dyn AccountsBridge>) {
        self.bridge = Some(bridge);
    }

    pub(super) fn action_locked(&self) -> bool {
        self.state.busy_id.is_some() || self.state.batch_busy.is_some()
    }

    fn action_failed(&mut self, label: &str, error: String) {
        let message = format!("{label}: {error}");
        self.state.status = Some(message.clone());
        self.state.banner = Some(BannerState {
            tone: "error".to_string(),
            text: message.clone(),
            retry_id: None,
        });
        crate::events::toast(message, ToastTone::Error);
    }

    /// 域层返回的账号视图落地：同 id 的行替换（`upsert_account_row`），
    /// 活的（is_active）同时把 live 对齐成它。
    pub fn apply_returned_account(&mut self, account: &AccountView, source: Option<&str>) {
        self.state.accounts = upsert_account_row(&self.state.accounts, account);
        if account.is_active {
            self.auto_refresh_scheduler.advance_live_epoch();
            self.state.live = upsert_live_from_account(&self.state.live, account, source);
        }
    }

    /// `acct-refresh-{id}`：`ss_accounts::refresh`，回填新视图。
    pub fn run_refresh(&mut self, id: &str, cx: &mut Context<Self>) {
        self.refresh_one(id, false, cx);
    }

    fn refresh_one(&mut self, id: &str, silent: bool, cx: &mut Context<Self>) {
        if self.action_locked() || self.state.refreshing_ids.iter().any(|entry| entry == id) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.refreshing_ids.push(id.to_string());
            cx.notify();
            return;
        };
        if !silent
            && self
                .state
                .banner
                .as_ref()
                .and_then(|banner| banner.retry_id.as_deref())
                == Some(id)
        {
            self.state.banner = None;
        }
        self.state.refreshing_ids.push(id.to_string());
        self.sync_quota(cx);
        let id = id.to_string();
        let request = id.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.refresh(&request),
            move |page, result, cx| {
                match &result {
                    _ if silent => {}
                    Ok(_) => {
                        crate::events::toast(
                            format!(
                                "{} {}",
                                t(page.locale, "common.refresh"),
                                t(page.locale, "common.done")
                            ),
                            ToastTone::Success,
                        );
                    }
                    Err(error) => {
                        page.action_failed(t(page.locale, "common.refresh"), error.clone());
                        // 单张刷新的错误横幅给「重试」带上这张卡的 id。
                        if let Some(banner) = page.state.banner.as_mut() {
                            banner.retry_id = Some(id.to_string());
                        }
                    }
                }
                page.complete_refresh(&id, result, cx);
            },
        );
    }

    pub(super) fn apply_refresh(&mut self, account: &AccountView) {
        if let Some(current) = self
            .state
            .accounts
            .iter_mut()
            .find(|row| row.id == account.id)
        {
            // A later switch owns the active flag. A removed account stays removed.
            let active = current.is_active;
            current.clone_from(account);
            current.is_active = active;
        }
    }

    fn hide_login(&self, cx: &Context<Self>) -> bool {
        self.state.privacy_mode
            || self
                .quota_popover
                .as_ref()
                .is_some_and(|panel| self.quota_popover_open && panel.read(cx).state.privacy_mode)
    }

    /// `acct-switch-{id}`：`ss_accounts::activate`，成功后同步 accounts / live。
    pub fn run_activate(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.action_locked() || self.state.row_busy(id) {
            return;
        }
        let Some(target) = self.state.accounts.iter().find(|row| row.id == id).cloned() else {
            return;
        };
        if !can_switch(&target) {
            return;
        }
        if self.bridge.is_none() {
            // 旧骨架：没有桥时只切左侧 agent tab。
            self.state.selected = Some(target.agent.clone());
            cx.notify();
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let login = login_line(&target);
        let was_hidden = self.hide_login(cx);
        self.state.busy_id = Some(id.to_string());
        self.sync_quota(cx);
        let id = id.to_string();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.activate(&id),
            move |page, result, cx| {
                match result {
                    Ok(outcome) => {
                        page.apply_returned_account(&outcome.account, Some("switch"));
                        let name = mask_account_text(&login, was_hidden || page.hide_login(cx));
                        page.announce_switch(
                            &outcome.account.id,
                            &name,
                            outcome.client_restart,
                            cx,
                        );
                    }
                    Err(error) => page.action_failed(t(page.locale, "accountsPage.switch"), error),
                }
                page.state.busy_id = None;
                page.sync_quota(cx);
            },
        );
    }

    pub fn run_check_in(&mut self, id: &str, cx: &mut Context<Self>) {
        self.check_in_action(id, CheckInAction::Claim, cx);
    }

    pub fn run_set_auto_check_in(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(row) = self.state.accounts.iter().find(|row| row.id == id) {
            self.check_in_action(
                id,
                CheckInAction::SetAuto(row.auto_check_in != Some(true)),
                cx,
            );
        }
    }

    fn check_in_action(&mut self, id: &str, action: CheckInAction, cx: &mut Context<Self>) {
        if self.action_locked() || self.state.row_busy(id) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            match action {
                CheckInAction::Claim => self.state.busy_id = Some(id.to_owned()),
                CheckInAction::SetAuto(enabled) => {
                    if let Some(row) = self.state.accounts.iter_mut().find(|row| row.id == id) {
                        row.auto_check_in = Some(enabled);
                    }
                }
            }
            cx.notify();
            return;
        };
        self.state.busy_id = Some(id.to_owned());
        self.sync_quota(cx);
        let id = id.to_owned();
        let request = id.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| match action {
                CheckInAction::Claim => worker.check_in(&request),
                CheckInAction::SetAuto(enabled) => worker.set_auto_check_in(&request, enabled),
            },
            move |page, result, cx| {
                page.state.busy_id = None;
                match result {
                    Ok(view) => {
                        page.apply_refresh(&view);
                        page.announce_check_in(action, &view);
                        // Only a new claim changes the balance. Turning automation
                        // off may return the last successful claim unchanged.
                        if !matches!(action, CheckInAction::SetAuto(false))
                            && view
                                .check_in
                                .as_ref()
                                .is_some_and(|v| v.outcome == CheckInOutcome::Claimed)
                            && page.state.accounts.iter().any(|row| row.id == id)
                        {
                            page.refresh_one(&id, true, cx);
                        }
                    }
                    Err(error) => {
                        let key = match action {
                            CheckInAction::Claim => "accountsPage.checkInAction",
                            CheckInAction::SetAuto(_) => "accountsPage.checkInAuto",
                        };
                        page.action_failed(t(page.locale, key), error);
                    }
                }
                page.sync_quota(cx);
            },
        );
    }

    fn announce_check_in(&mut self, action: CheckInAction, view: &AccountView) {
        let locale = self.locale;
        let check = view.check_in.as_ref();
        let outcome = check.map(|v| v.outcome);
        let face = check_in_face(check, chrono::Utc::now().timestamp());
        let failed = match action {
            CheckInAction::SetAuto(enabled) => enabled && outcome == Some(CheckInOutcome::Failed),
            CheckInAction::Claim => matches!(face, CheckInFace::Failed { .. }),
        };
        if failed {
            let text = check_in_failure_text(locale, check.and_then(|v| v.message.as_deref()));
            self.state.status = Some(text.clone());
            self.state.banner = Some(BannerState {
                tone: "error".into(),
                text,
                retry_id: None,
            });
            return;
        }
        let text = match action {
            CheckInAction::SetAuto(true) => t(locale, "accountsPage.checkInAutoOn").to_owned(),
            CheckInAction::SetAuto(false) => t(locale, "accountsPage.checkInAutoOff").to_owned(),
            CheckInAction::Claim if matches!(face, CheckInFace::Pending | CheckInFace::None) => {
                let text = if outcome == Some(CheckInOutcome::NotYet) {
                    t(locale, "accountsPage.checkInNotYet").to_owned()
                } else {
                    check_in_line(locale, &face)
                };
                crate::events::toast(text, ToastTone::Info);
                return;
            }
            CheckInAction::Claim => check_in_line(locale, &face),
        };
        self.state.status = Some(text.clone());
        self.state.banner = None;
        crate::events::toast(text, ToastTone::Success);
    }

    /// `acct-delete-{id}`：`ss_accounts::remove`。
    pub(super) fn request_remove(
        &self,
        id: &str,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        use super::display::{account_name, mask_account_text};
        let Some(account) = self.state.accounts.iter().find(|row| row.id == id) else {
            return;
        };
        let name = mask_account_text(&account_name(account), self.state.privacy_mode);
        let id = id.to_string();
        crate::dialog::Confirm {
            title: t(self.locale, "accountsPage.deleteTitle").into(),
            body: tf(self.locale, "accountsPage.deleteBody", &[("name", &name)]),
            ok: t(self.locale, "common.delete").into(),
        }
        .open(self.locale, self.mode, window, cx, move |page, cx| {
            page.run_remove(&id, cx)
        });
    }

    pub(super) fn request_batch_delete(
        &self,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let ids = self.selected_visible_ids();
        if ids.is_empty() {
            return;
        }
        crate::dialog::Confirm {
            title: tf(
                self.locale,
                "accountsPage.batchDeleteTitle",
                &[("count", &ids.len().to_string())],
            ),
            body: t(self.locale, "accountsPage.batchDeleteBody").into(),
            ok: t(self.locale, "common.delete").into(),
        }
        .open(self.locale, self.mode, window, cx, move |page, cx| {
            if page.selected_visible_ids() == ids {
                page.run_batch_delete(cx);
            }
        });
    }

    pub fn run_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.action_locked() {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.state.busy_id = Some(id.to_string());
        self.state.deleting_id = Some(id.to_string());
        match bridge.remove(id) {
            Ok(()) => {
                self.state.accounts.retain(|row| row.id != id);
                self.state.selected_ids.retain(|entry| entry != id);
                crate::events::toast(
                    format!(
                        "{} {}",
                        t(self.locale, "common.delete"),
                        t(self.locale, "common.done")
                    ),
                    ToastTone::Success,
                );
            }
            Err(error) => self.action_failed(t(self.locale, "common.delete"), error),
        }
        if self.state.busy_id.as_deref() == Some(id) {
            self.state.busy_id = None;
        }
        if self.state.deleting_id.as_deref() == Some(id) {
            self.state.deleting_id = None;
        }
        cx.notify();
    }

    /// `acct-toolbar-refresh-all`：当前 agent 的全部账号逐个 refresh。
    pub fn run_refresh_all(&mut self, cx: &mut Context<Self>) {
        if self.action_locked() || self.state.batch_refreshing {
            return;
        }
        let selected = self.state.selected.clone();
        let ids: Vec<String> = self
            .state
            .accounts
            .iter()
            .filter(|row| match selected.as_deref() {
                Some(agent) => row.agent == agent,
                None => true,
            })
            .map(|row| row.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        if self.bridge.is_none() {
            self.state.batch_refreshing = true;
            cx.notify();
            return;
        }
        self.refresh_many(&ids, cx);
    }

    /// `acct-batch-delete`：选中项逐个 remove，成功才从本地行里摘掉。
    pub fn run_batch_delete(&mut self, cx: &mut Context<Self>) {
        if self.action_locked() {
            return;
        }
        let ids = self.selected_visible_ids();
        if ids.is_empty() {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            // 旧骨架的本地假删，留给没接桥的页面测试。
            self.state.accounts.retain(|row| !ids.contains(&row.id));
            self.state.selected_ids.retain(|id| !ids.contains(id));
            cx.notify();
            return;
        };
        self.state.batch_busy = Some(BatchBusy::Delete);
        let mut deleted: Vec<String> = Vec::new();
        let mut last_error = String::new();
        for id in &ids {
            match bridge.remove(id) {
                Ok(()) => deleted.push(id.clone()),
                Err(error) => last_error = error,
            }
        }
        if !deleted.is_empty() {
            self.state.accounts.retain(|row| !deleted.contains(&row.id));
            self.state.selected_ids.retain(|id| !deleted.contains(id));
        }
        if last_error.is_empty() {
            crate::events::toast(
                tf(
                    self.locale,
                    "accountsPage.batchDeleted",
                    &[("count", &deleted.len().to_string())],
                ),
                ToastTone::Success,
            );
        } else {
            self.action_failed(t(self.locale, "common.delete"), last_error);
        }
        self.state.batch_busy = None;
        cx.notify();
    }

    /// `acct-auto-refresh-opt-{key}`：写 `state.auto_refresh_interval` 并把
    /// `gui_prefs.json` 的 `accounts_auto_refresh_ms` 落盘（None = 显式关闭）。
    pub fn set_auto_refresh_interval(&mut self, interval: Option<i64>, cx: &mut Context<Self>) {
        let next = crate::pages::accounts::auto_refresh::normalize_auto_refresh_ms(interval);
        self.state.auto_refresh_interval = next;
        if let Some(bridge) = self.bridge.clone() {
            // 写失败静默：偏好不该打断刷新。
            bridge.save_auto_refresh(next).ok();
        }
        self.auto_refresh_open = false;
        // 选项变更立即重建调度任务（关闭时只取消旧任务）。
        self.restart_auto_refresh_scheduler(cx);
        self.sync_quota(cx);
        cx.notify();
    }

    /// `account-context-menu-reauth`：重新授权 = 打开添加弹窗并起 OAuth；
    /// API key 的行停在粘贴页。
    pub fn run_reauth(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.state.row_busy(id) {
            return;
        }
        let Some(account) = self.state.accounts.iter().find(|row| row.id == id).cloned() else {
            return;
        };
        self.open_add(Some(&account.agent));
        if account.credential_kind == Some(CredentialKind::ApiKey) {
            self.add.step = AddStep::Token;
            cx.notify();
            return;
        }
        if self.add.step == AddStep::OAuth {
            self.run_start_login(cx);
        }
        cx.notify();
    }

    /// `account-context-menu-copy-identity`：复制账号标识（邮箱优先，否则账号名）。
    pub fn copy_identity(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(account) = self.state.accounts.iter().find(|row| row.id == id) else {
            return;
        };
        let identity = super::account_context_menu::identity(account);
        if identity.is_empty() {
            return;
        }
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(identity));
        crate::events::toast(
            t(self.locale, "accountsPage.copied").to_string(),
            ToastTone::Success,
        );
        cx.notify();
    }
}
