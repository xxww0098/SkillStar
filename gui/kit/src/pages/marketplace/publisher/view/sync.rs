use super::*;
use crate::pages::marketplace::load::{AutoRefresh, SnapshotView};
use crate::pages::marketplace::publisher::read_side::{
    DESCRIPTION_POLL_MS, fill_empty_descriptions,
};

impl SnapshotView for PublisherPage {
    fn auto(&mut self) -> &mut AutoRefresh {
        &mut self.auto
    }
    fn stale_scope(&self) -> Option<String> {
        if self.state.refreshing || self.state.snapshot_status != SnapshotStatusTag::Stale {
            return None;
        }
        active_scope(
            self.state.publisher_name.as_deref(),
            self.state.active_repo.as_deref(),
        )
    }
    fn sync_bridge(&self) -> Option<Rc<dyn MarketplaceBridge>> {
        self.bridge.clone()
    }
    fn reread(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
    }
}

pub(super) struct DescriptionWatch {
    source: String,
    epoch: u64,
    seen: u64,
    reading: bool,
    timer: Option<Task<()>>,
}
impl DescriptionWatch {
    fn new(source: String, epoch: u64) -> Self {
        Self {
            source,
            epoch,
            seen: 0,
            reading: false,
            timer: None,
        }
    }
    fn matches(&self, state: &PublisherState) -> bool {
        self.epoch == state.load_epoch && state.active_repo.as_deref() == Some(&self.source)
    }
}

impl PublisherPage {
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.state.started {
            return;
        }
        let Some(name) = self.state.publisher_name.clone() else {
            return;
        };
        let source = self.state.active_repo.clone();
        self.watch = None;
        self.state.loading_repos = source.is_none() && self.state.repos.is_empty();
        self.state.loading_skills = source.is_some() && self.state.skills.is_empty();
        self.state.load_epoch += 1;
        let epoch = self.state.load_epoch;
        crate::pages::marketplace::load::background(
            cx,
            move || match source {
                Some(source) => super::super::real_data::load_repo(&source),
                None => super::super::real_data::load_publisher_state(&name),
            },
            move |page, result, cx| {
                let state = &mut page.state;
                if epoch != state.load_epoch {
                    return;
                }
                state.loading_repos = false;
                state.loading_skills = false;
                match result {
                    Ok(next) => {
                        if state.active_repo.is_none() {
                            state.repos = next.repos;
                        }
                        state.skills = next.skills;
                        state.retain_selection();
                        state.snapshot_status = next.snapshot_status;
                        if next.snapshot_error.is_none() {
                            page.error_expanded = false;
                        }
                        state.snapshot_error = next.snapshot_error;
                        state.snapshot_error_info = next.snapshot_error_info;
                        if let Some(source) = state.active_repo.clone()
                            && state
                                .skills
                                .iter()
                                .any(|skill| skill.description.trim().is_empty())
                        {
                            page.watch = Some(DescriptionWatch::new(source, epoch));
                            page.poll_descriptions(cx);
                        }
                        if let Some(scope) = active_scope(
                            page.state.publisher_name.as_deref(),
                            page.state.active_repo.as_deref(),
                        ) {
                            match page.state.snapshot_status {
                                SnapshotStatusTag::Fresh => page.auto.reset_attempts(&scope),
                                SnapshotStatusTag::Stale => page.refresh_stale(scope, cx),
                                _ => {}
                            }
                        }
                    }
                    Err(message) => {
                        state.snapshot_error_info = None;
                        state.snapshot_error = Some(message);
                    }
                }
            },
        );
    }

    /// `sync_current_scope`（mod.rs:347-387）：refreshing 守卫不重入；scope 按当前层
    /// 选；成功后就地重读当前层，失败记快照错误。
    pub(super) fn sync_current_scope(&mut self, cx: &mut Context<Self>) {
        if self.state.refreshing {
            return;
        }
        let Some(scope) = active_scope(
            self.state.publisher_name.as_deref(),
            self.state.active_repo.as_deref(),
        ) else {
            return;
        };
        let jobs = self.jobs.get_or_insert_with(|| cx.new(|_| Jobs::default()));
        let Some(ticket) = jobs.update(cx, |j, cx| j.begin(Job::Publisher, false, cx)) else {
            return;
        };
        self.auto.reset_attempts(&scope);
        self.state.refreshing = true;
        self.state.refreshed_flash = false;
        let bridge = self
            .bridge
            .clone()
            .unwrap_or_else(crate::pages::marketplace::bridge::real_bridge);
        let epoch = self.state.load_epoch;
        let request = scope.clone();
        crate::pages::marketplace::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.sync_scope(&request),
            move |page, outcome, cx| {
                ticket.finish(cx);
                if page.state.load_epoch != epoch
                    || active_scope(
                        page.state.publisher_name.as_deref(),
                        page.state.active_repo.as_deref(),
                    )
                    .as_ref()
                        != Some(&scope)
                {
                    page.state.refreshing = false;
                    return;
                }
                match outcome {
                    Ok(()) => {
                        page.state.refreshing = false;
                        page.state.refreshed_flash = true;
                        page.error_expanded = false;
                        page.state.snapshot_error = None;
                        page.state.snapshot_error_info = None;
                        crate::events::toast(
                            mt(page.locale, "marketplace.snapshotRefreshed"),
                            crate::events::ToastTone::Success,
                        );
                        page.reload(cx);
                    }
                    Err(error) => {
                        page.state.refreshing = false;
                        page.state.snapshot_error = Some(error.clone());
                        page.state.snapshot_error_info = Some(SnapshotErrorInfo {
                            kind: SnapshotStatusTag::RemoteError,
                            scope,
                            detail: error,
                        });
                    }
                }
            },
        );
    }
}

impl PublisherPage {
    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.active = active;
        if active {
            self.poll_descriptions(cx);
        } else {
            self.skeleton_timer = None;
            self.skeleton_ready = false;
            if let Some(watch) = &mut self.watch {
                watch.timer = None;
            }
        }
    }

    fn poll_descriptions(&mut self, cx: &mut Context<Self>) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let Some(watch) = &mut self.watch else {
            return;
        };
        if !watch.matches(&self.state) {
            self.watch = None;
            return;
        }
        if !self.active || watch.reading {
            return;
        }
        let (progress, running) = bridge.repo_description_state(&watch.source);
        if running && progress == watch.seen {
            self.wait_for_descriptions(cx);
            return;
        }
        watch.seen = progress;
        watch.reading = true;
        let source = watch.source.clone();
        let epoch = watch.epoch;
        crate::pages::marketplace::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.reread_repo_skills(&source),
            move |page, result, cx| {
                let Some(watch) = &mut page.watch else {
                    return;
                };
                if watch.epoch != epoch || !watch.matches(&page.state) {
                    return;
                }
                watch.reading = false;
                match result {
                    Ok(rows) => {
                        if let Some(merged) = fill_empty_descriptions(&page.state.skills, &rows) {
                            page.state.skills = merged;
                            page.state.retain_selection();
                            cx.notify();
                        }
                    }
                    Err(error) => eprintln!("publisher description reread failed: {error}"),
                }
                if running
                    && page
                        .state
                        .skills
                        .iter()
                        .any(|row| row.description.trim().is_empty())
                {
                    page.wait_for_descriptions(cx);
                } else {
                    page.watch = None;
                }
            },
        );
    }

    fn wait_for_descriptions(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let Some(watch) = &mut self.watch else {
            return;
        };
        watch.timer = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(DESCRIPTION_POLL_MS))
                .await;
            // 关闭发布者窗口后无需继续观察。
            view.update(cx, |page, cx| page.poll_descriptions(cx)).ok();
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{DESCRIPTION_POLL_MS, DescriptionWatch, MarketplaceBridge, PublisherPage};
    use crate::pages::marketplace::types::MarketSkill;
    use gpui_kit::{AppContext, TestAppContext};
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Round {
        progress: Cell<u64>,
        running: Cell<bool>,
        reads: Cell<usize>,
    }

    fn skill(name: &str, description: &str) -> MarketSkill {
        MarketSkill {
            name: name.into(),
            source: Some("owner/repo".into()),
            description: description.into(),
            ..Default::default()
        }
    }

    impl MarketplaceBridge for Round {
        fn install_skill(&self, _: &str, _: &str) -> Result<String, String> {
            Err("read-only snapshot fixture".into())
        }
        fn uninstall_skill(&self, _: &str, _: &str) -> Result<String, String> {
            Err("read-only snapshot fixture".into())
        }
        fn repo_description_state(&self, _: &str) -> (u64, bool) {
            (self.progress.get(), self.running.get())
        }
        fn reread_repo_skills(&self, source: &str) -> Result<Vec<MarketSkill>, String> {
            assert_eq!(source, "owner/repo");
            self.reads.set(self.reads.get() + 1);
            let mut rows = vec![skill("a", "filled"), skill("b", "replacement")];
            if !self.running.get() {
                rows.push(skill("c", "last"));
            }
            Ok(rows)
        }
    }

    fn tick(cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(DESCRIPTION_POLL_MS));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn description_round_pauses_and_merges_only_empty_text(cx: &mut TestAppContext) {
        let bridge = Rc::new(Round::default());
        bridge.running.set(true);
        let view = cx.new(|_| PublisherPage::default());
        view.update(cx, |page, cx| {
            page.set_bridge(bridge.clone());
            let epoch = page.state.open_repo("owner/repo");
            let mut a = skill("a", "");
            a.installed = true;
            page.state.toggle_selected(&a);
            page.state.skills = vec![a, skill("b", "keep"), skill("c", "")];
            page.watch = Some(DescriptionWatch::new("owner/repo".into(), epoch));
            page.set_active(true, cx);
        });
        tick(cx);
        assert_eq!(bridge.reads.get(), 0);
        bridge.progress.set(1);
        tick(cx);
        tick(cx);
        assert_eq!(bridge.reads.get(), 1);
        view.update(cx, |page, cx| {
            assert_eq!(page.state.skills[0].description, "filled");
            assert!(page.state.skills[0].installed);
            assert_eq!(page.state.skills[1].description, "keep");
            assert!(page.state.selected.is_some());
            page.set_active(false, cx);
        });
        bridge.running.set(false);
        tick(cx);
        assert_eq!(bridge.reads.get(), 1);
        view.update(cx, |page, cx| {
            page.set_active(true, cx);
            assert!(page.watch.is_none());
            assert_eq!(page.state.skills[2].description, "last");
            page.watch = Some(DescriptionWatch::new(
                "owner/repo".into(),
                page.state.load_epoch,
            ));
            page.state.open_repo("other/repo");
            page.poll_descriptions(cx);
            assert!(page.watch.is_none());
        });
        assert_eq!(bridge.reads.get(), 2);
    }
}
