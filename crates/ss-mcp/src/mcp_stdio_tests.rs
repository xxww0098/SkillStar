use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::{is_mcp_invocation, is_mcp_serve, serve_with};
use crate::test_support::ENV_LOCK;

#[test]
fn serve_without_stdio_writes_only_stderr() {
    let mut stderr = Vec::new();
    let code = serve_with(
        &["skillstar".into(), "mcp".into(), "serve".into()],
        &mut stderr,
    );
    assert_ne!(code, 0);
    let text = String::from_utf8(stderr).expect("stderr is utf-8");
    assert!(text.contains("--stdio"), "{text}");
    assert!(!text.contains('{'), "usage errors stay off JSON: {text}");
}

#[test]
fn serve_stdio_discover_emits_only_jsonrpc() {
    let _guard = futures::executor::block_on(ENV_LOCK.lock());
    let temp = tempfile::tempdir().expect("tempdir");
    let previous_data = std::env::var_os("SKILLSTAR_DATA_DIR");
    let previous_home = std::env::var_os("HOME");
    let previous_log = std::env::var_os("RUST_LOG");
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe {
        std::env::set_var("SKILLSTAR_DATA_DIR", temp.path().join("data"));
        std::env::set_var("HOME", temp.path().join("home"));
        std::env::set_var("RUST_LOG", "trace");
    }

    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let (client, server) = tokio::io::duplex(64 * 1024);
            let server_task = tokio::spawn(super::stdio::serve_transport(server));
            let (client_read, mut client_write) = tokio::io::split(client);
            let discover = r#"{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"probe","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}}}}"#;
            client_write.write_all(discover.as_bytes()).await?;
            client_write.write_all(b"\n").await?;
            let tools = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"probe","version":"0"},"io.modelcontextprotocol/clientCapabilities":{}}}}"#;
            client_write.write_all(tools.as_bytes()).await?;
            client_write.write_all(b"\n").await?;
            client_write.shutdown().await?;

            let mut lines = BufReader::new(client_read).lines();
            let mut frames = Vec::new();
            while let Some(line) = lines.next_line().await? {
                if !line.is_empty() {
                    frames.push(line);
                }
            }
            server_task.await.expect("server task")
                .expect("server");
            Ok::<_, anyhow::Error>(frames)
        });

    restore_env("SKILLSTAR_DATA_DIR", previous_data);
    restore_env("HOME", previous_home);
    restore_env("RUST_LOG", previous_log);

    let frames = result.expect("stdio session");
    assert!(frames.len() >= 2, "{frames:?}");
    for frame in &frames {
        assert!(frame.starts_with('{'), "stdout frame is not JSON: {frame}");
        let value: serde_json::Value = serde_json::from_str(frame).expect("json");
        assert_eq!(value["jsonrpc"], "2.0");
        assert!(
            value.get("method").is_none(),
            "server must not emit requests: {frame}"
        );
    }
    let discover: serde_json::Value = serde_json::from_str(&frames[0]).unwrap();
    assert_eq!(discover["id"], 1);
    assert_eq!(
        discover["result"]["supportedVersions"],
        serde_json::json!(["2026-07-28"])
    );
    assert!(discover["result"]["capabilities"].get("roots").is_none());
    let tools: serde_json::Value = serde_json::from_str(&frames[1]).unwrap();
    assert_eq!(tools["id"], 2);
    let mut names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "apply_project_skills",
            "get_project_skills",
            "recommend_project_skills",
        ]
    );
}

#[test]
fn initialize_is_rejected() {
    let _guard = futures::executor::block_on(ENV_LOCK.lock());
    let temp = tempfile::tempdir().expect("tempdir");
    let previous_data = std::env::var_os("SKILLSTAR_DATA_DIR");
    let previous_home = std::env::var_os("HOME");
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe {
        std::env::set_var("SKILLSTAR_DATA_DIR", temp.path().join("data"));
        std::env::set_var("HOME", temp.path().join("home"));
    }
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let (client, server) = tokio::io::duplex(64 * 1024);
            let server_task = tokio::spawn(super::stdio::serve_transport(server));
            let (client_read, mut client_write) = tokio::io::split(client);
            let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}"#;
            client_write.write_all(initialize.as_bytes()).await?;
            client_write.write_all(b"\n").await?;
            client_write.shutdown().await?;
            let mut lines = BufReader::new(client_read).lines();
            let frame = lines.next_line().await?.expect("error frame");
            let _ = server_task.await;
            Ok::<_, anyhow::Error>(frame)
        });
    restore_env("SKILLSTAR_DATA_DIR", previous_data);
    restore_env("HOME", previous_home);
    let frame: serde_json::Value = serde_json::from_str(&result.expect("frame")).unwrap();
    assert_eq!(frame["id"], 1);
    assert_eq!(frame["error"]["code"], -32022);
    assert_eq!(
        frame["error"]["data"]["supported"],
        serde_json::json!(["2026-07-28"])
    );
}

#[test]
fn askpass_env_does_not_swallow_mcp() {
    let _guard = futures::executor::block_on(ENV_LOCK.lock());
    let previous = std::env::var_os("SKILLSTAR_GIT_ASKPASS_MODE");
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe { std::env::set_var("SKILLSTAR_GIT_ASKPASS_MODE", "1") };

    let serve_args = vec![
        "skillstar".into(),
        "mcp".into(),
        "serve".into(),
        "--stdio".into(),
    ];
    let approve_args = vec![
        "skillstar".into(),
        "mcp".into(),
        "approve".into(),
        "abcd".into(),
    ];
    let swallowed = |args: &[String]| {
        if is_mcp_serve(args) || is_mcp_invocation(args) {
            false
        } else {
            ss_git::transport::handle_internal_askpass(args)
        }
    };

    restore_env("SKILLSTAR_GIT_ASKPASS_MODE", previous);
    assert!(is_mcp_serve(&serve_args));
    assert!(!is_mcp_serve(&approve_args));
    assert!(!swallowed(&serve_args));
    assert!(!swallowed(&approve_args));
}

/// Puts `key` back to `previous`, removing it when it was unset.
///
/// The caller holds the test env lock.
fn restore_env(key: &str, previous: Option<std::ffi::OsString>) {
    // SAFETY: test helper; every caller holds the test env lock while it runs.
    unsafe {
        match previous {
            Some(value) => std::env::set_var(key, value),
            None => std::env::remove_var(key),
        }
    }
}
