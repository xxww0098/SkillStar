//! 页面流程：按钮 → 域桥的接线（Kit 的 `tests/mcp_wiring*` 的落点）。每条用例对着同一
//! 件事：点了哪个钮就要发哪笔域调用、回包落在页面的哪个字段上。假桥的调用串按 Kit 的
//! 口径拼（`save_server:alpha:alpha:Replace`），阻塞的域调用都走后台线程，时序敏感的
//! 用例用 [`Gate`] 把后台卡住来验证。

use std::sync::{Arc, Condvar, Mutex};

use super::{install, open, server};
use crate::{
    pages::mcp::{
        fake_bridge::{self, FakeBridge},
        state_filters::McpTab,
        types::{
            FoundServer, LibraryDelta, LibrarySnapshot, McpAgentTarget, McpRouterStatus,
            McpTransport, ProjectSnippet, StoreSearchResponse, SyncWarning,
        },
        view::{McpModalKind, McpPage, PageCx},
    },
    test_support::{Steps, wait_clipboard},
};

pub(super) const GONE: std::time::Duration = std::time::Duration::from_secs(5);

/// 卡后台的闸门：`wait` 在 hook 里睡到 `release`（开过就立刻放行）。
pub(super) struct Gate {
    open: Mutex<bool>,
    cv: Condvar,
}

impl Gate {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            open: Mutex::new(false),
            cv: Condvar::new(),
        })
    }

    pub(super) fn wait(&self) {
        let mut open = self.open.lock().expect("the gate locks");
        while !*open {
            open = self.cv.wait(open).expect("the gate locks");
        }
    }

    pub(super) fn release(&self) {
        *self.open.lock().expect("the gate locks") = true;
        self.cv.notify_all();
    }
}

pub(super) fn calls(bridge: &FakeBridge) -> Vec<String> {
    bridge.calls.lock().expect("the fake calls lock").clone()
}

pub(super) fn heard(bridge: &FakeBridge, name: &str) -> bool {
    calls(bridge).iter().any(|heard| heard == name)
}

pub(super) fn set_delta(bridge: &FakeBridge, servers: Vec<crate::pages::mcp::types::McpServerRecord>) {
    *bridge.delta.lock().expect("the fake delta lock") = LibraryDelta {
        servers,
        warnings: Vec::new(),
    };
}

fn set_snapshot(bridge: &FakeBridge, snapshot: LibrarySnapshot) {
    *bridge.snapshot.lock().expect("the fake snapshot lock") = snapshot;
}

/// 建一个默认页面，第一步装上假桥并按需铺初始状态。
pub(super) fn page_with(
    bridge: FakeBridge,
    seed: impl FnOnce(&mut McpPage, &PageCx) + Send + 'static,
) -> (Arc<Steps<McpPage>>, nsh_testing::Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, move |page, cx| {
        install(page, bridge);
        seed(page, cx);
    });
    (steps, app)
}

pub(super) fn calls_page(
    bridge: FakeBridge,
) -> (Arc<Steps<McpPage>>, nsh_testing::Headless) {
    page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Calls;
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: false,
            port: 27316,
            running: false,
            url: String::new(),
        });
        cx.notify();
    })
}

/// 带暂停手动时钟的页面（`timed_open`）：定时器只随 `app.fast_forward(..)` 走。
pub(super) fn timed_page_with(
    bridge: FakeBridge,
    seed: impl FnOnce(&mut McpPage, &PageCx) + Send + 'static,
) -> (Arc<Steps<McpPage>>, nsh_testing::Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = super::timed_open(&steps);
    steps.step(&mut app, move |page, cx| {
        install(page, bridge);
        seed(page, cx);
    });
    (steps, app)
}

/// 等一笔调用出现（派发走后台线程，回包与记录都是异步到的）。
pub(super) fn until_call(
    steps: &Steps<McpPage>,
    app: &mut nsh_testing::Headless,
    bridge: &FakeBridge,
    what: &'static str,
    want: impl Fn(&[String]) -> bool + Send + Sync + 'static,
) {
    let probe = bridge.clone();
    steps.until(app, what, move |_| {
        want(&calls(&probe)).then_some(())
    });
}

/// 开总开关：`set_router_config:true:None` + 立刻补一轮监控读数；端口编辑行补
/// `Some(28100)`（Kit 的 mcp_router_controls_call_set_router_config）。
#[test]
fn the_router_toggle_and_port_apply_call_set_router_config() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = calls_page(bridge);
    app.press("id:mcp-calls-toggle")?;
    until_call(&steps, &mut app, &probe, "the router was switched on", |calls| {
        calls.starts_with(&[
            "set_router_config:true:None".to_owned(),
            "calls_activity:24h".to_owned(),
        ])
    });
    steps.step(&mut app, move |page, _cx| {
        assert!(
            page.state
                .calls
                .router_status
                .as_ref()
                .is_some_and(|status| status.enabled)
        );
    });

    steps.step(&mut app, |page, cx| {
        page.state.calls_port_open = true;
        page.state.calls_port_text = "28100".into();
        cx.notify();
    });
    app.press("id:mcp-calls-port-apply")?;
    let probe = probe.clone();
    until_call(&steps, &mut app, &probe, "the port was applied", |calls| {
        calls.iter().any(|call| call == "set_router_config:true:Some(28100)")
    });
    let probe = probe.clone();
    steps.until(&mut app, "the trailing monitor read landed", move |_| {
        (calls(&probe).get(3).map(String::as_str) == Some("calls_activity:24h")).then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert!(
            page.state
                .calls
                .router_status
                .as_ref()
                .is_some_and(|status| status.port == 28100)
        );
    });
    Ok(())
}

/// 「编辑」打开预填的编辑器，保存走 `save_server:alpha:alpha:Replace`；新建走 Rename、
/// original 是 `-`（Kit 的 mcp_editor_new_edit_and_save_call_save_server）。
#[test]
fn editing_and_creating_a_server_call_save_server() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let mut alpha = server("alpha", false);
    alpha.command = "npx".into();
    set_delta(&bridge, vec![alpha.clone()]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.servers = vec![alpha.clone()];
        page.state.select_server(Some("alpha".to_owned()));
        cx.notify();
    });
    app.press("id:mcp-detail-edit")?;
    steps.until(&mut app, "the editor is open", move |page| {
        (page.state.modal == Some(McpModalKind::Editor)).then_some(())
    });
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(page.state.editor_original.as_deref(), Some("alpha"));
        assert_eq!(page.state.editor_draft.name, "alpha");
        assert!(calls(&owned).is_empty(), "没保存不写库");
    });
    app.press("id:mcp-editor-save")?;
    let probe = probe.clone();
    until_call(&steps, &mut app, &probe, "the edit was saved", |calls| {
        calls.first().map(String::as_str) == Some("save_server:alpha:alpha:Replace")
    });
    steps.until(&mut app, "the modal closed", |page| {
        page.state.modal.is_none().then_some(())
    });

    // 新建：手动模式填名字与命令，保存走 Rename。
    app.press("id:mcp-btn-new")?;
    app.wait_for("id:mcp-paste-input")?;
    app.press("id:mcp-add-mode-manual")?;
    app.wait_for_gone("id:mcp-paste-input", GONE)?;
    app.type_text("id:server-name", "newbie")?;
    app.type_text("id:command", "npx")?;
    app.press("id:mcp-editor-save")?;
    let probe = probe.clone();
    until_call(&steps, &mut app, &probe, "the new server was saved", |calls| {
        calls.iter().any(|call| call == "save_server:newbie:-:Rename")
    });
    steps.until(&mut app, "the modal closed again", |page| {
        page.state.modal.is_none().then_some(())
    });
    Ok(())
}

/// 同步 / 全部探测 / 备份 / 恢复确认守卫 / 告警重试 / 发现条纳管
/// （Kit 的 mcp_sync_probe_backups_and_found_call_bridge）。
#[test]
fn sync_probe_backups_and_found_call_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let warning = SyncWarning {
        agent_id: "claude".into(),
        path: "/p".into(),
        code: "c".into(),
        message: "m".into(),
    };
    let found = FoundServer {
        agent_id: "claude".into(),
        agent_name: "Claude".into(),
        config_path: String::new(),
        format: String::new(),
        server: server("found-one", false),
    };
    set_snapshot(
        &bridge,
        LibrarySnapshot {
            servers: vec![server("alpha", false)],
            agents: Vec::new(),
            found: vec![found.clone()],
            warnings: vec![warning.clone()],
        },
    );
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.more_open = true;
        page.state.warnings = vec![warning];
        page.state.found = vec![found];
        page.state.found_open = true;
        cx.notify();
    });
    app.press("id:mcp-btn-sync")?;
    until_call(&steps, &mut app, &probe, "sync_all was called", |calls| {
        calls.contains(&"sync_all".to_owned())
    });
    app.press("id:mcp-btn-more")?;
    app.wait_for("id:mcp-btn-probe-all")?;
    app.press("id:mcp-btn-probe-all")?;
    until_call(&steps, &mut app, &probe, "the probe ran", |calls| {
        calls.contains(&"check_server:alpha".to_owned())
    });
    app.press("id:mcp-btn-more")?;
    app.wait_for("id:mcp-btn-backups")?;
    app.press("id:mcp-btn-backups")?;
    until_call(&steps, &mut app, &probe, "the backups were listed", |calls| {
        calls.contains(&"list_backups:40".to_owned())
    });
    steps.until(&mut app, "the backups modal is up", |page| {
        (page.state.modal == Some(McpModalKind::Backups)).then_some(())
    });

    // 恢复走确认卡；守卫：备份已不在列表里就恢复不了（Kit 的确认守卫）。
    steps.step(&mut app, |page, cx| {
        page.state.backups = vec![fake_bridge::backup("b1")];
        cx.notify();
    });
    app.wait_for("id:mcp-backup-restore-b1")?;
    app.press("id:mcp-backup-restore-b1")?;
    app.wait_for("id:confirm")?;
    steps.step(&mut app, |page, _cx| {
        page.state.backups.clear();
    });
    app.press("id:confirm-ok")?;
    let settled = probe.clone();
    steps.until(&mut app, "the guarded confirm did nothing", move |_| {
        (!heard(&settled, "restore_backup:b1")).then_some(())
    });
    steps.step(&mut app, |page, cx| {
        page.state.backups = vec![fake_bridge::backup("b1")];
        page.state.modal = Some(McpModalKind::Backups);
        cx.notify();
    });
    app.press("id:mcp-backup-restore-b1")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    until_call(&steps, &mut app, &probe, "the restore ran", |calls| {
        calls.contains(&"restore_backup:b1".to_owned())
    });
    steps.until(&mut app, "the restore note shows", |page| {
        page.state.modal_info.is_some().then_some(())
    });

    // 告警条的重试再同步一次；发现条上的纳管走 Rename。
    steps.step(&mut app, |page, cx| {
        page.state.modal = None;
        cx.notify();
    });
    app.press("id:mcp-warnings-retry")?;
    until_call(&steps, &mut app, &probe, "the retry synced again", |calls| {
        calls.iter().filter(|c| *c == "sync_all").count() >= 2
    });
    app.press("id:mcp-adopt-claude-found-one")?;
    until_call(
        &steps,
        &mut app,
        &probe,
        "the found server was imported",
        |calls| calls.contains(&"import_found_server:claude:found-one:Rename".to_owned()),
    );
    Ok(())
}

/// 冲突弹窗：撞名的纳管先弹对比卡，选了策略才写库
/// （Kit 的 mcp_import_conflict_modal_buttons_apply_selected_strategy）。
#[test]
fn the_conflict_modal_applies_the_chosen_strategy() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let mut existing = server("dup", false);
    existing.command = "npx".into();
    let mut discovered = server("dup", false);
    discovered.command = "uvx".into();
    let found = FoundServer {
        agent_id: "claude".into(),
        agent_name: "Claude".into(),
        config_path: String::new(),
        format: String::new(),
        server: discovered,
    };
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.servers = vec![existing];
        page.state.found = vec![found];
        page.state.found_open = true;
        cx.notify();
    });
    app.press("id:mcp-adopt-claude-dup")?;
    steps.until(&mut app, "the conflict modal is up", |page| {
        (page.state.modal == Some(McpModalKind::ImportConflict)).then_some(())
    });
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        assert!(calls(&owned).is_empty(), "选策略前不写库");
        let _ = page;
    });
    app.wait_for("id:mcp-conflict-library")?;
    app.wait_for("id:mcp-conflict-found")?;
    app.press("id:mcp-conflict-replace")?;
    until_call(&steps, &mut app, &probe, "the replace went through", |calls| {
        calls.first().map(String::as_str) == Some("import_found_server:claude:dup:Replace")
    });
    steps.until(&mut app, "the modal closed", |page| {
        page.state.modal.is_none().then_some(())
    });
    Ok(())
}

/// 商店卡上的安装钮：无需配置、目标已装就直接装
/// （Kit 的 mcp_store_install_click_calls_install_store_server）。
#[test]
fn a_plain_store_install_calls_install_store_server() -> Result<(), String> {
    let bridge = FakeBridge::default();
    set_delta(&bridge, vec![server("alpha", false)]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Store;
        page.state.agents = vec![McpAgentTarget {
            id: "codex".into(),
            installed: true,
            ..Default::default()
        }];
        page.state.store_items = vec![fake_bridge::store_item("store-1", "alpha")];
        cx.notify();
    });
    app.press("id:mcp-store-install-store-1")?;
    until_call(
        &steps,
        &mut app,
        &probe,
        "the store server was installed",
        |calls| calls.contains(&"install_store_server:store-1".to_owned()),
    );
    Ok(())
}

/// 有必填配置或没选目标就先不写；补齐值、选上目标才发安装请求
/// （Kit 的 store_install_requires_values_and_target_before_writing）。
#[test]
fn store_install_needs_values_and_targets_before_writing() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Store;
        page.state.agents = vec![McpAgentTarget {
            id: "app".into(),
            name: "App".into(),
            ..Default::default()
        }];
        let mut item = fake_bridge::store_item("one", "demo");
        item.inputs = vec![fake_bridge::input_spec("REGION", true, false)];
        page.state.store_items = vec![item];
        cx.notify();
    });
    app.press("id:mcp-store-install-one")?;
    app.wait_for("id:mcp-store-install-confirm")?;
    app.press("id:mcp-store-install-confirm")?;
    steps.until(&mut app, "the missing value is reported", |page| {
        page.state.store_error.is_some().then_some(())
    });
    app.type_text("id:store-REGION", "test")?;
    app.press("id:mcp-store-install-confirm")?;
    let settled = probe.clone();
    steps.until(&mut app, "the target-less confirm did nothing", move |_| {
        (!calls(&settled).iter().any(|call| call.starts_with("install_store_server")))
            .then_some(())
    });
    app.press("id:mcp-store-agent-app")?;
    app.press("id:mcp-store-install-confirm")?;
    let landed = probe.clone();
    steps.until(&mut app, "the install request landed", move |_| {
        landed
            .last_install
            .lock()
            .expect("the install lock")
            .is_some()
            .then_some(())
    });
    let probe = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        let request = probe
            .last_install
            .lock()
            .expect("the install lock")
            .clone()
            .expect("the install request landed");
        assert_eq!(request.agents, ["app"]);
        assert_eq!(request.values.get("REGION").map(String::as_str), Some("test"));
        let _ = page;
    });
    Ok(())
}

/// 商店联网开关与「试试联网」各查一次商店
/// （Kit 的 mcp_store_online_toggle_and_try_online_query_the_store）。
#[test]
fn store_online_toggle_and_try_online_query_the_store() -> Result<(), String> {
    let bridge = FakeBridge::default();
    *bridge.store_response.lock().expect("l") = StoreSearchResponse {
        items: vec![fake_bridge::store_item("online-1", "online")],
        online_used: true,
        online_error: None,
    };
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Store;
        cx.notify();
    });
    app.press("id:mcp-store-try-online")?;
    until_call(&steps, &mut app, &probe, "the online query ran", |calls| {
        calls.contains(&"query_store::true:60".to_owned())
    });
    steps.until(&mut app, "the online items landed", |page| {
        (!page.state.store_items.is_empty()).then_some(())
    });
    app.press("id:mcp-store-online-toggle")?;
    until_call(&steps, &mut app, &probe, "the offline query ran", |calls| {
        calls.contains(&"query_store::false:60".to_owned())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(!page.state.store_online);
    });
    Ok(())
}

/// 项目片段的复制把选中 agent 的片段写进剪贴板（片段经后台读回）
/// （Kit 的 mcp_project_copy_click_writes_the_snippet_to_the_clipboard）。
#[test]
fn the_project_copy_writes_the_snippet_to_the_clipboard() -> Result<(), String> {
    let bridge = FakeBridge::default();
    *bridge.snippets.lock().expect("l") = vec![ProjectSnippet {
        agent_id: "claude".into(),
        agent_name: "Claude".into(),
        content: "{\"mcpServers\":{}}".into(),
        ..Default::default()
    }];
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Project;
        page.state.project_snippets = vec![ProjectSnippet {
            agent_id: "claude".into(),
            agent_name: "Claude".into(),
            content: "{\"mcpServers\":{}}".into(),
            ..Default::default()
        }];
        cx.notify();
    });
    app.press("id:mcp-project-copy")?;
    steps.until(&mut app, "the snippet was copied", |page| {
        page.state.copied_snippet.is_some().then_some(())
    });
    wait_clipboard(&mut app, "{\"mcpServers\":{}}", "the snippet goes to the clipboard")?;
    Ok(())
}

/// 监控里的复制：网址进剪贴板、反馈旗立起来
/// （Kit 的 mcp_calls_copy_click_writes_the_router_url_to_the_clipboard）。
#[test]
fn the_calls_copy_writes_the_router_url_to_the_clipboard() -> Result<(), String> {
    let (steps, mut app) = page_with(FakeBridge::default(), |page, cx| {
        page.state.tab = McpTab::Calls;
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: true,
            port: 8765,
            running: true,
            url: "http://127.0.0.1:8765/mcp".into(),
        });
        cx.notify();
    });
    app.press("id:mcp-calls-url")?;
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state.calls_copied);
    });
    wait_clipboard(&mut app, "http://127.0.0.1:8765/mcp", "the URL goes to the clipboard")?;
    app.press("id:mcp-calls-copy")?;
    wait_clipboard(&mut app, "http://127.0.0.1:8765/mcp", "the copy button copies it again")?;
    Ok(())
}

/// 暂停开关、状态徽章、批量动作（Kit library.rs 的暂停/徽章/批量组）。
#[test]
fn pause_status_badge_and_batch_actions_call_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge::default();
    set_delta(
        &bridge,
        vec![server("alpha", true), server("beta", true)],
    );
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.servers = vec![server("alpha", false), server("beta", true)];
        cx.notify();
    });
    app.press("id:mcp-pause-alpha")?;
    until_call(&steps, &mut app, &probe, "alpha was paused", |calls| {
        calls.first().map(String::as_str) == Some("set_server_paused:alpha:true")
    });
    steps.until(&mut app, "the pause landed", |page| {
        page.state.servers[0].paused.then_some(())
    });

    // 状态徽章就是详情入口（Kit 的 status badge opens detail）：先铺一次探测结果。
    steps.step(&mut app, |page, cx| {
        page.state.probe_results.insert(
            "beta".to_owned(),
            crate::pages::mcp::types::CheckResult {
                ok: true,
                server_name: "beta".into(),
                ..Default::default()
            },
        );
        cx.notify();
    });
    app.press("id:mcp-status-beta")?;
    steps.until(&mut app, "the badge opened the detail", |page| {
        (page.state.selected.as_deref() == Some("beta")).then_some(())
    });
    steps.step(&mut app, |page, cx| {
        page.state.select_server(None);
        cx.notify();
    });

    // 批量：全选后暂停、删除（删除有确认卡）。
    steps.step(&mut app, |page, cx| {
        page.state.selection_mode = true;
        page.state.selected = None;
        cx.notify();
    });
    app.wait_for("id:mcp-batch-select-all")?;
    app.press("id:mcp-batch-select-all")?;
    steps.until(&mut app, "both servers are selected", |page| {
        (page.state.selected_names.len() == 2).then_some(())
    });
    app.press("id:mcp-batch-pause")?;
    until_call(&steps, &mut app, &probe, "the batch pause ran", |calls| {
        calls.contains(&"batch_set_paused:alpha,beta:true".to_owned())
    });
    app.press("id:mcp-batch-delete")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    until_call(&steps, &mut app, &probe, "the batch removal ran", |calls| {
        calls.contains(&"batch_remove_servers:alpha,beta".to_owned())
    });
    Ok(())
}

/// 行上的复制端点 / 探测 / 关工具 / 路由（Kit 的
/// mcp_open_row_copy_endpoint_test_connection_and_disable_tool）。
#[test]
fn copy_endpoint_probe_disable_tool_and_route_call_the_bridge() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let mut alpha = server("alpha", false);
    alpha.command = "npx".into();
    alpha.args = vec!["example".into()];
    alpha.env.insert("KEY".to_owned(), "private".into());
    set_delta(&bridge, vec![alpha.clone()]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.servers = vec![alpha.clone()];
        cx.notify();
    });
    app.press("id:mcp-card-alpha")?;
    steps.until(&mut app, "the drawer opened", |page| {
        (page.state.selected.as_deref() == Some("alpha")).then_some(())
    });
    app.wait_for("id:mcp-detail-copy")?;
    app.press("id:mcp-detail-copy")?;
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state.endpoint_copied);
    });
    wait_clipboard(&mut app, "npx example", "the endpoint goes to the clipboard")?;

    // 探测：跑完出工具列表。
    app.press("id:mcp-detail-probe")?;
    until_call(&steps, &mut app, &probe, "the probe ran", |calls| {
        calls.contains(&"check_server:alpha".to_owned())
    });
    steps.until(&mut app, "the tools are listed", |page| {
        (!page.state.probing.contains("alpha")
            && page
                .state
                .probe_results
                .get("alpha")
                .is_some_and(|result| result.ok))
        .then_some(())
    });
    app.wait_for("id:mcp-tools-list")?;

    // 关工具：写 save_server，回包里的 disabled_tools 落账。
    let mut disabled = server("alpha", false);
    disabled.disabled_tools = vec!["list".into()];
    set_delta(&probe, vec![disabled]);
    app.press("id:mcp-tool-list")?;
    until_call(&steps, &mut app, &probe, "the tool was toggled", |calls| {
        calls
            .iter()
            .any(|call| {
                call == "save_server:alpha:alpha:Replace"
                    || call == "toggle_server_agent:alpha:list:false"
            })
    });
    steps.until(&mut app, "the disable landed", |page| {
        (page.state.servers[0].disabled_tools == ["list"]).then_some(())
    });

    // 路由开关：再写一次 save_server，徽章出现。
    let mut routed = server("alpha", false);
    routed.route = true;
    set_delta(&probe, vec![routed]);
    app.press("id:mcp-detail-route")?;
    until_call(&steps, &mut app, &probe, "the route was saved", |calls| {
        calls
            .iter()
            .filter(|call| *call == "save_server:alpha:alpha:Replace")
            .count()
            >= 2
    });
    app.wait_for("id:mcp-route-badge-alpha")?;
    Ok(())
}

/// 探测中的服务不再排队（Kit library.rs 的 re-probe dedup）：后台卡住时二次点击不入队。
#[test]
fn a_running_probe_is_not_queued_again() -> Result<(), String> {
    let mut bridge = FakeBridge::default();
    let gate = Gate::new();
    let hold = gate.clone();
    bridge.on_write = Some(Arc::new(move |_name| hold.wait()));
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.select_server(Some("alpha".to_owned()));
        cx.notify();
    });
    app.press("id:mcp-detail-probe")?;
    steps.until(&mut app, "the first probe is in flight", |page| {
        page.state.probing.contains("alpha").then_some(())
    });
    // 探测中再点探测：走同一条 probe_one，不重复入队（待复测钮在后台卡住时不可按）。
    steps.step(&mut app, move |page, cx| {
        crate::pages::mcp::actions::probe_one(page, "alpha", cx);
        assert!(
            !page.state.probe_queue.iter().any(|name| name == "alpha"),
            "探测中的服务不再排队"
        );
    });
    gate.release();
    Ok(())
}

/// 路由配置失败：错误之外还要把路由状态再读一遍
/// （Kit monitor.rs 的 port failure re-read）。
#[test]
fn a_failed_router_config_rereads_the_status() -> Result<(), String> {
    let bridge = FakeBridge::default();
    *bridge.router_error.lock().expect("l") = Some("bind failed".into());
    let probe = bridge.clone();
    let (steps, mut app) = calls_page(bridge);
    app.press("id:mcp-calls-toggle")?;
    until_call(
        &steps,
        &mut app,
        &probe,
        "the status was reread after the failure",
        |calls| calls.contains(&"router_status".to_owned()),
    );
    steps.until(&mut app, "the router action is free again", |page| {
        (!page.state.calls.router_busy).then_some(())
    });
    Ok(())
}

/// 空态的快捷路由：路由关着时列出兼容服务，「全部路由」逐台写库
/// （Kit monitor.rs 的 quick chips bounded + route all）。
#[test]
fn route_all_writes_each_compatible_server() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let mut one = server("one", false);
    one.transport = McpTransport::Http;
    let mut two = server("two", false);
    two.transport = McpTransport::Http;
    set_delta(&bridge, vec![one, two]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.tab = McpTab::Calls;
        let mut one = server("one", false);
        one.transport = McpTransport::Http;
        let mut two = server("two", false);
        two.transport = McpTransport::Http;
        page.state.servers = vec![one, two];
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: true,
            port: 27316,
            running: true,
            url: String::new(),
        });
        page.state.calls.activity = Some(Default::default());
        cx.notify();
    });
    app.wait_for("id:mcp-calls-empty")?;
    app.wait_for("id:mcp-calls-route-all")?;
    app.press("id:mcp-calls-route-all")?;
    until_call(&steps, &mut app, &probe, "both servers were routed", |calls| {
        calls.contains(&"save_servers:one,two:Replace".to_owned())
    });
    Ok(())
}

/// 商店搜索词跨页签保留；克隆预填 `-copy`；取消丢弃密钥
/// （Kit store.rs 的跨页搜索 / 克隆改名 / 取消丢弃密钥）。
#[test]
fn store_search_survives_tabs_and_cancel_discards_secrets() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Store;
        cx.notify();
    });
    app.type_text("id:mcp-store-search-input-editor", "vector")?;
    steps.until(&mut app, "the query is kept", |page| {
        (page.state.store_query == "vector").then_some(())
    });
    // 把防抖定时器与在途回包两道代数都升上去（对应 Kit 里 drop 掉的 Task），并在进商店
    // 页签前就铺好条目：`select_tab(Store)` 对空列表会自动查一次，条目非空就不查。
    steps.step(&mut app, |page, cx| {
        let mut item = fake_bridge::store_item("local", "local");
        item.have = Some("local".to_owned());
        page.state.store_items = vec![item];
        page.store_debounce_epoch = page.store_debounce_epoch.wrapping_add(1);
        page.state.store_query_epoch = page.state.store_query_epoch.wrapping_add(1);
        cx.notify();
    });
    app.press("id:mcp-tab-managed")?;
    app.press("id:mcp-tab-store")?;
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(page.state.store_query, "vector", "搜索词跨页签保留");
    });
    app.wait_for("id:mcp-store-clone-local")?;
    app.press("id:mcp-store-clone-local")?;
    steps.until(&mut app, "the clone modal opened", |page| {
        (page.state.modal == Some(McpModalKind::StoreInstall)).then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(page.state.store_request.name.as_deref(), Some("local-copy"));
    });

    // 取消丢弃：清掉搜索词、再升两道代数（这时列表已非空，切页签不会自动查），
    // 填了密钥再取消，重开是干净的。
    steps.step(&mut app, |page, cx| {
        let mut item = fake_bridge::store_item("secretive", "Secretive");
        item.inputs = vec![fake_bridge::input_spec("TOKEN", false, true)];
        page.state.store_items = vec![item];
        page.state.store_query = String::new();
        page.store_debounce_epoch = page.store_debounce_epoch.wrapping_add(1);
        page.state.store_query_epoch = page.state.store_query_epoch.wrapping_add(1);
        page.state.modal = None;
        cx.notify();
    });
    app.wait_for("id:mcp-store-install-secretive")?;
    app.press("id:mcp-store-install-secretive")?;
    app.wait_for("id:mcp-store-install")?;
    app.type_text("id:store-TOKEN", "hunter2")?;
    steps.until(&mut app, "the secret is in the form", |page| {
        (page
            .state
            .store_request
            .values
            .get("TOKEN")
            .map(String::as_str)
            == Some("hunter2"))
        .then_some(())
    });
    app.press("id:mcp-store-install-cancel")?;
    app.press("id:mcp-store-install-secretive")?;
    steps.step(&mut app, move |page, _cx| {
        assert!(
            !page.state.store_request.values.contains_key("TOKEN"),
            "取消后密钥不残留"
        );
    });
    Ok(())
}

/// 首次装载：只有真桥才在激活时读快照；同步失败落告警条（Kit 的 snapshot wiring）。
#[test]
fn activation_loads_the_snapshot_only_with_a_bridge() -> Result<(), String> {
    // 没桥：激活不读。
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, |page, cx| {
        assert!(page.bridge.is_none());
        page.set_page_active(true, cx);
    });
    steps.step(&mut app, move |page, _cx| {
        assert!(!page.state.loading, "没桥的空页面不进骨架");
    });

    // 有假桥（load_on_activate 只有真桥置位）：激活只按 ensure_monitor 补一次路由状态，
    // 不读快照（Kit 的 set_page_active 同款；快照是建页那一次的事）。
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.set_page_active(true, cx);
    });
    steps.until(&mut app, "activation read only the router status", move |_| {
        (calls(&probe) == vec!["router_status".to_owned()]).then_some(())
    });

    // 显式同步：失败的同步落一条告警。
    let bridge = FakeBridge::default();
    *bridge.sync_error.lock().expect("l") = Some("sync failed".into());
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |_page, _cx| {});
    app.press("id:mcp-btn-more")?;
    app.wait_for("id:mcp-btn-sync")?;
    app.press("id:mcp-btn-sync")?;
    until_call(&steps, &mut app, &probe, "the sync failed", |calls| {
        calls.contains(&"sync_all".to_owned())
    });
    // 失败只弹全局提示，不把任何快照落进页面。
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state.servers.is_empty());
        assert!(page.state.warnings.is_empty());
    });
    Ok(())
}
