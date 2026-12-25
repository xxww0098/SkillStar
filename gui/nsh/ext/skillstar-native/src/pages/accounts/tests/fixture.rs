//! 测试夹具：注入账号快照、切视图、配额快照的小构造器。id 与脸都照界面注册表
//! （`content.rs` / `quota_popover_rows.rs`）写，不另发明名字。

use nsh_testing::Headless;

use super::super::{
    fake_bridge::{base_state, claimed_check_in, cli_proxy_api_pool, sub2api_export},
    state::AccountsState,
    types::{
        AccountView, Credits, MoneyAmount, MoneyReading, ResetCardKind, UsageAction,
        UsageSnapshot, UsageUnit, UsageWindow,
    },
};

use super::StepsRef;

/// 一扇「满配」用量快照：两个可见窗口（一个 5 分钟后的重置）、一个禁用窗口、
/// credits、两条金额读数、两张重置卡、订阅到期。
pub(super) fn rich_usage() -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: 1_000,
        windows: vec![
            window("5h", "Five hours", 40.0, Some(12.0), Some(30.0), false),
            window("week", "Weekly", 75.0, Some(15.0), Some(60.0), false),
            window("bonus", "Bonus", 0.0, Some(0.0), Some(10.0), true),
        ],
        plan: Some("Pro".to_string()),
        credits: Some(Credits {
            label: "Credits".to_string(),
            remaining: Some(120.0),
            unlimited: false,
            unit: UsageUnit::Count,
        }),
        reset_credits: Some(2),
        reset_credit_kinds: Some(vec![
            ResetCardKind {
                key: "weekly".to_string(),
                count: 1,
                expires_at: Some(2_000_000),
                expires_at_per_card: None,
            },
            ResetCardKind {
                key: "monthly".to_string(),
                count: 1,
                expires_at: None,
                expires_at_per_card: Some(vec![1_900_000]),
            },
        ]),
        subscription_expires_at: Some(3_000_000),
        money_readings: Some(vec![
            MoneyReading {
                key: "today".to_string(),
                label: "Today".to_string(),
                amounts: vec![
                    MoneyAmount {
                        amount: 1.25,
                        currency: "USD".to_string(),
                    },
                    MoneyAmount {
                        amount: 8.0,
                        currency: "CNY".to_string(),
                    },
                ],
                count: Some(7),
            },
            MoneyReading {
                key: "month".to_string(),
                label: "Month".to_string(),
                amounts: vec![MoneyAmount {
                    amount: 42.0,
                    currency: "USD".to_string(),
                }],
                count: Some(120),
            },
        ]),
        action: Some(UsageAction {
            label: "Open dashboard".to_string(),
            url: "https://example.test/dashboard".to_string(),
        }),
        ..Default::default()
    }
}

/// 一扇带报错和上游动作链接的快照（quota-action 的脸）。
pub(super) fn error_usage_with_action() -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: 1_000,
        error: Some("quota endpoint refused".to_string()),
        action: Some(UsageAction {
            label: "Open dashboard".to_string(),
            url: "https://example.test/dashboard".to_string(),
        }),
        ..Default::default()
    }
}

fn window(
    key: &str,
    label: &str,
    remaining: f64,
    used: Option<f64>,
    total: Option<f64>,
    disabled: bool,
) -> UsageWindow {
    UsageWindow {
        key: key.to_string(),
        label: label.to_string(),
        remaining_percent: remaining,
        used,
        total,
        unit: UsageUnit::Percent,
        resets_at: Some(1_000_300),
        starts_at: Some(1_000_000),
        expiring: false,
        disabled,
    }
}

/// 账号 a：光杆（无用量快照）；账号 b：满配（[`rich_usage`]、订阅、签到已领、
/// 自动签到、可切换、带重置卡）。
pub(super) fn rich_state() -> AccountsState {
    let mut state = base_state();
    state.accounts[1] = rich_account("b");
    state
}

/// 满配账号（id 自定）。
pub(super) fn rich_account(id: &str) -> AccountView {
    AccountView {
        id: id.to_string(),
        agent: "codex".to_string(),
        display_name: format!("Account {id}"),
        email: Some("dev@example.com".to_string()),
        account_id: Some(format!("uid-{id}")),
        plan: Some("Pro".to_string()),
        created_at: 900,
        last_used_at: Some(950),
        is_active: true,
        supports_switch: Some(true),
        usage: Some(rich_usage()),
        supports_check_in: Some(true),
        supports_reset_card: Some(true),
        auto_check_in: Some(true),
        check_in: Some(claimed_check_in()),
        ..Default::default()
    }
}

/// 注入 [`rich_state`]：两账号（b 满配），加载完、不转圈。
pub(super) fn seed(steps: &StepsRef, app: &mut Headless) -> Result<(), String> {
    seed_state(steps, app, rich_state())
}

/// 注入任意快照（`loading` 关掉、卡空、错误与横幅都空）。
pub(super) fn seed_state(
    steps: &StepsRef,
    app: &mut Headless,
    mut state: AccountsState,
) -> Result<(), String> {
    state.loading = false;
    state.busy_id = None;
    state.refreshing_ids.clear();
    state.batch_busy = None;
    state.batch_refreshing = false;
    state.deleting_id = None;
    if state.selected.is_none() {
        state.selected = Some("codex".to_string());
    }
    let snapshot = state;
    steps.step(app, move |page, cx| {
        page.state = snapshot;
        // 快照里的窗口对进分钟时钟与错峰调度器（页面每轮更新轮收尾的同一道口）。
        page.sync_quota(cx);
    });
    Ok(())
}

/// 经工具栏的分段视图切换把视图切到 `grid` / `list` / `compact`（界面里点出来，不是直接
/// 改页面字段）。
pub(super) fn switch_view(app: &mut Headless, mode: &str) -> Result<(), String> {
    app.press(&format!("id:acct-view-{mode}"))?;
    app.wait_for(&format!("id:acct-{mode}-view"))?;
    Ok(())
}

/// 两个池子的扫描结果都备好（batch 页签用；装进页面之后配置也生效）。
pub(super) fn both_pools(bridge: &super::super::fake_bridge::FakeBridge) {
    bridge.set_scans(vec![
        (
            super::super::types::PoolSource::CliProxyApi,
            cli_proxy_api_pool(),
        ),
        (super::super::types::PoolSource::Sub2Api, sub2api_export()),
    ]);
}

/// 在检索框里打字（界面里点出来）。
pub(super) fn search(app: &mut Headless, query: &str) -> Result<(), String> {
    app.type_text("id:acct-search", query)
}
