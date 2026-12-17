use super::*;

#[gpui_kit::test]
fn returning_to_monitor_reuses_activity_and_clear_requires_confirmation(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let (handle, _view) = page_with_bridge(McpPageState::default(), &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        for id in [
            "mcp-calls-tab",
            "mcp-calls-period-24h",
            "mcp-tab-managed",
            "mcp-calls-tab",
        ] {
            w.click(id, cx);
            w.render_frame(cx);
        }
        assert_eq!(bridge.calls(), ["calls_activity:24h", "router_status"]);
        w.click("mcp-calls-period-7d", cx);
        w.render_frame(cx);
        w.click("mcp-calls-refresh", cx);
        assert_eq!(
            &bridge.calls()[2..],
            ["calls_activity:7d", "calls_activity:7d"]
        );
        w.click("mcp-calls-clear", cx);
        w.render_frame(cx);
        w.click("confirm-cancel", cx);
        assert_eq!(bridge.calls().len(), 4);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-calls-clear", cx);
        w.render_frame(cx);
        assert_eq!(bridge.calls().len(), 4);
        w.click("confirm-ok", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(&bridge.calls()[4..], ["calls_clear", "calls_activity:7d"]);
}

#[gpui_kit::test]
fn monitor_without_failures_omits_failure_panel(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut routed = server("routed", false);
    routed.route = true;
    let mut state = McpPageState {
        tab: McpTab::Calls,
        servers: vec![routed],
        ..Default::default()
    };
    state.calls.activity = Some(McpActivity {
        calls: 10.,
        series: vec![10.],
        ..Default::default()
    });
    let (handle, _view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mcp-calls-routed-count").visible());
        assert!(w.try_find("mcp-calls-failures").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn router_port_reverts_invalid_edits_and_rechecks_only_latest_save(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    bridge.router.borrow_mut().port = 27316;
    let mut state = McpPageState {
        tab: McpTab::Calls,
        ..Default::default()
    };
    state.calls.router_status = Some(bridge.router.borrow().clone());
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-calls-port-toggle", cx);
        w.render_frame(cx);
        assert_eq!(view.read(cx).state.calls_port_text, "27316");
        for raw in ["", "80", "65536"] {
            view.update(cx, |page, cx| {
                page.state.calls_port_text = raw.into();
                cx.notify();
            });
            w.render_frame(cx);
            w.click("mcp-calls-port-apply", cx);
            assert_eq!(view.read(cx).state.calls_port_text, "27316");
            assert!(view.read(cx).state.calls_port_open);
        }
        w.render_frame(cx);
        w.click("mcp-calls-port-apply", cx);
        assert!(!view.read(cx).state.calls_port_open);
        assert!(bridge.calls().is_empty());
        w.render_frame(cx);
        w.click("mcp-calls-toggle", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(2000));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-calls-port-toggle", cx);
        view.update(cx, |page, cx| {
            page.state.calls_port_text = String::new();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("mcp-calls-port", cx);
        w.input("28a100", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).state.calls_port_text, "28100");
        w.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        bridge.calls(),
        [
            "set_router_config:true:None",
            "calls_activity:24h",
            "set_router_config:true:Some(28100)",
            "calls_activity:24h",
        ]
    );
    cx.update(|cx| assert!(!view.read(cx).state.calls_port_open));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(3999));
    cx.run_until_parked();
    assert_eq!(bridge.calls().len(), 4);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(&bridge.calls()[4..], ["router_status"]);
}

#[gpui_kit::test]
fn snippet_copy_feedback_is_scoped_and_long_code_scrolls_inside_panel(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = McpPageState {
        tab: McpTab::Project,
        project_snippets: ["alpha", "beta"]
            .into_iter()
            .map(|id| ProjectSnippet {
                agent_id: id.into(),
                agent_name: id.into(),
                format: "toml".into(),
                rel_path: format!("{id}.toml"),
                content: format!("# {id}\n").repeat(120),
            })
            .collect(),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let note = w.find("mcp-project-note").bounds();
        let path = w.find("mcp-project-path").bounds();
        assert!(w.find("mcp-project-note").visible());
        assert!(w.find("mcp-project-format").bounds().origin.x - path.right() < px(12.));
        w.scroll(
            "mcp-project-code",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-800.))),
            cx,
        );
        w.render_frame(cx);
        assert_eq!(w.find("mcp-project-note").bounds(), note);
        assert_eq!(w.find("mcp-project-path").bounds(), path);
        w.click("mcp-project-copy", cx);
        assert_eq!(view.read(cx).state.copied_snippet.as_deref(), Some("alpha"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1000));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-project-agent-beta", cx);
        w.render_frame(cx);
        w.click("mcp-project-copy", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1599));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(view.read(cx).state.copied_snippet.as_deref(), Some("beta")));
    assert_eq!(
        cx.read_from_clipboard().and_then(|v| v.text()),
        Some("# beta\n".repeat(120))
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1));
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).state.copied_snippet.is_none()));
}

#[gpui_kit::test]
fn port_failure_rereads_the_saved_endpoint_and_drops_old_copy_feedback(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge {
        router_error: Some("save failed".into()),
        router: RefCell::new(McpRouterStatus {
            enabled: true,
            running: true,
            port: 27111,
            url: "http://127.0.0.1:27111".into(),
        }),
        ..Default::default()
    });
    let mut state = McpPageState {
        tab: McpTab::Calls,
        calls_port_open: true,
        calls_port_text: "28100".into(),
        calls_copied: true,
        ..Default::default()
    };
    state.calls.router_status = Some(McpRouterStatus {
        port: 27316,
        url: "http://127.0.0.1:27316".into(),
        ..Default::default()
    });
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-calls-port-apply", cx);
        w.render_frame(cx);
        let state = &view.read(cx).state;
        assert!(!state.calls_port_open && !state.calls_copied);
        assert_eq!(state.calls_port_text, "27111");
        assert!(!state.calls.router_busy && !state.calls.router_loading);
        assert_eq!(
            w.find("mcp-calls-url").label(),
            Some("http://127.0.0.1:27111")
        );
        assert!(!state.calls.router_settle_pending);
    })
    .unwrap();
    unsubscribe_notify(id);
    assert_eq!(
        seen.borrow().as_slice(),
        &[(ToastTone::Error, "save failed".to_owned())]
    );
    assert_eq!(
        bridge.calls(),
        ["set_router_config:false:Some(28100)", "router_status"]
    );
}

#[gpui_kit::test]
fn router_sync_warning_keeps_the_port_and_refreshes_the_selected_period(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ToastTone, subscribe_notify, unsubscribe_notify};
    use ss_gui_kit::pages::mcp::types::McpPeriod;
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge {
        router_warning: Some("demo sync unavailable".into()),
        ..Default::default()
    });
    let mut state = McpPageState {
        tab: McpTab::Calls,
        calls_port_open: true,
        calls_port_text: "65535".into(),
        ..Default::default()
    };
    state.calls.router_status = Some(McpRouterStatus {
        port: 27316,
        enabled: true,
        ..Default::default()
    });
    state.calls.period = McpPeriod::Month30d;
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let id = subscribe_notify(Rc::new(move |req| {
        sink.borrow_mut().push((req.tone, req.message.clone()))
    }));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-calls-port-apply", cx);
        let state = &view.read(cx).state;
        assert_eq!(state.calls.router_status.as_ref().unwrap().port, 65535);
        assert!(state.calls.activity.is_some());
        assert!(!state.calls_port_open);
    })
    .unwrap();
    unsubscribe_notify(id);
    assert_eq!(
        bridge.calls(),
        ["set_router_config:true:Some(65535)", "calls_activity:30d"]
    );
    let seen = seen.borrow();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].0, ToastTone::Warning);
    assert!(seen[0].1.ends_with("demo sync unavailable"));
}

#[gpui_kit::test]
fn monitor_quick_buttons_are_bounded_but_batch_includes_every_compatible_service(
    cx: &mut TestAppContext,
) {
    use ss_gui_kit::pages::mcp::types::McpTransport;
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = McpPageState {
        tab: McpTab::Calls,
        servers: (0..7).map(|i| server(&format!("srv-{i}"), false)).collect(),
        ..Default::default()
    };
    state.servers.insert(0, server("paused", true));
    state.servers.insert(
        2,
        McpServerRecord {
            transport: McpTransport::Sse,
            ..server("sse", false)
        },
    );
    state.calls.router_status = Some(McpRouterStatus {
        enabled: true,
        running: false,
        port: 27316,
        ..Default::default()
    });
    state.calls.activity = Some(McpActivity::default());
    let (handle, _view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mcp-calls-down-hint").visible());
        for key in ["paused", "sse", "srv-6"] {
            assert!(w.try_find(format!("mcp-calls-quick-route-{key}")).is_none())
        }
        assert!(w.find("mcp-calls-quick-route-srv-5").visible());
        w.click("mcp-calls-route-all", cx);
    })
    .unwrap();
    assert_eq!(
        bridge.calls(),
        ["save_servers:srv-0,srv-1,srv-2,srv-3,srv-4,srv-5,srv-6:Replace"]
    );
}

#[gpui_kit::test]
fn router_write_runs_off_ui_thread_and_ignores_double_click(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::actions;
    use std::{thread, time::Duration};
    cx.update(gpui_kit::init);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _entered = runtime.enter();
    // Tokio 的阻塞线程会唤醒测试调度器。
    cx.executor().allow_parking();
    let gui_thread = thread::current().id();
    let log = WorkerLog::default();
    let bridge = Rc::new(RecordingBridge {
        worker_log: Some(log.clone()),
        ..Default::default()
    });
    let mut state = McpPageState {
        tab: McpTab::Calls,
        ..Default::default()
    };
    state.calls.router_status = Some(McpRouterStatus {
        port: 27316,
        ..Default::default()
    });
    let (_handle, view) = page_with_bridge(state, &bridge, cx);
    view.update(cx, |page, cx| {
        actions::toggle_router_enabled(page, cx);
        assert!(page.state.calls.router_busy);
        actions::toggle_router_enabled(page, cx);
        actions::enable_router(page, cx);
    });
    for _ in 0..300 {
        cx.run_until_parked();
        if cx.update(|cx| view.read(cx).state.calls.activity.is_some()) {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    cx.update(|cx| {
        let state = &view.read(cx).state.calls;
        assert!(state.router_status.as_ref().unwrap().enabled);
        assert!(state.activity.is_some());
        assert!(!state.router_busy && !state.activity_loading);
    });
    let calls = log.lock().unwrap();
    assert_eq!(
        calls
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["set_router_config:true:None", "calls_activity:24h"]
    );
    assert!(calls.iter().all(|(_, id)| *id != gui_thread));
}
