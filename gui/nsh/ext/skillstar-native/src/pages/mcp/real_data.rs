//! MCP 页真实快照装载：`McpBridge::snapshot()`（ss-mcp-hub::get_snapshot）→ 工作态。
//! Kit 在建页时同步读；nsh 的阻塞读不进界面线程，走 [`McpPage::dispatch`] 在后台读、
//! 回来一次落状态。首次激活时由 [`McpPage::set_page_active`] 触发。

use super::{
    actions,
    types::SyncWarning,
    view::{McpPage, PageCx},
};

pub(in crate::pages::mcp) fn load_initial_state(page: &mut McpPage, cx: &PageCx) {
    if page.bridge.is_none() {
        return;
    }
    page.state.loading = true;
    page.dispatch(
        cx,
        |worker| worker.snapshot(),
        |page, result, _cx| {
            page.state.loading = false;
            match result {
                Ok(snapshot) => actions::apply_snapshot(page, snapshot),
                Err(error) => {
                    page.state.warnings = vec![SyncWarning {
                        agent_id: String::new(),
                        path: String::new(),
                        code: "snapshot".to_string(),
                        message: error,
                    }];
                }
            }
        },
    );
}
