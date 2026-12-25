//! 快照首次读取可能访问网络。阻塞适配器在域线程运行，过期响应不覆盖新页面。

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    time::Duration,
};

use nsh_core::prelude::*;

use super::bridge::MarketplaceBridge;
use super::read_side::{
    MAX_AUTO_REFRESH_RETRIES, PageCacheEntry, ReadSideState, STALE_RETRY_DELAY_MS,
    SYNC_BACKFILL_RELOAD_MS, cache_key, scope_for, with_scope_error,
};
use super::types::{SnapshotErrorInfo, SnapshotStatusTag};
use super::view::MarketplacePage;
use crate::page::Cx;

#[derive(Default)]
pub(super) struct BoardRequests {
    active: bool,
    left_with_installations: bool,
    pub(super) skeleton_ready: bool,
    pending_backfill: Option<u64>,
    sparse: BTreeSet<String>,
    pub(super) auto: AutoRefresh,
}

#[derive(Default)]
pub(super) struct AutoRefresh {
    attempts: BTreeMap<String, u32>,
    in_flight: BTreeSet<String>,
    /// 在途重试的代数：重读或重置预算都换新代，旧计时任务到点后自己发现过期
    /// （Kit 里是 drop 掉 Task 取消；nsh 的任务不随句柄取消）。
    retry_epoch: u64,
}

impl AutoRefresh {
    pub(super) fn reset_attempts(&mut self, scope: &str) {
        self.attempts.remove(scope);
        self.cancel_retry();
    }

    /// 作废在途的重试计时。
    pub(super) fn cancel_retry(&mut self) {
        self.retry_epoch = self.retry_epoch.wrapping_add(1);
    }
}

/// 市场与发布者页按同一个规则消耗每个快照的重试次数。
pub(super) trait SnapshotView: Sized + 'static {
    fn auto(&mut self) -> &mut AutoRefresh;
    fn stale_scope(&self) -> Option<String>;
    fn sync_bridge(&self) -> Option<Rc<dyn MarketplaceBridge>>;
    fn reread(&mut self, cx: &Cx<Self>);

    fn refresh_stale(&mut self, scope: String, cx: &Cx<Self>) {
        if self.stale_scope().as_deref() != Some(&scope) {
            return;
        }
        let Some(bridge) = self.sync_bridge() else {
            return;
        };
        let auto = self.auto();
        if auto.in_flight.contains(&scope) {
            return;
        }
        let used = auto.attempts.entry(scope.clone()).or_default();
        if *used >= MAX_AUTO_REFRESH_RETRIES {
            return;
        }
        *used += 1;
        let retry = *used < MAX_AUTO_REFRESH_RETRIES;
        auto.in_flight.insert(scope.clone());
        let request = scope.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.sync_scope(&request),
            move |page, result, cx| {
                page.auto().in_flight.remove(&scope);
                if page.stale_scope().as_deref() != Some(&scope) {
                    return;
                }
                match result {
                    Ok(()) => page.reread(cx),
                    Err(error) => {
                        eprintln!("marketplace background refresh failed: {error}");
                        if retry {
                            let auto = page.auto();
                            auto.retry_epoch = auto.retry_epoch.wrapping_add(1);
                            let epoch = auto.retry_epoch;
                            cx.spawn_with(|cx| async move {
                                timer(Duration::from_millis(STALE_RETRY_DELAY_MS)).await;
                                // 页面销毁后无需继续重试，换页后由 refresh_stale 复核 scope。
                                cx.with(|page, cx| {
                                    if page.auto().retry_epoch == epoch {
                                        page.refresh_stale(scope, cx);
                                    }
                                });
                            });
                        }
                    }
                }
            },
        );
    }
}

impl SnapshotView for MarketplacePage {
    fn auto(&mut self) -> &mut AutoRefresh {
        &mut self.requests.auto
    }
    fn stale_scope(&self) -> Option<String> {
        let state = &self.state;
        (!state.refreshing
            && state.direct_source.is_none()
            && state.snapshot_status == SnapshotStatusTag::Stale)
            .then(|| scope_for(state.tab, &state.query))
    }
    fn sync_bridge(&self) -> Option<Rc<dyn MarketplaceBridge>> {
        self.bridge.clone()
    }
    fn reread(&mut self, cx: &Cx<Self>) {
        self.reload_from_local(cx);
    }
}

impl ReadSideState {
    fn show_entry(&mut self, entry: PageCacheEntry) {
        self.loaded_skills = entry.skills;
        self.publishers = entry.publishers;
        if entry.snapshot_error.is_none() {
            self.snapshot_banner_detail_open = false;
        }
        self.snapshot_error = entry.snapshot_error;
        self.snapshot_status = entry.snapshot_status;
        self.snapshot_updated_at = entry.snapshot_updated_at;
        self.loading = false;
        self.apply_sort();
    }
}

impl MarketplacePage {
    pub(crate) fn is_active(&self) -> bool {
        self.requests.active
    }

    pub(crate) fn set_active(&mut self, active: bool, cx: &Cx<Self>) {
        self.requests.active = active;
        // 离开和回来都没有安装任务时，卡面的忙碌态没有变化。已完成的安装
        // 仍由 SkillsChanged 触发重读，避免每次关设置都重建整张市场看板。
        let installing = self.jobs.borrow().has_installations();
        if !active {
            self.requests.left_with_installations = installing;
        } else {
            if installing || self.requests.left_with_installations {
                cx.notify();
            }
            if self.requests.pending_backfill.take() == Some(self.state.load_epoch) {
                self.reload_from_local(cx);
            }
        }
    }

    pub(crate) fn load_initial(&mut self, cx: &Cx<Self>) {
        self.state.started = true;
        self.reload_from_local(cx);
    }

    pub(crate) fn reload_from_local(&mut self, cx: &Cx<Self>) {
        if !self.state.started {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.requests.auto.cancel_retry();
        self.requests.pending_backfill = None;
        self.requests.skeleton_ready = false;
        self.state.load_epoch += 1;
        let epoch = self.state.load_epoch;
        let tab = self.state.tab;
        let query = self.state.query.trim().to_owned();
        let key = cache_key(tab, &query);
        if let Some(entry) = self.state.page_cache.get(&key).cloned() {
            self.state.show_entry(entry);
        } else {
            self.state.loading =
                self.state.skills.is_empty() && self.state.publishers.is_empty();
            self.state.snapshot_status = SnapshotStatusTag::Unknown;
            self.state.snapshot_error = None;
            self.state.snapshot_banner_detail_open = false;
        }
        if self.state.loading {
            cx.spawn_with(|cx| async move {
                timer(Duration::from_millis(crate::delayed_flag::APPEAR_MS)).await;
                // 关闭窗口或更换查询后不再展示骨架。
                cx.with(|page, cx| {
                    if page.state.loading && page.state.load_epoch == epoch {
                        page.requests.skeleton_ready = true;
                        cx.notify();
                    }
                });
            });
        }
        cx.notify();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.load_page(tab, &query),
            move |page, result, cx| page.apply_board(epoch, result, cx),
        );
    }

    fn apply_board(
        &mut self,
        epoch: u64,
        result: Result<PageCacheEntry, String>,
        cx: &Cx<Self>,
    ) {
        if self.state.load_epoch != epoch {
            return;
        }
        let query = self.state.query.trim().to_owned();
        let scope = scope_for(self.state.tab, &query);
        let mut entry = match result {
            Ok(entry) => entry,
            Err(detail) => {
                self.state.loading = false;
                self.state.snapshot_status = SnapshotStatusTag::RemoteError;
                self.state.snapshot_error = Some(SnapshotErrorInfo {
                    kind: SnapshotStatusTag::RemoteError,
                    scope,
                    detail,
                });
                cx.notify();
                return;
            }
        };
        entry.snapshot_error = with_scope_error(entry.snapshot_error, &scope);
        let key = cache_key(self.state.tab, &query);
        self.state.page_cache.insert(key, entry.clone());
        self.state.show_entry(entry);
        let status = self.state.snapshot_status;
        let direct = self.state.direct_source.is_some();
        let sparse =
            !direct && query.chars().count() >= 2 && self.state.skills.len() < 5;
        cx.notify();
        if status == SnapshotStatusTag::Fresh {
            self.requests.auto.reset_attempts(&scope);
        }
        if direct {
            return;
        }
        if status == SnapshotStatusTag::Stale {
            self.refresh_stale(scope, cx);
        } else if sparse
            && self.requests.sparse.insert(query.to_lowercase())
            && let Some(bridge) = self.bridge.clone()
        {
            super::bridge::dispatch(
                self,
                bridge.as_ref(),
                cx,
                move |worker| worker.maybe_seed_search(&query),
                move |page, result, cx| {
                    if page.state.load_epoch != epoch {
                        return;
                    }
                    match result {
                        Ok(true) => page.reload_from_local(cx),
                        Ok(false) => {}
                        Err(error) => eprintln!("marketplace sparse search failed: {error}"),
                    }
                },
            );
        }
    }

    pub(super) fn schedule_backfill(&mut self, cx: &Cx<Self>) {
        if !self.state.started {
            return;
        }
        let epoch = self.state.load_epoch;
        cx.spawn_with(|cx| async move {
            timer(Duration::from_millis(SYNC_BACKFILL_RELOAD_MS)).await;
            // 后台补全只针对原页面和当时的查询。
            cx.with(|page, cx| {
                if page.state.load_epoch != epoch {
                    return;
                }
                if page.is_active() {
                    page.reload_from_local(cx);
                } else {
                    page.requests.pending_backfill = Some(epoch);
                }
            });
        });
    }
}
