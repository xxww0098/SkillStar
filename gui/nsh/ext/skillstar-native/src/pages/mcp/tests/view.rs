//! 画出来的样子（Kit 的 `tests/mcp_page.rs` 的落点）：tab 切换、受管列表、暂停切换、
//! 骨架与空态、详情抽屉、监控三态、弹窗四张、横幅、批量条。可见与否都问
//! `!hidden && !clipped`（滚出视口的行还在布局树里），几何在 `wait_for` 落定后量。

use std::sync::Arc;

use nsh_core::Point;
use nsh_engine::Points;
use nsh_testing::Headless;

use super::open;
use crate::{
    pages::mcp::{
        state_filters::{McpTab, SortOrder},
        types::{
            BackupEntry, ConflictStrategy, FoundServer, McpActivity, McpAgentTarget,
            McpPeriod, McpRouterStatus, McpServerRecord, McpToolActivity, ProjectSnippet,
            StoreInputSpec, StoreInstallRequest, StoreItem, SyncWarning,
        },
        view::{McpModalKind, McpPage, PageCx},
    },
    test_support::Steps,
};

const GONE: std::time::Duration = std::time::Duration::from_secs(5);

/// 不装域桥的裸页面（Kit 的 UI 用例都建 `McpPage::new(state)`）：动作在本页本地落。
pub(super) fn page_only(
    seed: impl FnOnce(&mut McpPage, &PageCx) + Send + 'static,
) -> (Arc<Steps<McpPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, move |page, cx| {
        seed(page, cx);
    });
    (steps, app)
}

pub(super) fn server(name: &str, paused: bool) -> McpServerRecord {
    McpServerRecord {
        name: name.into(),
        paused,
        agents: vec!["claude".into()],
        ..Default::default()
    }
}

/// 元素在屏上：有布局、没被藏、没被裁。
pub(super) fn showing(app: &Headless, selector: &str) -> bool {
    app.screen()
        .layout(selector)
        .expect("layout query works")
        .is_some_and(|view| !view.hidden && !view.clipped)
}

fn height(app: &Headless, selector: &str) -> f32 {
    app.screen()
        .layout(selector)
        .expect("layout query works")
        .unwrap_or_else(|| panic!("{selector} is on screen"))
        .bounds
        .size
        .height
        .0
}

fn agent(id: &str, installed: bool, no_remote: bool) -> McpAgentTarget {
    McpAgentTarget {
        id: id.into(),
        name: id.into(),
        installed,
        no_remote,
        ..Default::default()
    }
}

/// tab、受管列表、暂停切换（Kit 的 mcp_page_tabs_managed_list_and_pause_toggle）。
#[test]
fn tabs_managed_list_and_pause_toggle() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false), server("beta", true)];
        cx.notify();
    });
    app.wait_for("id:mcp-workbench")?;
    app.wait_for("id:mcp-tabs")?;
    app.wait_for("id:mcp-tab-managed")?;
    app.wait_for("id:mcp-library-list")?;
    app.wait_for("id:mcp-card-alpha")?;
    assert!(showing(&app, "id:mcp-card-alpha"));
    assert!((height(&app, "id:mcp-card-alpha") - 68.).abs() < 0.5, "服务行高 68");
    assert!(showing(&app, "id:mcp-status-beta"), "暂停徽章就是状态徽章");
    app.press("id:mcp-tab-store")?;
    steps.until(&mut app, "the store tab is on", |page| {
        (page.state.tab == McpTab::Store).then_some(())
    });
    app.wait_for("id:mcp-store-view")?;
    app.wait_for("id:mcp-store-filters")?;
    app.press("id:mcp-tab-managed")?;
    steps.until(&mut app, "back on the managed tab", |page| {
        (page.state.tab == McpTab::Managed).then_some(())
    });
    app.press("id:mcp-pause-alpha")?;
    steps.until(&mut app, "alpha is paused", |page| {
        page.state.servers[0].paused.then_some(())
    });
    Ok(())
}

/// 骨架与空态（Kit 的 mcp_page_skeleton_and_empty_states）。
#[test]
fn skeleton_and_empty_states() -> Result<(), String> {
    let (steps, mut app) = page_only(|_page, _cx| {});
    app.wait_for("id:mcp-empty-state")?;
    app.wait_for("id:mcp-empty-new")?;
    app.wait_for("id:mcp-empty-store")?;
    assert!(!showing(&app, "id:mcp-library-skeleton"));

    steps.step(&mut app, |page, cx| {
        page.state.loading = true;
        cx.notify();
    });
    app.wait_for("id:mcp-library-skeleton")?;
    app.wait_for("id:mcp-skel-0-icon")?;
    app.wait_for("id:mcp-skel-0-name")?;
    app.wait_for("id:mcp-skel-0-cmd")?;
    app.wait_for("id:mcp-skel-0-switch")?;
    app.wait_for("id:mcp-skel-4-switch")?;
    assert!(!showing(&app, "id:mcp-skel-5"), "骨架只画五行");
    assert!((height(&app, "id:mcp-skel-0") - 68.).abs() < 0.5);

    steps.step(&mut app, |page, cx| {
        page.state.loading = false;
        page.state.tab = McpTab::Store;
        cx.notify();
    });
    app.wait_for("id:mcp-store-empty")?;
    steps.step(&mut app, |page, cx| {
        page.state.store_loading = true;
        cx.notify();
    });
    app.wait_for("id:mcp-store-skeletons")?;
    app.wait_for("id:mcp-store-skel-0-avatar")?;
    app.wait_for("id:mcp-store-skel-0-d1")?;
    app.wait_for("id:mcp-store-skel-0-cta")?;
    assert!((height(&app, "id:mcp-store-skel-0") - 156.).abs() < 0.5);
    Ok(())
}

/// 详情抽屉：暂停开关、智能体行、关闭（Kit 的 mcp_page_detail_drawer_opens_and_closes）。
#[test]
fn the_detail_drawer_opens_and_closes() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.select_server(Some("alpha".to_owned()));
        page.state.agents = vec![agent("claude", true, false)];
        cx.notify();
    });
    app.wait_for("id:mcp-detail-drawer")?;
    app.wait_for("id:mcp-detail-pause-toggle")?;
    app.wait_for("id:mcp-agent-all-on")?;
    app.wait_for("id:mcp-agent-all-off")?;
    app.wait_for("id:mcp-agent-search")?;
    app.wait_for("id:mcp-agent-scope-installed")?;
    // 抽屉面宽 328：nsh 的 chrome::detail 轨道是详情列（一张卡 + 一个 gap = 352），两侧
    // 各留 SKILL_SCROLL_PT(12) 内边距，里面 w_full 的抽屉面正好 328 —— 与 Kit 量的 328
    // 同值（Kit 是独立常量，这里是详情列减内边距的自然结果）。
    let drawer = app
        .screen()
        .layout("id:mcp-detail-drawer")?
        .expect("the drawer is on screen");
    let drawer_w = crate::layout::DETAIL_COLUMN_W - 2.0 * crate::layout::SKILL_SCROLL_PT;
    assert!(
        (drawer.bounds.size.width.0 - drawer_w).abs() < 0.5,
        "抽屉宽 328（详情列 352 减两侧内边距；Kit 同值）"
    );
    app.press("id:mcp-detail-pause-toggle")?;
    steps.until(&mut app, "alpha is paused from the drawer", |page| {
        page.state.servers[0].paused.then_some(())
    });
    app.press("id:mcp-detail-close")?;
    steps.until(&mut app, "the drawer closed", |page| {
        page.state.selected.is_none().then_some(())
    });
    Ok(())
}

/// 顶栏与更多菜单（Kit 的 mcp_page_toolbar_and_more_menu）。
#[test]
fn the_toolbar_and_more_menu() -> Result<(), String> {
    let (steps, mut app) = page_only(|_page, _cx| {});
    app.wait_for("id:mcp-search-input")?;
    app.wait_for("id:mcp-btn-new")?;
    app.wait_for("id:mcp-btn-more")?;
    app.press("id:mcp-btn-more")?;
    steps.until(&mut app, "the menu is open", |page| {
        page.state.more_open.then_some(())
    });
    app.wait_for("id:mcp-more-menu")?;
    app.wait_for("id:mcp-btn-sync")?;
    app.wait_for("id:mcp-btn-probe-all")?;
    app.wait_for("id:mcp-sort-toggle")?;
    app.wait_for("id:mcp-select-toggle")?;
    app.wait_for("id:mcp-btn-backups")?;
    app.press("id:mcp-sort-toggle")?;
    steps.until(&mut app, "the sort flipped and the menu closed", |page| {
        (page.state.sort_order == SortOrder::Desc && !page.state.more_open).then_some(())
    });
    Ok(())
}

/// 监控页签的空态、快捷路由、读数、展开与骨架
/// （Kit 的 mcp_page_calls_tab_empty_and_activity_states）。
#[test]
fn calls_tab_empty_activity_and_skeleton() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Calls;
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: false,
            port: 27316,
            running: false,
            url: "http://127.0.0.1:27316/mcp".into(),
        });
        cx.notify();
    });
    app.wait_for("id:mcp-calls-view")?;
    app.wait_for("id:mcp-calls-empty")?;
    app.wait_for("id:mcp-calls-enable-router")?;
    app.wait_for("id:mcp-calls-period-24h")?;
    app.wait_for("id:mcp-calls-status")?;
    app.wait_for("id:mcp-calls-state")?;
    app.wait_for("id:mcp-calls-copy")?;
    app.wait_for("id:mcp-calls-url")?;
    app.wait_for("id:mcp-calls-port-toggle")?;
    app.wait_for("id:mcp-calls-toggle")?;
    app.press("id:mcp-calls-port-toggle")?;
    steps.until(&mut app, "the port row opened", |page| {
        page.state.calls_port_open.then_some(())
    });

    // 路由开着、读数为零：快捷路由与「全部路由」。
    steps.step(&mut app, |page, cx| {
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: true,
            port: 27316,
            running: true,
            url: String::new(),
        });
        page.state.calls.activity = Some(McpActivity::default());
        page.state.servers = vec![server("routesrv", false)];
        cx.notify();
    });
    app.wait_for("id:mcp-calls-route-all")?;
    app.wait_for("id:mcp-calls-quick-route-routesrv")?;

    // 有读数：统计、柱图（0 / 60 / 30 与失败叠条 6）、服务条、失败历史。
    steps.step(&mut app, |page, cx| {
        page.state.calls.activity = Some(McpActivity {
            calls: 15.,
            series: vec![0., 10., 5.],
            failed_series: vec![0., 1., 0.],
            servers: vec![super::super::types::McpServerActivity {
                name: "srv".into(),
                calls: 5.,
                failed: 1.,
                p95_ms: 12.,
                tools: vec![McpToolActivity {
                    name: "run".into(),
                    calls: 5.,
                    failed: 1.,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            failures: vec![super::super::types::McpFailure {
                server: "srv".into(),
                tool: "run".into(),
                error: "boom".into(),
                count: 1.,
                ..Default::default()
            }],
            ..Default::default()
        });
        cx.notify();
    });
    app.wait_for("id:mcp-calls-stat-calls")?;
    app.wait_for("id:mcp-calls-series")?;
    app.wait_for("id:mcp-calls-bar-1")?;
    // 零桶的柱是 0 高：nsh 的布局树不收零尺寸叶子，树上看不到它（Kit 里量到 0 高）。
    assert!(!showing(&app, "id:mcp-calls-bar-0"), "零桶没有柱");
    assert!((height(&app, "id:mcp-calls-bar-1") - 60.).abs() < 0.5);
    assert!((height(&app, "id:mcp-calls-failed-1") - 6.).abs() < 0.5);
    assert!((height(&app, "id:mcp-calls-bar-2") - 30.).abs() < 0.5);
    let track = app.screen().layout("id:mcp-calls-track-srv")?;
    let track = track.expect("the track is on screen");
    assert!(track.bounds.size.width.0 > 200., "服务条比图标宽");
    let share = app
        .screen()
        .layout("id:mcp-calls-share-srv")?
        .expect("the share bar is on screen");
    assert!((share.bounds.size.width.0 - track.bounds.size.width.0).abs() < 0.5);
    app.wait_for("id:mcp-calls-failures")?;
    app.wait_for("id:mcp-calls-server-srv")?;
    app.wait_for("id:mcp-calls-failure-0")?;
    app.press("id:mcp-calls-server-srv")?;
    app.wait_for("id:mcp-calls-tool-srv-run")?;
    app.press("id:mcp-calls-failure-0")?;
    app.wait_for("id:mcp-calls-history-0")?;
    app.press("id:mcp-calls-period-7d")?;
    steps.until(&mut app, "the period switched", |page| {
        (page.state.calls.period == McpPeriod::Week7d).then_some(())
    });

    // 读数挂起：骨架。
    steps.step(&mut app, |page, cx| {
        page.state.calls.activity = None;
        page.state.calls.activity_loading = true;
        cx.notify();
    });
    app.wait_for("id:mcp-calls-skeleton")?;
    app.wait_for("id:mcp-calls-skel-head")?;
    app.wait_for("id:mcp-calls-skel-body")?;
    app.wait_for("id:mcp-calls-skel-series")?;
    Ok(())
}

/// 项目页签：片段胶囊、复制、空态跳转
/// （Kit 的 mcp_page_project_tab_lists_snippets_and_empty_state）。
#[test]
fn the_project_tab_lists_snippets_and_empty_state() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Project;
        page.state.project_snippets = vec![
            ProjectSnippet {
                agent_id: "claude".into(),
                agent_name: "Claude".into(),
                content: "{".into(),
                ..Default::default()
            },
            ProjectSnippet {
                agent_id: "gemini".into(),
                agent_name: "Gemini".into(),
                content: "x".into(),
                ..Default::default()
            },
        ];
        cx.notify();
    });
    app.wait_for("id:mcp-project-view")?;
    app.wait_for("id:mcp-project-agent-claude")?;
    app.wait_for("id:mcp-project-copy")?;
    app.press("id:mcp-project-agent-gemini")?;
    steps.until(&mut app, "gemini is selected", |page| {
        (page.state.selected_project_agent.as_deref() == Some("gemini")).then_some(())
    });
    Ok(())
}

/// 项目页签空态给「去服务」。（Kit 同用例的后半段。）
#[test]
fn the_empty_project_tab_points_at_servers() -> Result<(), String> {
    let (_steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Project;
        cx.notify();
    });
    app.wait_for("id:mcp-project-go-servers")?;
    Ok(())
}

/// 弹窗宿主：编辑器（粘贴/手动）、备份、冲突，各自的关闭
/// （Kit 的 mcp_page_modal_host_editor_and_backups）。
#[test]
fn modal_host_editor_backups_and_conflict() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.modal = Some(McpModalKind::Editor);
        cx.notify();
    });
    app.wait_for("id:mcp-modal-card")?;
    let card = app
        .screen()
        .layout("id:mcp-modal-card")?
        .expect("the modal card is on screen");
    assert!((card.bounds.size.width.0 - 560.).abs() < 0.5, "编辑器卡宽 560");
    app.wait_for("id:mcp-paste-input")?;
    app.wait_for("id:mcp-paste-submit")?;
    app.press("id:mcp-add-mode-manual")?;
    app.wait_for("id:mcp-editor-name")?;
    app.wait_for("id:mcp-editor-command")?;
    app.wait_for("id:mcp-editor-transport-http")?;
    app.wait_for_gone("id:mcp-paste-input", GONE)?;
    steps.step(&mut app, |page, _cx| {
        use crate::pages::mcp::view::EditAddMode;
        assert_eq!(page.state.add_mode, EditAddMode::Manual);
    });

    steps.step(&mut app, |page, cx| {
        page.state.modal = Some(McpModalKind::Backups);
        cx.notify();
    });
    app.wait_for("id:mcp-backups-modal")?;
    let card = app
        .screen()
        .layout("id:mcp-modal-card")?
        .expect("the backups card is on screen");
    assert!((card.bounds.size.width.0 - 640.).abs() < 0.5, "备份卡宽 640");
    app.wait_for("id:mcp-backups-empty")?;
    app.press("id:mcp-backups-close")?;
    app.wait_for_gone("id:mcp-modal-card", GONE)?;

    steps.step(&mut app, |page, cx| {
        page.state.modal = Some(McpModalKind::ImportConflict);
        page.state.conflict_name = "dup".into();
        page.state.conflict_agent = "claude".into();
        cx.notify();
    });
    app.wait_for("id:mcp-import-conflict-modal")?;
    app.wait_for("id:mcp-conflict-rename")?;
    app.press("id:mcp-conflict-close")?;
    app.wait_for_gone("id:mcp-modal-card", GONE)?;
    Ok(())
}

/// 商店安装表单与备份行（Kit 的 mcp_page_store_install_and_backups_modal_rows）。
#[test]
fn store_install_form_and_backup_rows() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.modal = Some(McpModalKind::StoreInstall);
        page.state.store_error = Some("Missing required field".into());
        let mut request = StoreInstallRequest::default();
        request.item.inputs = vec![StoreInputSpec {
            key: "API_KEY".into(),
            secret: true,
            required: true,
            ..Default::default()
        }];
        page.state.store_request = request;
        page.state.agents = vec![agent("claude", true, false)];
        cx.notify();
    });
    app.wait_for("id:mcp-store-install-name")?;
    app.wait_for("id:mcp-store-input-API_KEY")?;
    app.wait_for("id:mcp-store-agent-claude")?;
    app.wait_for("id:mcp-store-agents-select-all")?;
    app.wait_for("id:mcp-store-install-error")?;

    steps.step(&mut app, |page, cx| {
        page.state.modal = Some(McpModalKind::Backups);
        page.state.backups = vec![BackupEntry {
            id: "b1".into(),
            file_name: "a.bak".into(),
            ..Default::default()
        }];
        cx.notify();
    });
    app.wait_for("id:mcp-backups-modal")?;
    app.wait_for("id:mcp-backup-row-b1")?;
    app.wait_for("id:mcp-backup-restore-b1")?;
    Ok(())
}

/// 告警条与发现条（Kit 的 mcp_page_warnings_banner_and_toggle 和 found_banner）。
#[test]
fn warning_and_found_banners_toggle() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.warnings = vec![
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
        ];
        page.state.found = vec![
            FoundServer {
                agent_id: "claude".into(),
                agent_name: "Claude".into(),
                config_path: String::new(),
                format: String::new(),
                server: server("srv", false),
            },
            FoundServer {
                agent_id: "codex".into(),
                agent_name: "Codex".into(),
                config_path: String::new(),
                format: String::new(),
                server: server("srv2", false),
            },
        ];
        cx.notify();
    });
    app.wait_for("id:mcp-warnings-banner")?;
    app.wait_for("id:mcp-warnings-toggle")?;
    app.wait_for("id:mcp-warnings-retry")?;
    app.press("id:mcp-warnings-toggle")?;
    steps.until(&mut app, "the warnings expanded", |page| {
        page.state.warnings_expanded.then_some(())
    });
    app.wait_for("id:mcp-found-banner")?;
    app.wait_for("id:mcp-found-toggle")?;
    app.wait_for("id:mcp-adopt-all")?;
    app.press("id:mcp-found-toggle")?;
    steps.until(&mut app, "the found list expanded", |page| {
        (page.state.found_open && page.state.found_open_chosen).then_some(())
    });
    app.wait_for("id:mcp-found-claude-srv")?;
    app.wait_for("id:mcp-adopt-claude-srv")?;
    Ok(())
}

/// 商店联网开关与「试试联网」（无桥本地落）。
#[test]
fn store_online_toggle_and_try_online() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Store;
        cx.notify();
    });
    app.wait_for("id:mcp-store-online-toggle")?;
    app.wait_for("id:mcp-store-try-online")?;
    app.press("id:mcp-store-try-online")?;
    steps.until(&mut app, "the store went online", |page| {
        (page.state.store_online && page.state.store_items.is_empty()).then_some(())
    });
    app.press("id:mcp-store-online-toggle")?;
    steps.until(&mut app, "the store went offline", |page| {
        (!page.state.store_online).then_some(())
    });
    Ok(())
}

/// 批量选择条（Kit 的 mcp_page_batch_selection_bar_actions）。
#[test]
fn the_batch_selection_bar_actions() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false), server("beta", true)];
        page.state.selection_mode = true;
        cx.notify();
    });
    app.wait_for("id:mcp-batch-bar")?;
    app.wait_for("id:mcp-batch-select-all")?;
    app.wait_for("id:mcp-batch-clear")?;
    app.wait_for("id:mcp-batch-enable")?;
    app.wait_for("id:mcp-batch-pause")?;
    app.wait_for("id:mcp-batch-delete")?;
    app.wait_for("id:mcp-batch-done")?;
    app.press("id:mcp-batch-select-all")?;
    steps.until(&mut app, "both servers are selected", |page| {
        (page.state.selected_names.len() == 2).then_some(())
    });
    app.press("id:mcp-batch-done")?;
    steps.until(&mut app, "selection mode is off", |page| {
        (!page.state.selection_mode).then_some(())
    });
    Ok(())
}

/// 快捷开关与多选都不开详情（Kit 的 mcp_quick_actions_and_multi_select_do_not_open_detail）。
#[test]
fn quick_actions_and_multi_select_do_not_open_detail() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.agents = vec![agent("claude", true, false)];
        cx.notify();
    });
    app.press("id:mcp-row-agent-alpha-claude")?;
    steps.until(&mut app, "the quick toggle flipped", |page| {
        page.state.servers[0].agents.is_empty().then_some(())
    });
    app.press("id:mcp-pause-alpha")?;
    steps.until(&mut app, "the quick pause flipped", |page| {
        (page.state.servers[0].paused && page.state.selected.is_none()).then_some(())
    });
    steps.step(&mut app, |page, cx| {
        page.state.selection_mode = true;
        cx.notify();
    });
    app.press("id:mcp-card-alpha")?;
    steps.until(&mut app, "the card toggled the selection", |page| {
        (page.state.selected_names.contains("alpha") && page.state.selected.is_none())
            .then_some(())
    });
    Ok(())
}

/// 商店卡尺寸与克隆（Kit 的 mcp_store_keeps_existing_results_while_searching_and_opens_a_copy）。
#[test]
fn store_card_geometry_and_the_clone_prefill() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Store;
        let mut item = StoreItem {
            id: "local".into(),
            name: "local".into(),
            ..Default::default()
        };
        item.have = Some("local".into());
        page.state.store_items = vec![item];
        cx.notify();
    });
    app.wait_for("id:mcp-store-card-local")?;
    let card = app
        .screen()
        .layout("id:mcp-store-card-local")?
        .expect("the store card is on screen");
    assert!(
        (card.bounds.size.height.0 - 156.).abs() < 0.5,
        "商店卡高 156"
    );
    // 卡宽走 card_shell 的响应式轨道（三列均分内容宽，边缘与顶栏齐平），不是定宽：
    // 夹具窗口没有壳（无侧栏），内容区比产品宽，量到 404。这里钉「卡宽 == 页面轨道
    // 算出的宽」这条行为；带壳的产品窗口下是 336（`shell/tests_pages.rs` 里量）。
    steps.step(&mut app, move |page, _cx| {
        let expected = page.state.store_width.card(false);
        let got = card.bounds.size.width.0;
        assert!(
            (got - expected).abs() < 0.5,
            "商店卡宽随轨道（量到 {got}，轨道给 {expected}；Kit 固定 336）"
        );
        let _ = page;
    });
    app.press("id:mcp-store-clone-local")?;
    steps.until(&mut app, "the clone modal opened", |page| {
        (page.state.modal == Some(McpModalKind::StoreInstall)).then_some(())
    });
    app.wait_for("id:mcp-store-install-name")?;
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(page.state.store_request.name.as_deref(), Some("local-copy"));
    });
    Ok(())
}

/// 抽屉的筛选、批量开关与隐藏智能体保留
/// （Kit 的 drawer_filters_bulk_changes_and_preserves_hidden_agents）。
#[test]
fn the_drawer_filters_bulk_changes_and_preserves_hidden_agents() -> Result<(), String> {
    let mut alpha = server("alpha", true);
    alpha.agents = vec!["claude".into(), "codex".into()];
    alpha.transport = crate::pages::mcp::types::McpTransport::Http;
    let (steps, mut app) = page_only(move |page, cx| {
        page.state.servers = vec![alpha.clone()];
        page.state.select_server(Some("alpha".to_owned()));
        page.state.agents = vec![
            agent("claude", true, false),
            agent("codex", false, true),
            agent("cursor", false, false),
        ];
        page.state.agent_scope_installed = true;
        cx.notify();
    });
    app.wait_for("id:mcp-detail-paused")?;
    app.wait_for("id:mcp-agent-conflict-codex")?;
    app.wait_for("id:mcp-agent-tile-codex")?;
    app.wait_for("id:mcp-agent-tile-claude")?;
    assert!(!showing(&app, "id:mcp-agent-tile-cursor"), "未安装不显示");
    let first = app
        .screen()
        .layout("id:mcp-agent-tile-codex")?
        .expect("codex tile");
    let second = app
        .screen()
        .layout("id:mcp-agent-tile-claude")?
        .expect("claude tile");
    assert!((first.bounds.size.height.0 - 34.).abs() < 0.5, "瓷砖高 34");
    assert!(
        (first.bounds.size.width.0 - second.bounds.size.width.0).abs() < 0.5,
        "两块瓷砖同宽"
    );
    assert!(
        (first.bounds.origin.y.0 - second.bounds.origin.y.0).abs() < 0.5,
        "两块瓷砖同排"
    );
    let edit = app
        .screen()
        .layout("id:mcp-detail-edit")?
        .expect("the edit button");
    let scroll = app
        .screen()
        .layout("id:mcp-detail-scroll")?
        .expect("the scroll");
    assert!(
        edit.bounds.origin.y.0 >= scroll.bounds.origin.y.0 + scroll.bounds.size.height.0 - 0.5,
        "底部动作条在滚动区之下"
    );

    // 切到全部范围：cursor 出现。
    app.press("id:mcp-agent-scope-all")?;
    app.wait_for("id:mcp-agent-tile-cursor")?;

    // 搜索词过滤瓷砖；批量关掉只动看得见的（codex 被词挡住，保留）。
    steps.step(&mut app, |page, cx| {
        page.state.agent_query = "  CODEX ".into();
        cx.notify();
    });
    app.wait_for_gone("id:mcp-agent-tile-claude", GONE)?;
    app.press("id:mcp-agent-all-off")?;
    steps.until(&mut app, "only the visible agent was cleared", |page| {
        (page.state.servers[0].agents == ["claude"]).then_some(())
    });
    app.press("id:mcp-agent-all-on")?;
    steps.until(&mut app, "only the visible agent was set", |page| {
        (page.state.servers[0].agents == ["claude", "codex"]).then_some(())
    });

    // 范围切回已安装：查询清空。
    app.press("id:mcp-agent-scope-installed")?;
    steps.until(&mut app, "the scope cleared the query", |page| {
        page.state.agent_query.is_empty().then_some(())
    });
    app.wait_for("id:mcp-agent-tile-claude")?;
    Ok(())
}

/// 编辑器的 SSE 路由锁（Kit 的 switching_editor_to_sse_clears_and_locks_routing）。
#[test]
fn switching_the_editor_to_sse_clears_and_locks_routing() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.modal = Some(McpModalKind::Editor);
        cx.notify();
    });
    app.press("id:mcp-add-mode-manual")?;
    app.wait_for("id:mcp-editor-advanced-toggle")?;
    assert!(!showing(&app, "id:mcp-editor-route"), "未摊开没有路由开关");
    app.press("id:mcp-editor-advanced-toggle")?;
    app.wait_for("id:mcp-editor-route")?;
    app.wait_for("id:mcp-editor-timeout")?;
    // 摊开后路由行在超时行的上面（Kit 的同款断言，量的是两条行的纵坐标）。
    let route = app
        .screen()
        .layout("id:mcp-editor-route")?
        .expect("the route row is on screen");
    let timeout = app
        .screen()
        .layout("id:mcp-editor-timeout")?
        .expect("the timeout row is on screen");
    assert!(
        route.bounds.origin.y.0 < timeout.bounds.origin.y.0,
        "路由行在超时行之上"
    );
    app.press("id:mcp-editor-route")?;
    steps.until(&mut app, "the route flag is on", |page| {
        page.state.editor_draft.route.then_some(())
    });
    app.press("id:mcp-editor-transport-sse")?;
    steps.until(&mut app, "sse cleared the route flag", |page| {
        (!page.state.editor_draft.route).then_some(())
    });
    app.press("id:mcp-editor-route")?;
    steps.step(&mut app, move |page, _cx| {
        assert!(!page.state.editor_draft.route, "sse 下路由开关锁住");
    });
    app.press("id:mcp-editor-transport-http")?;
    // 切回 http：路由旗恢复成进 sse 前的值（Kit 的 route_before_sse）。
    steps.until(&mut app, "http restored the route flag", |page| {
        page.state.editor_draft.route.then_some(())
    });
    Ok(())
}

/// 虚拟列表滚到底要重绑格子：服务列表、商店网格、工具列表各一条
/// （nsh 的格子内容只构建一次，行内容必须回 `dynamic` 读 `at.index()`）。
#[test]
fn the_library_list_rebinds_rows_after_a_wheel_jump() -> Result<(), String> {
    let (_steps, mut app) = page_only(|page, cx| {
        page.state.servers = (0..40)
            .map(|index| server(&format!("s{index:02}"), false))
            .collect();
        cx.notify();
    });
    app.wait_for("id:mcp-card-s00")?;
    app.wait_for("id:mcp-library-list")?;
    app.wheel(
        "id:mcp-library-list",
        Point::new(Points(0.0), Points(40_000.0)),
    )?;
    // 滚到底：最后一行在屏上、位置在视口里，最前面那行不在。
    app.wait_for("id:mcp-card-s39")?;
    assert!(showing(&app, "id:mcp-card-s39"), "最后一行在屏上");
    let viewport = app
        .screen()
        .layout("id:mcp-library-list")?
        .expect("the list viewport");
    let row = app
        .screen()
        .layout("id:mcp-card-s39")?
        .expect("the last row");
    assert!(
        row.bounds.origin.y.0 >= viewport.bounds.origin.y.0
            && row.bounds.origin.y.0 < viewport.bounds.origin.y.0 + viewport.bounds.size.height.0,
        "最后一行落在视口里"
    );
    assert!(!showing(&app, "id:mcp-card-s00"), "最前面那行不在屏上");
    Ok(())
}

#[test]
fn the_store_grid_rebinds_rows_after_a_wheel_jump() -> Result<(), String> {
    let (_steps, mut app) = page_only(|page, cx| {
        page.state.tab = McpTab::Store;
        page.state.store_items = (0..30)
            .map(|index| {
                let mut item = StoreItem {
                    id: format!("item{index:02}"),
                    name: format!("item{index:02}"),
                    ..Default::default()
                };
                item.title = format!("item{index:02}");
                item
            })
            .collect();
        cx.notify();
    });
    app.wait_for("id:mcp-store-card-item00")?;
    app.wait_for("id:mcp-store-grid")?;
    app.wheel(
        "id:mcp-store-grid",
        Point::new(Points(0.0), Points(40_000.0)),
    )?;
    app.wait_for("id:mcp-store-card-item29")?;
    assert!(showing(&app, "id:mcp-store-card-item29"), "最后一排卡在屏上");
    assert!(
        !showing(&app, "id:mcp-store-card-item00"),
        "最前面那排卡不在屏上"
    );
    Ok(())
}

#[test]
fn the_tools_list_rebinds_rows_after_a_wheel_jump() -> Result<(), String> {
    let (_steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.select_server(Some("alpha".to_owned()));
        page.state.probe_results.insert(
            "alpha".to_owned(),
            crate::pages::mcp::types::CheckResult {
                ok: true,
                server_name: "alpha".into(),
                tools: (0..20)
                    .map(|index| crate::pages::mcp::types::DiscoveredTool {
                        name: format!("t{index:02}"),
                        description: String::new(),
                    })
                    .collect(),
                ..Default::default()
            },
        );
        cx.notify();
    });
    app.wait_for("id:mcp-tools-list")?;
    app.wait_for("id:mcp-tool-t00")?;
    app.wheel(
        "id:mcp-tools-list",
        Point::new(Points(0.0), Points(40_000.0)),
    )?;
    app.wait_for("id:mcp-tool-t19")?;
    assert!(showing(&app, "id:mcp-tool-t19"), "最后一个工具在屏上");
    assert!(!showing(&app, "id:mcp-tool-t00"), "最前面的工具不在屏上");
    Ok(())
}

/// 冲突弹窗的策略键位对上 ConflictStrategy（对账 Kit 的 wiring 用例口径）。
#[test]
fn conflict_buttons_map_to_strategies() {
    assert_eq!(ConflictStrategy::Keep.as_str(), "keep");
    assert_eq!(ConflictStrategy::Replace.as_str(), "replace");
    assert_eq!(ConflictStrategy::Rename.as_str(), "rename");
}

/// 读数里没有失败时省掉失败面板：已路由计数在、失败面板根本不建
/// （Kit monitor.rs 的 monitor_without_failures_omits_failure_panel）。
#[test]
fn monitor_without_failures_omits_the_failure_panel() -> Result<(), String> {
    let (_steps, mut app) = page_only(|page, cx| {
        let mut routed = server("routed", false);
        routed.route = true;
        page.state.tab = McpTab::Calls;
        page.state.servers = vec![routed];
        page.state.calls.router_status = Some(McpRouterStatus::default());
        page.state.calls.activity = Some(McpActivity {
            calls: 10.,
            series: vec![10.],
            ..Default::default()
        });
        cx.notify();
    });
    app.wait_for("id:mcp-calls-routed-count")?;
    assert!(showing(&app, "id:mcp-calls-routed-count"), "已路由计数在");
    assert!(
        app.screen().layout("id:mcp-calls-failures")?.is_none(),
        "没有失败就没有失败面板"
    );
    Ok(())
}

/// 安装范围「已安装」按 visible_agents 过滤目标瓷砖：已装的、某服务在用的在列，两头都
/// 不占的藏着，切到全部范围才出现（Kit store.rs 的 install_scope_changes_only_listed_targets
/// 的过滤半边，`state_filters::visible_agents` 的界面专条）。
#[test]
fn the_install_scope_filters_agents_to_the_visible_list() -> Result<(), String> {
    let mut existing = server("Calendar", false);
    existing.market_id = Some("one".into());
    existing.agents = vec!["claude".into()];
    let (_steps, mut app) = page_only(move |page, cx| {
        page.state.tab = McpTab::Store;
        page.state.servers = vec![existing];
        page.state.agents = vec![
            agent("app", true, false),
            agent("claude", false, false),
            agent("hidden", false, false),
        ];
        let mut item = StoreItem {
            id: "one".into(),
            name: "Calendar".into(),
            title: "Calendar".into(),
            ..Default::default()
        };
        item.inputs = vec![StoreInputSpec {
            key: "TOKEN".into(),
            required: true,
            ..Default::default()
        }];
        page.state.store_items = vec![item];
        cx.notify();
    });
    app.wait_for("id:mcp-store-card-one")?;
    app.press("id:mcp-store-install-one")?;
    app.wait_for("id:mcp-store-install-name")?;
    // 打开即「已安装」范围：app 已装、claude 被服务在用，hidden 两头都不占。
    app.wait_for("id:mcp-store-agent-app")?;
    app.wait_for("id:mcp-store-agent-claude")?;
    assert!(showing(&app, "id:mcp-store-agent-claude"));
    assert!(
        app.screen().layout("id:mcp-store-agent-hidden")?.is_none(),
        "两头不占的不列"
    );
    app.press("id:mcp-store-agent-scope")?;
    app.wait_for("id:mcp-store-agent-hidden")?;
    // 切回「已安装」：hidden 收走。
    app.press("id:mcp-store-agent-scope")?;
    app.wait_for_gone("id:mcp-store-agent-hidden", GONE)?;
    Ok(())
}

/// 在最小窗口（960×600）里开一个只装 MCP 页的窗口。
fn minimum_window() -> (Arc<Steps<McpPage>>, Headless) {
    use nsh_core::{
        Size,
        platform::{ColorScheme, Os},
    };
    let steps = Arc::new(Steps::new("step"));
    let opener = steps.clone();
    let mut config = nsh_engine::EngineConfig::new(nsh_engine::Root::new::<super::Harness>(move || {
        crate::test_support::WithSteps(opener.clone())
    }));
    config.viewport = Size::new(Points(960.0), Points(600.0));
    config.environment = nsh_engine::Environment {
        os: Os::MacOs,
        color_scheme: ColorScheme::Dark,
        ..Default::default()
    };
    let app = Headless::start(config)
        .map_err(|error| format!("the headless engine did not start: {error}"))
        .unwrap_or_else(|error: String| panic!("{error}"));
    (steps, app)
}

/// 窗口最小的时候（960×600）编辑器也收得住：卡封在窗口的 90% 里，字段区让位，错误条在，
/// 「取消 / 保存」留在窗口里（Kit 的卡写 `max_h(relative(0.9))`、字段区按 GPUI 默认的
/// `flex-shrink: 1` 让位；nsh 默认不让——2026-12-22 无头里量到卡 648 高，两枚钮在窗口
/// 下沿之外）。
#[test]
fn the_editor_keeps_its_buttons_inside_a_minimum_window() -> Result<(), String> {
    let (steps, mut app) = minimum_window();
    steps.step(&mut app, |page, cx| {
        page.state.modal = Some(McpModalKind::Editor);
        cx.notify();
    });
    app.wait_for("id:mcp-modal-card")?;
    app.press("id:mcp-add-mode-manual")?;
    app.wait_for("id:mcp-editor-command")?;
    app.press("id:mcp-editor-advanced-toggle")?;
    app.wait(std::time::Duration::from_millis(64))?;
    // 空表单保存：错误条进来。
    app.press("id:mcp-editor-save")?;
    app.wait_for("id:mcp-editor-error")?;
    app.wait(std::time::Duration::from_millis(64))?;
    let box_of = |id: &str| -> Result<nsh_core::Bounds<Points>, String> {
        app.screen()
            .layout(&format!("id:{id}"))?
            .map(|node| node.bounds)
            .ok_or_else(|| format!("{id} is not on screen"))
    };
    let (card, fields, error, save, cancel) = (
        box_of("mcp-modal-card")?,
        box_of("mcp-editor-fields")?,
        box_of("mcp-editor-error")?,
        box_of("mcp-editor-save")?,
        box_of("mcp-editor-cancel")?,
    );
    assert!(
        (card.size.height.0 - 540.0).abs() < 0.5 && (card.origin.y.0 - 30.0).abs() < 0.5,
        "the card is capped at 90% of the window and centred: {card:?}"
    );
    assert!(
        fields.size.height.0 < 440.0 - 50.0,
        "the field area gives up its room: {fields:?}"
    );
    let bottom = |bounds: nsh_core::Bounds<Points>| bounds.origin.y.0 + bounds.size.height.0;
    assert!(
        error.origin.y.0 >= bottom(fields) && save.origin.y.0 >= bottom(error),
        "error strip then buttons, below the field area: {fields:?} {error:?} {save:?}"
    );
    assert!(
        bottom(save) <= bottom(card) && bottom(cancel) <= bottom(card) && bottom(save) <= 600.0,
        "the buttons must stay inside the card and on screen: card {card:?}, save {save:?}, cancel {cancel:?}"
    );
    Ok(())
}
