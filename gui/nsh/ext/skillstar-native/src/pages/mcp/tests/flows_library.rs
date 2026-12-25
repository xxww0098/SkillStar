//! 粘贴入库的端到端（Kit library.rs 的两条粘贴用例）：粘贴框里逐字打字 → 解析 → 预览 →
//! 保存，每一步都从界面上点出来；解析回包由假桥喂，调用串按 Kit 的口径对齐。

use super::{
    flows::{calls, page_with, set_delta, until_call},
    server,
};
use crate::{
    pages::mcp::{
        fake_bridge::FakeBridge,
        state_filters::McpTab,
        types::{McpAgentTarget, ParsedPasteResult},
        view::McpModalKind,
    },
};

/// 单条粘贴：解析失败先亮错误、原文留在框里；换一份成功的回包再交，进手动表单预览
/// （超时与目标智能体预填），保存走 `save_server:demo:-:Rename`、选中保存后的名字
/// （Kit 的 pasted_server_is_reviewed_before_save_and_can_be_retried）。
#[test]
fn pasted_config_is_reviewed_before_it_saves() -> Result<(), String> {
    let bridge = FakeBridge::default();
    *bridge.parse_error.lock().expect("the parse error locks") = Some("invalid input".into());
    let mut imported = server("demo", false);
    imported.command = "npx".into();
    imported.startup_timeout_sec = Some(45.);
    set_delta(&bridge, vec![server("demo-2", false)]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.agents = vec![McpAgentTarget {
            id: "codex".into(),
            installed: true,
            ..Default::default()
        }];
        page.state.servers = vec![server("demo", false)];
        cx.notify();
    });
    app.press("id:mcp-btn-new")?;
    app.wait_for("id:mcp-paste-input")?;
    // 粘贴框逐字打字（外壳的 id 只包着输入框，打字落 `id:paste` 上）。
    app.type_text("id:paste", "npx demo")?;
    app.press("id:mcp-paste-submit")?;
    steps.until(&mut app, "the parse error is up", |page| {
        (page.state.editor_error.as_deref() == Some("invalid input")).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.editor.paste, "npx demo", "失败的原文留在框里");
    });

    // 换一份成功的解析回包再交一次：单条进手动表单预览。
    let feeding = probe.clone();
    let imported = imported.clone();
    steps.step(&mut app, move |page, cx| {
        *feeding.parsed.lock().expect("the parsed lock") = Some(Ok(ParsedPasteResult {
            servers: vec![imported],
            detected_kind: "command".into(),
        }));
        let _ = (page, cx);
    });
    app.press("id:mcp-paste-submit")?;
    steps.until(&mut app, "the paste preview is up", |page| {
        page.state.modal_info.is_some().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(page.state.editor_error.is_none(), "成功后错误清掉");
        assert_eq!(page.state.editor.timeout, "45", "超时预填");
        assert_eq!(page.state.editor_draft.agents, ["codex"], "目标智能体预选");
        assert_eq!(page.state.editor_draft.name, "demo");
    });
    app.press("id:mcp-editor-save")?;
    until_call(&steps, &mut app, &probe, "the paste was saved", |calls| {
        calls == vec![
            "parse_paste:npx demo".to_owned(),
            "parse_paste:npx demo".to_owned(),
            "save_server:demo:-:Rename".to_owned(),
        ]
    });
    steps.until(&mut app, "the modal closed on the saved name", |page| {
        (page.state.modal.is_none() && page.state.selected.as_deref() == Some("demo-2"))
            .then_some(())
    });
    Ok(())
}

/// 多条粘贴直接批量入库：粘贴框逐字打字 → `parse_paste` → 两条回包 → `save_servers`，
/// 弹窗收掉、页签保持 Project（Kit 的 batch_paste_keeps_project_tab_and_renames_conflicts，
/// 编辑器从粘贴框打字起步）。
#[test]
fn a_multi_server_paste_imports_in_one_batch() -> Result<(), String> {
    let bridge = FakeBridge::default();
    *bridge.parsed.lock().expect("the parsed lock") = Some(Ok(ParsedPasteResult {
        servers: vec![server("one", false), server("two", false)],
        detected_kind: "JSON".into(),
    }));
    set_delta(&bridge, vec![server("one", false), server("two", false)]);
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Project;
        // Project 页签的顶栏没有「新建」，编辑器状态与 Kit 同款铺进去；打字与提交照点。
        page.state.modal = Some(McpModalKind::Editor);
        page.state.agents = vec![McpAgentTarget {
            id: "codex".into(),
            installed: true,
            ..Default::default()
        }];
        cx.notify();
    });
    app.wait_for("id:mcp-paste-input")?;
    app.type_text("id:paste", "sample")?;
    app.press("id:mcp-paste-submit")?;
    until_call(
        &steps,
        &mut app,
        &probe,
        "the batch was saved in one call",
        |calls| {
            calls
                == vec![
                    "parse_paste:sample".to_owned(),
                    "save_servers:one,two:Rename".to_owned(),
                ]
        },
    );
    steps.until(&mut app, "the modal closed", |page| {
        page.state.modal.is_none().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.tab, McpTab::Project, "批量粘贴保持原页签");
        assert_eq!(page.state.servers.len(), 2, "两条都进了库");
    });
    let after = calls(&probe);
    assert!(
        after
            .iter()
            .all(|call| !call.starts_with("save_server:")),
        "多条粘贴不走逐条保存"
    );
    Ok(())
}
