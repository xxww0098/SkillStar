//! 生产入口给 MCP 页装的域桥：`RealMcpBridge`（ss-mcp-hub / ss-core）。

use std::rc::Rc;

use super::{bridge::RealMcpBridge, view::McpPage};

/// 把真实域桥装进页面。壳建页时调（[`super::host::McpHost::new`]）；快照等第一次
/// 激活才读（[`McpPage::set_page_active`]）。
pub(crate) fn install_mcp_bridge(page: &mut McpPage) {
    page.set_bridge(Rc::new(RealMcpBridge));
    page.load_on_activate = true;
}
