//! accounts 重置卡「使用」确认的真实动作 —— 确认卡「使用」→ AccountsBridge::use_reset_card。

use gpui_kit::Context;

use crate::events::ToastTone;
use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::auto_refresh::{RefreshErrorKind, classify_refresh_error};
use crate::pages::accounts::reset_card::usable_reset_cards;
use crate::pages::accounts::state::BannerState;
use crate::pages::accounts::types::ResetCardResult;
use crate::pages::accounts::view::AccountsPage;

fn reset_card_failure_message(locale: Locale, error: &str) -> String {
    format!("{}: {error}", t(locale, "accountsPage.resetCardUse"))
}

/// Only an explicit confirmation can enqueue a reset. The account and window
/// stay fixed while an already-running refresh finishes.
pub struct ConfirmedReset {
    id: String,
    key: String,
}

impl AccountsPage {
    pub(super) fn request_reset(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.action_locked() || self.state.row_busy(id) {
            return;
        }
        let account = self.state.accounts.iter().find(|r| r.id == id);
        let cards = usable_reset_cards(self.locale, account);
        if !cards.is_empty() {
            self.reset_card_chosen = super::reset_card::default_reset_card(account, &cards);
            self.reset_confirm_account = Some(id.to_owned());
            cx.notify();
        }
    }

    pub(crate) fn close_reset(&mut self, cx: &mut Context<Self>) {
        self.reset_confirm_account = None;
        self.reset_card_chosen.clear();
        cx.notify();
    }

    /// `reset-card-confirm-ok`：花掉确认卡里选中的那一张。收场只报一条 toast，
    /// 不插横幅；只有桥报错才按调用失败处理。
    pub fn run_use_reset_card(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.reset_confirm_account.as_deref() != Some(id) || self.action_locked() {
            return;
        }
        let account = self.state.accounts.iter().find(|r| r.id == id);
        if !usable_reset_cards(self.locale, account)
            .iter()
            .any(|card| card.key == self.reset_card_chosen)
        {
            return;
        }
        let key = std::mem::take(&mut self.reset_card_chosen);
        self.close_reset(cx);
        if self.bridge.is_none() {
            return;
        }
        self.state.busy_id = Some(id.to_owned());
        self.pending_reset = Some(ConfirmedReset {
            id: id.to_owned(),
            key,
        });
        self.sync_quota(cx);
        self.resume_confirmed_reset(cx);
    }

    pub(super) fn resume_confirmed_reset(&mut self, cx: &mut Context<Self>) {
        let Some(request) = &self.pending_reset else {
            return;
        };
        if self.state.refreshing_ids.contains(&request.id) {
            return;
        }
        let Some(ConfirmedReset { id, key }) = self.pending_reset.take() else {
            return;
        };
        if self.state.busy_id.as_deref() != Some(&id) {
            return;
        }
        // A refresh can remove a card or the account's ability to use it.
        // Never substitute a different window for the one the user approved.
        let account = self.state.accounts.iter().find(|r| r.id == id);
        let card = usable_reset_cards(self.locale, account)
            .into_iter()
            .find(|c| c.key == key);
        let (Some(card), Some(bridge)) = (card, self.bridge.clone()) else {
            self.state.busy_id = None;
            crate::events::toast(
                t(self.locale, "accountsPage.resetCardNoCredit").to_owned(),
                ToastTone::Info,
            );
            self.sync_quota(cx);
            cx.notify();
            return;
        };
        let request = id.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.use_reset_card(&request, &card.key),
            move |page, result, cx| {
                match result {
                    Ok(outcome) => {
                        page.apply_refresh(&outcome.account);
                        let now = page.auto_refresh_now_ms(cx);
                        page.auto_refresh_scheduler
                            .record_snapshot(&outcome.account, now);
                        page.announce_reset_card_outcome(
                            &card.label,
                            outcome.result,
                            outcome.note.as_deref(),
                        );
                    }
                    Err(error) => {
                        let now = page.auto_refresh_now_ms(cx);
                        page.auto_refresh_scheduler.record_failure(&id, &error, now);
                        let message = reset_card_failure_message(page.locale, &error);
                        page.state.status = Some(message.clone());
                        page.state.banner = Some(BannerState {
                            tone: "error".into(),
                            text: message.clone(),
                            retry_id: None,
                        });
                        crate::events::toast(message, ToastTone::Error);
                        if classify_refresh_error(&error) == RefreshErrorKind::AuthRequired
                            && let Some(row) = page.state.accounts.iter_mut().find(|r| r.id == id)
                        {
                            row.requires_reauth = true;
                        }
                    }
                }
                page.state.busy_id = None;
                page.ensure_auto_refresh_scheduler(cx);
                page.sync_quota(cx);
            },
        );
    }

    fn announce_reset_card_outcome(
        &mut self,
        label: &str,
        result: ResetCardResult,
        note: Option<&str>,
    ) {
        let locale = self.locale;
        match result {
            ResetCardResult::Spent => {
                let reason = note.unwrap_or("").trim();
                if reason.is_empty() {
                    crate::events::toast(
                        tf(locale, "accountsPage.resetCardSpent", &[("kind", label)]),
                        ToastTone::Success,
                    );
                } else {
                    crate::events::toast(
                        tf(
                            locale,
                            "accountsPage.resetCardSpentStale",
                            &[("kind", label), ("reason", reason)],
                        ),
                        ToastTone::Info,
                    );
                }
            }
            ResetCardResult::Unconfirmed => {
                crate::events::toast(
                    tf(
                        locale,
                        "accountsPage.resetCardUnconfirmed",
                        &[("kind", label)],
                    ),
                    ToastTone::Info,
                );
            }
            ResetCardResult::NothingToReset => {
                crate::events::toast(
                    t(locale, "accountsPage.resetCardNothingToReset").to_string(),
                    ToastTone::Info,
                );
            }
            ResetCardResult::NoCredit => {
                crate::events::toast(
                    t(locale, "accountsPage.resetCardNoCredit").to_string(),
                    ToastTone::Info,
                );
            }
            ResetCardResult::AlreadyRedeemed => {
                crate::events::toast(
                    t(locale, "accountsPage.resetCardAlreadyUsed").to_string(),
                    ToastTone::Info,
                );
            }
        }
    }
}
