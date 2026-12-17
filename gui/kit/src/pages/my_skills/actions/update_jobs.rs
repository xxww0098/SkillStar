//! A single worker runs each batch. The progress stream ends before the final
//! snapshot reload, so an event can never be applied to a later batch.
use super::*;
use crate::events::{
    ShellEvent, ToastAction, ToastRequest, ToastTone, publish_toast_request, toast,
};
use crate::pages::my_skills::updates::{
    SettledUpdateOutcome, can_arm_batch, should_background_check,
};
use ss_skills::update::SettledUpdate;

impl MySkillsPage {
    pub(crate) fn maybe_check_updates(&mut self, cx: &mut Context<Self>) {
        if should_background_check(
            &self.state.skills,
            self.state.last_update_check,
            chrono::Utc::now().timestamp_millis(),
            self.state.busy.as_deref(),
        ) {
            self.check_skill_updates(false, cx);
        }
    }

    pub fn run_check_updates(&mut self, cx: &mut Context<Self>) {
        self.check_skill_updates(true, cx);
    }

    fn check_skill_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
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
            move |page: &mut Self, result: Result<usize, String>, cx: &mut Context<Self>| {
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

    pub fn run_update_skills(&mut self, names: Vec<String>, token: String, cx: &mut Context<Self>) {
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
        let job = match tokio::runtime::Handle::try_current() {
            Ok(handle) => handle.spawn_blocking(move || {
                worker.update_skills(&names, &|name, outcome| {
                    // The window can be closed while the domain finishes a write.
                    tx.unbounded_send((name.to_owned(), outcome)).ok();
                })
            }),
            Err(error) => {
                self.finish_updates(Err(error.to_string()), cx);
                return;
            }
        };
        cx.spawn(async move |page, cx| {
            use futures::StreamExt;
            while let Some((name, outcome)) = rx.next().await {
                if page
                    .update(cx, |page, cx| {
                        if page.settle_update(name, outcome) {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|report| report);
            // There is no notification target after window teardown.
            page.update(cx, |page, cx| page.finish_updates(result, cx))
                .ok();
        })
        .detach();
    }

    fn settle_update(&mut self, name: String, outcome: SettledUpdate) -> bool {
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

    fn finish_updates(&mut self, result: Result<UpdateReport, String>, cx: &mut Context<Self>) {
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
        if let Some(bus) = &self.bus {
            bus.update(cx, |_, cx| cx.emit(ShellEvent::SkillsChanged));
        } else {
            self.reload_after_import(cx);
        }
        cx.notify();
    }

    fn show_update_report(&self, report: &UpdateReport) {
        let Some(notice) = report_notification(report, self.locale) else {
            return;
        };
        let action = notice
            .action_label_key
            .zip(self.bus.as_ref())
            .map(|(key, bus)| {
                let bus = bus.clone();
                ToastAction {
                    label: t(self.locale, key).to_owned(),
                    run: Rc::new(move |cx| {
                        bus.update(cx, |_, cx| {
                            cx.emit(ShellEvent::SelectPage(crate::nav::PageId::Projects))
                        })
                    }),
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::my_skills::updates::{
        UpstreamProblemKind, effective_upstream_problem, show_skill_update_action,
    };
    use gpui_kit::{AppContext as _, TestAppContext};

    #[test]
    fn settled_cards_do_not_reorder_or_unlock_the_active_batch() {
        let mut page = MySkillsPage::default();
        page.state.skills = ["a", "b", "c", "d"]
            .into_iter()
            .map(|name| SkillRecord {
                name: name.into(),
                update_available: true,
                ..Default::default()
            })
            .collect();
        page.state.updating_batch = page.state.skills.iter().map(|s| s.name.clone()).collect();
        page.state.busy = Some("update_all".into());
        assert!(page.settle_update("b".into(), SettledUpdate::Updated));
        assert!(page.settle_update("c".into(), SettledUpdate::Removed));
        assert!(page.settle_update("a".into(), SettledUpdate::Unchanged));
        assert!(!page.settle_update("b".into(), SettledUpdate::Unchanged));
        assert!(!page.settle_update("other".into(), SettledUpdate::Removed));
        let state = &page.state;
        let results = Some(&state.settled_updates);
        assert!(show_skill_update_action(&state.skills[0], results));
        assert!(!show_skill_update_action(&state.skills[1], results));
        assert_eq!(
            effective_upstream_problem(&state.skills[2], results),
            Some(UpstreamProblemKind::Removed)
        );
        assert!(!can_arm_batch(&["a".into()], state.busy.as_deref()));
        assert_eq!(state.updating_batch.iter().collect::<Vec<_>>(), ["d"]);
    }

    #[gpui_kit::test]
    fn project_failure_action_opens_projects(cx: &mut TestAppContext) {
        use crate::events::{subscribe_notify, unsubscribe_notify};
        use std::cell::RefCell;
        cx.update(gpui_kit::init);
        let shell = cx.new(crate::shell::ShellView::new);
        let request = Rc::new(RefCell::new(None));
        let captured = request.clone();
        let listener = subscribe_notify(Rc::new(move |notice| {
            *captured.borrow_mut() = Some(notice.clone())
        }));
        cx.update(|cx| {
            let page = MySkillsPage {
                bus: shell.read(cx).bus().cloned(),
                ..Default::default()
            };
            page.show_update_report(&UpdateReport {
                project_failures: vec!["project".into()],
                ..Default::default()
            });
        });
        unsubscribe_notify(listener);
        let request = request.take().unwrap();
        assert!(request.pinned);
        let action = request.action.unwrap();
        cx.update(|cx| (action.run)(cx));
        cx.update(|cx| {
            assert_eq!(
                shell.read(cx).state().current_page,
                crate::nav::PageId::Projects
            )
        });
    }
}
