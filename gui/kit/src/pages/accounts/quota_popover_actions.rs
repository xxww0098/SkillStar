//! 全局账号额度下拉窗的真实动作 —— quota-refresh / quota-switch / 重启客户端 / 错误重试。

use std::rc::Rc;

use gpui_kit::Context;

use crate::events::ToastTone;
use crate::i18n::{t, tf};
use crate::pages::accounts::bridge::AccountsBridge;
use crate::pages::accounts::display::{can_switch, login_line, mask_account_text};
use crate::pages::accounts::equality::{upsert_account_row, upsert_live_from_account};
use crate::pages::accounts::quota_popover_view::{Intent, QuotaPopoverView};
use crate::pages::accounts::state::BannerState;
use crate::pages::accounts::types::AccountView;

impl QuotaPopoverView {
    /// 注入账号页共用的事实桥（测试用假桥 / 产品入口 `real_bridge`）。
    pub fn set_bridge(&mut self, bridge: Rc<dyn AccountsBridge>) {
        self.bridge = Some(bridge);
    }

    fn apply_returned_account(&mut self, account: &AccountView) {
        self.state.accounts = upsert_account_row(&self.state.accounts, account);
        if account.is_active {
            self.state.live = upsert_live_from_account(&self.state.live, account, None);
        }
    }

    /// `quota-refresh-{id}`：`ss_accounts::refresh`，回填新视图。
    pub fn quota_refresh(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.mounted {
            cx.emit(Intent::Refresh(id.to_string()));
            return;
        }
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        if self.state.refreshing_ids.iter().any(|entry| entry == id) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.refreshing_ids.push(id.to_string());
            cx.notify();
            return;
        };
        if self
            .state
            .banner
            .as_ref()
            .and_then(|banner| banner.retry_id.as_deref())
            == Some(id)
        {
            self.state.banner = None;
        }
        self.state.refreshing_ids.push(id.to_string());
        match bridge.refresh(id) {
            Ok(updated) => {
                self.apply_returned_account(&updated);
                crate::events::toast(
                    format!(
                        "{} {}",
                        t(self.locale, "common.refresh"),
                        t(self.locale, "common.done")
                    ),
                    ToastTone::Success,
                );
            }
            Err(error) => {
                let message = format!("{}: {error}", t(self.locale, "common.refresh"));
                self.state.status = Some(message.clone());
                self.state.banner = Some(BannerState {
                    tone: "error".to_string(),
                    text: message.clone(),
                    retry_id: Some(id.to_string()),
                });
                crate::events::toast(message, ToastTone::Error);
            }
        }
        self.state.refreshing_ids.retain(|entry| entry != id);
        cx.notify();
    }

    /// `quota-switch-{id}`：`ss_accounts::activate`，成功后同步 accounts / live。
    pub fn quota_activate(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.mounted {
            cx.emit(Intent::Activate(id.to_string()));
            return;
        }
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        let Some(target) = self.state.accounts.iter().find(|row| row.id == id).cloned() else {
            return;
        };
        if !can_switch(&target) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.selected = Some(target.agent.clone());
            cx.notify();
            return;
        };
        self.state.busy_id = Some(id.to_string());
        match bridge.activate(id) {
            Ok(outcome) => {
                self.apply_returned_account(&outcome.account);
                crate::events::toast(
                    tf(
                        self.locale,
                        "accountsPage.switchedBanner",
                        &[(
                            "name",
                            &mask_account_text(&login_line(&target), self.state.privacy_mode),
                        )],
                    ),
                    ToastTone::Success,
                );
            }
            Err(error) => {
                let message = format!("{}: {error}", t(self.locale, "accountsPage.switch"));
                self.state.status = Some(message.clone());
                self.state.banner = Some(BannerState {
                    tone: "error".to_string(),
                    text: message.clone(),
                    retry_id: None,
                });
                crate::events::toast(message, ToastTone::Error);
            }
        }
        self.state.busy_id = None;
        cx.notify();
    }

    /// 只有失败的单账号刷新可以直接重试。
    pub fn quota_retry_error(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.state.banner.as_ref().and_then(|b| b.retry_id.clone()) {
            self.quota_refresh(&id, cx);
        }
    }

    /// `quota-popover-restart-button`：重启这个账号的桌面端（D-131）。
    pub fn quota_restart_client(&mut self, cx: &mut Context<Self>) {
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        let Some(id) = self.restart_account.clone() else {
            return;
        };
        if self.mounted {
            cx.emit(Intent::Restart(id));
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let client = self.restart_client.clone().unwrap_or_default();
        self.state.busy_id = Some(id.clone());
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |b| b.restart_client(&id),
            move |panel, result, cx| {
                super::actions::finish_restart(&mut panel.state, panel.locale, &client, result);
                panel.restart_client = None;
                panel.restart_account = None;
                cx.notify();
            },
        );
    }

    /// `quota-popover-auto-opt-{key}`：写 `state.auto_refresh_interval` 并落盘
    /// `gui_prefs.json` 的 `accounts_auto_refresh_ms`。
    pub fn set_auto_refresh_interval(&mut self, interval: Option<i64>, cx: &mut Context<Self>) {
        let next = crate::pages::accounts::auto_refresh::normalize_auto_refresh_ms(interval);
        self.state.auto_refresh_interval = next;
        if self.mounted {
            cx.emit(Intent::AutoRefresh(next));
        } else if let Some(bridge) = self.bridge.clone() {
            // A standalone preview has no parent scheduler. Keep the in-memory preference on error.
            bridge.save_auto_refresh(next).ok();
        }
        self.auto_refresh_open = false;
        cx.notify();
    }
}
