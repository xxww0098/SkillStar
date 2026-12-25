use super::*;
use crate::pages::marketplace::load::{AutoRefresh, SnapshotView};
use crate::pages::marketplace::progress::{Job, begin_job, finish_job};
use crate::pages::marketplace::publisher::read_side::{
    DESCRIPTION_POLL_MS, active_scope, fill_empty_descriptions,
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
    fn reread(&mut self, cx: &Cx<Self>) {
        self.reload(cx);
    }
}

/// 观察一个仓库的描述回填（Kit 的 DescriptionWatch；nsh 的轮询链没有句柄可存，
/// 旧计时靠代数自己发现过期）。
pub(super) struct DescriptionWatch {
    source: String,
    epoch: u64,
    seen: u64,
    reading: bool,
}
impl DescriptionWatch {
    pub(super) fn new(source: String, epoch: u64) -> Self {
        Self {
            source,
            epoch,
            seen: 0,
            reading: false,
        }
    }
    fn matches(&self, state: &PublisherState) -> bool {
        self.epoch == state.load_epoch && state.active_repo.as_deref() == Some(&self.source)
    }
}

impl PublisherPage {
    pub(crate) fn reload(&mut self, cx: &Cx<Self>) {
        if !self.state.started {
            return;
        }
        let Some(name) = self.state.publisher_name.clone() else {
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let source = self.state.active_repo.clone();
        self.watch = None;
        self.state.loading_repos = source.is_none() && self.state.repos.is_empty();
        self.state.loading_skills = source.is_some() && self.state.skills.is_empty();
        self.state.load_epoch += 1;
        let epoch = self.state.load_epoch;
        // 读走这一页的桥（真桥在阻塞线程上跑，同步的假桥当场答）。原先这里直接调
        // real_data：首读里要初始化市集快照，测试里下钻一位发布者就真去读盘、出网。
        crate::pages::marketplace::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |bridge| match source {
                Some(source) => bridge.repo_state(&source),
                None => bridge.publisher_state(&name),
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
                page.sync_skeleton(cx);
                page.sync_board(cx);
            },
        );
    }

    /// `sync_current_scope`：refreshing 守卫不重入；scope 按当前层选；成功后就地
    /// 重读当前层，失败记快照错误。
    pub(crate) fn sync_current_scope(&mut self, cx: &Cx<Self>) {
        if self.state.refreshing {
            return;
        }
        let Some(scope) = active_scope(
            self.state.publisher_name.as_deref(),
            self.state.active_repo.as_deref(),
        ) else {
            return;
        };
        let Some(ticket) = begin_job(&self.jobs, Job::Publisher, false, cx) else {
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
                finish_job(&page.jobs, &ticket, cx);
                if page.state.load_epoch != epoch || active_scope(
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

    pub(crate) fn set_active(&mut self, active: bool, cx: &Cx<Self>) {
        self.active = active;
        if active {
            // 隐藏期间共享任务簿记可能变了；描述轮询也从这儿续上。
            cx.notify();
            self.poll_descriptions(cx);
        } else {
            self.skeleton_epoch = None;
            self.skeleton_ready = false;
        }
    }

    fn poll_descriptions(&mut self, cx: &Cx<Self>) {
        enum Decision {
            /// 上游还在跑、进度没动：等下一轮。
            Reschedule,
            /// 读一次仓库技能，把空描述填上。
            Read {
                progress: u64,
                running: bool,
                source: String,
                epoch: u64,
            },
        }
        let bridge = match self.bridge.clone() {
            Some(bridge) => bridge,
            None => return,
        };
        let decision = {
            let Some(watch) = &self.watch else {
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
                Decision::Reschedule
            } else {
                Decision::Read {
                    progress,
                    running,
                    source: watch.source.clone(),
                    epoch: watch.epoch,
                }
            }
        };
        let (progress, running, source, epoch) = match decision {
            Decision::Reschedule => {
                self.wait_for_descriptions(cx);
                return;
            }
            Decision::Read {
                progress,
                running,
                source,
                epoch,
            } => (progress, running, source, epoch),
        };
        if let Some(watch) = self.watch.as_mut() {
            watch.seen = progress;
            watch.reading = true;
        }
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

    fn wait_for_descriptions(&mut self, cx: &Cx<Self>) {
        if !self.active {
            return;
        }
        let Some(watch) = &self.watch else {
            return;
        };
        let (source, epoch) = (watch.source.clone(), watch.epoch);
        cx.spawn_with(|cx| async move {
            timer(std::time::Duration::from_millis(DESCRIPTION_POLL_MS)).await;
            // 关闭发布者窗口后无需继续观察（watch 不匹配时 poll 直接收摊）。
            cx.with(|page, cx| {
                if page
                    .watch
                    .as_ref()
                    .is_some_and(|watch| watch.epoch == epoch && watch.source == source)
                {
                    page.poll_descriptions(cx);
                }
            });
        });
    }
}
