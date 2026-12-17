//! Account refresh is sequential. Cancellation releases queued rows without
//! starting new requests or dropping the current request's result.
use super::*;
use crate::theme::Token;
use gpui_kit::{TestSupportExt as _, *};
use std::collections::{HashSet, VecDeque};

#[derive(Default)]
pub struct RefreshBatch {
    queued: VecDeque<String>,
    total: usize,
    done: usize,
    failed: usize,
    last_error: String,
    cancelled: bool,
}

impl AccountsPage {
    pub(in crate::pages::accounts) fn refresh_many(
        &mut self,
        ids: &[String],
        cx: &mut Context<Self>,
    ) {
        if self.action_locked() || self.state.batch_refreshing {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let mut seen = HashSet::new();
        let queued: VecDeque<_> = ids
            .iter()
            .filter(|id| seen.insert(*id) && !self.state.refreshing_ids.contains(id))
            .cloned()
            .collect();
        if queued.is_empty() {
            return;
        }
        self.state.batch_refreshing = true;
        self.state.refreshing_ids.extend(queued.iter().cloned());
        self.refresh_batch = Some(RefreshBatch {
            total: queued.len(),
            queued,
            ..Default::default()
        });
        self.sync_quota(cx);
        self.refresh_next(bridge, cx);
    }

    fn refresh_next(&mut self, bridge: Rc<dyn AccountsBridge>, cx: &mut Context<Self>) {
        while let Some(id) = self
            .refresh_batch
            .as_mut()
            .and_then(|b| b.queued.pop_front())
        {
            if let Some(worker) = bridge.worker() {
                let request = id.clone();
                crate::domain_task::run(
                    cx,
                    move || worker.refresh(&request),
                    move |page, result, cx| {
                        page.apply_batch_item(&id, result, cx);
                        page.refresh_next(bridge, cx);
                    },
                );
                return;
            }
            self.apply_batch_item(&id, bridge.refresh(&id), cx);
        }
        self.finish_batch(cx);
    }

    fn apply_batch_item(
        &mut self,
        id: &str,
        result: Result<AccountView, String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(batch) = &mut self.refresh_batch {
            batch.done += 1;
            if let Err(error) = &result {
                batch.failed += 1;
                batch.last_error.clone_from(error);
            }
        }
        self.complete_refresh(id, result, cx);
    }

    fn finish_batch(&mut self, cx: &mut Context<Self>) {
        self.state.batch_refreshing = false;
        if let Some(batch) = self.refresh_batch.take()
            && !batch.cancelled
        {
            let ok = batch.done - batch.failed;
            if batch.failed == 0 {
                let text = tf(
                    self.locale,
                    "accountsPage.batchRefreshed",
                    &[("count", &ok.to_string())],
                );
                self.state.status = Some(text.clone());
                self.state.banner = None;
                crate::events::toast(text, ToastTone::Success);
            } else {
                let text = if ok > 0 {
                    tf(
                        self.locale,
                        "accountsPage.batchRefreshPartial",
                        &[("ok", &ok.to_string()), ("fail", &batch.failed.to_string())],
                    )
                } else {
                    format!("{}: {}", t(self.locale, "common.refresh"), batch.last_error)
                };
                self.state.status = Some(text.clone());
                self.state.banner = Some(BannerState {
                    tone: "error".into(),
                    text: text.clone(),
                    retry_id: None,
                });
                crate::events::toast(text, ToastTone::Error);
            }
        }
        self.sync_quota(cx);
        cx.notify();
    }

    pub(crate) fn cancel_refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(batch) = &mut self.refresh_batch {
            batch.cancelled = true;
            self.state
                .refreshing_ids
                .retain(|id| !batch.queued.contains(id));
            batch.queued.clear();
            self.resume_confirmed_reset(cx);
            self.sync_quota(cx);
            cx.notify();
        }
    }

    pub(crate) fn refresh_job(&self) -> Option<crate::desktop_shell::Job> {
        let batch = self
            .refresh_batch
            .as_ref()
            .filter(|b| b.total > 1 && !b.cancelled)?;
        let title = tf(
            self.locale,
            "wait.refreshingAccounts",
            &[
                ("done", &batch.done.to_string()),
                ("total", &batch.total.to_string()),
            ],
        );
        Some(crate::desktop_shell::Job {
            id: "accounts-refresh".into(),
            title,
            fraction: Some(batch.done as f64 / batch.total as f64),
            cancellable: true,
            ..Default::default()
        })
    }

    pub(crate) fn refresh_corner(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.refresh_job()?;
        let m = self.mode;
        Some(
            div()
                .id("accounts-refresh-job")
                .w(px(320.))
                .flex()
                .flex_col()
                .p(px(12.))
                .gap(px(8.))
                .occlude()
                .rounded(px(16.))
                .shadow_lg()
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Card.color(m))
                .text_size(px(12.))
                .text_color(Token::Fg.color(m))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(crate::icons::spin(
                            "accounts-refresh-progress".into(),
                            "loader",
                            15.,
                            Token::Accent.color(m),
                            cx,
                        ))
                        .child(div().flex_1().child(job.title))
                        .child(
                            div()
                                .id("accounts-refresh-cancel")
                                .cursor_pointer()
                                .text_color(Token::AccentFg.color(m))
                                .child(t(self.locale, "common.cancel"))
                                .on_click(cx.listener(|page, _, _, cx| page.cancel_refresh(cx)))
                                .test_support(),
                        ),
                )
                .child(
                    div()
                        .h(px(4.))
                        .rounded_full()
                        .bg(Token::Well.color(m))
                        .child(
                            div()
                                .id("accounts-refresh-fill")
                                .h_full()
                                .rounded_full()
                                .w(relative(job.fraction.unwrap_or_default() as f32))
                                .bg(Token::Accent.color(m))
                                .test_support(),
                        ),
                )
                .test_support()
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountView, AccountsPage, RefreshBatch};
    use gpui_kit::{AppContext, TestAppContext};
    #[gpui_kit::test]
    fn cancelling_a_batch_releases_only_queued_ids_and_keeps_the_inflight_result(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let view = cx.new(|_| AccountsPage::default());
        view.update(cx, |p, cx| {
            p.refresh_batch = Some(RefreshBatch {
                total: 4,
                done: 1,
                queued: ["c".to_string(), "d".to_string()].into(),
                ..Default::default()
            });
            p.state.accounts = vec![AccountView {
                id: "b".into(),
                ..Default::default()
            }];
            p.state.batch_refreshing = true;
            p.state.refreshing_ids = vec!["b".into(), "c".into(), "d".into(), "other".into()];
            assert!(p.refresh_corner(cx).is_some());
            p.cancel_refresh(cx);
            assert!(p.refresh_corner(cx).is_none());
            assert_eq!(p.state.refreshing_ids, ["b", "other"]);
            assert!(p.state.batch_refreshing);
            p.apply_batch_item(
                "b",
                Ok(AccountView {
                    id: "b".into(),
                    display_name: "updated".into(),
                    ..Default::default()
                }),
                cx,
            );
            p.finish_batch(cx);
            assert_eq!(p.state.accounts[0].display_name, "updated");
            assert_eq!(p.state.refreshing_ids, ["other"]);
            assert!(!p.state.batch_refreshing);
            assert!(p.state.status.is_none());
        });
    }
}
