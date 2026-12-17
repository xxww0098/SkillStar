//! mcp 页按钮 → McpBridge 的接线测试：点击走 bridge，返回的状态落账。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};

use ss_gui_kit::pages::mcp::bridge::McpBridge;
use ss_gui_kit::pages::mcp::state_filters::McpTab;
use ss_gui_kit::pages::mcp::types::{
    BackupEntry, BackupRestoreResult, CheckResult, ConflictStrategy, LibraryDelta, LibrarySnapshot,
    McpActivity, McpRouterConfigResult, McpRouterStatus, McpServerRecord, ParsedPasteResult,
    ProjectSnippet, StoreInstallRequest, StoreItem, StoreSearchResponse,
};
use ss_gui_kit::pages::mcp::view::{McpModalKind, McpPage, McpPageState};

fn server(name: &str, paused: bool) -> McpServerRecord {
    McpServerRecord {
        name: name.into(),
        paused,
        command: "npx".into(),
        agents: vec!["claude".into()],
        ..Default::default()
    }
}

type WorkerLog = std::sync::Arc<std::sync::Mutex<Vec<(String, std::thread::ThreadId)>>>;

#[derive(Default)]
struct RecordingBridge {
    fail_removal: bool,
    parsed: RefCell<Option<Result<ParsedPasteResult, String>>>,
    save_error: RefCell<Option<String>>,
    batch: RefCell<Vec<McpServerRecord>>,
    router_error: Option<String>,
    router_warning: Option<String>,
    worker_log: Option<WorkerLog>,
    calls: RefCell<Vec<String>>,
    snapshot: RefCell<LibrarySnapshot>,
    delta: RefCell<LibraryDelta>,
    router: RefCell<McpRouterStatus>,
    store_response: RefCell<StoreSearchResponse>,
    last_install: RefCell<Option<StoreInstallRequest>>,
}

impl RecordingBridge {
    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    fn record(&self, call: String) {
        if let Some(log) = &self.worker_log {
            log.lock()
                .unwrap()
                .push((call.clone(), std::thread::current().id()));
        }
        self.calls.borrow_mut().push(call);
    }
}

impl McpBridge for RecordingBridge {
    fn worker(&self) -> Option<Box<dyn McpBridge + Send>> {
        Some(Box::new(Self {
            worker_log: Some(self.worker_log.clone()?),
            router: self.router.clone(),
            ..Default::default()
        }))
    }

    fn snapshot(&self) -> Result<LibrarySnapshot, String> {
        self.record("snapshot".into());
        Ok(self.snapshot.borrow().clone())
    }

    fn save_server(
        &self,
        server: &McpServerRecord,
        original_name: Option<&str>,
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        self.record(format!(
            "save_server:{}:{}:{conflict:?}",
            server.name,
            original_name.unwrap_or("-")
        ));
        if let Some(error) = self.save_error.take() {
            return Err(error);
        }
        Ok(self.delta.borrow().clone())
    }

    fn save_servers(
        &self,
        servers: &[McpServerRecord],
        conflict: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        *self.batch.borrow_mut() = servers.to_vec();
        let names: Vec<String> = servers.iter().map(|s| s.name.clone()).collect();
        self.record(format!("save_servers:{}:{conflict:?}", names.join(",")));
        if let Some(error) = self.save_error.take() {
            return Err(error);
        }
        Ok(self.delta.borrow().clone())
    }

    fn toggle_server_agent(
        &self,
        name: &str,
        agent_id: &str,
        enabled: bool,
    ) -> Result<LibraryDelta, String> {
        self.record(format!("toggle_server_agent:{name}:{agent_id}:{enabled}"));
        Ok(self.delta.borrow().clone())
    }

    fn set_server_agents(&self, name: &str, agent_ids: &[String]) -> Result<LibraryDelta, String> {
        self.record(format!("set_server_agents:{name}:{}", agent_ids.join(",")));
        Ok(self.delta.borrow().clone())
    }

    fn set_server_paused(&self, name: &str, paused: bool) -> Result<LibraryDelta, String> {
        self.record(format!("set_server_paused:{name}:{paused}"));
        Ok(self.delta.borrow().clone())
    }

    fn batch_set_paused(&self, names: &[String], paused: bool) -> Result<LibraryDelta, String> {
        self.record(format!("batch_set_paused:{}:{paused}", names.join(",")));
        Ok(self.delta.borrow().clone())
    }

    fn remove_server(&self, name: &str) -> Result<LibraryDelta, String> {
        self.record(format!("remove_server:{name}"));
        Ok(self.delta.borrow().clone())
    }

    fn batch_remove_servers(&self, names: &[String]) -> Result<LibraryDelta, String> {
        self.record(format!("batch_remove_servers:{}", names.join(",")));
        if self.fail_removal {
            return Err("write failed".into());
        }
        Ok(self.delta.borrow().clone())
    }

    fn import_found_server(
        &self,
        agent_id: &str,
        name: &str,
        conflict: ConflictStrategy,
    ) -> Result<LibrarySnapshot, String> {
        self.record(format!(
            "import_found_server:{agent_id}:{name}:{conflict:?}"
        ));
        Ok(self.snapshot.borrow().clone())
    }

    fn remove_found_server(&self, agent_id: &str, name: &str) -> Result<LibrarySnapshot, String> {
        self.record(format!("remove_found_server:{agent_id}:{name}"));
        Ok(self.snapshot.borrow().clone())
    }

    fn sync_all(&self) -> Result<LibrarySnapshot, String> {
        self.record("sync_all".into());
        Ok(self.snapshot.borrow().clone())
    }

    fn parse_paste(&self, raw: &str) -> Result<ParsedPasteResult, String> {
        self.record(format!("parse_paste:{raw}"));
        self.parsed
            .take()
            .unwrap_or_else(|| Ok(ParsedPasteResult::default()))
    }

    fn check_server(&self, name: &str) -> Result<CheckResult, String> {
        self.record(format!("check_server:{name}"));
        Ok(CheckResult {
            ok: true,
            server_name: name.into(),
            tools: vec![ss_gui_kit::pages::mcp::types::DiscoveredTool {
                name: "list".into(),
                description: String::new(),
            }],
            ..Default::default()
        })
    }

    fn list_backups(&self, limit: Option<u32>) -> Result<Vec<BackupEntry>, String> {
        self.record(format!("list_backups:{limit:?}"));
        Ok(vec![BackupEntry {
            id: "b1".into(),
            file_name: "b1".into(),
            ..Default::default()
        }])
    }

    fn restore_backup(&self, backup_id: &str) -> Result<BackupRestoreResult, String> {
        self.record(format!("restore_backup:{backup_id}"));
        Ok(BackupRestoreResult {
            id: backup_id.into(),
            ..Default::default()
        })
    }

    fn install_store_server(&self, request: &StoreInstallRequest) -> Result<LibraryDelta, String> {
        self.last_install.replace(Some(request.clone()));
        self.record(format!("install_store_server:{}", request.item.id));
        Ok(self.delta.borrow().clone())
    }

    fn query_store(
        &self,
        query: &str,
        online: bool,
        limit: u32,
    ) -> Result<StoreSearchResponse, String> {
        self.record(format!("query_store:{query}:{online}:{limit}"));
        Ok(self.store_response.borrow().clone())
    }

    fn project_snippets(
        &self,
        agents: &[String],
        project_root: Option<&str>,
    ) -> Result<Vec<ProjectSnippet>, String> {
        self.record(format!(
            "project_snippets:{}:{}",
            agents.join(","),
            project_root.unwrap_or("-")
        ));
        Ok(Vec::new())
    }

    fn calls_activity(&self, period: &str) -> Result<McpActivity, String> {
        self.record(format!("calls_activity:{period}"));
        Ok(McpActivity::default())
    }

    fn calls_clear(&self) -> Result<(), String> {
        self.record("calls_clear".into());
        Ok(())
    }

    fn router_status(&self) -> Result<McpRouterStatus, String> {
        self.record("router_status".into());
        Ok(self.router.borrow().clone())
    }

    fn set_router_config(
        &self,
        enabled: bool,
        port: Option<u16>,
    ) -> Result<McpRouterConfigResult, String> {
        self.record(format!("set_router_config:{enabled}:{port:?}"));
        if let Some(message) = &self.router_error {
            return Err(message.clone());
        }
        let mut status = self.router.borrow().clone();
        status.enabled = enabled;
        if let Some(port) = port {
            status.port = u32::from(port);
            status.url = format!("http://127.0.0.1:{port}");
        }
        status.running = enabled;
        self.router.replace(status.clone());
        Ok(McpRouterConfigResult {
            status,
            warning: self.router_warning.clone(),
        })
    }
}

fn page_with_bridge(
    state: McpPageState,
    bridge: &Rc<RecordingBridge>,
    cx: &mut TestAppContext,
) -> (
    gpui_kit::WindowHandle<gpui_kit::base::Root>,
    gpui_kit::Entity<McpPage>,
) {
    let owned = bridge.clone();
    common::open_window(cx, Some(size(px(1286.), px(800.))), move |_, cx| {
        let mut page = McpPage::new(state);
        page.set_bridge(owned);
        cx.new(|_| page)
    })
}

#[path = "mcp_wiring/library.rs"]
mod library;
#[path = "mcp_wiring/monitor.rs"]
mod monitor;
#[path = "mcp_wiring/store.rs"]
mod store;

#[gpui_kit::test]
fn mcp_router_controls_call_set_router_config(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.router.borrow_mut() = McpRouterStatus {
        enabled: false,
        port: 27316,
        running: false,
        url: String::new(),
    };
    let state = McpPageState {
        tab: McpTab::Calls,
        calls: ss_gui_kit::pages::mcp::calls_state::CallsState {
            router_status: Some(McpRouterStatus {
                enabled: false,
                port: 27316,
                running: false,
                url: String::new(),
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-calls-toggle", cx);
    })
    .unwrap();
    assert_eq!(
        bridge.calls(),
        ["set_router_config:true:None", "calls_activity:24h"]
    );
    cx.update(|cx| {
        assert!(
            view.read(cx)
                .state
                .calls
                .router_status
                .as_ref()
                .unwrap()
                .enabled
        )
    });

    view.update(cx, |page, _| {
        page.state.calls_port_open = true;
        page.state.calls_port_text = "28100".into();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-calls-port-apply", cx);
    })
    .unwrap();
    assert_eq!(
        &bridge.calls()[2..],
        ["set_router_config:true:Some(28100)", "calls_activity:24h"]
    );
}

#[gpui_kit::test]
fn mcp_editor_new_edit_and_save_call_save_server(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("alpha", false)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        selected: Some("alpha".into()),
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    // mcp-detail-edit opens the editor prefilled from the selected server.
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-detail-edit", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let state = &view.read(cx).state;
        assert_eq!(state.modal, Some(McpModalKind::Editor));
        assert_eq!(state.editor_original.as_deref(), Some("alpha"));
        assert_eq!(state.editor_draft.name, "alpha");
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-editor-save", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[0], "save_server:alpha:alpha:Replace");
    cx.update(|cx| assert!(view.read(cx).state.modal.is_none()));

    // mcp-btn-new opens a blank editor; save goes through with original=None.
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-new", cx);
        window.render_frame(cx);
        window.click("mcp-add-mode-manual", cx);
        window.render_frame(cx);
        window.click("mcp-editor-name", cx);
        window.input("newbie", cx);
        window.click("mcp-editor-command", cx);
        window.input("npx", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-editor-save", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[1], "save_server:newbie:-:Rename");

    view.update(cx, |page, _| page.state.modal = None);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-new", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state.modal, Some(McpModalKind::Editor));
        assert!(view.read(cx).state.editor_original.is_none());
        assert_eq!(view.read(cx).state.editor_draft.name, "");
    });
}

#[gpui_kit::test]
fn mcp_sync_probe_backups_and_found_call_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let warning = ss_gui_kit::pages::mcp::types::SyncWarning {
        agent_id: "claude".into(),
        path: "/p".into(),
        code: "c".into(),
        message: "m".into(),
    };
    let found = ss_gui_kit::pages::mcp::types::FoundServer {
        agent_id: "claude".into(),
        agent_name: "Claude".into(),
        server: server("found-one", false),
        ..Default::default()
    };
    *bridge.snapshot.borrow_mut() = LibrarySnapshot {
        servers: vec![server("alpha", false)],
        found: vec![found.clone()],
        warnings: vec![warning.clone()],
        ..Default::default()
    };
    let state = McpPageState {
        servers: vec![server("alpha", false)],
        more_open: true,
        warnings: vec![warning],
        found: vec![found],
        found_open: true,
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-sync", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[0], "sync_all");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-more", cx);
        window.render_frame(cx);
        window.click("mcp-btn-probe-all", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[1], "check_server:alpha");

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-btn-more", cx);
        window.render_frame(cx);
        window.click("mcp-btn-backups", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[2], "list_backups:Some(40)");
    cx.update(|cx| assert_eq!(view.read(cx).state.modal, Some(McpModalKind::Backups)));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-backup-restore-b1", cx);
        window.render_frame(cx);
        view.update(cx, |p, cx| {
            p.state.backups[0].target_path = Some("/tmp/example/config.toml".into());
            cx.notify();
        });
        window.render_frame(cx);
        window.click("confirm-ok", cx);
        window.render_frame(cx);
        assert_eq!(bridge.calls().len(), 3);
        window.click("mcp-backup-restore-b1", cx);
        window.render_frame(cx);
        window.click("confirm-ok", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[3], "restore_backup:b1");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-modal-info").visible());
    })
    .unwrap();

    view.update(cx, |page, _| page.state.modal = None);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-warnings-retry", cx);
    })
    .unwrap();
    assert!(bridge.calls().contains(&"sync_all".to_string()));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-adopt-claude-found-one", cx);
    })
    .unwrap();
    assert!(
        bridge
            .calls()
            .iter()
            .any(|c| c == "import_found_server:claude:found-one:Rename")
    );
}

#[gpui_kit::test]
fn mcp_store_install_click_calls_install_store_server(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.delta.borrow_mut() = LibraryDelta {
        servers: vec![server("alpha", false)],
        warnings: Vec::new(),
    };
    let state = McpPageState {
        tab: McpTab::Store,
        agents: vec![ss_gui_kit::pages::mcp::types::McpAgentTarget {
            id: "codex".into(),
            installed: true,
            ..Default::default()
        }],
        store_items: vec![StoreItem {
            id: "store-1".into(),
            name: "alpha".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-store-install-store-1", cx);
    })
    .unwrap();
    assert_eq!(
        bridge.calls(),
        vec!["install_store_server:store-1".to_string()]
    );
}

#[gpui_kit::test]
fn mcp_import_conflict_modal_buttons_apply_selected_strategy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut existing = server("dup", false);
    existing.command = "npx".into();
    let mut discovered = server("dup", false);
    discovered.command = "uvx".into();
    let state = McpPageState {
        servers: vec![existing],
        found: vec![ss_gui_kit::pages::mcp::types::FoundServer {
            agent_id: "claude".into(),
            agent_name: "Claude".into(),
            server: discovered,
            ..Default::default()
        }],
        found_open: true,
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-adopt-claude-dup", cx);
    })
    .unwrap();
    assert!(bridge.calls().is_empty());
    cx.update(|cx| {
        assert_eq!(
            view.read(cx).state.modal,
            Some(McpModalKind::ImportConflict)
        )
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mcp-conflict-library").visible());
        assert!(window.find("mcp-conflict-found").visible());
        window.click("mcp-conflict-replace", cx);
    })
    .unwrap();
    assert_eq!(
        bridge.calls(),
        vec!["import_found_server:claude:dup:Replace".to_string()]
    );
    cx.update(|cx| assert!(view.read(cx).state.modal.is_none()));
}

#[gpui_kit::test]
fn mcp_store_online_toggle_and_try_online_query_the_store(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    *bridge.store_response.borrow_mut() = StoreSearchResponse {
        items: vec![StoreItem {
            id: "online-1".into(),
            name: "online".into(),
            ..Default::default()
        }],
        online_used: true,
        online_error: None,
    };
    let state = McpPageState {
        tab: McpTab::Store,
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-store-try-online", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls(), vec!["query_store::true:60".to_string()]);
    cx.update(|cx| {
        assert!(view.read(cx).state.store_online);
        assert_eq!(view.read(cx).state.store_items[0].id, "online-1");
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-store-online-toggle", cx);
    })
    .unwrap();
    assert_eq!(bridge.calls()[1], "query_store::false:60");
    cx.update(|cx| assert!(!view.read(cx).state.store_online));
}

#[gpui_kit::test]
fn mcp_project_copy_click_writes_the_snippet_to_the_clipboard(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = McpPageState {
        tab: McpTab::Project,
        project_snippets: vec![ProjectSnippet {
            agent_id: "claude".into(),
            agent_name: "Claude".into(),
            content: "{\"mcpServers\":{}}".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, _view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-project-copy", cx);
    })
    .unwrap();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("{\"mcpServers\":{}}")
    );
}

#[gpui_kit::test]
fn mcp_calls_copy_click_writes_the_router_url_to_the_clipboard(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut state = McpPageState {
        tab: McpTab::Calls,
        ..Default::default()
    };
    state.calls.router_status = Some(McpRouterStatus {
        enabled: true,
        port: 8765,
        running: true,
        url: "http://127.0.0.1:8765/mcp".into(),
    });
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-calls-url", cx);
    })
    .unwrap();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("http://127.0.0.1:8765/mcp")
    );
    cx.update(|cx| assert!(view.read(cx).state.calls_copied));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-calls-copy", cx);
    })
    .unwrap();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("http://127.0.0.1:8765/mcp")
    );
}

#[gpui_kit::test]
fn store_install_requires_values_and_target_before_writing(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::mcp::types::{McpAgentTarget, StoreInputSpec};
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let state = McpPageState {
        tab: McpTab::Store,
        agents: vec![McpAgentTarget {
            id: "app".into(),
            name: "App".into(),
            ..Default::default()
        }],
        store_items: vec![StoreItem {
            id: "one".into(),
            name: "demo".into(),
            inputs: vec![StoreInputSpec {
                key: "REGION".into(),
                required: true,
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-store-install-one", cx);
        w.render_frame(cx);
        w.click("mcp-store-install-confirm", cx);
        assert!(view.read(cx).state.store_error.is_some());
        w.click("mcp-store-input-REGION", cx);
        w.input("test", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("mcp-store-install-confirm", cx);
        assert!(bridge.calls().is_empty());
        w.click("mcp-store-agent-app", cx);
        w.click("mcp-store-install-confirm", cx);
    })
    .unwrap();
    let request = bridge.last_install.borrow();
    let request = request.as_ref().unwrap();
    assert_eq!(request.agents, ["app"]);
    assert_eq!(request.values.get("REGION").unwrap(), "test");
}

#[gpui_kit::test]
fn mcp_open_row_copy_endpoint_test_connection_and_disable_tool(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let bridge = Rc::new(RecordingBridge::default());
    let mut alpha = server("alpha", false);
    alpha.args.push("example".into());
    alpha.env.insert("KEY".into(), "private".into());
    let state = McpPageState {
        servers: vec![alpha.clone()],
        ..Default::default()
    };
    let (handle, view) = page_with_bridge(state, &bridge, cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-card-alpha", cx);
        window.render_frame(cx);
        window.click("mcp-detail-copy", cx);
        assert!(view.read(cx).state.endpoint_copied);
        window.click("mcp-detail-probe", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-status-alpha").visible());
        assert!(window.find("mcp-tool-list").visible());
    })
    .unwrap();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("npx example")
    );
    alpha.disabled_tools.push("list".into());
    bridge.delta.borrow_mut().servers = vec![alpha.clone()];
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("mcp-tool-list", cx)
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state.servers[0].disabled_tools, ["list"]));
    alpha.route = true;
    bridge.delta.borrow_mut().servers = vec![alpha];
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mcp-detail-route", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-route-badge-alpha").visible());
    })
    .unwrap();
    assert_eq!(
        &bridge.calls()[..3],
        [
            "check_server:alpha",
            "save_server:alpha:alpha:Replace",
            "save_server:alpha:alpha:Replace"
        ]
    );
}
