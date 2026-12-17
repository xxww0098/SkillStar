use super::*;
#[gpui_kit::test]
fn mcp_pause_click_calls_bridge_and_applies_delta(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("alpha", true)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-pause-alpha", cx);
    })
    .unwrap();

    assert_eq!(
        bridge.calls(),
        vec!["set_server_paused:alpha:true".to_string()]
    );
    cx.update(|cx| assert!(view.read(cx).state.servers[0].paused));
}

#[gpui_kit::test]
fn mcp_detail_pause_click_calls_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("alpha", true)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        selected: Some("alpha".into()),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-detail-pause-toggle", cx);
    })
    .unwrap();

    assert_eq!(
        bridge.calls(),
        vec!["set_server_paused:alpha:true".to_string()]
    );
    cx.update(|cx| assert!(view.read(cx).state.servers[0].paused));
}

#[gpui_kit::test]
fn mcp_detail_delete_selects_the_first_remaining_service(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("beta", false)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![server("alpha", false), server("beta", false)],
        selected: Some("alpha".into()),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-detail-delete", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();

    assert_eq!(bridge.calls(), vec!["remove_server:alpha".to_string()]);
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.servers.len(), 1);
        assert_eq!(view.read(cx).state.selected.as_deref(), Some("beta"));
    });
}

#[gpui_kit::test]
fn mcp_batch_delete_and_pause_call_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("alpha", false), server("beta", false)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![server("alpha", false), server("beta", false)],
        selection_mode: true,
        selected_names: ["alpha".to_string(), "beta".to_string()]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-batch-pause", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[0], "batch_set_paused:alpha,beta:true");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-batch-enable", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[1], "batch_set_paused:alpha,beta:false");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-batch-delete", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert!(bridge.calls()[2].starts_with("batch_remove_servers:"));
    cx.update(|cx| {
        assert!(!view.read(cx).state.selection_mode);
        assert!(view.read(cx).state.selected_names.is_empty());
    });
}

#[gpui_kit::test]
fn mcp_agent_checkbox_clicks_call_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut alpha = server("alpha", false);
    alpha.agents = vec!["claude".into()];
    let mut after = alpha.clone();
    after.agents = vec!["claude".into(), "codex".into()];
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![after],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![alpha],
        agents: vec![
            ss_gui_kit::pages::mcp::types::McpAgentTarget {
                id: "claude".into(),
                name: "Claude".into(),
                installed: true,
                ..Default::default()
            },
            ss_gui_kit::pages::mcp::types::McpAgentTarget {
                id: "codex".into(),
                name: "Codex".into(),
                ..Default::default()
            },
        ],
        selected: Some("alpha".into()),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-agent-tile-codex", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[0], "toggle_server_agent:alpha:codex:true");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-agent-all-on", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[1], "set_server_agents:alpha:claude,codex");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-agent-all-off", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[2], "set_server_agents:alpha:");
    let _ = view;
}

#[gpui_kit::test]
fn batch_selection_replaces_hidden_names_and_stays_above_the_scroll(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    cx.update(gpui_kit::init);
    let mut rows: Vec<_> = (0..30)
        .map(|i| server(&format!("row-{i:02}"), i % 2 == 0))
        .collect();
    rows.push(server("other", true));
    let state = McpPageState {
        servers: rows,
        search: "row".into(),
        selection_mode: true,
        selected_names: ["other".into()].into_iter().collect(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-status-filter-paused", cx);
        w.render_frame(cx);
        assert!(w.try_find("mcp-card-row-01").is_none());
        assert_eq!(
            w.find("mcp-pause-row-00").bounds().size,
            size(px(38.), px(22.))
        );
        let summary = w.find("mcp-status-summary").bounds();
        let bar = w.find("mcp-batch-bar").bounds();
        assert!(w.try_find("mcp-card-row-28").is_none());
        let first = w.find("mcp-card-row-00").bounds();
        let third = w.find("mcp-card-row-04").bounds();
        assert!(first.top() >= summary.bottom());
        assert_eq!(
            bar.bottom() + px(14.),
            w.find("mcp-scroll").bounds().bottom()
        );
        w.scroll(
            "mcp-library-list",
            ScrollDelta::Pixels(point(px(0.), px(-170.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("mcp-card-row-04").bounds().top() < third.top());
        assert_eq!(bar, w.find("mcp-batch-bar").bounds());
        assert_eq!(summary, w.find("mcp-status-summary").bounds());
        w.click("mcp-batch-select-all", cx);
        let selected = &page.read(cx).state.selected_names;
        assert_eq!(selected.len(), 15);
        assert!(!selected.contains("other"));
        assert!(!selected.contains("row-01"));
        assert!(selected.contains("row-28"));
        w.render_frame(cx);
        w.click("mcp-status-filter-active", cx);
        w.render_frame(cx);
        w.click("mcp-batch-select-all", cx);
        let selected = &page.read(cx).state.selected_names;
        assert_eq!(selected.len(), 15);
        assert!(selected.contains("row-01"));
        assert!(!selected.contains("row-28"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn empty_search_does_not_offer_an_empty_library_and_zero_selection_cannot_delete(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        servers: vec![server("single", false)],
        selection_mode: true,
        search: "absent".into(),
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, None, |_, cx| cx.new(|_| McpPage::new(state)));
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mcp-no-match").visible());
        assert!(w.try_find("mcp-empty-state").is_none());
        assert!(w.try_find("mcp-status-filter-all").is_none());
        w.click("mcp-batch-delete", cx);
        w.render_frame(cx);
        assert!(w.try_find("confirm-ok").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn editor_exposes_invalid_timeout_and_keeps_the_footer_visible(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut sample = server("demo", false);
    sample.command = "node".into();
    sample.route = true;
    let state = McpPageState {
        servers: vec![sample],
        selected: Some("demo".into()),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-detail-edit", cx);
        w.render_frame(cx);
        assert!(page.read(cx).state.editor.advanced);
        let card = w.find("mcp-modal-card").bounds();
        let footer = w.find("mcp-editor-save").bounds();
        assert!(footer.bottom() <= card.bottom());
        assert!(w.find("mcp-editor-fields").bounds().bottom() <= footer.top());
        assert!(w.find("mcp-editor-args").bounds().size.height >= px(64.));
        page.update(cx, |p, cx| {
            p.state.editor.advanced = false;
            p.state.editor.timeout = "0".into();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("mcp-editor-save", cx);
        w.render_frame(cx);
        assert!(page.read(cx).state.editor.advanced);
        assert!(w.find("mcp-editor-error").visible());
        w.click("mcp-editor-close", cx);
        w.render_frame(cx);
        assert!(w.try_find("mcp-editor").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn batch_delete_failure_retains_selection_and_explicit_detail_dismissal(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let servers = vec![server("alpha", false), server("beta", true)];
    let bridge = Rc::new(RecordingBridge {
        fail_removal: true,
        ..Default::default()
    });
    bridge.delta.borrow_mut().servers = servers.clone();
    let state = McpPageState {
        servers,
        selected: Some("alpha".into()),
        selection_mode: true,
        selected_names: ["beta".into()].into_iter().collect(),
        ..Default::default()
    };
    let (win, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-detail-close", cx);
        w.render_frame(cx);
        w.click("mcp-batch-pause", cx);
        w.render_frame(cx);
        assert!(w.try_find("mcp-detail-drawer").is_none());
        w.click("mcp-batch-delete", cx);
        w.render_frame(cx);
        w.click("confirm-ok", cx);
        w.render_frame(cx);
        assert!(page.read(cx).state.selected_names.contains("beta"));
        assert!(page.read(cx).state.selection_mode);
        assert!(w.find("mcp-batch-bar").visible());
    })
    .unwrap();
}

fn editor_state() -> McpPageState {
    use ss_gui_kit::pages::mcp::types::McpAgentTarget;
    McpPageState {
        agents: vec![
            McpAgentTarget {
                id: "codex".into(),
                installed: true,
                ..Default::default()
            },
            McpAgentTarget {
                id: "offline".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn pasted_server_is_reviewed_before_save_and_can_be_retried(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = editor_state();
    state.servers.push(server("demo", false));
    bridge.delta.borrow_mut().servers = vec![server("demo", false), server("demo-2", false)];
    *bridge.parsed.borrow_mut() = Some(Err("invalid input".into()));
    let (handle, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-btn-new", cx);
        w.render_frame(cx);
        let paste = w.find("mcp-add-mode-paste").bounds();
        let manual = w.find("mcp-add-mode-manual").bounds();
        assert!((paste.size.width - manual.size.width).abs() <= px(1.));
        assert!(paste.size.width > px(240.));
        w.click("mcp-paste-input", cx);
        w.input("npx demo", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-paste-submit", cx);
        w.render_frame(cx);
        assert!(w.find("mcp-editor-error").visible());
        assert_eq!(page.read(cx).state.editor.paste, "npx demo");
        let mut imported = server("demo", false);
        imported.startup_timeout_sec = Some(45.);
        *bridge.parsed.borrow_mut() = Some(Ok(ParsedPasteResult {
            servers: vec![imported],
            detected_kind: "command".into(),
        }));
        w.click("mcp-paste-submit", cx);
        w.render_frame(cx);
        let state = &page.read(cx).state;
        assert!(!state.editor.advanced);
        assert_eq!(state.editor_draft.agents, ["codex"]);
        assert_eq!(state.editor.timeout, "45");
        assert!(state.editor_error.is_none());
        assert!(
            w.find("mcp-modal-info").bounds().bottom() < w.find("mcp-editor-name").bounds().top()
        );
        assert_eq!(
            bridge.calls(),
            ["parse_paste:npx demo", "parse_paste:npx demo"]
        );
        w.click("mcp-add-mode-paste", cx);
        w.render_frame(cx);
        assert!(w.try_find("mcp-modal-info").is_none());
        assert_eq!(page.read(cx).state.editor.paste, "npx demo");
        w.click("mcp-add-mode-manual", cx);
        w.render_frame(cx);
        assert!(w.find("mcp-modal-info").visible());
        *bridge.save_error.borrow_mut() = Some("save failed".into());
        w.click("mcp-editor-save", cx);
        w.render_frame(cx);
        assert_eq!(
            page.read(cx).state.editor_error.as_deref(),
            Some("save failed")
        );
        assert_eq!(page.read(cx).state.editor_draft.name, "demo");
        w.click("mcp-editor-save", cx);
        assert!(page.read(cx).state.modal.is_none());
        assert_eq!(page.read(cx).state.selected.as_deref(), Some("demo-2"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn batch_paste_keeps_project_tab_and_renames_conflicts(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = editor_state();
    state.tab = McpTab::Project;
    *bridge.parsed.borrow_mut() = Some(Ok(ParsedPasteResult {
        servers: vec![server("one", false), server("two", false)],
        detected_kind: "JSON".into(),
    }));
    let (handle, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        page.update(cx, |p, cx| {
            ss_gui_kit::pages::mcp::actions::open_new_server_editor(p);
            p.state.editor.paste = "sample".into();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("mcp-paste-submit", cx);
        assert_eq!(
            bridge.calls(),
            ["parse_paste:sample", "save_servers:one,two:Rename"]
        );
        assert!(bridge.batch.borrow().iter().all(|s| s.agents == ["codex"]));
        assert_eq!(page.read(cx).state.tab, McpTab::Project);
        assert!(page.read(cx).state.modal.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn validation_follows_form_order_and_clears_on_change(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::mcp_strings::ms;
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let (handle, page) = page_with_bridge(editor_state(), &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-btn-new", cx);
        w.render_frame(cx);
        w.click("mcp-add-mode-manual", cx);
        page.update(cx, |p, cx| {
            p.state.editor.args = "'unfinished".into();
            p.state.editor.timeout = "0".into();
            cx.notify();
        });
    })
    .unwrap();
    for (key, id, value) in [
        ("validationNameRequired", "mcp-editor-name", "demo"),
        ("validationCommandRequired", "mcp-editor-command", "node"),
    ] {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("mcp-editor-save", cx);
            w.render_frame(cx);
            let p = page.read(cx);
            assert_eq!(p.state.editor_error, Some(ms(p.locale, key)));
            assert!(!p.state.editor.advanced);
            w.click(id, cx);
            w.input(value, cx);
        })
        .unwrap();
        cx.update(|cx| assert!(page.read(cx).state.editor_error.is_none()));
    }
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-editor-save", cx);
        assert!(page.read(cx).state.editor_error.is_some());
        assert!(!page.read(cx).state.editor.advanced);
        assert!(bridge.calls().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn editing_selects_saved_name_even_if_another_service_appears(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    bridge.delta.borrow_mut().servers = vec![server("unrelated", false), server("renamed", false)];
    let mut state = editor_state();
    state.servers.push(server("before", false));
    state.selected = Some("before".into());
    let (handle, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-detail-edit", cx);
        page.update(cx, |p, cx| {
            p.state.editor_draft.name = "renamed".into();
            cx.notify();
        });
        w.render_frame(cx);
        w.click("mcp-editor-save", cx);
        assert_eq!(bridge.calls(), ["save_server:renamed:before:Replace"]);
        assert_eq!(page.read(cx).state.selected.as_deref(), Some("renamed"));
    })
    .unwrap();
}

fn probed_library(count: usize) -> McpPageState {
    use ss_gui_kit::pages::mcp::types::DiscoveredTool;
    let result = CheckResult {
        ok: true,
        server_name: "calendar".into(),
        server_version: "1.0".into(),
        duration_ms: 128.,
        tools: (0..count)
            .map(|index| DiscoveredTool {
                name: format!("item-{index}"),
                description: "A long description that should stay on a single line".into(),
            })
            .collect(),
        ..Default::default()
    };
    McpPageState {
        servers: vec![server("demo", false)],
        selected: Some("demo".into()),
        probe_results: [("demo".into(), result)].into(),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn tool_list_scrolls_independently_and_toggles_from_anywhere_in_the_row(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(probed_library(80)))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(
            w.find("mcp-detail-probe-status")
                .label()
                .is_some_and(|s| s.contains("80") && s.ends_with("128ms"))
        );
        assert!(!w.find("mcp-status-demo").label().unwrap().contains("ms"));
        let list = w.find("mcp-tools-list").bounds();
        assert_eq!(list.size.height, px(166.));
        assert_eq!(w.find("mcp-tool-row-item-0").bounds().size.height, px(32.));
        assert!(w.try_find("mcp-tool-row-item-79").is_none());
        let endpoint = w.find("mcp-detail-copy").bounds();
        w.click("mcp-tool-row-item-0", cx);
        w.render_frame(cx);
        assert_eq!(page.read(cx).state.servers[0].disabled_tools, ["item-0"]);
        w.scroll(
            "mcp-tools-list",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-6000.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("mcp-tool-row-item-79").visible());
        assert_eq!(list, w.find("mcp-tools-list").bounds());
        assert_eq!(endpoint, w.find("mcp-detail-copy").bounds());
        w.click("mcp-tool-row-item-79", cx);
        assert_eq!(
            page.read(cx).state.servers[0].disabled_tools,
            ["item-0", "item-79"]
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn rechecking_keeps_the_last_tools_and_blocks_duplicate_probes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = probed_library(2);
    state.probing.insert("demo".into());
    let (win, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("mcp-tools-list").bounds().size.height, px(70.));
        assert!(w.find("mcp-tool-row-item-1").visible());
        assert_eq!(
            w.find("mcp-detail-probe-status").label(),
            w.find("mcp-status-demo").label()
        );
        w.click("mcp-btn-probe", cx);
        assert!(bridge.calls().is_empty());
        page.update(cx, |page, cx| {
            page.state.probing.clear();
            page.state.probe_results.insert(
                "demo".into(),
                CheckResult {
                    error: Some("service unavailable".into()),
                    ..Default::default()
                },
            );
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("mcp-tools-list").is_none());
        assert_eq!(
            w.find("mcp-detail-probe-error").label(),
            Some("service unavailable")
        );
        w.click("mcp-btn-probe", cx);
        w.render_frame(cx);
        assert!(w.try_find("mcp-detail-probe-error").is_none());
        assert!(w.find("mcp-tool-row-list").visible());
        assert_eq!(bridge.calls(), ["check_server:demo"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn status_chip_opens_details_without_toggling_batch_selection(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::types::McpAgentTarget;
    cx.update(gpui_kit::init);
    let mut state = probed_library(1);
    state.selected = None;
    state.selection_mode = true;
    state.agents.push(McpAgentTarget {
        id: "claude".into(),
        name: "Claude".into(),
        installed: true,
        supports_tools_off: false,
        ..Default::default()
    });
    let (win, page) = page_with_bridge(state, &Rc::new(RecordingBridge::default()), cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-status-demo", cx);
        w.render_frame(cx);
        assert!(page.read(cx).state.selected_names.is_empty());
        let warning = w.find("mcp-detail-tools-unsupported");
        assert!(warning.label().unwrap().contains("Claude"));
        assert!(warning.bounds().bottom() < w.find("mcp-tools-list").bounds().top());
        w.click("mcp-card-demo", cx);
        assert!(page.read(cx).state.selected_names.contains("demo"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn retrying_sync_does_not_toggle_the_warning_list(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::types::SyncWarning;
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = McpPageState {
        warnings: vec![SyncWarning::default(), SyncWarning::default()],
        ..Default::default()
    };
    bridge.snapshot.borrow_mut().warnings = state.warnings.clone();
    let (win, page) = page_with_bridge(state, &bridge, cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-warnings-retry", cx);
        w.render_frame(cx);
        assert!(!page.read(cx).state.warnings_expanded);
        w.click("mcp-warnings-toggle", cx);
        w.render_frame(cx);
        w.click("mcp-warnings-retry", cx);
        assert!(page.read(cx).state.warnings_expanded);
        assert_eq!(bridge.calls(), ["sync_all", "sync_all"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn detail_shows_only_transport_keys_with_timeout_as_a_separate_chip(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::types::McpTransport;
    cx.update(gpui_kit::init);
    let mut demo = server("demo", false);
    demo.env.insert("LOG_LEVEL".into(), "private value".into());
    demo.headers
        .insert("X-Region".into(), "private header".into());
    demo.startup_timeout_sec = Some(45.);
    let state = McpPageState {
        servers: vec![demo],
        selected: Some("demo".into()),
        ..Default::default()
    };
    let (win, page) = page_with_bridge(state, &Rc::new(RecordingBridge::default()), cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("mcp-detail-key-0").label(), Some("LOG_LEVEL"));
        assert!(w.try_find("mcp-detail-key-1").is_none());
        assert_eq!(w.find("mcp-detail-timeout").label(), Some("timeout 45s"));
        page.update(cx, |p, cx| {
            p.state.servers[0].transport = McpTransport::Http;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("mcp-detail-key-0").label(), Some("X-Region"));
        assert!(w.try_find("mcp-detail-key-1").is_none());
        page.update(cx, |p, cx| {
            p.state.servers[0].headers.clear();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("mcp-detail-keys-label").is_none());
        assert!(w.find("mcp-detail-timeout").visible());
        page.update(cx, |p, cx| {
            p.state.servers[0].startup_timeout_sec = None;
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("mcp-detail-timeout").is_none());
    })
    .unwrap();
}
