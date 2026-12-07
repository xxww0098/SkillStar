//! The loopback MCP router's life in the GUI process.
//!
//! Same shape as the other wakes (`channel_wake`, `skill_wake`): it runs only
//! while the desktop shell runs — closing the window hides it, D-115 — and it
//! follows `config/mcp_router.json` without a restart: off, on, another port.
//! The router itself is `ss_mcp_hub::router`; `skillstar mcp route` is the
//! foreground face for a terminal or a headless machine.

/// Keep the router in step with the preference for as long as the process lives.
pub fn spawn(handle: &tokio::runtime::Handle) {
    handle.spawn(ss_mcp_hub::router::supervise());
}
