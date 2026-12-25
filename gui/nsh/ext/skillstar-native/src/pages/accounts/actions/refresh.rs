//! Account refresh is sequential. Cancellation releases queued rows without
//! starting new requests or dropping the current request's result.
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use super::super::bridge::AccountsBridge;
use super::super::state::BannerState;
use super::super::types::AccountView;
use super::super::view::{AccountsPage, PageCx};
use crate::events::{ToastTone, toast};
use crate::i18n::{t, tf};

#[derive(Default)]
pub struct RefreshBatch {
    pub(super) queued: VecDeque<String>,
    pub(super) total: usize,
    pub(super) done: usize,
    pub(super) failed: usize,
    pub(super) last_error: String,
    pub(super) cancelled: bool,
}

impl AccountsPage {
    pub(crate) fn refresh_many(&mut self, ids: &[String], cx: &PageCx) {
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

    fn refresh_next(&mut self, bridge: Rc<dyn AccountsBridge>, cx: &PageCx) {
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

    /// 一条批次结果落地：计数、回填（取消后的队列不再往回写）、收场或接着下一条。
    pub(super) fn apply_batch_item(
        &mut self,
        id: &str,
        result: Result<AccountView, String>,
        cx: &PageCx,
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

    fn finish_batch(&mut self, cx: &PageCx) {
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
                toast(text, ToastTone::Success);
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
                toast(text, ToastTone::Error);
            }
        }
        self.sync_quota(cx);
        cx.notify();
    }

    /// 「中止」只放掉还在排队的，正在飞的那一条照常落地（Kit 的批次取消语义）。
    pub(crate) fn cancel_refresh(&mut self, cx: &PageCx) {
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

    /// 角落任务卡（右下角那一枚）：多账号的刷新给进度和「中止」。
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
}

#[cfg(test)]
mod tests {
    use super::super::super::types::AccountView;
    use super::super::super::view::AccountsPage;
    use super::RefreshBatch;

    /// 批次取消只放掉排队的 id；正在飞的那一条的行照常可落地（完整流程由无头用例钉）。
    #[test]
    fn cancelling_a_batch_releases_only_queued_ids_and_keeps_the_inflight_row() {
        let mut page = AccountsPage {
            refresh_batch: Some(RefreshBatch {
                total: 4,
                done: 1,
                queued: ["c".to_string(), "d".to_string()].into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        page.state.accounts = vec![AccountView {
            id: "b".into(),
            ..Default::default()
        }];
        page.state.batch_refreshing = true;
        page.state.refreshing_ids = vec!["b".into(), "c".into(), "d".into(), "other".into()];
        assert!(page.refresh_job().is_some());
        let batch = page.refresh_batch.as_mut().expect("a batch");
        batch.cancelled = true;
        page.state
            .refreshing_ids
            .retain(|id| !batch.queued.contains(id));
        batch.queued.clear();
        assert_eq!(page.state.refreshing_ids, ["b", "other"]);
        assert!(page.state.batch_refreshing);
        // 正在飞的那一条照常落地：行回填，账号不复活已删的 id。
        page.apply_refresh(&AccountView {
            id: "b".into(),
            display_name: "updated".into(),
            ..Default::default()
        });
        assert_eq!(page.state.accounts[0].display_name, "updated");
        assert_eq!(page.state.accounts.len(), 1);
    }
}
