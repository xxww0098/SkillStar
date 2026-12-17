//! MCP 页视图骨架的无头测试：tab 切换、受管列表、暂停切换、空态/骨架。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::mcp::state_filters::McpTab;
use ss_gui_kit::pages::mcp::types::{FoundServer, McpServerRecord, SyncWarning};
use ss_gui_kit::pages::mcp::view::{McpPage, McpPageState};

fn server(name: &str, paused: bool) -> McpServerRecord {
    McpServerRecord {
        name: name.into(),
        paused,
        agents: vec!["claude".into()],
        ..Default::default()
    }
}

#[gpui_kit::test]
fn mcp_page_tabs_managed_list_and_pause_toggle(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        servers: vec![server("alpha", false), server("beta", true)],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-workbench").visible());
        assert!(window.find("mcp-tabs").visible());
        assert!(window.find("mcp-tab-managed").visible());
        assert!(window.find("mcp-library-list").visible());
        assert!(window.find("mcp-card-alpha").visible());
        assert_eq!(window.find("mcp-card-alpha").bounds().size.height, px(68.));
        assert!(window.find("mcp-status-beta").visible());
        window.click("mcp-tab-store", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.tab, McpTab::Store));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-store-view").visible());
        assert!(window.find("mcp-store-filters").visible());
        window.click("mcp-tab-managed", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-pause-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.servers[0].paused));
}

#[gpui_kit::test]
fn mcp_page_skeleton_and_empty_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-empty-state").visible());
        assert!(window.find("mcp-empty-new").visible());
        assert!(window.find("mcp-empty-store").visible());
    })
    .unwrap();
    view.update(cx, |page, _| page.state.loading = true);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-library-skeleton").visible());
        assert!(window.find("mcp-skel-0-icon").visible());
        assert!(window.find("mcp-skel-0-name").visible());
        assert!(window.find("mcp-skel-0-cmd").visible());
        assert!(window.find("mcp-skel-0-switch").visible());
        assert!(window.find("mcp-skel-4-switch").visible());
        assert!(window.try_find("mcp-skel-5").is_none());
        assert_eq!(window.find("mcp-skel-0").bounds().size.height, px(68.0));
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state.loading = false;
        page.state.tab = McpTab::Store;
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-store-empty").visible());
    })
    .unwrap();
    view.update(cx, |page, _| page.state.store_loading = true);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-store-skeletons").visible());
        assert!(window.find("mcp-store-skel-0-avatar").visible());
        assert!(window.find("mcp-store-skel-0-d1").visible());
        assert!(window.find("mcp-store-skel-0-cta").visible());
        assert_eq!(
            window.find("mcp-store-skel-0").bounds().size.height,
            px(156.0)
        );
        assert_eq!(
            window.find("mcp-store-skel-0").bounds().size.width,
            (window.find("mcp-store-view").bounds().size.width - px(32.0)) / 3.0
        );
    })
    .unwrap();
}
#[gpui_kit::test]
fn mcp_page_detail_drawer_opens_and_closes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        selected: Some("alpha".into()),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-detail-drawer").visible());
        assert_eq!(
            window.find("mcp-detail-drawer").bounds().size.width,
            px(328.0)
        );
        assert!(window.find("mcp-detail-pause-toggle").visible());
        assert!(window.find("mcp-agent-all-on").visible());
        assert!(window.find("mcp-agent-all-off").visible());
        assert!(window.find("mcp-agent-search").visible());
        assert!(window.find("mcp-agent-scope-installed").visible());
        window.click("mcp-detail-pause-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.servers[0].paused));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("mcp-detail-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.selected.is_none()));
}
#[gpui_kit::test]
fn mcp_page_toolbar_and_more_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-toolbar").visible());
        assert!(window.find("mcp-search-input").visible());
        assert!(window.find("mcp-btn-new").visible());
        assert!(window.find("mcp-btn-more").visible());
        window.click("mcp-btn-more", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.more_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-more-menu").visible());
        assert!(window.find("mcp-btn-sync").visible());
        assert!(window.find("mcp-btn-probe-all").visible());
        assert!(window.find("mcp-sort-toggle").visible());
        assert!(window.find("mcp-select-toggle").visible());
        assert!(window.find("mcp-btn-backups").visible());
        window.click("mcp-sort-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.sort_order,
            ss_gui_kit::pages::mcp::state_filters::SortOrder::Desc
        );
        assert!(!view.read(cx).state.more_open);
    });
}
#[gpui_kit::test]
fn mcp_page_calls_tab_empty_and_activity_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        tab: McpTab::Calls,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-calls-view").visible());
        assert!(window.find("mcp-calls-empty").visible());
        assert!(window.find("mcp-calls-enable-router").visible());
        assert!(window.find("mcp-calls-period-24h").visible());
        assert!(window.find("mcp-calls-status").visible());
        assert!(window.find("mcp-calls-state").visible());
        assert!(window.find("mcp-calls-copy").visible());
        assert!(window.try_find("mcp-calls-url").is_some());
        assert!(window.find("mcp-calls-port-toggle").visible());
        assert!(window.find("mcp-calls-toggle").visible());
        window.click("mcp-calls-port-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.calls_port_open));
    view.update(cx, |page, _| {
        page.state.calls.router_status = Some(ss_gui_kit::pages::mcp::types::McpRouterStatus {
            enabled: true,
            ..Default::default()
        });
        page.state.calls.activity = Some(Default::default());
        page.state.servers = vec![ss_gui_kit::pages::mcp::types::McpServerRecord {
            name: "routesrv".into(),
            ..Default::default()
        }];
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-calls-route-all").visible());
        assert!(window.find("mcp-calls-quick-route-routesrv").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state.calls.activity = Some(ss_gui_kit::pages::mcp::types::McpActivity {
            calls: 15.,
            series: vec![0.0, 10.0, 5.0],
            failed_series: vec![0.0, 1.0, 0.0],
            servers: vec![ss_gui_kit::pages::mcp::types::McpServerActivity {
                name: "srv".into(),
                calls: 5.0,
                failed: 1.0,
                p95_ms: 12.0,
                tools: vec![ss_gui_kit::pages::mcp::types::McpToolActivity {
                    name: "run".into(),
                    calls: 5.,
                    failed: 1.,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            failures: vec![ss_gui_kit::pages::mcp::types::McpFailure {
                server: "srv".into(),
                tool: "run".into(),
                error: "boom".into(),
                count: 1.0,
                ..Default::default()
            }],
            ..Default::default()
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-calls-stat-calls").visible());
        assert!(window.find("mcp-calls-series").visible());
        assert_eq!(window.find("mcp-calls-bar-0").bounds().size.height, px(0.));
        assert_eq!(window.find("mcp-calls-bar-1").bounds().size.height, px(60.));
        assert_eq!(
            window.find("mcp-calls-failed-1").bounds().size.height,
            px(6.)
        );
        assert_eq!(window.find("mcp-calls-bar-2").bounds().size.height, px(30.));
        let width = window.find("mcp-calls-track-srv").bounds().size.width;
        assert!(width > px(200.));
        assert_eq!(
            window.find("mcp-calls-share-srv").bounds().size.width,
            width
        );
        assert!(window.find("mcp-calls-failures").visible());
        assert!(window.find("mcp-calls-server-srv").visible());
        assert!(window.find("mcp-calls-failure-0").visible());
        window.click("mcp-calls-server-srv", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-calls-tool-srv-run").visible());
        window.click("mcp-calls-failure-0", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-calls-history-0").visible());
        window.click("mcp-calls-period-7d", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.calls.period,
            ss_gui_kit::pages::mcp::types::McpPeriod::Week7d
        );
    });
    view.update(cx, |page, _| {
        page.state.calls.activity = None;
        page.state.calls.activity_loading = true;
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-calls-skeleton").visible());
        assert!(window.find("mcp-calls-skel-head").visible());
        assert!(window.find("mcp-calls-skel-body").visible());
        assert!(window.find("mcp-calls-skel-series").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn mcp_page_project_tab_lists_snippets_and_empty_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        tab: McpTab::Project,
        project_snippets: vec![
            ss_gui_kit::pages::mcp::types::ProjectSnippet {
                agent_id: "claude".into(),
                agent_name: "Claude".into(),
                content: "{".into(),
                ..Default::default()
            },
            ss_gui_kit::pages::mcp::types::ProjectSnippet {
                agent_id: "gemini".into(),
                agent_name: "Gemini".into(),
                content: "x".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-project-view").visible());
        assert!(window.find("mcp-project-agent-claude").visible());
        assert!(window.find("mcp-project-copy").visible());
        window.click("mcp-project-agent-gemini", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.selected_project_agent.as_deref(),
            Some("gemini")
        );
    });

    let (handle2, _v2) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            McpPage::new(McpPageState {
                tab: McpTab::Project,
                ..Default::default()
            })
        })
    });
    cx.update_window(handle2.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-project-go-servers").visible());
    })
    .unwrap();
}
#[gpui_kit::test]
fn mcp_page_modal_host_editor_and_backups(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        modal: Some(ss_gui_kit::pages::mcp::view::McpModalKind::Editor),
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-modal-backdrop").visible());
        assert_eq!(window.find("mcp-modal-card").bounds().size.width, px(560.0));
        assert!(window.find("mcp-paste-input").visible());
        assert!(window.find("mcp-paste-submit").visible());
        window.click("mcp-add-mode-manual", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-editor-name").visible());
        assert!(window.find("mcp-editor-command").visible());
        assert!(window.find("mcp-editor-transport-http").visible());
        assert!(window.try_find("mcp-paste-input").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.add_mode,
            ss_gui_kit::pages::mcp::view::EditAddMode::Manual
        );
    });
    view.update(cx, |page, _| {
        page.state.modal = Some(ss_gui_kit::pages::mcp::view::McpModalKind::Backups);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-backups-modal").visible());
        assert_eq!(window.find("mcp-modal-card").bounds().size.width, px(640.));
        assert!(window.find("mcp-backups-empty").visible());
        window.click("mcp-backups-close", cx);
        window.render_frame(cx);
        assert!(window.try_find("mcp-modal-card").is_none());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state.modal = Some(ss_gui_kit::pages::mcp::view::McpModalKind::ImportConflict);
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-import-conflict-modal").visible());
        assert!(window.find("mcp-conflict-rename").visible());
        window.click("mcp-conflict-close", cx);
        window.render_frame(cx);
        assert!(window.try_find("mcp-modal-card").is_none());
    })
    .unwrap();
}
#[gpui_kit::test]
fn mcp_page_store_install_and_backups_modal_rows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        modal: Some(ss_gui_kit::pages::mcp::view::McpModalKind::StoreInstall),
        store_error: Some("Missing required field".into()),
        store_request: ss_gui_kit::pages::mcp::types::StoreInstallRequest {
            item: ss_gui_kit::pages::mcp::types::StoreItem {
                inputs: vec![ss_gui_kit::pages::mcp::types::StoreInputSpec {
                    key: "API_KEY".into(),
                    secret: true,
                    required: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        },
        agents: vec![ss_gui_kit::pages::mcp::types::McpAgentTarget {
            id: "claude".into(),
            name: "Claude".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-store-install-name").visible());
        assert!(window.find("mcp-store-input-API_KEY").visible());
        assert!(window.find("mcp-store-agent-claude").visible());
        assert!(window.find("mcp-store-agents-select-all").visible());
        assert!(window.find("mcp-store-install-error").visible());
    })
    .unwrap();
    view.update(cx, |page, _| {
        page.state.modal = Some(ss_gui_kit::pages::mcp::view::McpModalKind::Backups);
        page.state.backups = vec![ss_gui_kit::pages::mcp::types::BackupEntry {
            id: "b1".into(),
            file_name: "a.bak".into(),
            ..Default::default()
        }];
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-backups-modal").visible());
        assert!(window.find("mcp-backup-row-b1").visible());
        assert!(window.find("mcp-backup-restore-b1").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn mcp_page_warnings_banner_and_toggle(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        warnings: vec![
            SyncWarning {
                agent_id: "claude".into(),
                message: "first".into(),
                ..Default::default()
            },
            SyncWarning {
                agent_id: "codex".into(),
                message: "second".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-warnings-banner").visible());
        assert!(window.find("mcp-warnings-toggle").visible());
        assert!(window.find("mcp-warnings-retry").visible());
        window.click("mcp-warnings-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.warnings_expanded));
}

#[gpui_kit::test]
fn mcp_page_found_banner_toggle_and_adopt_all(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        found: vec![
            FoundServer {
                agent_id: "claude".into(),
                agent_name: "Claude".into(),
                server: McpServerRecord {
                    name: "srv".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            FoundServer {
                agent_id: "codex".into(),
                agent_name: "Codex".into(),
                server: McpServerRecord {
                    name: "srv2".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-found-banner").visible());
        assert!(window.find("mcp-found-toggle").visible());
        assert!(window.find("mcp-adopt-all").visible());
        window.click("mcp-found-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.found_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-found-claude-srv").visible());
        assert!(window.find("mcp-adopt-claude-srv").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn mcp_page_store_online_toggle_and_try_online(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        tab: McpTab::Store,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-store-online-toggle").visible());
        assert!(window.find("mcp-store-try-online").visible());
        window.click("mcp-store-try-online", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state.store_online));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("mcp-store-try-online").is_none());
        window.click("mcp-store-online-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.store_online));
}

#[gpui_kit::test]
fn mcp_page_batch_selection_bar_actions(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        servers: vec![server("alpha", false), server("beta", true)],
        selection_mode: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-batch-bar").visible());
        assert!(window.find("mcp-batch-select-all").visible());
        assert!(window.find("mcp-batch-clear").visible());
        assert!(window.find("mcp-batch-enable").visible());
        assert!(window.find("mcp-batch-pause").visible());
        assert!(window.find("mcp-batch-delete").visible());
        assert!(window.find("mcp-batch-done").visible());
        window.click("mcp-batch-select-all", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.selected_names.len(), 2));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-batch-done", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state.selection_mode));
}

#[gpui_kit::test]
fn mcp_quick_actions_and_multi_select_do_not_open_detail(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        agents: vec![ss_gui_kit::pages::mcp::types::McpAgentTarget {
            id: "claude".into(),
            name: "Claude".into(),
            installed: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-row-agent-alpha-claude", cx);
        window.render_frame(cx);
        window.click("mcp-pause-alpha", cx);
    })
    .unwrap();
    view.update(cx, |page, cx| {
        assert!(page.state.servers[0].agents.is_empty());
        assert!(page.state.servers[0].paused);
        assert!(page.state.selected.is_none());
        page.state.selection_mode = true;
        cx.notify();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-card-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(view.read(cx).state.selected_names.contains("alpha"));
        assert!(view.read(cx).state.selected.is_none());
    });
}

#[gpui_kit::test]
fn mcp_store_keeps_existing_results_while_searching_and_opens_a_copy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = McpPageState {
        tab: McpTab::Store,
        store_loading: true,
        store_items: vec![ss_gui_kit::pages::mcp::types::StoreItem {
            id: "local".into(),
            name: "local".into(),
            have: Some("local".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1082.), px(600.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("mcp-store-card-local").bounds().size,
            size(px(336.), px(156.))
        );
        window.click("mcp-store-clone-local", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-store-install-name").visible());
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.store_request.name.as_deref(),
            Some("local-copy")
        )
    });
}

#[gpui_kit::test]
fn drawer_filters_bulk_changes_and_preserves_hidden_agents(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::types::{McpAgentTarget, McpTransport};
    cx.update(gpui_kit::init);
    let mut alpha = server("alpha", true);
    alpha.agents = vec!["claude".into(), "codex".into()];
    alpha.transport = McpTransport::Http;
    let state = McpPageState {
        servers: vec![alpha],
        selected: Some("alpha".into()),
        agents: ["claude", "codex", "cursor"]
            .into_iter()
            .map(|id| McpAgentTarget {
                id: id.into(),
                name: id.into(),
                installed: id == "claude",
                no_remote: id == "codex",
                ..Default::default()
            })
            .collect(),
        agent_scope_installed: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| McpPage::new(state))
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-detail-paused").visible());
        assert!(window.find("mcp-agent-conflict-codex").visible());
        let first = window.find("mcp-agent-tile-codex").bounds();
        let second = window.find("mcp-agent-tile-claude").bounds();
        assert_eq!(first.size, size(px(135.), px(34.)));
        assert_eq!(second.size, first.size);
        assert_eq!((second.left() - first.left()).abs(), px(141.));
        assert_eq!(
            window.find("mcp-agent-tile-codex").bounds().top(),
            window.find("mcp-agent-tile-claude").bounds().top()
        );
        assert!(window.try_find("mcp-agent-tile-cursor").is_none());
        assert!(
            window.find("mcp-detail-edit").bounds().top()
                >= window.find("mcp-detail-scroll").bounds().bottom()
        );
        window.click("mcp-agent-scope-all", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-agent-tile-cursor").visible());
        view.update(cx, |page, cx| {
            page.state.agent_query = "  CODEX ".into();
            cx.notify();
        });
        window.render_frame(cx);
        window.click("mcp-agent-all-off", cx);
        window.render_frame(cx);
        assert_eq!(view.read(cx).state.servers[0].agents, ["claude"]);
        window.click("mcp-agent-all-on", cx);
        window.render_frame(cx);
        assert_eq!(view.read(cx).state.servers[0].agents, ["claude", "codex"]);
        window.click("mcp-agent-scope-installed", cx);
        window.render_frame(cx);
        assert!(view.read(cx).state.agent_query.is_empty());
        assert!(window.find("mcp-agent-tile-claude").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn switching_editor_to_sse_clears_and_locks_routing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| McpPage::default())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-new", cx);
        window.render_frame(cx);
        window.click("mcp-add-mode-manual", cx);
        window.render_frame(cx);
        assert!(window.try_find("mcp-editor-route").is_none());
        window.click("mcp-editor-advanced-toggle", cx);
        window.render_frame(cx);
        window.click("mcp-editor-route", cx);
        assert!(view.read(cx).state.editor_draft.route);
        window.render_frame(cx);
        window.click("mcp-editor-transport-sse", cx);
        window.render_frame(cx);
        assert!(!view.read(cx).state.editor_draft.route);
        window.click("mcp-editor-route", cx);
        assert!(!view.read(cx).state.editor_draft.route);
        window.click("mcp-editor-transport-sse", cx);
        window.render_frame(cx);
        window.click("mcp-editor-transport-http", cx);
        window.render_frame(cx);
        assert!(view.read(cx).state.editor_draft.route);
        assert!(
            window.find("mcp-editor-route").bounds().bottom()
                < window.find("mcp-editor-timeout").bounds().top()
        );
    })
    .unwrap();
}
