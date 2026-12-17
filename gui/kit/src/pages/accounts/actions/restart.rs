//! One offer per successful switch. The tray expires independently of a hovered toast.
use super::super::{
    state::AccountsState,
    types::{RestartOffer, RestartOutcome},
};
use super::*;
use crate::events::{ShellEvent, ToastAction, ToastKind, ToastRequest, publish_toast_request};
use std::time::Duration;

const OFFER: &str = "accounts-restart-offer";
const TTL: u32 = 15_000;

#[derive(Default)]
pub struct RestartPrompt {
    epoch: u64,
    pub(in crate::pages::accounts) tray: Option<(String, String)>,
}

impl AccountsPage {
    fn invalidate_restart(&mut self) {
        self.restart.epoch = self.restart.epoch.wrapping_add(1);
        self.restart.tray = None;
    }

    pub(super) fn announce_switch(
        &mut self,
        id: &str,
        name: &str,
        offer: Option<RestartOffer>,
        cx: &mut Context<Self>,
    ) {
        self.invalidate_restart();
        self.state.banner = None;
        let message = tf(
            self.locale,
            "accountsPage.switchedBanner",
            &[("name", name)],
        );
        self.state.status = Some(message.clone());
        let Some(offer) = offer else {
            crate::events::toast(message, ToastTone::Success);
            return;
        };
        let id = id.to_owned();
        let client = offer.client;
        let epoch = self.restart.epoch;
        self.restart.tray = Some((id.clone(), client.clone()));
        let handle = cx.weak_entity();
        publish_toast_request(ToastRequest {
            message: tf(
                self.locale,
                "accountsPage.switchedNeedsRestart",
                &[("name", name), ("client", &client)],
            ),
            tone: ToastTone::Success,
            replace_key: Some(OFFER.into()),
            ttl_ms: Some(TTL),
            pending: None,
            kind: Some(ToastKind::Action),
            pinned: false,
            undo: false,
            action: Some(ToastAction {
                label: t(self.locale, "accountsPage.restartClient").into(),
                run: Rc::new(move |cx| {
                    if let Some(page) = handle.upgrade() {
                        page.update(cx, |page, cx| page.start_restart(epoch, &id, &client, cx));
                    }
                }),
            }),
        });
        let timer = cx
            .background_executor()
            .timer(Duration::from_millis(TTL.into()));
        cx.spawn(async move |page, cx| {
            timer.await;
            // The workspace may have closed before expiry.
            page.update(cx, |page, cx| {
                if page.restart.epoch == epoch {
                    page.restart.tray = None;
                    page.sync_quota(cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::pages::accounts) fn dismiss_restart(&mut self, cx: &mut Context<Self>) {
        if self.action_locked() {
            return;
        }
        self.invalidate_restart();
        if let Some(bus) = &self.bus {
            bus.update(cx, |_, cx| cx.emit(ShellEvent::DismissNotice(OFFER)));
        }
        self.sync_quota(cx);
        cx.notify();
    }

    pub(in crate::pages::accounts) fn restart_offered(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some((account, client)) = self.restart.tray.clone()
            && account == id
        {
            self.start_restart(self.restart.epoch, id, &client, cx);
        }
    }

    fn start_restart(&mut self, epoch: u64, id: &str, client: &str, cx: &mut Context<Self>) {
        if self.action_locked()
            || self.restart.epoch != epoch
            || !self
                .state
                .accounts
                .iter()
                .any(|a| a.id == id && a.is_active)
        {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.invalidate_restart();
        self.restart.tray = Some((id.to_owned(), client.to_owned()));
        self.state.busy_id = Some(id.to_owned());
        self.sync_quota(cx);
        publish_toast_request(ToastRequest {
            message: tf(
                self.locale,
                "accountsPage.restartingClient",
                &[("client", client)],
            ),
            tone: ToastTone::Info,
            replace_key: Some("accounts-restart".into()),
            ttl_ms: None,
            pending: Some(true),
            kind: Some(ToastKind::Progress),
            pinned: false,
            undo: false,
            action: None,
        });
        let (id, client) = (id.to_owned(), client.to_owned());
        super::super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.restart_client(&id),
            move |page, result, cx| {
                finish_restart(&mut page.state, page.locale, &client, result);
                page.restart.tray = None;
                page.sync_quota(cx);
            },
        );
    }
}

pub(in crate::pages::accounts) fn finish_restart(
    state: &mut AccountsState,
    l: Locale,
    client: &str,
    result: Result<RestartOutcome, String>,
) {
    state.busy_id = None;
    let warning = match result {
        Ok(outcome)
            if outcome.restarted
                && outcome
                    .warning
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .is_empty() =>
        {
            let key = if outcome.reapplied {
                "accountsPage.clientRestartedRewritten"
            } else {
                "accountsPage.clientRestarted"
            };
            let message = tf(l, key, &[("client", client)]);
            state.status = Some(message.clone());
            state.banner = None;
            crate::events::toast(message, ToastTone::Success);
            return;
        }
        Ok(outcome) => outcome.warning.unwrap_or_default(),
        Err(error) => error,
    };
    let reason = if warning.trim().is_empty() {
        t(l, "common.failed")
    } else {
        warning.trim()
    };
    let message = format!("{}: {reason}", t(l, "accountsPage.restartClient"));
    state.status = Some(message.clone());
    state.banner = Some(BannerState {
        tone: "error".into(),
        text: message.clone(),
        retry_id: None,
    });
    crate::events::toast(message, ToastTone::Error);
}
