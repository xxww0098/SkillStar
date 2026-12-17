//! 快照首次读取可能访问网络。阻塞适配器在域线程运行，过期响应不覆盖新页面。
use gpui_kit::Context;

use super::read_side::{
    MAX_AUTO_REFRESH_RETRIES, PageCacheEntry, ReadSideState, STALE_RETRY_DELAY_MS,
    SYNC_BACKFILL_RELOAD_MS, cache_key, scope_for, with_scope_error,
};
use super::types::{SnapshotErrorInfo, SnapshotStatusTag};
use super::view::MarketplacePage;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

pub(super) fn background<V: 'static, T: Send + 'static>(
    cx: &mut Context<V>,
    read: impl FnOnce() -> T + Send + 'static,
    apply: impl FnOnce(&mut V, Result<T, String>, &mut Context<V>) + 'static,
) {
    crate::domain_task::run(cx, move || Ok(read()), apply);
}

#[derive(Default)]
pub(super) struct BoardRequests {
    active: bool,
    pub(super) skeleton_ready: bool,
    pending_backfill: Option<u64>,
    sparse: BTreeSet<String>,
    pub(super) auto: AutoRefresh,
}

#[derive(Default)]
pub(super) struct AutoRefresh {
    attempts: BTreeMap<String, u32>,
    in_flight: BTreeSet<String>,
    retry: Option<gpui_kit::Task<()>>,
}

impl AutoRefresh {
    pub(super) fn reset_attempts(&mut self, scope: &str) {
        self.attempts.remove(scope);
        self.retry = None;
    }
}

/// 市场与发布者页按同一个规则消耗每个快照的重试次数。
pub(super) trait SnapshotView: Sized + 'static {
    fn auto(&mut self) -> &mut AutoRefresh;
    fn stale_scope(&self) -> Option<String>;
    fn sync_bridge(&self) -> Option<std::rc::Rc<dyn super::bridge::MarketplaceBridge>>;
    fn reread(&mut self, cx: &mut Context<Self>);

    fn refresh_stale(&mut self, scope: String, cx: &mut Context<Self>) {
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
                            page.auto().retry = Some(cx.spawn(async move |view, cx| {
                                cx.background_executor()
                                    .timer(Duration::from_millis(STALE_RETRY_DELAY_MS))
                                    .await;
                                // 页面销毁后无需继续重试，换页后由 refresh_stale 复核 scope。
                                view.update(cx, |page, cx| page.refresh_stale(scope, cx))
                                    .ok();
                            }));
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
        let state = self.state();
        (!state.refreshing
            && state.direct_source.is_none()
            && state.snapshot_status == SnapshotStatusTag::Stale)
            .then(|| scope_for(state.tab, &state.query))
    }
    fn sync_bridge(&self) -> Option<std::rc::Rc<dyn super::bridge::MarketplaceBridge>> {
        self.bridge.clone()
    }
    fn reread(&mut self, cx: &mut Context<Self>) {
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

    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.requests.active = active;
        if active && self.requests.pending_backfill.take() == Some(self.state().load_epoch) {
            self.reload_from_local(cx);
        }
    }

    pub(crate) fn load_initial(&mut self, cx: &mut Context<Self>) {
        self.state_mut().started = true;
        self.reload_from_local(cx);
    }

    pub(crate) fn reload_from_local(&mut self, cx: &mut Context<Self>) {
        if !self.state().started {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        self.requests.auto.retry = None;
        self.requests.pending_backfill = None;
        self.requests.skeleton_ready = false;
        let state = self.state_mut();
        state.load_epoch += 1;
        let epoch = state.load_epoch;
        let tab = state.tab;
        let query = state.query.trim().to_owned();
        let key = cache_key(tab, &query);
        if let Some(entry) = state.page_cache.get(&key).cloned() {
            state.show_entry(entry);
        } else {
            state.loading = state.skills.is_empty() && state.publishers.is_empty();
            state.snapshot_status = SnapshotStatusTag::Unknown;
            state.snapshot_error = None;
            state.snapshot_banner_detail_open = false;
        }
        if state.loading {
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(crate::delayed_flag::APPEAR_MS))
                    .await;
                // 关闭窗口或更换查询后不再展示骨架。
                view.update(cx, |page, cx| {
                    if page.state().loading && page.state().load_epoch == epoch {
                        page.requests.skeleton_ready = true;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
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
        cx: &mut Context<Self>,
    ) {
        let state = self.state_mut();
        if state.load_epoch != epoch {
            return;
        }
        let query = state.query.trim().to_owned();
        let scope = scope_for(state.tab, &query);
        let mut entry = match result {
            Ok(entry) => entry,
            Err(detail) => {
                state.loading = false;
                state.snapshot_status = SnapshotStatusTag::RemoteError;
                state.snapshot_error = Some(SnapshotErrorInfo {
                    kind: SnapshotStatusTag::RemoteError,
                    scope,
                    detail,
                });
                cx.notify();
                return;
            }
        };
        entry.snapshot_error = with_scope_error(entry.snapshot_error, &scope);
        let key = cache_key(state.tab, &query);
        state.page_cache.insert(key, entry.clone());
        state.show_entry(entry);
        let status = state.snapshot_status;
        let direct = state.direct_source.is_some();
        let sparse = !direct && query.chars().count() >= 2 && state.skills.len() < 5;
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
                    if page.state().load_epoch != epoch {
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

    pub(super) fn schedule_backfill(&mut self, cx: &mut Context<Self>) {
        if !self.state().started {
            return;
        }
        let epoch = self.state().load_epoch;
        cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SYNC_BACKFILL_RELOAD_MS))
                .await;
            // 后台补全只针对原页面和当时的查询。
            view.update(cx, |page, cx| {
                if page.state().load_epoch != epoch {
                    return;
                }
                if page.is_active() {
                    page.reload_from_local(cx);
                } else {
                    page.requests.pending_backfill = Some(epoch);
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        bridge::MarketplaceBridge,
        types::{MarketSkill, MarketTabId},
    };
    use super::*;
    use gpui_kit::{AppContext, TestAppContext};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    #[derive(Default)]
    struct Snapshot {
        reads: Cell<u32>,
        stale: Cell<bool>,
        seeds: RefCell<Vec<String>>,
        syncs: RefCell<Vec<String>>,
    }

    impl MarketplaceBridge for Snapshot {
        fn install_skill(&self, _: &str, _: &str) -> Result<String, String> {
            Err("read-only snapshot fixture".into())
        }
        fn uninstall_skill(&self, _: &str, _: &str) -> Result<String, String> {
            Err("read-only snapshot fixture".into())
        }
        fn load_page(&self, tab: MarketTabId, query: &str) -> Result<PageCacheEntry, String> {
            self.reads.set(self.reads.get() + 1);
            Ok(PageCacheEntry {
                skills: vec![MarketSkill {
                    name: format!("{}-{query}-{}", tab.as_str(), self.reads.get()),
                    ..Default::default()
                }],
                snapshot_status: if self.stale.get() {
                    SnapshotStatusTag::Stale
                } else {
                    SnapshotStatusTag::Fresh
                },
                ..Default::default()
            })
        }
        fn maybe_seed_search(&self, query: &str) -> Result<bool, String> {
            self.seeds.borrow_mut().push(query.into());
            Ok(true)
        }
        fn sync_scope(&self, scope: &str) -> Result<(), String> {
            self.syncs.borrow_mut().push(scope.into());
            Err("offline".into())
        }
    }

    fn advance(cx: &mut TestAppContext, ms: u64) {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn sparse_queries_backfill_once_and_late_boards_do_not_replace_results(
        cx: &mut TestAppContext,
    ) {
        let bridge = Rc::new(Snapshot::default());
        let view = cx.new(|_| MarketplacePage::default());
        view.update(cx, |page, cx| {
            page.set_bridge(bridge.clone());
            page.load_initial(cx);
            let old = page.state().load_epoch;
            page.state_mut().on_search_input("  editor ");
            page.reload_from_local(cx);
            assert_eq!(bridge.reads.get(), 3);
            assert_eq!(page.state().skills[0].name, "all-editor-3");
            page.apply_board(old, Err("late".into()), cx);
            assert!(page.state().snapshot_error.is_none());
            assert_eq!(
                page.state().page_cache["all|editor"].skills[0].name,
                "all-editor-3"
            );
            page.state_mut().on_search_input("Editor");
            page.reload_from_local(cx);
            page.state_mut().on_search_input("example/toolkit");
            page.reload_from_local(cx);
            assert!(page.state().direct_source.is_some());
            assert_eq!(bridge.seeds.borrow().as_slice(), ["editor"]);
        });
    }

    #[gpui_kit::test]
    fn stale_retries_stop_at_scope_budget_and_fresh_rearms_it(cx: &mut TestAppContext) {
        let bridge = Rc::new(Snapshot::default());
        bridge.stale.set(true);
        let view = cx.new(|_| MarketplacePage::default());
        view.update(cx, |page, cx| {
            page.set_bridge(bridge.clone());
            page.load_initial(cx);
        });
        advance(cx, STALE_RETRY_DELAY_MS - 1);
        assert_eq!(bridge.syncs.borrow().len(), 1);
        advance(cx, 1);
        assert_eq!(bridge.syncs.borrow().len(), 2);
        advance(cx, STALE_RETRY_DELAY_MS);
        advance(cx, STALE_RETRY_DELAY_MS);
        assert_eq!(
            bridge.syncs.borrow().len(),
            MAX_AUTO_REFRESH_RETRIES as usize
        );
        view.update(cx, |page, cx| {
            bridge.stale.set(false);
            page.reload_from_local(cx);
            bridge.stale.set(true);
            page.reload_from_local(cx);
            assert_eq!(bridge.syncs.borrow().len(), 4);
            page.state_mut().select_tab(MarketTabId::Trending);
            page.reload_from_local(cx);
            assert_eq!(
                bridge.syncs.borrow().last().unwrap(),
                "leaderboard_trending"
            );
            bridge.stale.set(false);
            page.reload_from_local(cx);
        });
        advance(cx, STALE_RETRY_DELAY_MS);
        assert_eq!(bridge.syncs.borrow().len(), 5);
    }

    #[gpui_kit::test]
    fn snapshot_backfill_waits_for_visibility_and_drops_obsolete_queries(cx: &mut TestAppContext) {
        let bridge = Rc::new(Snapshot::default());
        let view = cx.new(|_| MarketplacePage::default());
        view.update(cx, |page, cx| {
            page.set_bridge(bridge.clone());
            page.load_initial(cx);
            page.schedule_backfill(cx);
        });
        advance(cx, SYNC_BACKFILL_RELOAD_MS);
        assert_eq!(bridge.reads.get(), 1);
        view.update(cx, |page, cx| {
            page.set_active(true, cx);
            assert_eq!(bridge.reads.get(), 2);
            page.schedule_backfill(cx);
            page.state_mut().select_tab(MarketTabId::Hot);
            page.reload_from_local(cx);
        });
        advance(cx, SYNC_BACKFILL_RELOAD_MS);
        assert_eq!(bridge.reads.get(), 3);
        view.update(cx, |page, cx| page.schedule_backfill(cx));
        advance(cx, SYNC_BACKFILL_RELOAD_MS);
        assert_eq!(bridge.reads.get(), 4);
    }
}
