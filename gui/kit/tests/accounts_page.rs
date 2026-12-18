//! accounts 页骨架的无头测试：acct-page / toolbar / list-view 卡片 / 空态与选择。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Role, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::filter::{AccountViewMode, SortDirection};
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{AccountView, UsageSnapshot, UsageWindow};
use ss_gui_kit::pages::accounts::view::AccountsPage;

#[gpui_kit::test]
fn accounts_page_loading_skeleton_and_toolbar(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-page").visible());
        assert!(window.find("acct-top-drag").visible());
        assert!(window.find("accounts-toolbar-drag").visible());
        assert!(window.find("acct-toolbar").visible());
        assert!(window.find("acct-toolbar-add").visible());
        assert!(window.find("acct-view-grid").visible());
        assert!(window.find("acct-skeleton").visible());
        assert!(window.find("acct-skel-0-title").visible());
        assert!(window.find("acct-skel-0-act").visible());
        assert!(window.find("acct-skel-2-q1").visible());
        assert_eq!(window.find("acct-skel-0").bounds().size.width, px(336.0));
        assert!(window.try_find("acct-skel-3").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn accounts_page_list_cards_and_state_toggles(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![
            AccountView {
                id: "a".into(),
                agent: "claude".into(),
                display_name: "Alice".into(),
                plan: Some("Pro".into()),
                ..Default::default()
            },
            AccountView {
                id: "b".into(),
                agent: "claude".into(),
                display_name: "Bob".into(),
                plan: Some("Team".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-grid-view").visible());
        assert!(window.find("acct-grid-row-0").visible());
        assert!(window.find("acct-backdrop-a").visible());
        assert!(window.find("acct-card-head-a").visible());
        assert!(window.find("acct-grip-a").visible());
        assert!(window.find("acct-agent-icon-a").visible());
        assert!(window.find("acct-card-a").visible());
        assert!(window.find("acct-name-a").visible());
        assert!(window.find("acct-plan-a").visible());
        assert!(window.find("acct-quota-a").visible());
        window.click("acct-select-a", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected_ids, vec!["a".to_string()]));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-selection-bar").visible());
        assert!(window.find("acct-selected-count").visible());
        window.click("acct-view-list", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.view_mode, AccountViewMode::List));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-list-view").visible());
        window.click("acct-view-compact", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.view_mode, AccountViewMode::Compact));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-compact-view").visible());
        assert!(window.find("acct-compact-row-0").visible());
        window.click("acct-toolbar-privacy", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.privacy_mode));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-sort-dir", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.sort_dir, SortDirection::Asc));
}

#[gpui_kit::test]
fn accounts_page_empty_and_no_match_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: AccountsState {
                loading: false,
                ..Default::default()
            },
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-empty").visible());
        assert!(window.find("acct-empty-hint").visible());
    })
    .unwrap();

    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            ..Default::default()
        }],
        search_query: "zzz".into(),
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-no-match").visible());
        assert!(window.find("acct-no-match-hint").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_usage_window_meter_ids(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{UsageSnapshot, UsageWindow};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            usage: Some(UsageSnapshot {
                windows: vec![
                    UsageWindow {
                        key: "five_hour".into(),
                        label: "5h".into(),
                        remaining_percent: 50.0,
                        resets_at: Some(36000),
                        ..Default::default()
                    },
                    UsageWindow {
                        key: "week".into(),
                        label: "Weekly".into(),
                        remaining_percent: 80.0,
                        resets_at: Some(36000),
                        disabled: true,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-win-label-five_hour").visible());
        assert!(window.find("acct-pct-five_hour").visible());
        assert!(window.find("acct-meter-five_hour").visible());
        assert!(window.find("acct-meter-five_hour-fill").visible());
        assert!(window.find("acct-pace-five_hour").visible());
        assert!(window.find("acct-plate-five_hour").visible());
        assert!(window.find("acct-countdown-five_hour").visible());
        // 上游停用的窗口照画整行：窗口名、牌、百分比、条与匀速线都在，行高与在计量的
        // 行一致；整行是禁用形态，不写「暂不适用」。
        let disabled_row = window.find("acct-window-week");
        assert!(disabled_row.visible());
        assert_eq!(disabled_row.disabled(), Some(true));
        assert_ne!(
            window.find("acct-window-five_hour").disabled(),
            Some(true),
            "a window in force is not marked disabled"
        );
        assert!(window.find("acct-win-label-week").visible());
        assert!(window.find("acct-pct-week").visible());
        assert!(window.find("acct-plate-week").visible());
        assert!(window.find("acct-countdown-week").visible());
        assert!(window.find("acct-meter-week").visible());
        assert!(window.find("acct-meter-week-fill").visible());
        assert!(window.find("acct-pace-week").visible());
        assert!(window.try_find("acct-suspended-week").is_none());
        assert!(window.try_find("acct-win-suspended-week").is_none());
        assert_eq!(
            disabled_row.bounds().size.height,
            window.find("acct-window-five_hour").bounds().size.height
        );
        let meter = window.find("acct-meter-five_hour").bounds();
        let fill = window.find("acct-meter-five_hour-fill").bounds();
        let pace = window.find("acct-pace-five_hour").bounds();
        assert!(meter.size.width > px(0.0));
        assert!(fill.size.width > px(0.0) && fill.size.width < meter.size.width);
        assert!(pace.size.height > meter.size.height);
        assert!((f32::from(fill.size.width) * 2.0 - f32::from(meter.size.width)).abs() < 1.1);
        window.click("acct-view-list", cx);
        window.render_frame(cx);
        let row_meter = window.find("acct-meter-five_hour").bounds();
        let row_fill = window.find("acct-meter-five_hour-fill").bounds();
        assert!(window.find("acct-meter-week").visible());
        assert_eq!(
            window.find("acct-window-week").disabled(),
            Some(true),
            "the list row keeps the disabled form"
        );
        assert!((px(180.)..=px(260.)).contains(&row_meter.size.width));
        assert_eq!(
            window.find("acct-list-quota").bounds().origin.x,
            window.find("acct-quota-a").bounds().origin.x
        );
        assert_eq!(
            window.find("acct-list-subscription").bounds().origin.x,
            window.find("acct-expiry-a").bounds().origin.x
        );
        assert_eq!(
            window.find("acct-list-actions").bounds().origin.x,
            window.find("acct-actions-a").bounds().origin.x
        );
        assert!(window.try_find("acct-backdrop-a").is_none());
        assert!(
            (f32::from(row_fill.size.width) * 2.0 - f32::from(row_meter.size.width)).abs() < 1.1
        );
        window.click("acct-view-compact", cx);
        window.render_frame(cx);
        assert!(window.find("acct-compact-five_hour").visible());
        assert!(window.try_find("acct-meter-five_hour").is_none());
        assert!(window.try_find("acct-compact-week").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_usage_extras_credits_readings_reset_subscription(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{
        Credits, MoneyAmount, MoneyReading, UsageSnapshot, UsageUnit,
    };
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            usage: Some(UsageSnapshot {
                credits: Some(Credits {
                    label: "Credits".into(),
                    remaining: Some(5.0),
                    unlimited: false,
                    unit: UsageUnit::Count,
                }),
                money_readings: Some(vec![MoneyReading {
                    key: "wallets".into(),
                    label: "wallets".into(),
                    amounts: vec![MoneyAmount {
                        amount: 1.66,
                        currency: "CNY".into(),
                    }],
                    count: Some(27),
                }]),
                reset_credits: Some(3),
                subscription_expires_at: Some(100_000),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-credits").visible());
        assert!(window.find("acct-readings").visible());
        assert!(window.find("acct-reset-cards").visible());
        assert!(window.find("acct-subscription-a").visible());
        assert!(window.try_find("acct-quota-empty").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_checkin_row_and_status_badges(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{CheckInOutcome, CheckInState, CredentialKind};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![
            AccountView {
                id: "a".into(),
                agent: "claude".into(),
                display_name: "Alice".into(),
                is_active: true,
                requires_reauth: true,
                credential_kind: Some(CredentialKind::ApiKey),
                supports_check_in: Some(true),
                auto_check_in: Some(false),
                check_in: Some(CheckInState {
                    outcome: CheckInOutcome::Claimed,
                    credit: Some(100.0),
                    streak: Some(52),
                    ask_again_at: i64::MAX,
                    ..Default::default()
                }),
                ..Default::default()
            },
            AccountView {
                id: "b".into(),
                agent: "claude".into(),
                display_name: "Bob".into(),
                supports_check_in: Some(true),
                check_in: Some(CheckInState {
                    outcome: CheckInOutcome::Claimed,
                    ask_again_at: 1_000_000,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-current-a").visible());
        assert!(window.find("acct-credential-a").visible());
        assert!(window.find("acct-reauth-a").visible());
        assert!(window.find("acct-checkin-a").visible());
        assert!(window.find("acct-checkin-text-a").visible());
        assert!(window.try_find("acct-checkin-press-a").is_none());
        assert!(window.find("acct-checkin-auto-a").visible());
        assert!(window.find("acct-checkin-press-b").visible());
        window.click("acct-checkin-auto-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let rows = &view.read(cx).state.accounts;
        assert_eq!(
            rows.iter().find(|row| row.id == "a").unwrap().auto_check_in,
            Some(true)
        );
    });
}
#[gpui_kit::test]
fn accounts_page_filter_and_sort_panels(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::filter::{AccountFilter, AccountSortBy};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            plan: Some("Pro".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("acct-filter-panel").is_none());
        window.click("acct-filter-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-filter-panel").visible());
        assert!(window.find("acct-filter-opt-pro").visible());
        window.click("acct-filter-opt-pro", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.filter, AccountFilter::Pro);
        assert!(!view.read(cx).filter_open);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-sort-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-sort-panel").visible());
        window.click("acct-sort-opt-quota", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.sort_by, AccountSortBy::Quota);
        assert!(!view.read(cx).sort_open);
    });
}
#[gpui_kit::test]
fn list_header_select_all_replaces_the_bar_toggle_and_tracks_the_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        view_mode: AccountViewMode::List,
        accounts: vec![
            AccountView {
                id: "a".into(),
                agent: "claude".into(),
                display_name: "Alice".into(),
                ..Default::default()
            },
            AccountView {
                id: "b".into(),
                agent: "claude".into(),
                display_name: "Bob".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // 一个都没选：没有选择栏，工具栏也没有「删除选中」，全选在表头的选择框列。
        assert!(window.try_find("acct-selection-bar").is_none());
        assert!(window.try_find("acct-batch-delete").is_none());
        let header = window.find("acct-list-header").bounds();
        let all = window.find("acct-select-all");
        let r#box = all.bounds();
        let first = window.find("acct-select-a").bounds();
        assert!(r#box.top() >= header.top() && r#box.bottom() <= header.bottom());
        // 与每行的选择框同尺寸、同一条竖线，账号列在它右边。
        assert_eq!(r#box.size, first.size);
        assert_eq!(r#box.left(), first.left());
        assert_eq!(r#box.left(), window.find("acct-select-b").bounds().left());
        assert!(window.find("acct-list-account").bounds().left() > r#box.right());
        assert_eq!((all.role(), all.label()), (Some(Role::CheckBox), Some("全选")));
        assert_eq!((all.checked(), all.indeterminate()), (Some(false), Some(false)));
        // 选一行：表头报部分选中，选择栏出来读已选数。
        window.click("acct-select-a", cx);
        window.render_frame(cx);
        let all = window.find("acct-select-all");
        assert_eq!((all.checked(), all.indeterminate()), (Some(false), Some(true)));
        assert_eq!(all.label(), Some("全选"));
        assert!(window.find("acct-selection-bar").visible());
        assert!(window.find("acct-selected-count").visible());
        // 点表头：补齐剩下的行，读作全选。
        window.click("acct-select-all", cx);
        window.render_frame(cx);
        let all = window.find("acct-select-all");
        assert_eq!((all.checked(), all.indeterminate()), (Some(true), Some(false)));
        assert_eq!(all.label(), Some("取消全选"));
        // 批量删除挪到了工具栏，紧跟刷新全部；不再有单独的「刷新选中」。
        assert!(window.try_find("acct-batch-refresh").is_none());
        let delete = window.find("acct-batch-delete").bounds();
        let refresh = window.find("acct-toolbar-refresh-all").bounds();
        assert!(window.find("acct-toolbar").bounds().contains(&delete.center()));
        assert!(delete.left() >= refresh.right());
        assert!(delete.right() <= window.find("acct-toolbar-privacy").bounds().left());
        assert_eq!(delete.size.height, px(32.));
        assert_eq!(refresh.size.height, px(32.));
        // 再点一次：全清，选择栏和工具栏的删除钮跟着收起。
        window.click("acct-select-all", cx);
        window.render_frame(cx);
        assert!(window.try_find("acct-selection-bar").is_none());
        assert!(window.try_find("acct-batch-delete").is_none());
        assert_eq!(window.find("acct-select-all").checked(), Some(false));
    })
    .unwrap();
    assert!(cx.update(|cx| view.read(cx).state.selected_ids.is_empty()));
    // 网格与紧凑视图没有表头，也就没有全选：顶部不出选择栏，勾一张卡才出。
    for (mode, list_id) in [
        (AccountViewMode::Compact, "acct-compact-view"),
        (AccountViewMode::Grid, "acct-grid-view"),
    ] {
        view.update(cx, |page, cx| {
            page.state.view_mode = mode;
            cx.notify();
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.find(list_id).visible());
            assert!(window.try_find("acct-select-all").is_none());
            assert!(window.try_find("acct-selection-bar").is_none());
            window.click("acct-select-b", cx);
            window.render_frame(cx);
            assert!(window.try_find("acct-select-all").is_none());
            assert!(window.find("acct-selection-bar").visible());
            // 选择栏里只有已选数；删除钮在工具栏。
            assert!(window.find("acct-batch-delete").visible());
            assert!(
                window.find("acct-batch-delete").bounds().top()
                    < window.find("acct-selection-bar").bounds().top()
            );
        })
        .unwrap();
        assert_eq!(
            cx.update(|cx| view.read(cx).state.selected_ids.clone()),
            ["b".to_string()]
        );
        view.update(cx, |page, cx| {
            page.state.selected_ids.clear();
            cx.notify();
        });
    }
}
#[gpui_kit::test]
fn revealed_account_lands_fully_inside_the_viewport_and_the_landing_settles(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    // 两列十行，最后一张带重授权条、比别的卡高：网格行要画完才向它看齐。
    // 不标在役，默认排序「当前优先」才会把它留在末位。
    let mut rows: Vec<AccountView> = (0..20)
        .map(|n| AccountView {
            id: format!("a{n:02}"),
            agent: "codex".into(),
            display_name: format!("user{n:02}@example.org"),
            ..Default::default()
        })
        .collect();
    rows[19].requires_reauth = true;
    let state = AccountsState {
        loading: false,
        selected: Some("codex".into()),
        accounts: rows,
        reveal_account_id: Some("a19".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1050.), px(620.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        for _ in 0..4 {
            window.render_frame(cx);
        }
        // 整张卡落在视口里，不只是中心点。
        let viewport = window.find("acct-scroll").bounds();
        let card = window.find("acct-card-a19").bounds();
        for corner in [card.origin, card.bottom_right()] {
            assert!(
                viewport.contains(&corner),
                "{viewport:?} does not contain {corner:?} of {card:?}"
            );
        }
        // 落定以后滚回顶部。
        window.scroll(
            "acct-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(40_000.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.find("acct-card-a00").visible());
    })
    .unwrap();
    // 之后别的卡长高了，列表也不能被拉回上次定位的账号。
    view.update(cx, |page, cx| {
        page.state.accounts[0].requires_reauth = true;
        page.state.accounts[0].usage = Some(UsageSnapshot {
            windows: (0..4)
                .map(|i| UsageWindow {
                    key: format!("w{i}"),
                    label: format!("Model {i}"),
                    remaining_percent: 50.,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        cx.notify();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        for _ in 0..4 {
            window.render_frame(cx);
        }
        assert!(window.find("acct-card-a00").visible());
        assert!(window.try_find("acct-card-a19").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_selection_bar_actions_and_clear_filters(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![
            AccountView {
                id: "a".into(),
                agent: "claude".into(),
                display_name: "Alice".into(),
                ..Default::default()
            },
            AccountView {
                id: "b".into(),
                agent: "claude".into(),
                display_name: "Bob".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        // 网格视图没有全选入口：没勾选时不出选择栏，卡片逐个勾。
        assert!(window.try_find("acct-select-all").is_none());
        assert!(window.try_find("acct-selection-bar").is_none());
        window.click("acct-select-a", cx);
        window.render_frame(cx);
        window.click("acct-select-b", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected_ids.len(), 2));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-selection-bar").visible());
        assert!(window.try_find("acct-select-all").is_none());
        // 选择栏里不再有按钮：刷新走工具栏原有的那枚，删除钮在工具栏。
        assert!(window.try_find("acct-batch-refresh").is_none());
        assert!(window.find("acct-batch-delete").visible());
        window.click("acct-toolbar-refresh-all", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.batch_refreshing));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-batch-delete", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).state.accounts.is_empty());
        assert!(view.read(cx).state.selected_ids.is_empty());
    });

    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            ..Default::default()
        }],
        search_query: "zzz".into(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-clear-filters").visible());
        window.click("acct-clear-filters", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.search_query.is_empty()));
}
#[gpui_kit::test]
fn accounts_page_add_dialog_opens_tabs_and_closes(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::add_flow::AddStep;
    use ss_gui_kit::pages::accounts::types::AgentRow;
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        agents: vec![AgentRow {
            id: "claude".into(),
            display_name: "Claude".into(),
            ..Default::default()
        }],
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("acct-add-card").is_none());
        window.click("acct-toolbar-add", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).add.agent.as_deref(), Some("claude"));
        assert_eq!(view.read(cx).add.step, AddStep::OAuth);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-add-card").visible());
        assert_eq!(window.find("acct-add-card").bounds().size.width, px(488.0));
        assert!(window.find("acct-add-veil").visible());
        assert!(window.find("acct-add-close").visible());
        assert!(window.find("acct-tab-oauth").visible());
        assert!(window.find("acct-add-token").visible());
        assert!(window.find("acct-tab-local").visible());
        assert!(window.find("acct-add-oauth").visible());
        window.click("acct-add-token", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-add-token-input").visible());
        assert!(window.find("acct-add-token-submit").visible());
        window.click("acct-tab-local", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-add-local").visible());
        window.click("acct-add-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).add.is_open()));
}
#[gpui_kit::test]
fn accounts_page_empty_state_details_and_add_button(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::AgentRow;
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        selected: Some("claude".into()),
        agents: vec![AgentRow {
            id: "claude".into(),
            display_name: "Claude".into(),
            ..Default::default()
        }],
        accounts: vec![],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-empty").visible());
        assert!(window.find("acct-empty-icon-claude").visible());
        assert!(window.find("acct-add-label").visible());
        assert!(window.find("acct-add-claude").visible());
        window.click("acct-add-claude", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).add.agent.as_deref(), Some("claude")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-add-card").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_switch_button_gates_on_supports_switch(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![
            AccountView {
                id: "wb".into(),
                agent: "workbuddy".into(),
                display_name: "Workbuddy".into(),
                supports_switch: Some(false),
                ..Default::default()
            },
            AccountView {
                id: "codex".into(),
                agent: "codex".into(),
                display_name: "Codex".into(),
                supports_switch: Some(true),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-switch-wb").visible());
        assert!(window.find("acct-switch-tip-wb").visible());
        assert!(window.find("acct-switch-codex").visible());
        window.click("acct-switch-codex", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected.as_deref(), Some("codex")));
}
#[gpui_kit::test]
fn accounts_page_error_and_banner_bars(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::state::BannerState;
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            ..Default::default()
        }],
        error: Some("boom".into()),
        banner: Some(BannerState {
            tone: "error".into(),
            text: "failed".into(),
            retry_id: Some("a".into()),
        }),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-error").visible());
        assert!(window.find("acct-error-close").visible());
        assert!(window.find("acct-banner").visible());
        assert!(window.find("acct-banner-retry").visible());
        assert!(window.find("acct-banner-close").visible());
        window.click("acct-banner-retry", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            view.read(cx)
                .state
                .refreshing_ids
                .contains(&"a".to_string())
        )
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-banner-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.banner.is_none()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("acct-banner").is_none());
        window.click("acct-error-close", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).state.error.is_none());
        assert!(view.read(cx).state.banner.is_none());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("acct-error").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_auto_refresh_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-auto-refresh-trigger").visible());
        window.click("acct-auto-refresh-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).auto_refresh_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-auto-refresh-panel").visible());
        assert!(window.find("acct-auto-refresh-scroll").visible());
        assert!(window.find("acct-auto-refresh-opt-off").visible());
        assert!(window.find("acct-auto-refresh-opt-30000").visible());
        window.click("acct-auto-refresh-opt-30000", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.auto_refresh_interval, Some(30_000));
        assert!(!view.read(cx).auto_refresh_open);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-auto-refresh-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-auto-refresh-preview").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_add_dialog_oauth_mode_fields(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{AgentRow, OAuthModeOption};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        agents: vec![AgentRow {
            id: "claude".into(),
            display_name: "Claude".into(),
            oauth_modes: Some(vec![
                OAuthModeOption {
                    id: "browser".into(),
                    label: "Browser".into(),
                    option_key: None,
                    fields: None,
                },
                OAuthModeOption {
                    id: "idc".into(),
                    label: "IDC".into(),
                    option_key: None,
                    fields: Some(vec!["idcRegion".into(), "idcStartUrl".into()]),
                },
            ]),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-toolbar-add", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).add.agent.as_deref(), Some("claude")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-oauth-modes").visible());
        assert!(window.find("acct-oauth-mode-idc").visible());
        assert!(window.try_find("acct-idc-region").is_none());
        window.click("acct-oauth-mode-idc", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).add.oauth_mode, "idc"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-idc-region").visible());
        assert!(window.find("acct-idc-start-url").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_quota_error_and_refresh(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::UsageSnapshot;
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            usage: Some(UsageSnapshot {
                error: Some("quota failed".into()),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-quota-error-a").visible());
        assert!(window.find("acct-refresh-a").visible());
        window.click("acct-refresh-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            view.read(cx)
                .state
                .refreshing_ids
                .contains(&"a".to_string())
        )
    });
}
#[gpui_kit::test]
fn accounts_page_reset_card_confirm_flow(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{ResetCardKind, UsageSnapshot};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            supports_reset_card: Some(true),
            usage: Some(UsageSnapshot {
                reset_credits: Some(3),
                reset_credit_kinds: Some(vec![
                    ResetCardKind {
                        key: "five_hour".into(),
                        count: 1,
                        ..Default::default()
                    },
                    ResetCardKind {
                        key: "week".into(),
                        count: 2,
                        ..Default::default()
                    },
                ]),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("acct-reset-cards").visible());
        window.click("acct-reset-cards", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).reset_confirm_account.as_deref(), Some("a"));
        assert_eq!(view.read(cx).reset_card_chosen, "five_hour");
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("reset-card-confirm").visible());
        assert_eq!(
            window.find("reset-card-confirm").bounds().size.width,
            px(420.0)
        );
        assert!(window.find("reset-card-confirm-body").visible());
        assert!(window.find("reset-card-option-five_hour").visible());
        assert!(window.find("reset-card-option-week").visible());
        window.click("reset-card-option-week", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).reset_card_chosen, "week"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let card=window.find("reset-card-confirm").bounds();
        let cancel=window.find("reset-card-confirm-cancel").bounds();
        let ok=window.find("reset-card-confirm-ok").bounds();
        assert_eq!(cancel.size,size(px(88.),px(28.)));
        assert_eq!(ok.left()-cancel.right(),px(8.));
        assert_eq!(ok.right()-card.center().x,card.center().x-cancel.left());
        window.click("reset-card-confirm-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).reset_confirm_account.is_none()));
}
#[gpui_kit::test]
fn accounts_page_reset_card_tip_lines(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{ResetCardKind, UsageSnapshot};
    cx.update(gpui_kit::init);
    let soon = chrono::Utc::now().timestamp() + 100_000;
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "claude".into(),
            display_name: "Alice".into(),
            usage: Some(UsageSnapshot {
                reset_credits: Some(2),
                reset_credit_kinds: Some(vec![ResetCardKind {
                    key: "week".into(),
                    count: 2,
                    expires_at_per_card: Some(vec![soon, soon]),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let tips = ss_gui_kit::pages::accounts::reset_card::reset_card_tip(
        ss_gui_kit::i18n::Locale::ZhCn,
        state.accounts[0].usage.as_ref(),
        soon - 100_000,
    )
    .unwrap();
    assert_eq!(tips.len(), 1);
    assert!(tips[0].contains("x2"));
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("acct-reset-tip").is_none());
        window.click("acct-reset-cards", cx);
        window.render_frame(cx);
        assert!(window.try_find("reset-card-confirm").is_none());
        view.update(cx, |page, cx| {
            let row = &mut page.state.accounts[0];
            row.supports_reset_card = Some(true);
            row.usage = Some(UsageSnapshot {
                reset_credits: Some(0),
                ..Default::default()
            });
            cx.notify();
        });
        window.render_frame(cx);
        window.click("acct-reset-cards", cx);
        window.render_frame(cx);
        assert!(window.try_find("reset-card-confirm").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn accounts_page_context_menu_opens_from_card_head(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            supports_switch: Some(true),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("acct-card-head-a", cx);
        window.render_frame(cx);
        assert!(window.try_find("account-context-menu").is_none());
        window.right_click("acct-card-head-a", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).context_menu_account.as_deref(), Some("a")));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("account-context-menu").visible());
        assert_eq!(
            window.find("account-context-menu").bounds().size.width,
            px(180.0)
        );
        assert!(window.try_find("account-context-menu-open-agent").is_none());
        assert!(window.find("account-context-menu-delete").visible());
        assert!(window.find("account-context-menu-refresh").visible());
        window.click("account-context-menu-refresh", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).context_menu_account.is_none());
        assert!(
            view.read(cx)
                .state
                .refreshing_ids
                .contains(&"a".to_string())
        );
    });
}
#[gpui_kit::test]
fn accounts_page_context_menu_serving_uses_live(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::AgentLive;
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            is_active: true,
            supports_switch: Some(false),
            ..Default::default()
        }],
        live: vec![AgentLive {
            agent: "codex".into(),
            account_id: Some("other".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.right_click("acct-card-head-a", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("account-context-menu").visible());
        assert!(window.try_find("account-context-menu-activate").is_none());
    })
    .unwrap();
}
