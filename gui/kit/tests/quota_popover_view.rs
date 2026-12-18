//! quotaPopover 骨架测试。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::quota_popover_view::QuotaPopoverView;
use ss_gui_kit::pages::accounts::state::AccountsState;
use ss_gui_kit::pages::accounts::types::{
    AccountView, AgentRow, MoneyAmount, MoneyReading, UsageSnapshot,
};

#[gpui_kit::test]
fn quota_popover_view_groups_alerts_and_expand(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts: vec![
            AccountView {
                id: "a".into(),
                agent: "codex".into(),
                display_name: "Alice".into(),
                is_active: true,
                requires_reauth: true,
                usage: Some(UsageSnapshot {
                    reset_credits: Some(2),
                    ..Default::default()
                }),
                ..Default::default()
            },
            AccountView {
                id: "b".into(),
                agent: "codex".into(),
                display_name: "Bob".into(),
                usage: Some(UsageSnapshot {
                    money_readings: Some(vec![MoneyReading {
                        key: "wallets".into(),
                        amounts: vec![MoneyAmount {
                            amount: 8.75,
                            currency: "USD".into(),
                        }],
                        ..Default::default()
                    }]),
                    ..Default::default()
                }),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-panel").visible());
        assert_eq!(
            window.find("quota-popover-panel").bounds().size.width,
            px(340.0)
        );
        assert!(window.find("quota-popover-title").visible());
        let header = window.find("quota-popover-header").bounds();
        let footer = window.find("quota-popover-footer").bounds();
        assert_eq!(header.size.height, px(40.));
        assert_eq!(footer.size.height, px(34.));
        assert!(header.contains(&window.find("quota-popover-alerts").bounds().center()));
        for id in [
            "quota-popover-privacy",
            "quota-popover-refresh-all",
            "quota-popover-share-shot",
        ] {
            let b = window.find(id).bounds();
            assert_eq!(b.size, size(px(26.), px(26.)));
            assert!(header.contains(&b.center()));
        }
        for id in [
            "quota-popover-auto-trigger",
            "quota-popover-add",
            "quota-popover-footer-workbench",
        ] {
            assert!(footer.contains(&window.find(id).bounds().center()));
        }
        assert!(window.find("quota-group-codex").visible());
        assert!(window.find("quota-group-head-codex").visible());
        assert!(window.try_find("quota-well-a").is_none());
        assert!(window.find("quota-reauth-a").visible());
        assert!(window.try_find("quota-reset-cards").is_none());
        assert!(window.find("quota-backdrop-codex").visible());
        assert!(window.find("quota-grip-codex").visible());
        assert!(window.find("quota-group-identity-codex").visible());
        assert!(window.try_find("quota-refresh-a").is_none());
        assert!(window.find("quota-group-expand-codex").visible());
        assert!(window.try_find("quota-alternates-codex").is_none());
        window.click("quota-group-expand-codex", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-refresh-expanded-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).expanded.contains("codex"));
        assert!(
            view.read(cx)
                .state
                .refreshing_ids
                .contains(&"a".to_string())
        );
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-alternates-codex").visible());
        assert!(window.find("quota-refresh-expanded-a").visible());
        assert!(window.find("quota-alt-b").visible());
        assert!(window.try_find("quota-alt-grip-b").is_none());
        assert!(window.find("quota-alt-reading-b").visible());
        assert_eq!(window.find("quota-alt-reading-b").label(), Some("$8.75"));
        assert!(window.find("quota-switch-b").visible());
        window.click("quota-switch-b", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected.as_deref(), Some("codex")));
}

#[gpui_kit::test]
fn quota_popover_view_empty_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-empty").visible());
        assert!(window.find("quota-popover-empty-hint").visible());
        assert!(window.find("quota-popover-panel").bounds().size.height < px(340.));
        assert!(window.find("quota-popover-empty-cta").visible());
        assert!(window.try_find("quota-popover-scroll").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn quota_popover_view_error_strip_and_close(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        error: Some("boom".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-error").visible());
        assert!(window.find("quota-popover-error-text").visible());
        assert!(window.try_find("quota-popover-error-retry").is_none());
        assert!(window.find("quota-popover-error-close").visible());
        window.click("quota-popover-error-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.error.is_none()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("quota-popover-error").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn quota_popover_view_reading_rows(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{MoneyAmount, MoneyReading, UsageSnapshot};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            is_active: true,
            usage: Some(UsageSnapshot {
                money_readings: Some(vec![MoneyReading {
                    key: "wallets".into(),
                    label: "wallets".into(),
                    amounts: vec![MoneyAmount {
                        amount: 1.66,
                        currency: "CNY".into(),
                    }],
                    count: Some(27),
                }]),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-reading-0").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn quota_popover_view_window_readings(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{UsageSnapshot, UsageWindow};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            is_active: true,
            usage: Some(UsageSnapshot {
                windows: vec![UsageWindow {
                    key: "five_hour".into(),
                    label: "5h".into(),
                    remaining_percent: 50.0,
                    resets_at: Some(chrono::Utc::now().timestamp() + 900),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-window-five_hour").visible());
        assert!(window.find("acct-win-label-five_hour").visible());
        assert!(window.find("acct-pct-five_hour").visible());
        assert!(window.find("acct-plate-reset-five_hour").visible());
        assert_eq!(
            window.find("acct-plate-five_hour").bounds().size.height,
            px(15.)
        );
    })
    .unwrap();
}
#[gpui_kit::test]
fn quota_popover_view_credits_notice_and_restart(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::types::{Credits, UsageSnapshot, UsageUnit};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            is_active: true,
            usage: Some(UsageSnapshot {
                reset_credits: Some(2),
                credits: Some(Credits {
                    label: "Credits".into(),
                    remaining: Some(5.0),
                    unlimited: false,
                    unit: UsageUnit::Count,
                }),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let view = QuotaPopoverView {
        state,
        notice: Some("hello".into()),
        restart_client: Some("Codex".into()),
        ..Default::default()
    };
    let (handle, view) =
        common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| cx.new(|_| view));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-well-a").visible());
        assert!(window.find("quota-reset-cards").visible());
        assert!(window.find("quota-reset-cards-count").visible());
        assert!(window.find("quota-credits").visible());
        // 可用积分的数值紧跟标签的冒号，不甩到行尾。
        assert_eq!(
            window.find("quota-credits-label").label(),
            Some("可用积分:")
        );
        let label = window.find("quota-credits-label").bounds();
        let value = window.find("quota-credits").bounds();
        assert!((value.left() - label.right() - px(5.)).abs() <= px(1.));
        assert!(window.find("quota-popover-notice").visible());
        assert!(window.find("quota-popover-notice-text").visible());
        assert!(window.find("quota-popover-restart").visible());
        assert!(window.find("quota-popover-restart-text").visible());
        assert!(window.find("quota-popover-restart-button").visible());
        window.click("quota-popover-restart-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).restart_client.is_none()));
}
#[gpui_kit::test]
fn quota_popover_view_switch_gates_on_supports_switch(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "workbuddy".into(),
            display_name: "Workbuddy".into(),
            ..Default::default()
        }],
        accounts: vec![
            AccountView {
                id: "wb".into(),
                agent: "workbuddy".into(),
                display_name: "Main".into(),
                is_active: true,
                ..Default::default()
            },
            AccountView {
                id: "alt".into(),
                agent: "workbuddy".into(),
                display_name: "Alt".into(),
                supports_switch: Some(false),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-group-expand-workbuddy", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-switch-alt").visible());
        assert!(window.find("quota-switch-tip-alt").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn quota_popover_view_auto_refresh_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-auto-trigger").visible());
        window.click("quota-popover-auto-trigger", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).auto_refresh_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-auto-panel").visible());
        assert!(window.find("quota-popover-auto-scroll").visible());
        assert!(window.find("quota-popover-auto-opt-off").visible());
        assert!(window.find("quota-popover-auto-opt-30000").visible());
        window.click("quota-popover-auto-opt-30000", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.auto_refresh_interval, Some(30_000));
        assert!(!view.read(cx).auto_refresh_open);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("quota-popover-auto-trigger", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let menu = window.find("quota-popover-auto-panel").bounds();
        let panel = window.find("quota-popover-panel").bounds();
        assert!(menu.top() >= panel.top());
        assert!(menu.bottom() <= window.find("quota-popover-footer").bounds().top());
        window.scroll(
            "quota-popover-auto-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-600.))),
            cx,
        );
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-auto-preview").visible());
        window.click("quota-popover-auto-opt-900000", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.auto_refresh_interval, Some(900_000)));
}

#[gpui_kit::test]
fn quota_popover_view_capturing_long_mode_id(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = AccountsState {
        agents: vec![AgentRow {
            id: "codex".into(),
            display_name: "Codex".into(),
            ..Default::default()
        }],
        accounts: vec![AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            is_active: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            capturing: true,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("quota-popover-long").visible());
        assert!(window.try_find("quota-popover-scroll").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn standby_primary_switch_respects_agent_capabilities(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(340.), px(468.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state: AccountsState {
                agents: vec![AgentRow {
                    id: "codex".into(),
                    ..Default::default()
                }],
                accounts: vec![AccountView {
                    id: "standby".into(),
                    agent: "codex".into(),
                    display_name: "Test".into(),
                    supports_switch: Some(true),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("quota-group-codex").bounds().size.width, px(322.));
        w.click("quota-standby-standby", cx);
        assert_eq!(view.read(cx).state.selected.as_deref(), Some("codex"));
        view.update(cx, |page, cx| {
            page.state.accounts[0].supports_switch = Some(false);
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("quota-standby-standby").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn dragging_alternates_keeps_primary_and_never_reorders_parent(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, test::TestEventExt as _};
    cx.update(gpui_kit::init);
    let state = AccountsState {
        loading: false,
        agents: ["codex", "hidden", "claude"]
            .into_iter()
            .map(|id| AgentRow {
                id: id.into(),
                display_name: id.into(),
                ..Default::default()
            })
            .collect(),
        accounts: ["a", "b", "c", "d"]
            .into_iter()
            .map(|id| AccountView {
                id: id.into(),
                agent: if id == "d" { "claude" } else { "codex" }.into(),
                display_name: format!("{id}@example.org"),
                is_active: id == "a",
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("quota-group-expand-codex", cx);
        w.render_frame(cx);
        let from = w.find("quota-alt-grip-b").bounds().center();
        let to = w.find("quota-alt-grip-c").bounds().center() + point(px(0.), px(2.));
        w.pointer_move(from, None, cx);
        w.pointer_down(from, Left, cx);
        w.pointer_move(to, Some(Left), cx);
        assert!(cx.has_active_drag());
        w.pointer_up(to, Left, cx);
        assert_eq!(view.read(cx).state.account_order["codex"], ["a", "c", "b"]);
        assert_eq!(view.read(cx).state.agents[0].id, "codex");
        w.render_frame(cx);
        let head = w.find("quota-group-expand-codex").bounds().center();
        let dy = w.find("quota-group-claude").bounds().center().y
            - w.find("quota-group-codex").bounds().center().y;
        let end = head + point(px(0.), dy + px(3.));
        w.pointer_move(head, None, cx);
        w.pointer_down(head, Left, cx);
        w.pointer_move(end, Some(Left), cx);
        w.pointer_up(end, Left, cx);
        let panel = view.read(cx);
        assert_eq!(
            panel
                .state
                .agents
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["hidden", "claude", "codex"]
        );
        assert!(panel.expanded.contains("codex"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn drag_on_quota_body_scrolls_without_moving_groups(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, test::TestEventExt as _};
    cx.update(gpui_kit::init);
    let mut state = AccountsState {
        loading: false,
        ..Default::default()
    };
    for id in [
        "codex",
        "grok",
        "claude",
        "kiro",
        "opencode",
        "workbuddy",
        "devin",
        "zcode",
    ] {
        state.agents.push(AgentRow {
            id: id.into(),
            display_name: id.into(),
            ..Default::default()
        });
        state.accounts.push(AccountView {
            id: id.into(),
            agent: id.into(),
            display_name: format!("{id}@example.org"),
            ..Default::default()
        });
    }
    let (win, view) = common::open_window(cx, Some(size(px(420.), px(800.))), |_, cx| {
        cx.new(|_| QuotaPopoverView {
            state,
            ..Default::default()
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let start = w.find("quota-well-grok").bounds().center();
        let end = start - point(px(0.), px(68.));
        let before = w.find("quota-group-grok").bounds().top();
        w.pointer_move(start, None, cx);
        w.pointer_down(start, Left, cx);
        w.pointer_move(end, Some(Left), cx);
        assert!(!cx.has_active_drag());
        w.pointer_up(end, Left, cx);
        w.render_frame(cx);
        assert_eq!(before - w.find("quota-group-grok").bounds().top(), px(68.));
        assert_eq!(view.read(cx).state.agents[1].id, "grok");
    })
    .unwrap();
}
