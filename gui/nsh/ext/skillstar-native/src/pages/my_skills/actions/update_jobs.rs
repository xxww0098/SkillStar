//! A single worker runs each batch. The progress stream ends before the final
//! snapshot reload, so an event can never be applied to a later batch.
use nsh_core::prelude::*;

use super::*;
use crate::events::{
    ShellEvent, ToastAction, ToastRequest, ToastTone, publish_toast_request, toast,
};
use crate::pages::my_skills::updates::{
    SettledUpdateOutcome, can_arm_batch, should_background_check,
};
use crate::pages::my_skills::view::PageCx;
use ss_skills::update::SettledUpdate;

impl MySkillsPage {
    pub(crate) fn maybe_check_updates(&mut self, cx: &PageCx) {
        if should_background_check(
            &self.state.skills,
            self.state.last_update_check,
            chrono::Utc::now().timestamp_millis(),
            self.state.busy.as_deref(),
        ) {
            self.check_skill_updates(false, cx);
        }
    }

    pub fn run_check_updates(&mut self, cx: &PageCx) {
        self.check_skill_updates(true, cx);
    }

    fn check_skill_updates(&mut self, manual: bool, cx: &PageCx) {
        if self.state.checking_updates || self.state.loading || self.state.busy.is_some() {
            return;
        }
        self.state.checking_updates = true;
        self.state.manual_checking = manual;
        self.state.last_update_check = Some(chrono::Utc::now().timestamp_millis());
        cx.notify();
        let Some(actions) = self.actions.clone() else {
            return;
        };
        let finish =
            move |page: &mut Self, result: Result<usize, String>, cx: &PageCx| {
                page.state.checking_updates = false;
                page.state.manual_checking = false;
                if manual {
                    match result {
                        Ok(0) => toast(
                            t(page.locale, "mySkills.checkUpdatesNone").to_string(),
                            ToastTone::Success,
                        ),
                        Ok(count) => toast(
                            tf(
                                page.locale,
                                "mySkills.checkUpdatesFound",
                                &[("count", &count.to_string())],
                            ),
                            ToastTone::Info,
                        ),
                        Err(error) => toast(
                            format!("{}: {error}", t(page.locale, "mySkills.checkUpdatesFailed")),
                            ToastTone::Error,
                        ),
                    }
                } else if let Err(error) = result {
                    eprintln!("Background skill update check failed: {error}");
                }
                // A batch already in progress owns its final reload and sort.
                if page.state.busy.is_none() {
                    page.reload_after_import(cx);
                }
                cx.notify();
            };
        if let Some(worker) = actions.worker() {
            crate::domain_task::run(cx, move || worker.check_updates(), finish);
        } else {
            finish(self, actions.check_updates(), cx);
        }
    }

    pub fn run_update_skills(&mut self, names: Vec<String>, token: String, cx: &PageCx) {
        if !can_arm_batch(&names, self.state.busy.as_deref())
            || names.iter().any(|name| self.links.busy(name))
        {
            return;
        }
        self.state.updating_batch = names.iter().cloned().collect();
        self.state.settled_updates.clear();
        self.state.busy = Some(token);
        cx.notify();
        let Some(actions) = self.actions.clone() else {
            return;
        };
        let Some(worker) = actions.worker() else {
            let result = actions.update_skills(&names, &|_, _| {});
            self.finish_updates(result, cx);
            return;
        };
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        // The window can be closed while the domain finishes a write.
        let job = blocking(move || {
            worker.update_skills(&names, &|name, outcome| {
                tx.unbounded_send((name.to_owned(), outcome)).ok();
            })
        });
        cx.spawn_with(move |cx| async move {
            use futures::StreamExt;
            while let Some((name, outcome)) = rx.next().await {
                cx.with(|page, cx| {
                    if page.settle_update(name, outcome) {
                        cx.notify();
                    }
                });
            }
            let result = match job.await {
                Ok(report) => report,
                Err(error) => Err(error.to_string()),
            };
            cx.with(|page, cx| page.finish_updates(result, cx));
            cx.notify();
        });
    }

    pub(crate) fn settle_update(&mut self, name: String, outcome: SettledUpdate) -> bool {
        if !self.state.updating_batch.remove(&name) {
            return false;
        }
        let result = match outcome {
            SettledUpdate::Updated => SettledUpdateOutcome::Updated,
            SettledUpdate::Unchanged => SettledUpdateOutcome::Unchanged,
            SettledUpdate::Removed => SettledUpdateOutcome::Removed,
            SettledUpdate::IdentityChanged { .. } => SettledUpdateOutcome::IdentityChanged,
        };
        self.state.settled_updates.insert(name, result);
        true
    }

    pub(crate) fn finish_updates(&mut self, result: Result<UpdateReport, String>, cx: &PageCx) {
        match result {
            Ok(report) => self.show_update_report(&report),
            Err(error) => toast(
                format!("{}: {error}", t(self.locale, "mySkills.updateFailed")),
                ToastTone::Error,
            ),
        }
        self.state.updating_batch.clear();
        self.state.settled_updates.clear();
        self.state.busy = None;
        self.notify_library_change(cx);
        cx.notify();
    }

    pub(crate) fn show_update_report(&self, report: &UpdateReport) {
        let Some(notice) = report_notification(report, self.locale) else {
            return;
        };
        let action = notice.action_label_key.map(|key| ToastAction {
            label: t(self.locale, key).to_owned(),
            run: Rc::new(move || {
                crate::events::publish_shell_event(ShellEvent::SelectPage(
                    crate::nav::PageId::Projects,
                ));
            }),
        });
        publish_toast_request(ToastRequest {
            tone: notice_toast_tone(notice.tone),
            message: notice.message,
            replace_key: Some("skill-update".into()),
            pinned: notice.pinned,
            action,
            ttl_ms: None,
            kind: None,
            pending: None,
            undo: false,
        });
    }
}
