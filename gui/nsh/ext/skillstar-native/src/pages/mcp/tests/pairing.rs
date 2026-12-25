//! 会来去的一块插在带状态的兄弟前面：MCP 页的三处——服务列表前的提醒条、抽屉正文最前的
//! 暂停警告条（后面是智能体检索框和工具列表）、工具区里的不支持警告条（后面是工具列表）。
//! 它们来去时后面的不能被重建：滚动位置要还在，输入框接着收字。nsh 把无键的新元素配给
//! 「下一个同类旧兄弟」，直接做兄弟的话后面的会被顶到别的节点上整块重来（见
//! [`crate::page::Cx::transient`]）。

use nsh_core::{Point, geometry::Points};
use nsh_testing::Headless;

use super::view::{page_only, server, showing};
use crate::{
    pages::mcp::types::{CheckResult, DiscoveredTool, McpAgentTarget, SyncWarning},
    test_support::geom::{near, rect},
};

const GONE: std::time::Duration = std::time::Duration::from_secs(5);

/// `ids` 里头一个用户看得见的（有布局、没被藏、没被裁）：它从头到尾都得在屏上。
fn first_showing(app: &Headless, ids: impl IntoIterator<Item = String>) -> Result<String, String> {
    ids.into_iter()
        .find(|id| showing(app, &format!("id:{id}")))
        .ok_or_else(|| "none of the rows is on screen".to_string())
}

/// 同步失败的提醒条从上面进来、再收走：服务列表还是原来那个节点，屏上的行只让条推下去
/// 一个身位、收走了回原处。
#[test]
fn a_sync_warning_strip_pushes_the_library_down_without_remaking_it() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = (0..40)
            .map(|index| server(&format!("s{index:02}"), false))
            .collect();
        cx.notify();
    });
    app.wait_for("id:mcp-card-s00")?;
    app.wait_for("id:mcp-library-list")?;
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。
    app.wheel(
        "id:mcp-library-list",
        Point::new(Points(0.0), Points(1_200.0)),
    )?;
    app.wait(std::time::Duration::from_millis(64))?;
    let list = app.screen().id("id:mcp-library-list")?;
    let watched = first_showing(
        &app,
        (0..40).map(|index| format!("mcp-card-s{index:02}")),
    )?;
    let start = rect(&app, &watched).y;

    steps.step(&mut app, |page, cx| {
        page.state.warnings = vec![SyncWarning {
            agent_id: "claude".into(),
            path: "/w/claude.json".into(),
            code: "parse".into(),
            message: "broken json".into(),
        }];
        cx.notify();
    });
    app.wait_for("id:mcp-warnings-banner")?;
    let banner = rect(&app, "id:mcp-warnings-banner");
    let pushed = rect(&app, &watched);
    assert_eq!(
        app.screen().id("id:mcp-library-list")?,
        list,
        "the warning strip remade the library list"
    );
    assert!(
        near(pushed.y - start, banner.h + 10.0),
        "{watched} {start} → {pushed:?}, banner {banner:?}"
    );

    steps.step(&mut app, |page, cx| {
        page.state.warnings.clear();
        cx.notify();
    });
    app.wait_for_gone("id:mcp-warnings-banner", GONE)?;
    assert_eq!(
        app.screen().id("id:mcp-library-list")?,
        list,
        "clearing the strip remade the library list"
    );
    assert!(near(rect(&app, &watched).y, start), "{watched} did not come back");
    Ok(())
}

/// 抽屉开着一个回包把服务改成暂停（暂停开关、批量暂停）：正文最前的警告条进来，智能体
/// 检索框不能被重建——接着打的字都得落进去。
#[test]
fn the_paused_notice_keeps_the_agent_search_alive() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.agent_scope_installed = false;
        page.state.select_server(Some("alpha".to_owned()));
        cx.notify();
    });
    app.wait_for("id:mcp-agent-editor")?;
    app.type_text("id:mcp-agent-editor", "clau")?;
    let editor = app.screen().id("id:mcp-agent-editor")?;
    steps.step(&mut app, |page, cx| {
        if let Some(server) = page.state.servers.first_mut() {
            server.paused = true;
        }
        cx.notify();
    });
    app.wait_for("id:mcp-detail-paused")?;
    assert_eq!(
        app.screen().id("id:mcp-agent-editor")?,
        editor,
        "the paused notice remade the agent search"
    );
    app.type_text("id:mcp-agent-editor", "de")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.agent_query, "claude");
    });
    Ok(())
}

/// 给服务勾上一个不支持关工具的智能体（抽屉里点一下瓷砖）：工具区里的警告条进来，工具
/// 列表还是原来那个节点、滚动位置还在。
#[test]
fn the_unsupported_notice_keeps_the_tools_list_where_it_was_scrolled() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        let mut alpha = server("alpha", false);
        alpha.agents.clear();
        page.state.servers = vec![alpha];
        page.state.agents = vec![McpAgentTarget {
            id: "claude".into(),
            name: "Claude".into(),
            installed: true,
            supports_tools_off: false,
            ..Default::default()
        }];
        page.state.select_server(Some("alpha".to_owned()));
        page.state.probe_results.insert(
            "alpha".to_owned(),
            CheckResult {
                ok: true,
                server_name: "alpha".into(),
                tools: (0..20)
                    .map(|index| DiscoveredTool {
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
    let list = app.screen().id("id:mcp-tools-list")?;
    let top = rect(&app, "id:mcp-tools-list").y;
    // 滚到中间（20 行 × 32，窗口 166）。
    app.wheel("id:mcp-tools-list", Point::new(Points(0.0), Points(237.0)))?;
    app.wait(std::time::Duration::from_millis(64))?;
    let watched = first_showing(&app, (0..20).map(|index| format!("mcp-tool-t{index:02}")))?;
    let start = rect(&app, &watched).y;
    assert!(start >= top, "{watched} is on screen: {start}");

    steps.step(&mut app, |page, cx| {
        if let Some(server) = page.state.servers.first_mut() {
            server.agents = vec!["claude".into()];
        }
        cx.notify();
    });
    app.wait_for("id:mcp-detail-tools-unsupported")?;
    assert_eq!(
        app.screen().id("id:mcp-tools-list")?,
        list,
        "the unsupported notice remade the tools list"
    );
    let now = rect(&app, &watched);
    assert!(
        showing(&app, &watched) && near(now.y - start, rect(&app, "id:mcp-detail-tools-unsupported").h + 10.0),
        "{watched} {start} → {now:?}"
    );
    Ok(())
}
