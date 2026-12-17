use super::*;
use ss_gui_kit::pages::mcp::types::{McpAgentTarget, StoreInputSpec};

fn catalog() -> McpPageState {
    let mut existing = server("Calendar", false);
    existing.market_id = Some("one".into());
    McpPageState {
        tab: McpTab::Store,
        agents: ["app", "claude", "hidden"]
            .into_iter()
            .map(|id| McpAgentTarget {
                id: id.into(),
                name: id.into(),
                installed: id == "app",
                ..Default::default()
            })
            .collect(),
        servers: vec![existing],
        store_items: vec![StoreItem {
            id: "one".into(),
            name: "Calendar".into(),
            title: "Calendar".into(),
            have: Some("Calendar".into()),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn install_scope_changes_only_listed_targets(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = catalog();
    state.store_items[0].inputs.push(StoreInputSpec {
        key: "TOKEN".into(),
        required: true,
        secret: true,
        description: "Access token".into(),
        ..Default::default()
    });
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-store-install-one", cx);
        w.render_frame(cx);
        w.click("mcp-store-install-confirm", cx);
        assert!(view.read(cx).state.store_error.is_some());
        w.click("mcp-store-input-TOKEN", cx);
        w.input("sample", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(view.read(cx).state.store_error.is_none());
        assert!(w.find("mcp-store-agent-claude").visible());
        for id in [
            "mcp-store-agent-scope",
            "mcp-store-agent-hidden",
            "mcp-store-agent-scope",
            "mcp-store-agents-deselect-all",
        ] {
            w.click(id, cx);
            w.render_frame(cx);
        }
        assert_eq!(view.read(cx).state.store_request.agents, ["hidden"]);
        w.click("mcp-store-agents-select-all", cx);
        w.click("mcp-store-install-confirm", cx);
        assert!(view.read(cx).state.store_request.values.is_empty());
    })
    .unwrap();
    let request = bridge.last_install.borrow();
    assert_eq!(
        request.as_ref().unwrap().agents,
        ["hidden", "app", "claude"]
    );
}

#[gpui_kit::test]
fn store_clone_opens_new_service_in_place_even_after_automatic_rename(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = catalog();
    let mut copy = state.servers[0].clone();
    copy.name = "Calendar-2".into();
    bridge.delta.borrow_mut().servers = vec![state.servers[0].clone(), copy];
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-store-clone-one", cx);
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).state.store_request.name.as_deref(),
            Some("Calendar-copy")
        );
        w.click("mcp-store-install-confirm", cx);
        w.render_frame(cx);
        assert_eq!(
            view.read(cx).state.store_items[0].have.as_deref(),
            Some("Calendar-2")
        );
        w.click("mcp-store-install-one", cx);
        let s = &view.read(cx).state;
        assert_eq!(s.tab, McpTab::Store);
        assert_eq!(s.modal, Some(McpModalKind::Editor));
        assert_eq!(s.editor_original.as_deref(), Some("Calendar-2"));
    })
    .unwrap();
    assert_eq!(bridge.calls(), ["install_store_server:one"]);
}

#[gpui_kit::test]
fn store_keeps_results_and_finishes_latest_search_across_tabs(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    bridge.store_response.borrow_mut().items = catalog().store_items;
    let (handle, view) = page_with_bridge(catalog(), &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-tab-managed", cx);
        w.render_frame(cx);
        w.click("mcp-tab-store", cx);
        w.render_frame(cx);
        assert!(bridge.calls().is_empty());
        w.click("mcp-store-search-input", cx);
        w.input("cal", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).state.store_query, "cal");
        w.click("mcp-tab-managed", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(bridge.calls().is_empty());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(201));
    cx.run_until_parked();
    assert_eq!(bridge.calls(), ["query_store:cal:false:60"]);
}

#[gpui_kit::test]
fn catalog_scroll_keeps_filters_and_only_builds_visible_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = McpPageState {
        tab: McpTab::Store,
        store_items: (0..60)
            .map(|index| StoreItem {
                id: index.to_string(),
                title: format!("Service {index}"),
                featured: index == 59,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (handle, _view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let filters = w.find("mcp-store-filters").bounds();
        let card = w.find("mcp-store-card-0").bounds();
        assert_eq!(
            card.origin.y - w.find("mcp-content").bounds().origin.y,
            px(49.)
        );
        assert!(w.try_find("mcp-store-card-59").is_none());
        w.scroll(
            "mcp-store-grid",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-20000.))),
            cx,
        );
        w.render_frame(cx);
        assert_eq!(w.find("mcp-store-filters").bounds(), filters);
        assert!(w.find("mcp-store-card-59").visible());
        w.click("mcp-store-filter-featured", cx);
        w.render_frame(cx);
        assert_eq!(w.find("mcp-store-card-59").bounds(), card);
    })
    .unwrap();
}

#[gpui_kit::test]
fn store_cancel_discards_secret_and_blank_name_uses_catalog_name(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = catalog();
    state.store_items[0].inputs.push(StoreInputSpec {
        key: "KEY".into(),
        secret: true,
        ..Default::default()
    });
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    for action in ["mcp-store-install-close", "mcp-store-install-cancel"] {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("mcp-store-install-one", cx);
            w.render_frame(cx);
            w.click("mcp-store-input-KEY", cx);
            w.input("example", cx);
        })
        .unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).state.store_request.values["KEY"], "example");
            w.click(action, cx);
            assert!(view.read(cx).state.store_request.values.is_empty());
            assert!(bridge.calls().is_empty());
        })
        .unwrap();
    }
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-store-install-one", cx);
        view.update(cx, |page, cx| {
            page.state.store_request.name = Some("   ".into());
            cx.notify();
        });
        w.render_frame(cx);
        w.click("mcp-store-install-confirm", cx);
    })
    .unwrap();
    let request = bridge.last_install.borrow();
    let request = request.as_ref().unwrap();
    assert_eq!(request.name.as_deref(), Some("Calendar"));
    assert!(request.values.is_empty());
}
