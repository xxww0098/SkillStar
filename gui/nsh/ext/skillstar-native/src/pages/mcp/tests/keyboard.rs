//! 详情键位（Kit library.rs / 壳层 workspace.rs 的 Esc 次序）：开着的弹窗先收、更多菜单
//! 随后、谁开着先关谁；详情抽屉不在 Esc 次序里（Kit 的壳层按键路由对 MCP 页只有弹窗与
//! more_open 两步，抽屉只能按「关闭」钮收）。

use super::view::{page_only, server};
use crate::pages::mcp::view::McpModalKind;

#[test]
fn escape_closes_the_modal_first_then_the_more_menu() -> Result<(), String> {
    let (steps, mut app) = page_only(|page, cx| {
        page.state.servers = vec![server("alpha", false)];
        page.state.select_server(Some("alpha".to_owned()));
        page.state.modal = Some(McpModalKind::Editor);
        page.state.more_open = true;
        cx.notify();
    });
    app.press_keys(&["escape"])?;
    steps.until(&mut app, "the modal closed first", |page| {
        (page.state.modal.is_none() && page.state.more_open).then_some(())
    });
    app.press_keys(&["escape"])?;
    steps.until(&mut app, "the menu closed next", |page| {
        (!page.state.more_open).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(
            page.state.selected.is_some(),
            "详情抽屉不被 Esc 关（Kit 的壳层路由里没有这一步）"
        );
    });
    Ok(())
}
