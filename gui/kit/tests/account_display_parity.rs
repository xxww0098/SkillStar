//! 从实际挂载的账号卡和托盘读取可访问名称，校验隐私和读数布局。
#![allow(clippy::unwrap_used, reason = "integration test assertions")]
mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::{
    filter::AccountViewMode, quota_popover_view::QuotaPopoverView, state::AccountsState, types::*,
    view::AccountsPage,
};

fn sample(id: &str) -> AccountView {
    AccountView {
        id: id.into(),
        agent: "codex".into(),
        display_name: "demo.user@example.org".into(),
        plan: Some("Pro".into()),
        usage: Some(UsageSnapshot {
            credits: Some(Credits {
                label: " cReDiTs ".into(),
                remaining: Some(56.),
                unit: UsageUnit::Count,
                ..Default::default()
            }),
            windows: vec![UsageWindow {
                key: "week".into(),
                label: "7d".into(),
                remaining_percent: 42.,
                ..Default::default()
            }],
            reset_credits: Some(3),
            ..Default::default()
        }),
        ..Default::default()
    }
}
fn state(accounts: Vec<AccountView>) -> AccountsState {
    AccountsState {
        loading: false,
        view_mode: AccountViewMode::Grid,
        privacy_mode: true,
        selected: Some("codex".into()),
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts,
        ..Default::default()
    }
}
fn wallet() -> MoneyReading {
    MoneyReading {
        key: "wallets".into(),
        amounts: vec![MoneyAmount {
            amount: 3.60,
            currency: "CNY".into(),
        }],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn filters_scope_plans_and_counts_to_the_current_agent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut a = sample("a");
    a.display_name.clear();
    a.requires_reauth = true;
    a.usage.as_mut().unwrap().error = Some("  ".into());
    let mut b = sample("b");
    b.usage.as_mut().unwrap().error = Some("offline".into());
    let mut other = sample("other");
    other.agent = "claude".into();
    other.plan = Some("Free".into());
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![a, b, other]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("acct-name-a").label(), Some("暂无邮箱"));
        assert_eq!(
            window.find("acct-name-b").label(),
            Some("demo***@example.org")
        );
        window.click("acct-filter-trigger", cx);
        window.render_frame(cx);
        assert!(window.try_find("acct-filter-opt-free").is_none());
        assert!(window.try_find("acct-filter-opt-team").is_none());
        assert_eq!(window.find("acct-filter-count-pro").label(), Some("2"));
        assert_eq!(window.find("acct-filter-count-error").label(), Some("1"));
        assert_eq!(window.find("acct-filter-count-reauth").label(), Some("1"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn grid_credits_share_the_footer_only_without_money(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![sample("a")]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let credits = window.find("acct-credits");
        assert_eq!(window.find("acct-credits-label").label(), Some("可用积分:"));
        let reset = window.find("acct-reset-cards").bounds();
        assert!((credits.bounds().center().y - reset.center().y).abs() <= px(1.));
        assert!(credits.bounds().right() <= reset.left());
        view.update(cx, |page, cx| {
            let u = page.state.accounts[0].usage.as_mut().unwrap();
            u.credits.as_mut().unwrap().label = "Rewards".into();
            u.money_readings = Some(vec![wallet()]);
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(window.find("acct-credits-label").label(), Some("Rewards:"));
        let money = window.find("acct-reading-0-value");
        assert_eq!(money.label(), Some("¥3.60"));
        assert!(money.bounds().top() >= window.find("acct-credits").bounds().bottom());
        assert!(money.bounds().bottom() <= window.find("acct-reset-cards").bounds().top());
    })
    .unwrap();
}

#[gpui_kit::test]
fn grid_credits_value_follows_the_label_in_every_form(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![sample("a")]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        let follows = |window: &mut gpui_kit::Window| {
            let label = window.find("acct-credits-label").bounds();
            let value = window.find("acct-credits").bounds();
            assert!((value.left() - label.right() - px(5.)).abs() <= px(1.), "{label:?} {value:?}");
            assert!((value.center().y - label.center().y).abs() <= px(1.));
            value
        };
        // 与重置卡胶囊同排：数值紧跟冒号，胶囊照旧贴右。
        window.render_frame(cx);
        let value = follows(window);
        let reset = window.find("acct-reset-cards").bounds();
        assert!((reset.center().y - value.center().y).abs() <= px(1.));
        assert!(value.right() < reset.left());
        let well = window.find("acct-usage-a").bounds();
        assert!(well.right() - reset.right() <= px(12.), "{well:?} {reset:?}");
        // 有窗口、没有重置卡：带分隔线的小字行。
        view.update(cx, |page, cx| {
            page.state.accounts[0].usage.as_mut().unwrap().reset_credits = None;
            cx.notify();
        });
        window.render_frame(cx);
        follows(window);
        assert!(window.try_find("acct-reset-cards").is_none());
        // 没有窗口：大字行。
        view.update(cx, |page, cx| {
            page.state.accounts[0].usage.as_mut().unwrap().windows.clear();
            cx.notify();
        });
        window.render_frame(cx);
        follows(window);
    })
    .unwrap();
}

#[gpui_kit::test]
fn tray_separates_alternates_and_preserves_reading_priority(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut a = sample("a");
    a.is_active = true;
    a.usage.as_mut().unwrap().money_readings = Some(vec![wallet()]);
    let mut b = sample("b");
    let windows = &mut b.usage.as_mut().unwrap().windows;
    for key in ["hour", "day"] {
        windows.push(UsageWindow {
            key: key.into(),
            remaining_percent: 65.,
            ..Default::default()
        });
    }
    let mut c = sample("c");
    c.usage = None;
    let mut d = sample("d");
    d.usage.as_mut().unwrap().windows[0].disabled = true;
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state: state(vec![a, b, c, d]),
            expanded: ["codex".to_owned()].into(),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let order = [
            "quota-window-week",
            "quota-credits",
            "quota-reading-0",
            "quota-reset-cards",
        ];
        for pair in order.windows(2) {
            assert!(window.find(pair[0]).bounds().bottom() <= window.find(pair[1]).bounds().top());
        }
        assert!(
            window.find("quota-group-codex").bounds().bottom()
                < window.find("quota-alternates-codex").bounds().top()
        );
        assert_eq!(
            window.find("quota-alt-title-b").label(),
            Some("demo***@example.org")
        );
        assert_eq!(window.find("quota-alt-pill-b-week").label(), Some("42%"));
        assert_eq!(window.find("quota-alt-pill-b-hour").label(), Some("65%"));
        assert!(window.try_find("quota-alt-pill-b-day").is_none());
        assert_eq!(window.find("quota-alt-reading-c").label(), None);
        assert!(window.try_find("quota-alt-pill-d-week").is_none());
        assert_eq!(window.find("quota-alt-reading-d").label(), Some("56"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn virtualized_rows_scroll_reveal_and_filter_across_layouts(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let mut rows: Vec<_> = (0..300)
        .map(|n| sample(&format!("sample-{n:03}")))
        .collect();
    rows[1].usage.as_mut().unwrap().windows.push(UsageWindow {
        key: "five_hour".into(),
        ..Default::default()
    });
    let (handle, view) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(rows),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        for mode in [
            AccountViewMode::Grid,
            AccountViewMode::Compact,
            AccountViewMode::List,
        ] {
            view.update(cx, |page, cx| {
                page.state.view_mode = mode;
                page.state.search_query.clear();
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.find("acct-card-sample-000").visible());
            assert!(w.try_find("acct-card-sample-299").is_none());
            w.scroll(
                "acct-scroll",
                ScrollDelta::Pixels(point(px(0.), px(-1800.))),
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("acct-card-sample-000").is_none(), "{mode:?}");
            view.update(cx, |page, cx| {
                page.state.reveal_account_id = Some("sample-298".into());
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(
                w.find("acct-scroll")
                    .bounds()
                    .contains(&w.find("acct-card-sample-298").bounds().center()),
                "{mode:?}"
            );
            view.update(cx, |page, cx| {
                page.state.search_query = "sample-009".into();
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.find("acct-card-sample-009").visible());
            assert!(w.try_find("acct-card-sample-298").is_none());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn stale_windows_remain_visible_and_errors_follow_privacy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut row = sample("a");
    let usage = row.usage.as_mut().unwrap();
    usage.error = Some("demo.user@example.org: offline".into());
    usage.windows.push(UsageWindow {
        key: "five_hour".into(),
        ..Default::default()
    });
    usage.subscription_expires_at = Some(100);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![row]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("acct-warning-a").visible());
        assert!(w.try_find("acct-quota-error-a").is_none());
        assert!(
            w.find("acct-window-five_hour").bounds().bottom()
                <= w.find("acct-window-week").bounds().top()
        );
        assert!(
            w.find("acct-subscription-a").bounds().top()
                >= w.find("acct-usage-a").bounds().bottom()
        );
        view.update(cx, |page, cx| {
            let u = page.state.accounts[0].usage.as_mut().unwrap();
            u.windows.clear();
            u.reset_credits = None;
            u.credits = None;
            cx.notify();
        });
        w.render_frame(cx);
        let msg = w.find("acct-quota-error-a");
        assert_eq!(
            msg.label(),
            Some(ss_gui_kit::i18n::t(
                ss_gui_kit::i18n::Locale::ZhCn,
                "accountsPage.quotaFailed"
            ))
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn compact_disabled_only_falls_back_to_extras_then_empty(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut row = sample("a");
    let u = row.usage.as_mut().unwrap();
    u.windows[0].disabled = true;
    u.money_readings = Some(vec![wallet()]);
    let mut data = state(vec![row]);
    data.view_mode = AccountViewMode::Compact;
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: data,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("acct-compact-week").is_none());
        assert!(w.try_find("acct-pct-week").is_none());
        assert!(w.find("acct-credits").visible());
        assert!(w.find("acct-readings").visible());
        assert!(w.find("acct-reset-cards").visible());
        view.update(cx, |page, cx| {
            let u = page.state.accounts[0].usage.as_mut().unwrap();
            u.credits = None;
            u.money_readings = None;
            u.reset_credits = None;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.find("acct-quota-empty").visible());
        view.update(cx, |page, cx| {
            page.state.accounts[0].usage.as_mut().unwrap().windows[0].disabled = false;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.find("acct-compact-week").visible());
        assert!(w.try_find("acct-quota-empty").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn table_wraps_reset_chips_and_uses_larger_actions_than_cards(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut row = sample("demo");
    let usage = row.usage.as_mut().unwrap();
    usage.credits = None;
    usage.reset_credits = Some(0);
    usage.windows = (0..4)
        .map(|i| UsageWindow {
            key: format!("w{i}"),
            label: format!("Model {i}"),
            remaining_percent: 60.,
            ..Default::default()
        })
        .collect();
    let mut data = state(vec![row]);
    data.view_mode = AccountViewMode::List;
    let (handle, view) = common::open_window(cx, Some(size(px(1080.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: data,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.find("acct-plan-demo").label(), Some("PRO 20X"));
        let reset = w.find("acct-reset-cards").bounds();
        assert!(reset.size.width > px(60.));
        assert!(reset.top() >= w.find("acct-window-w3").bounds().bottom());
        for (mode, side) in [
            (AccountViewMode::List, 28.),
            (AccountViewMode::Compact, 22.),
            (AccountViewMode::Grid, 22.),
        ] {
            view.update(cx, |page, cx| {
                page.state.view_mode = mode;
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            for button in ["acct-switch-demo", "acct-refresh-demo", "acct-delete-demo"] {
                assert_eq!(w.find(button).bounds().size, size(px(side), px(side)));
            }
            let reset = w.find("acct-reset-cards").bounds();
            if mode == AccountViewMode::Grid {
                assert_eq!(reset.size.height, px(16.));
            } else {
                assert!(reset.size.width > px(60.));
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn reset_chip_takes_its_own_line_under_the_windows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    // 只有一个窗口时旁边明明放得下，重置卡也不跟窗口读数同行。
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![sample("solo")]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        for mode in [AccountViewMode::Compact, AccountViewMode::List] {
            view.update(cx, |page, cx| {
                page.state.view_mode = mode;
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            let reset = w.find("acct-reset-cards").bounds();
            let window = if mode == AccountViewMode::Compact {
                w.find("acct-compact-week").bounds()
            } else {
                w.find("acct-window-week").bounds()
            };
            assert!(reset.top() >= window.bottom(), "{mode:?} {reset:?} {window:?}");
            assert!(
                (reset.left() - window.left()).abs() <= px(1.),
                "{mode:?} {reset:?} {window:?}"
            );
            assert!(reset.right() < w.find("acct-quota-solo").bounds().right());
        }
        // 没有窗口时照旧接在点数那一行里。
        view.update(cx, |page, cx| {
            page.state.view_mode = AccountViewMode::Compact;
            page.state.accounts[0].usage.as_mut().unwrap().windows.clear();
            cx.notify();
        });
        w.render_frame(cx);
        w.render_frame(cx);
        let reset = w.find("acct-reset-cards").bounds();
        let credits = w.find("acct-credits").bounds();
        assert!((reset.center().y - credits.center().y).abs() <= px(1.));
        assert!(reset.left() >= credits.right());
    })
    .unwrap();
}

#[gpui_kit::test]
fn crowded_meter_truncates_counts_before_the_name_and_keeps_time_and_percent(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let now = chrono::Utc::now().timestamp();
    let mut account = sample("crowded");
    let grant = UsageWindow {
        key: "grant".into(),
        label: "GLM-5.4".into(),
        remaining_percent: 94.25,
        unit: UsageUnit::Count,
        used: Some(5_744_668.),
        total: Some(100_000_000.),
        starts_at: Some(now - 86400),
        resets_at: Some(now + 172800),
        expiring: true,
        ..Default::default()
    };
    account.usage = Some(UsageSnapshot {
        windows: vec![
            grant.clone(),
            UsageWindow {
                key: "bare".into(),
                label: grant.label.clone(),
                ..Default::default()
            },
            UsageWindow {
                key: "roomy".into(),
                label: "5h".into(),
                starts_at: None,
                resets_at: None,
                expiring: false,
                ..grant
            },
            UsageWindow {
                key: "long".into(),
                label: "Antigravity · Agent Home Segment Weekly Limit".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    let mut data = state(vec![account]);
    data.view_mode = AccountViewMode::List;
    for width in [1204., 1080.] {
        let data = data.clone();
        let (handle, _) = common::open_window(cx, Some(size(px(width), px(800.))), |_, cx| {
            cx.new(|_| AccountsPage {
                state: data,
                ..Default::default()
            })
        });
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            let b = |id: &'static str| w.find(id).bounds();
            let chip = b("acct-chip-grant");
            let plate = b("acct-plate-grant");
            let pct = b("acct-pct-grant");
            let track = b("acct-meter-grant");
            let pace = b("acct-pace-grant");
            assert_eq!(
                b("acct-win-label-grant").size.width,
                b("acct-win-label-bare").size.width
            );
            if width == 1204. {
                assert!((px(44.)..b("acct-chip-roomy").size.width).contains(&chip.size.width));
            } else {
                assert!(chip.size.width > px(0.));
            }
            assert!(
                chip.right() <= plate.left() && plate.right() <= pct.left(),
                "{chip:?} {plate:?} {pct:?} {track:?}"
            );
            assert!(pct.right() <= track.right());
            assert!(b("acct-win-label-long").right() <= b("acct-pct-long").left());
            assert_eq!(track.size.height, px(6.));
            assert_eq!(pace.top(), track.top() - px(2.));
            assert_eq!(pace.bottom(), track.bottom() + px(2.));
            assert!(w.find("acct-plate-clock-grant").visible());
            assert!(w.try_find("acct-plate-reset-grant").is_none());
            assert!(w.try_find("acct-plate-bare").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn account_menus_toggle_on_second_press_and_switch_on_first_press(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![sample("a")]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        for key in ["filter", "sort", "auto-refresh"] {
            let trigger = format!("acct-{key}-trigger");
            let panel = format!("acct-{key}-panel");
            w.click(trigger.clone(), cx);
            w.render_frame(cx);
            assert!(w.find(panel.clone()).visible());
            w.click(trigger.clone(), cx);
            w.render_frame(cx);
            assert!(w.try_find(panel.clone()).is_none(), "{key} reopened");
        }
        w.click("acct-filter-trigger", cx);
        w.render_frame(cx);
        w.click("acct-sort-trigger", cx);
        w.render_frame(cx);
        assert!(w.try_find("acct-filter-panel").is_none());
        assert!(w.find("acct-sort-panel").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn quota_action_is_independent_of_the_error_and_hidden_when_readings_exist(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let mut row = sample("a");
    row.usage = Some(UsageSnapshot {
        action: Some(UsageAction {
            label: "Verify account".into(),
            url: "https://example.invalid/verify".into(),
        }),
        ..Default::default()
    });
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: state(vec![row]),
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let action = w.find("acct-quota-action-a");
        assert_eq!(action.label(), Some("Verify account"));
        assert!(action.bounds().top() > w.find("acct-quota-empty").bounds().bottom());
        assert!(action.bounds().bottom() < w.find("acct-actions-a").bounds().top());
        w.click("acct-quota-action-a", cx);
        view.update(cx, |page, cx| {
            let usage = page.state.accounts[0].usage.as_mut().unwrap();
            usage.windows.push(UsageWindow {
                key: "current".into(),
                ..Default::default()
            });
            usage.error = Some("stale".into());
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.find("acct-window-current").visible());
        assert!(w.try_find("acct-quota-action-a").is_none());
        assert!(w.try_find("acct-quota-error-a").is_none());
        assert!(w.find("acct-warning-a").visible());
        view.update(cx, |page, cx| {
            let usage = page.state.accounts[0].usage.as_mut().unwrap();
            usage.windows.clear();
            usage.action.as_mut().unwrap().url = "file:///example".into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("acct-quota-action-a").is_none());
    })
    .unwrap();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.invalid/verify")
    );
}

#[gpui_kit::test]
fn hidden_windows_and_privacy_changes_recompute_the_visible_error(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut row = sample("a");
    let reason = "demo@example.invalid  \n   Please retry ".repeat(12);
    row.usage = Some(UsageSnapshot {
        error: Some(reason.clone()),
        ..Default::default()
    });
    let mut initial = state(vec![row]);
    initial.privacy_mode = false;
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: initial,
            ..Default::default()
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let text = reason.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(w.find("acct-quota-error-a").label(), Some(text.as_str()));
        let height = w.find("acct-card-a").bounds().size.height;
        page.update(cx, |p, cx| {
            p.state.privacy_mode = true;
            cx.notify();
        });
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.find("acct-card-a").bounds().size.height < height);
        for mode in [
            AccountViewMode::Grid,
            AccountViewMode::List,
            AccountViewMode::Compact,
        ] {
            page.update(cx, |p, cx| {
                p.state.view_mode = mode;
                if mode == AccountViewMode::Compact {
                    p.state.accounts[0]
                        .usage
                        .as_mut()
                        .unwrap()
                        .windows
                        .push(UsageWindow {
                            disabled: true,
                            key: "hidden".into(),
                            ..Default::default()
                        });
                }
                cx.notify();
            });
            w.render_frame(cx);
            let error = w.find("acct-quota-error-a");
            assert_eq!(error.label(), Some("额度读取失败"));
            if mode != AccountViewMode::Grid {
                assert!(error.bounds().size.height <= px(15.));
            }
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn expired_check_in_and_reauth_keep_separate_actions_in_each_view(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::add_flow::AddStep;
    cx.update(gpui_kit::init);
    for mode in [
        AccountViewMode::Grid,
        AccountViewMode::List,
        AccountViewMode::Compact,
    ] {
        let mut row = sample("a");
        row.requires_reauth = true;
        row.credential_kind = Some(CredentialKind::ApiKey);
        row.supports_check_in = Some(true);
        row.check_in = Some(CheckInState {
            outcome: CheckInOutcome::Done,
            ask_again_at: 1,
            ..Default::default()
        });
        let mut initial = state(vec![row]);
        initial.view_mode = mode;
        let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
            cx.new(|_| AccountsPage {
                state: initial,
                ..Default::default()
            })
        });
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            let badge = w.find("acct-credential-a").bounds();
            assert_eq!(
                badge.size.height,
                px(if mode == AccountViewMode::Grid {
                    18.
                } else {
                    17.
                })
            );
            let retry = w.find("acct-checkin-press-a").bounds();
            let reauth = w.find("acct-reauth-a").bounds();
            assert!(!retry.intersects(&reauth));
            assert!(w.find("acct-checkin-auto-a").visible());
            w.click("acct-reauth-a", cx);
            assert_eq!(page.read(cx).add.step, AddStep::Token);
            assert!(page.read(cx).state.selected_ids.is_empty());
            assert!(page.read(cx).state.busy_id.is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn minimum_width_preserves_active_key_identity_and_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut row = sample("a");
    row.is_active = true;
    row.credential_kind = Some(CredentialKind::ApiKey);
    row.plan = Some("Ultra".into());
    let mut data = state(vec![row]);
    data.view_mode = AccountViewMode::List;
    data.privacy_mode = false;
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: data,
            locale: ss_gui_kit::i18n::Locale::En,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        for (masked, label) in [
            (false, "demo.user@example.org"),
            (true, "demo***@example.org"),
        ] {
            view.update(cx, |page, cx| {
                page.state.privacy_mode = masked;
                cx.notify();
            });
            w.render_frame(cx);
            w.render_frame(cx);
            let title = w.find("acct-name-a");
            assert_eq!(title.label(), Some(label));
            assert!(title.bounds().size.width >= px(35.), "{:?}", title.bounds());
            let mut edge = title.bounds().right();
            for id in [
                "acct-current-a",
                "acct-credential-a",
                "acct-plan-a",
                "acct-quota-a",
                "acct-actions-a",
            ] {
                let bounds = w.find(id).bounds();
                assert!(bounds.left() >= edge, "{id} {bounds:?} {edge:?}");
                edge = bounds.right();
            }
            assert!(edge <= px(960.));
        }
    })
    .unwrap();
}
