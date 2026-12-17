//! 账号页错峰自动刷新的调度器：把 `auto_refresh.rs` 的纯判读接成 GPUI 定时任务。
//!
//! 账号快照加载后启动，视图变化时保留未到时的同一轮任务；
//! `set_auto_refresh_interval` 改周期后调 `restart_auto_refresh_scheduler` 重建任务。
//! 每一步只挑一个账号（`pick_next_lru_account`），经 `AccountsBridge::refresh`
//! 落一次刷新，并按 `classify_refresh_error` 的退避写进 `AutoRefreshSlot`。

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use gpui_kit::{Context, Task};

use crate::pages::accounts::auto_refresh::{
    AutoRefreshSlot, DEFAULT_JITTER_RATIO, DEFAULT_MIN_GAP_MS, RefreshErrorKind,
    classify_refresh_error, compute_backoff_ms, compute_staggered_delay_ms, eligible_count,
    pick_next_lru_account,
};
use crate::pages::accounts::types::AccountView;
use crate::pages::accounts::view::AccountsPage;

/// 自动刷新调度器的运行时状态：每账号最近一次尝试/成功与退避。
#[derive(Default)]
pub struct AutoRefreshScheduler {
    last_resume: Option<Instant>,
    live_epoch: u64,
    pending_stale: bool,
    scheduled: Option<Wake>,
    stale_queue: std::collections::VecDeque<String>,
    sweeping: HashSet<String>,
    pub slots: HashMap<String, AutoRefreshSlot>,
    /// 调度代际：每次重启递增，旧任务醒来发现代际不符就退出。
    pub epoch: u64,
    pub task: Option<Task<()>>,
    /// 是否已在首次渲染时启动过（之后只有 restart 会建任务）。
    pub started: bool,
    /// 调度时钟基准：`base_wall_ms` 对应 `started_at` 这一刻。
    pub base_wall_ms: i64,
    pub started_at: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wake {
    Cycle { cycle_ms: i64, count: usize },
    Cooldown(i64),
}

impl Wake {
    fn delay_ms(self, now_ms: i64, random: f64) -> i64 {
        match self {
            Self::Cycle { cycle_ms, count } => compute_staggered_delay_ms(
                cycle_ms,
                count,
                DEFAULT_MIN_GAP_MS,
                DEFAULT_JITTER_RATIO,
                random,
            ),
            Self::Cooldown(until) => until.saturating_sub(now_ms).max(1),
        }
    }
}

impl AutoRefreshScheduler {
    pub(super) fn advance_live_epoch(&mut self) -> u64 {
        self.live_epoch = self.live_epoch.wrapping_add(1);
        self.live_epoch
    }

    pub(super) fn record_snapshot(&mut self, row: &AccountView, now_ms: i64) {
        let error = row
            .usage
            .as_ref()
            .and_then(|u| u.error.as_deref())
            .unwrap_or_default()
            .trim();
        if error.is_empty() {
            self.record_success(&row.id, now_ms);
        } else {
            // A warning embedded in a successful snapshot is not a rejected credential.
            let kind = match classify_refresh_error(error) {
                RefreshErrorKind::RateLimited => RefreshErrorKind::RateLimited,
                _ => RefreshErrorKind::Transient,
            };
            self.record_error(&row.id, kind, now_ms);
        }
    }

    /// 一次成功：清掉退避与封禁，刷新最近成功/尝试时刻。
    pub fn record_success(&mut self, id: &str, now_ms: i64) {
        let slot = self.slots.entry(id.to_string()).or_default();
        slot.last_refreshed_at = Some(now_ms);
        slot.last_attempted_at = Some(now_ms);
        slot.consecutive_errors = 0;
        slot.cooldown_until = None;
        slot.is_forbidden = false;
    }

    /// 一次失败：AuthRequired 钉住该账号（直到下一次成功），其余按错误类型指数退避。
    pub fn record_failure(&mut self, id: &str, error: &str, now_ms: i64) {
        self.record_error(id, classify_refresh_error(error), now_ms);
    }

    fn record_error(&mut self, id: &str, kind: RefreshErrorKind, now_ms: i64) {
        let slot = self.slots.entry(id.to_string()).or_default();
        slot.last_attempted_at = Some(now_ms);
        if kind == RefreshErrorKind::AuthRequired {
            slot.is_forbidden = true;
            slot.cooldown_until = None;
            return;
        }
        slot.consecutive_errors = slot.consecutive_errors.saturating_add(1);
        slot.cooldown_until =
            Some(now_ms.saturating_add(compute_backoff_ms(kind, slot.consecutive_errors)));
    }

    fn next_wake(&self, accounts: &[AccountView], cycle_ms: i64, now_ms: i64) -> Option<Wake> {
        let count = eligible_count(accounts, &self.slots, now_ms);
        if count > 0 {
            return Some(Wake::Cycle { cycle_ms, count });
        }
        accounts
            .iter()
            .filter(|row| !row.requires_reauth)
            .filter_map(|row| self.slots.get(&row.id))
            .filter(|slot| !slot.is_forbidden)
            .filter_map(|slot| slot.cooldown_until)
            .filter(|until| *until > now_ms)
            .min()
            .map(Wake::Cooldown)
    }
}

impl AccountsPage {
    pub(crate) fn load_initial(&mut self, warmup: bool, cx: &mut Context<Self>) {
        self.state.loading = true;
        if warmup {
            self.auto_refresh_scheduler.last_resume = Some(cx.background_executor().now());
            cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(800))
                    .await;
                // 首次补刷只属于启动时的页面，退出后丢弃唤醒。
                page.update(cx, |page, cx| page.refresh_after_load(cx)).ok();
            })
            .detach();
        }
        crate::domain_task::run(cx, super::real_data::snapshot, Self::finish_initial);
    }

    fn refresh_after_load(&mut self, cx: &mut Context<Self>) {
        if self.state.loading {
            self.auto_refresh_scheduler.pending_stale = true;
        } else {
            self.refresh_stale(cx);
        }
    }

    fn finish_initial(
        &mut self,
        result: Result<super::real_data::Snapshot, String>,
        cx: &mut Context<Self>,
    ) {
        self.state.loading = false;
        match result {
            Ok(mut snapshot) => {
                // 读盘期间仍可添加账号。已确认的导入或切换优先，保留其它客户端的初始结果。
                for row in &self.state.accounts {
                    snapshot.accounts =
                        super::equality::upsert_account_row(&snapshot.accounts, row);
                }
                snapshot.live.retain(|local| {
                    !self
                        .state
                        .live
                        .iter()
                        .any(|current| current.agent == local.agent)
                });
                self.state.live.extend(snapshot.live);
                self.state.accounts = snapshot.accounts;
                self.ensure_auto_refresh_scheduler(cx);
                if std::mem::take(&mut self.auto_refresh_scheduler.pending_stale) {
                    self.refresh_stale(cx);
                }
            }
            Err(error) => {
                self.state.error = Some(error);
                self.auto_refresh_scheduler.pending_stale = false;
                // 索引不可用时仍能读出客户端中尚未纳管的身份。
                self.reconcile_live(cx);
            }
        }
        self.sync_quota(cx);
    }

    fn reconcile_live(&mut self, cx: &mut Context<Self>) {
        let epoch = self.auto_refresh_scheduler.advance_live_epoch();
        crate::domain_task::run(
            cx,
            super::real_data::reconcile_live,
            move |page, outcome, cx| {
                page.finish_reconcile(epoch, outcome, cx);
            },
        );
    }

    fn finish_reconcile(
        &mut self,
        epoch: u64,
        result: Result<Vec<super::types::AgentLive>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.auto_refresh_scheduler.live_epoch != epoch
            || self.state.busy_id.is_some()
            || self.state.batch_busy.is_some()
        {
            return;
        }
        match result {
            Ok(live) => {
                self.state.live = live;
                self.sync_quota(cx);
            }
            Err(_) => {
                eprintln!("Unable to reconcile active clients, keeping previous account state")
            }
        }
    }

    /// Returning to the workbench should not wait for the next periodic tick.
    pub(crate) fn resume_usage(&mut self, cx: &mut Context<Self>) {
        self.ensure_auto_refresh_scheduler(cx);
        let now = cx.background_executor().now();
        let cooldown = Duration::from_millis(crate::desktop_shell::RESUME_SYNC_COOLDOWN_MS);
        if self
            .auto_refresh_scheduler
            .last_resume
            .is_some_and(|last| now.saturating_duration_since(last) < cooldown)
        {
            return;
        }
        self.auto_refresh_scheduler.last_resume = Some(now);
        if !self.state.loading && self.state.busy_id.is_none() && self.state.batch_busy.is_none() {
            self.reconcile_live(cx);
        }
        self.refresh_after_load(cx);
    }

    pub fn refresh_stale(&mut self, cx: &mut Context<Self>) {
        use super::auto_refresh::{DEFAULT_STALE_MAX_AGE_SECS, pick_stale_accounts};
        if self.bridge.is_none()
            || !self.auto_refresh_scheduler.sweeping.is_empty()
            || self.state.batch_refreshing
            || self.state.busy_id.is_some()
            || self.state.batch_busy.is_some()
        {
            return;
        }
        let in_flight = self.state.refreshing_ids.iter().cloned().collect();
        self.auto_refresh_scheduler.stale_queue = pick_stale_accounts(
            super::equality::order_accounts_serving_first(&self.state.accounts, &self.state.live),
            &self.auto_refresh_scheduler.slots,
            self.auto_refresh_now_ms(cx),
            &in_flight,
            DEFAULT_STALE_MAX_AGE_SECS,
        )
        .into();
        self.pump_stale(cx);
    }

    fn pump_stale(&mut self, cx: &mut Context<Self>) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        if self.state.batch_refreshing
            || self.state.busy_id.is_some()
            || self.state.batch_busy.is_some()
        {
            self.auto_refresh_scheduler.stale_queue.clear();
            return;
        }
        let mut busy = self
            .state
            .accounts
            .iter()
            .filter(|row| self.state.refreshing_ids.contains(&row.id))
            .map(|row| row.agent.clone())
            .collect::<HashSet<_>>();
        while self.auto_refresh_scheduler.sweeping.len() < 3 {
            let Some((index, agent)) = self
                .auto_refresh_scheduler
                .stale_queue
                .iter()
                .enumerate()
                .find_map(|(i, id)| {
                    self.state
                        .accounts
                        .iter()
                        .find(|a| a.id == *id && !a.requires_reauth && !busy.contains(&a.agent))
                        .map(|a| (i, a.agent.clone()))
                })
            else {
                break;
            };
            let Some(id) = self.auto_refresh_scheduler.stale_queue.remove(index) else {
                break;
            };
            busy.insert(agent.clone());
            self.auto_refresh_scheduler.sweeping.insert(agent.clone());
            self.state.refreshing_ids.push(id.clone());
            let request = id.clone();
            super::bridge::dispatch(
                self,
                bridge.as_ref(),
                cx,
                move |worker| worker.refresh(&request),
                move |page, result, cx| {
                    page.auto_refresh_scheduler.sweeping.remove(&agent);
                    page.complete_refresh(&id, result, cx);
                    if !page.auto_refresh_scheduler.stale_queue.is_empty() {
                        let page = cx.weak_entity();
                        cx.defer(move |cx| {
                            if let Some(view) = page.upgrade() {
                                view.update(cx, |page, cx| page.pump_stale(cx));
                            }
                        });
                    }
                },
            );
        }
        self.sync_quota(cx);
    }

    pub(super) fn complete_refresh(
        &mut self,
        id: &str,
        outcome: Result<AccountView, String>,
        cx: &mut Context<Self>,
    ) {
        let now = self.auto_refresh_now_ms(cx);
        match outcome {
            Ok(updated) => {
                self.apply_refresh(&updated);
                self.auto_refresh_scheduler.record_snapshot(&updated, now);
            }
            Err(error) => {
                self.auto_refresh_scheduler.record_failure(id, &error, now);
                if classify_refresh_error(&error) == RefreshErrorKind::AuthRequired
                    && let Some(account) = self.state.accounts.iter_mut().find(|row| row.id == id)
                {
                    account.requires_reauth = true;
                }
            }
        }
        self.state.refreshing_ids.retain(|entry| entry != id);
        self.resume_confirmed_reset(cx);
        self.ensure_auto_refresh_scheduler(cx);
        self.sync_quota(cx);
    }

    pub fn ensure_auto_refresh_scheduler(&mut self, cx: &mut Context<Self>) {
        if !self.auto_refresh_scheduler.started {
            self.auto_refresh_scheduler.started = true;
            self.auto_refresh_scheduler.base_wall_ms = chrono::Utc::now().timestamp_millis();
            self.auto_refresh_scheduler.started_at = Some(cx.background_executor().now());
        }
        let now = self.auto_refresh_now_ms(cx);
        let plan = self.state.auto_refresh_interval.and_then(|cycle| {
            self.auto_refresh_scheduler
                .next_wake(&self.state.accounts, cycle, now)
        });
        let scheduler = &mut self.auto_refresh_scheduler;
        if scheduler.scheduled == plan {
            return;
        }
        scheduler.scheduled = plan;
        scheduler.epoch = scheduler.epoch.wrapping_add(1);
        scheduler.task = None;
        let Some(plan) = plan else {
            return;
        };
        let epoch = scheduler.epoch;
        let delay = plan.delay_ms(now, auto_refresh_random());
        scheduler.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay.max(1) as u64))
                .await;
            // The owning window may have closed while the timer was asleep.
            this.update(cx, |page, cx| {
                if page.auto_refresh_scheduler.epoch != epoch {
                    return;
                }
                page.auto_refresh_scheduler.scheduled = None;
                page.auto_refresh_scheduler.task = None;
                page.auto_refresh_tick(cx);
                page.ensure_auto_refresh_scheduler(cx);
            })
            .ok();
        }));
    }

    pub fn restart_auto_refresh_scheduler(&mut self, cx: &mut Context<Self>) {
        self.auto_refresh_scheduler.task = None;
        self.auto_refresh_scheduler.scheduled = None;
        self.ensure_auto_refresh_scheduler(cx);
    }

    pub(super) fn auto_refresh_now_ms(&self, cx: &Context<Self>) -> i64 {
        match self.auto_refresh_scheduler.started_at {
            Some(started_at) => {
                let elapsed = cx
                    .background_executor()
                    .now()
                    .saturating_duration_since(started_at);
                self.auto_refresh_scheduler
                    .base_wall_ms
                    .saturating_add(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
            }
            None => chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 走一拍：按 LRU 选一个账号 → bridge.refresh → 记 AutoRefreshSlot
    /// （成功清退避，失败按 classify_refresh_error 退避）。一次只挑一个。
    pub fn auto_refresh_tick(&mut self, cx: &mut Context<Self>) {
        if self.state.auto_refresh_interval.is_none()
            || !self.auto_refresh_scheduler.sweeping.is_empty()
        {
            return;
        }
        if self.state.busy_id.is_some()
            || self.state.batch_busy.is_some()
            || self.state.deleting_id.is_some()
        {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let now_ms = self.auto_refresh_now_ms(cx);
        let in_flight: HashSet<String> = self.state.refreshing_ids.iter().cloned().collect();
        let Some(id) = pick_next_lru_account(
            super::equality::order_accounts_serving_first(&self.state.accounts, &self.state.live),
            &self.auto_refresh_scheduler.slots,
            now_ms,
            &in_flight,
        ) else {
            return;
        };
        self.state.refreshing_ids.push(id.clone());
        self.sync_quota(cx);
        let request = id.clone();
        super::bridge::dispatch(
            self,
            bridge.as_ref(),
            cx,
            move |worker| worker.refresh(&request),
            move |page, result, cx| page.complete_refresh(&id, result, cx),
        );
    }
}

/// 0..1 的抖动种子：用时钟亚秒纳秒当随机源（不新增依赖）。
fn auto_refresh_random() -> f64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    (nanos % 1000) as f64 / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str) -> AccountView {
        AccountView {
            id: id.to_string(),
            agent: "codex".to_string(),
            ..Default::default()
        }
    }

    #[gpui_kit::test]
    fn startup_preserves_a_new_import_and_updates_an_open_tray(cx: &mut gpui_kit::TestAppContext) {
        use crate::pages::accounts::{real_data::Snapshot, types::AgentLive};
        use gpui_kit::AppContext;
        cx.update(gpui_kit::init);
        let page = cx.new(|_| AccountsPage::default());
        page.update(cx, |page, cx| {
            page.open_quota_popover(cx);
            page.refresh_after_load(cx);
            page.refresh_after_load(cx);
            assert!(page.auto_refresh_scheduler.pending_stale);
            let mut current = account("new");
            current.is_active = true;
            page.apply_returned_account(&current, None);
            let mut old = account("old");
            old.is_active = true;
            let live = vec![
                AgentLive {
                    agent: "codex".into(),
                    account_id: Some("old".into()),
                    ..Default::default()
                },
                AgentLive {
                    agent: "cursor".into(),
                    identity: Some("other@example.org".into()),
                    ..Default::default()
                },
            ];
            page.finish_initial(
                Ok(Snapshot {
                    accounts: vec![old],
                    live,
                }),
                cx,
            );
            assert!(!page.state.loading);
            assert!(!page.auto_refresh_scheduler.pending_stale);
            assert_eq!(page.state.accounts.len(), 2);
            assert!(!page.state.accounts[0].is_active);
            assert_eq!(page.state.live[0].account_id.as_deref(), Some("new"));
            assert_eq!(
                page.state.live[1].identity.as_deref(),
                Some("other@example.org")
            );
            let tray = page.quota_popover.as_ref().unwrap().read(cx);
            assert!(!tray.state.loading);
            assert_eq!(tray.state.live, page.state.live);
            assert_eq!(tray.state.accounts, page.state.accounts);
        });
    }

    #[gpui_kit::test]
    fn late_probe_cannot_undo_a_switch_even_if_the_same_account_was_selected(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::AppContext;
        cx.update(gpui_kit::init);
        let page = cx.new(|_| AccountsPage::default());
        page.update(cx, |page, cx| {
            let mut current = account("current");
            current.is_active = true;
            page.apply_returned_account(&current, Some("switch"));
            let first = page.auto_refresh_scheduler.advance_live_epoch();
            page.apply_returned_account(&current, Some("switch"));
            page.finish_reconcile(first, Ok(vec![]), cx);
            assert_eq!(page.state.live[0].account_id.as_deref(), Some("current"));
            let second = page.auto_refresh_scheduler.advance_live_epoch();
            let last = page.auto_refresh_scheduler.advance_live_epoch();
            page.finish_reconcile(second, Ok(vec![]), cx);
            page.finish_reconcile(last, Err("offline".into()), cx);
            assert_eq!(page.state.live.len(), 1);
            assert!(page.state.error.is_none());
            let next = page.auto_refresh_scheduler.advance_live_epoch();
            page.finish_reconcile(next, Ok(vec![]), cx);
            assert!(page.state.live.is_empty());
        });
    }

    #[test]
    fn record_failure_forbids_auth_and_backs_off_transient() {
        let mut scheduler = AutoRefreshScheduler::default();
        scheduler.record_failure("a", "login required: nope", 1_000);
        assert!(scheduler.slots["a"].is_forbidden);
        scheduler.record_failure("b", "HTTP 429 too many requests", 1_000);
        assert_eq!(scheduler.slots["b"].cooldown_until, Some(61_000));
        scheduler.record_success("b", 2_000);
        assert_eq!(scheduler.slots["b"].consecutive_errors, 0);
        assert_eq!(scheduler.slots["b"].cooldown_until, None);
        assert_eq!(scheduler.slots["b"].last_refreshed_at, Some(2_000));
    }

    #[test]
    fn next_delay_steps_eligible_and_waits_out_the_earliest_cooldown() {
        let mut scheduler = AutoRefreshScheduler::default();
        let accounts = vec![account("a"), account("b")];
        let delay = |scheduler: &AutoRefreshScheduler, now| {
            scheduler
                .next_wake(&accounts, 30_000, now)
                .map(|wake| wake.delay_ms(now, 0.5))
        };
        assert_eq!(delay(&scheduler, 0), Some(15_000));
        for id in ["a", "b"] {
            scheduler.slots.insert(
                id.to_string(),
                AutoRefreshSlot {
                    cooldown_until: Some(5_000),
                    ..Default::default()
                },
            );
        }
        assert_eq!(delay(&scheduler, 0), Some(5_000));
        assert_eq!(delay(&scheduler, 5_000), Some(15_000));
    }
}
