//! The sync layer's half of MCP routing: with the router on, a `route`d server
//! reaches an agent as the router's endpoint, while the fields that name the
//! server itself — its command, URL and secret headers — stay in
//! `library.json`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

#[allow(dead_code, reason = "each test file uses a different part of the shared fixtures")]
mod common;

use common::{SandboxEnv, stdio_server};
use ss_mcp_hub::library::sync::sync_library_with_roots;
use ss_mcp_hub::targets::{McpPathRoots, builtin_targets};
use ss_mcp_hub::{LibraryFile, McpServer, Transport};

const PORT: u16 = 27316;

fn router_config(enabled: bool) {
    let path = ss_core::infra::paths::mcp_router_config_path();
    std::fs::create_dir_all(path.parent().expect("a config directory")).expect("config dir");
    std::fs::write(
        &path,
        format!("{{\"enabled\":{enabled},\"port\":{PORT}}}"),
    )
    .expect("write the router preference");
}

fn sync_one(roots: &McpPathRoots, server: McpServer) -> String {
    let mut library = LibraryFile {
        servers: vec![server],
        ..Default::default()
    };
    let warnings = sync_library_with_roots(roots, &mut library).expect("sync the library");
    assert!(
        warnings.iter().all(|warning| warning.code != "write_failed"),
        "{warnings:?}"
    );
    let spec = builtin_targets(roots)
        .into_iter()
        .find(|spec| spec.id == "claude")
        .expect("the claude target");
    std::fs::read_to_string(&spec.primary_path).expect("the agent config was written")
}

#[test]
fn a_routed_server_is_written_as_the_router_endpoint() {
    let sandbox = SandboxEnv::enter();
    router_config(true);
    let roots = McpPathRoots::from_sandbox(sandbox.home().to_path_buf());

    let mut server = stdio_server("routed", &["claude"]);
    server.route = true;
    server.env.insert("SECRET".into(), "s3cr3t".into());
    let raw = sync_one(&roots, server);

    assert!(
        raw.contains(&format!("http://127.0.0.1:{PORT}/mcp/claude")),
        "{raw}"
    );
    assert!(!raw.contains("npx"), "the command stays out of the config: {raw}");
    assert!(!raw.contains("s3cr3t"), "secrets stay out of the config: {raw}");
}

#[test]
fn with_the_router_off_the_server_is_written_directly() {
    let sandbox = SandboxEnv::enter();
    router_config(false);
    let roots = McpPathRoots::from_sandbox(sandbox.home().to_path_buf());

    let mut server = stdio_server("routed", &["claude"]);
    server.route = true;
    let raw = sync_one(&roots, server);

    assert!(raw.contains("npx"), "{raw}");
    assert!(!raw.contains("27316"), "{raw}");
}

#[test]
fn a_server_that_is_not_routed_stays_direct() {
    let sandbox = SandboxEnv::enter();
    router_config(true);
    let roots = McpPathRoots::from_sandbox(sandbox.home().to_path_buf());

    let raw = sync_one(&roots, stdio_server("direct", &["claude"]));
    assert!(raw.contains("npx"), "{raw}");
    assert!(!raw.contains("/mcp/claude"), "{raw}");
}

#[test]
fn a_legacy_sse_server_is_never_routed() {
    let sandbox = SandboxEnv::enter();
    router_config(true);
    let roots = McpPathRoots::from_sandbox(sandbox.home().to_path_buf());

    let server = McpServer {
        name: "legacy".into(),
        transport: Transport::Sse,
        url: "https://mcp.example.com/sse".into(),
        route: true,
        agents: vec!["claude".into()],
        ..Default::default()
    };
    let raw = sync_one(&roots, server);
    assert!(raw.contains("mcp.example.com"), "{raw}");
    assert!(!raw.contains("27316"), "{raw}");
}
