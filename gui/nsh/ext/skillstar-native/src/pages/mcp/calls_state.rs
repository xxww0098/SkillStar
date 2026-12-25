//! MCP 调用监控页的状态机。
//!
//! 异步 bridge 由调用方喂进来：begin_* 拿 epoch，finish_* 带结果回填。
//! 晚到的旧窗口结果被 epoch 丢弃。

use crate::i18n::Locale;
use crate::pages::mcp::mcp_strings::ms;
use crate::pages::mcp::types::{McpActivity, McpPeriod, McpRouterConfigResult, McpRouterStatus};

/// 路由 supervisor 绑定后等它起来的时间。
pub(crate) const ROUTER_SETTLE_MS: u64 = 4_000;

#[derive(Clone, Debug, Default)]
pub(crate) struct CallsState {
    pub(crate) period: McpPeriod,
    pub(crate) activity: Option<McpActivity>,
    pub(crate) activity_loading: bool,
    pub(crate) clearing: bool,
    pub(crate) router_status: Option<McpRouterStatus>,
    pub(crate) router_loading: bool,
    pub(crate) router_epoch: u64,
    pub(crate) router_busy: bool,
    pub(crate) activity_epoch: u64,
    pub(crate) router_settle_pending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EnsureJobs {
    pub(crate) refresh_router: bool,
    pub(crate) refresh_calls: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RefreshCallsOutcome {
    Applied,
    Stale,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RouterConfigOutcome {
    Saved { warning: Option<String> },
    Failed(String),
}

impl CallsState {
    /// `refreshCalls` 的前半：升 epoch、置 loading。
    pub(crate) fn begin_refresh_calls(&mut self) -> u64 {
        self.activity_epoch = self.activity_epoch.wrapping_add(1);
        self.activity_loading = true;
        self.activity_epoch
    }

    /// `refreshCalls` 的后半：epoch 不等就丢；否则回填/报错并收 loading。
    pub(crate) fn finish_refresh_calls(
        &mut self,
        epoch: u64,
        result: Result<McpActivity, String>,
    ) -> RefreshCallsOutcome {
        if epoch != self.activity_epoch {
            return RefreshCallsOutcome::Stale;
        }
        self.activity_loading = false;
        match result {
            Ok(activity) => {
                self.activity = Some(activity);
                RefreshCallsOutcome::Applied
            }
            Err(err) => RefreshCallsOutcome::Failed(err),
        }
    }

    /// `ensureCallsLoaded`：哪个还缺且不在 loading 就去拉。
    pub(crate) fn ensure_jobs(&self) -> EnsureJobs {
        EnsureJobs {
            refresh_router: self.router_status.is_none()
                && !self.router_loading
                && !self.router_busy,
            refresh_calls: self.activity.is_none() && !self.activity_loading,
        }
    }

    /// `setCallsPeriod`：同窗不动作；不同窗改 period 并立即刷新。
    #[allow(dead_code, reason = "Kit 同款：页签行直接改 period 后刷新（Kit 的 view/calls.rs 同样不走它），只有 calls_state.rs 自己的单元测试在钉行为；随纯逻辑文件原样搬来")]
    pub(crate) fn set_calls_period(&mut self, period: McpPeriod) -> Option<u64> {
        if self.period == period {
            return None;
        }
        self.period = period;
        Some(self.begin_refresh_calls())
    }

    pub(crate) fn begin_router_status(&mut self) -> u64 {
        self.router_epoch = self.router_epoch.wrapping_add(1);
        self.router_loading = true;
        self.router_epoch
    }

    /// `refreshRouterStatus` 的收尾；Some 是待 toast 的错。
    pub(crate) fn finish_router_status(
        &mut self,
        epoch: u64,
        result: Result<McpRouterStatus, String>,
    ) -> Option<String> {
        if epoch != self.router_epoch {
            return None;
        }
        self.router_loading = false;
        match result {
            Ok(status) => {
                self.router_status = Some(status);
                None
            }
            Err(err) => Some(err),
        }
    }

    pub(crate) fn begin_router_config(&mut self) {
        // 保存前发起的状态读取不能覆盖新开关和端口。
        self.router_epoch = self.router_epoch.wrapping_add(1);
        self.router_loading = false;
        self.router_settle_pending = false;
        self.router_busy = true;
    }

    /// `saveRouterConfig` 的收尾：回填 status、决定 toast、记 settle。
    pub(crate) fn finish_router_config(
        &mut self,
        locale: Locale,
        enabled: bool,
        result: Result<McpRouterConfigResult, String>,
    ) -> RouterConfigOutcome {
        self.router_busy = false;
        match result {
            Ok(res) => {
                self.router_status = Some(res.status);
                self.router_settle_pending = enabled;
                let warning = res
                    .warning
                    .filter(|s| !s.is_empty())
                    .map(|detail| format!("{} · {detail}", ms(locale, "callsRouterSyncWarning")));
                RouterConfigOutcome::Saved { warning }
            }
            Err(err) => RouterConfigOutcome::Failed(err),
        }
    }

    /// 到点该做的那次 router 状态刷新（`scheduleRouterSettle`）。
    pub(crate) fn take_router_settle(&mut self) -> Option<u64> {
        if self.router_settle_pending {
            self.router_settle_pending = false;
            Some(ROUTER_SETTLE_MS)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn activity() -> McpActivity {
        McpActivity::default()
    }

    #[test]
    fn epoch_guard_drops_a_stale_answer() {
        let mut state = CallsState::default();
        let epoch1 = state.begin_refresh_calls();
        let epoch2 = state.begin_refresh_calls();
        assert_eq!(
            state.finish_refresh_calls(epoch1, Ok(activity())),
            RefreshCallsOutcome::Stale
        );
        assert!(state.activity.is_none());
        assert!(state.activity_loading);
        assert_eq!(
            state.finish_refresh_calls(epoch2, Ok(activity())),
            RefreshCallsOutcome::Applied
        );
        assert!(state.activity.is_some());
        assert!(!state.activity_loading);
    }

    #[test]
    fn ensure_jobs_and_period_switching() {
        let mut state = CallsState::default();
        assert_eq!(
            state.ensure_jobs(),
            EnsureJobs {
                refresh_router: true,
                refresh_calls: true
            }
        );
        assert_eq!(state.set_calls_period(McpPeriod::Day24h), None);
        let epoch = state.set_calls_period(McpPeriod::Week7d).unwrap();
        assert_eq!(state.period, McpPeriod::Week7d);
        assert!(state.activity_loading);
        assert_eq!(state.activity_epoch, epoch);
        assert!(!state.ensure_jobs().refresh_calls);
    }

    #[test]
    fn stale_probes_cannot_overwrite_a_saved_port_or_release_a_newer_read() {
        let mut state = CallsState::default();
        let old = state.begin_router_status();
        state.begin_router_config();
        assert!(!state.ensure_jobs().refresh_router);
        state.finish_router_config(
            Locale::En,
            true,
            Ok(McpRouterConfigResult {
                status: McpRouterStatus {
                    port: 31234,
                    enabled: true,
                    ..Default::default()
                },
                warning: None,
            }),
        );
        let current = state.begin_router_status();
        assert_eq!(
            state.finish_router_status(old, Ok(Default::default())),
            None
        );
        assert!(state.router_loading);
        assert_eq!(state.router_status.as_ref().unwrap().port, 31234);
        assert_eq!(state.finish_router_status(old, Err("old".into())), None);
        assert_eq!(
            state
                .finish_router_status(current, Err("current".into()))
                .as_deref(),
            Some("current")
        );
        assert!(!state.router_loading);
    }

    #[test]
    fn router_status_and_config_flow() {
        let mut state = CallsState::default();
        let read = state.begin_router_status();
        assert!(state.router_loading);
        assert_eq!(
            state.finish_router_status(read, Err("e".into())).as_deref(),
            Some("e")
        );
        assert!(!state.router_loading);
        state.finish_router_status(
            read,
            Ok(McpRouterStatus {
                enabled: true,
                ..Default::default()
            }),
        );
        assert!(state.router_status.is_some());

        state.begin_router_config();
        let out = state.finish_router_config(
            Locale::En,
            true,
            Ok(McpRouterConfigResult {
                status: McpRouterStatus::default(),
                warning: None,
            }),
        );
        assert_eq!(out, RouterConfigOutcome::Saved { warning: None });
        assert!(!state.router_busy);
        assert_eq!(state.take_router_settle(), Some(ROUTER_SETTLE_MS));
        assert_eq!(state.take_router_settle(), None);

        let out = state.finish_router_config(
            Locale::En,
            false,
            Ok(McpRouterConfigResult {
                status: McpRouterStatus::default(),
                warning: Some("w".into()),
            }),
        );
        assert!(matches!(
            out,
            RouterConfigOutcome::Saved { warning: Some(_) }
        ));
        assert!(!state.router_settle_pending);
    }
}
