//! MCP client selection, configuration formats and upgrades from the previous roster.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

#[allow(dead_code, reason = "each test file uses a different part of the shared fixtures")]
mod common;

use common::{SandboxEnv, stdio_server};
use ss_mcp_hub::edit::jsonc::parse_jsonc;
use ss_mcp_hub::formats::read_entries_from_target;
use ss_mcp_hub::targets::{
    McpPathRoots, build_project_snippets, builtin_targets, canonical_agent_id, project_targets,
    resolve_target_spec,
};
use ss_mcp_hub::{
    ConflictStrategy, McpServer, Transport, get_snapshot, remove_found_server, remove_server,
    save_server, sync_all,
};
use std::fs;

#[test]
fn mcp_targets_match_the_supported_clients_and_project_targets_are_a_subset() {
    let sb = SandboxEnv::enter();
    let roots = McpPathRoots::from_env();
    assert_eq!(roots.home_dir, sb.home());
    let targets = builtin_targets(&roots);
    let clients: Vec<_> = targets
        .iter()
        .map(|t| (t.id.as_str(), t.name.as_str()))
        .collect();
    assert_eq!(
        clients,
        [
            ("grok-build-desktop", "Grok Build"),
            ("grok", "Grok"),
            ("codex", "Codex"),
            ("claude", "Claude Code"),
            ("antigravity", "Antigravity"),
            ("opencode", "OpenCode"),
            ("pi", "Pi"),
            ("omp", "omp"),
            ("zcode", "ZCode"),
            ("workbuddy", "Workbuddy CN"),
            ("devin", "Devin"),
            ("dsh", "DeepSeek Harness"),
            ("muse-code", "Muse Code"),
            ("amp", "Amp"),
            ("kiro", "Kiro"),
        ]
    );
    assert_eq!(canonical_agent_id("agy"), "antigravity");
    assert_eq!(resolve_target_spec(&roots, "kiro-cli").unwrap().id, "kiro");
    assert_eq!(
        resolve_target_spec(&roots, "grok-build-tui").unwrap().id,
        "grok"
    );
    for retired in ["cursor", "grok-app", "gemini-cli", "deveco", "workbuddy-ai"] {
        assert!(resolve_target_spec(&roots, retired).is_err(), "{retired}");
    }
    for project in project_targets() {
        assert!(
            clients.contains(&(project.agent_id, project.agent_name)),
            "{}",
            project.agent_id
        );
    }
}

#[test]
fn grok_desktop_and_tui_use_independent_files_and_detection() {
    let sb = SandboxEnv::enter();
    let roots = McpPathRoots::from_env();
    let tui = sb.home().join(".grok/config.toml");
    let desktop = sb.home().join(".cursor/mcp.json");

    save_server(
        stdio_server("terminal", &["grok-build-tui"]),
        None,
        ConflictStrategy::Replace,
    )
    .unwrap();
    assert!(
        fs::read_to_string(&tui)
            .unwrap()
            .contains("[mcp_servers.terminal]")
    );
    assert!(!desktop.exists());

    save_server(
        stdio_server("desktop", &["grok-build-desktop"]),
        None,
        ConflictStrategy::Replace,
    )
    .unwrap();
    let json = parse_jsonc(&fs::read_to_string(&desktop).unwrap()).unwrap();
    assert_eq!(json["mcpServers"]["desktop"]["command"], "npx");
    assert!(json["mcpServers"].get("terminal").is_none());
    assert!(!fs::read_to_string(&tui).unwrap().contains("desktop"));

    assert!(resolve_target_spec(&roots, "grok").unwrap().installed);
    assert!(
        !resolve_target_spec(&roots, "grok-build-desktop")
            .unwrap()
            .installed
    );
    #[cfg(target_os = "macos")]
    {
        fs::create_dir_all(sb.home().join("Applications/Grok Build.app")).unwrap();
        assert!(
            resolve_target_spec(&roots, "grok-build-desktop")
                .unwrap()
                .installed
        );
    }
}

#[test]
fn retired_clients_are_rejected_and_their_existing_files_are_preserved() {
    let sb = SandboxEnv::enter();
    let contents = r#"{ "mcpServers": { "old-only": { "command": "old" } } }"#;
    for rel in [
        ".cursor/mcp.json",
        ".copilot/mcp-config.json",
        ".codebuddy/mcp.json",
    ] {
        let path = sb.home().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    let snapshot = get_snapshot().unwrap();
    assert!(snapshot.found.is_empty(), "{:?}", snapshot.found);
    for id in [
        "cursor",
        "copilot",
        "codebuddy",
        "deveco",
        "liveagent",
        "zed",
    ] {
        assert!(
            save_server(stdio_server("new", &[id]), None, ConflictStrategy::Replace).is_err(),
            "{id}"
        );
        assert!(remove_found_server(id, "old-only").is_err(), "{id}");
    }
    sync_all().unwrap();
    for rel in [
        ".cursor/mcp.json",
        ".copilot/mcp-config.json",
        ".codebuddy/mcp.json",
    ] {
        assert_eq!(fs::read_to_string(sb.home().join(rel)).unwrap(), contents);
    }
}

#[test]
fn legacy_library_drops_retired_ids_and_merges_ownership_for_same_client_aliases() {
    let sb = SandboxEnv::enter();
    let gemini_settings = sb.home().join(".gemini/settings.json");
    fs::create_dir_all(gemini_settings.parent().unwrap()).unwrap();
    let original_gemini =
        r#"{ "mcpServers": { "gemini-only": { "httpUrl": "https://example.com/mcp" } } }"#;
    fs::write(&gemini_settings, original_gemini).unwrap();

    // Legacy library.json referencing `gemini` and `gemini-cli` must be cleaned without touching ~/.gemini/settings.json.
    let lib_path = ss_core::infra::paths::mcp_library_path();
    fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    fs::write(
        &lib_path,
        r#"{
  "version": 1,
  "servers": [
    {
      "name": "demo",
      "transport": "stdio",
      "command": "npx",
      "agents": ["claude", "gemini", "gemini-cli", "kiro-cli", "kiro", "grok-app", "cursor"]
    },
    {"name":"retired-only","command":"echo","agents":["grok-app","cursor"]}
  ],
  "applied": {
    "kiro-cli": { "mcp": ["kiro-old"] },
    "kiro": { "mcp": ["kiro-new"] },
    "grok-app": { "mcp": ["demo"] },
    "cursor": { "mcp": ["demo"] },
    "gemini": { "mcp": ["demo"] },
    "gemini-cli": { "mcp": ["demo"] }
  }
}"#,
    )
    .unwrap();

    let snap = get_snapshot().unwrap();
    assert!(
        !snap
            .found
            .iter()
            .any(|f| f.agent_id == "gemini" || f.server.name == "gemini-only")
    );
    assert_eq!(snap.servers[0].agents, ["claude", "kiro"]);
    assert_eq!(snap.servers[1].name, "retired-only");
    assert!(snap.servers[1].agents.is_empty());
    assert_eq!(
        fs::read_to_string(&gemini_settings).unwrap(),
        original_gemini
    );

    let persisted = fs::read_to_string(&lib_path).unwrap();
    assert!(
        !persisted.contains("gemini"),
        "legacy gemini ledger must be purged: {persisted}"
    );

    let lib: serde_json::Value = serde_json::from_str(&persisted).unwrap();
    assert_eq!(
        lib["applied"],
        serde_json::json!({"kiro": {"mcp": ["kiro-new", "kiro-old"]}})
    );
    let after = sync_all().unwrap();
    assert!(after.warnings.is_empty(), "{:?}", after.warnings);
    assert!(!sb.home().join(".cursor/mcp.json").exists());
    assert!(!sb.home().join(".grok/config.toml").exists());
    assert_eq!(
        fs::read_to_string(&gemini_settings).unwrap(),
        original_gemini
    );

    let rejected = save_server(
        stdio_server("bad", &["gemini"]),
        None,
        ConflictStrategy::Replace,
    );
    assert!(rejected.is_err());
}

#[test]
fn amp_and_muse_use_their_own_settings_and_project_formats() {
    let sb = SandboxEnv::enter();
    let amp = sb.home().join(".config/amp/settings.jsonc");
    let muse = sb.home().join(".config/muse/settings.json");
    for path in [&amp, &muse] {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
    }
    fs::write(
        &amp,
        r#"{
  // my settings
  "amp.tools.disable": [],
}"#,
    )
    .unwrap();
    let srv = McpServer {
        name: "docs".into(),
        transport: Transport::Http,
        url: "https://example.org/mcp".into(),
        agents: vec!["amp".into(), "muse-code".into()],
        startup_timeout_sec: Some(15.0),
        ..Default::default()
    };
    let saved = save_server(srv.clone(), None, ConflictStrategy::Replace).unwrap();
    assert!(saved.warnings.is_empty(), "{:?}", saved.warnings);
    let amp_text = fs::read_to_string(&amp).unwrap();
    assert!(amp_text.contains("// my settings"));
    assert_eq!(
        parse_jsonc(&amp_text).unwrap()["amp.mcpServers"]["docs"]["url"],
        srv.url
    );
    assert_eq!(
        ss_mcp_hub::parse_pasted_config(&amp_text).unwrap().servers[0].name,
        "docs"
    );
    let settings = || parse_jsonc(&fs::read_to_string(&muse).unwrap()).unwrap();
    assert_eq!(settings()["schema_version"], 1);
    assert_eq!(
        settings()["mcp_servers"]["docs"]["transport"],
        "streamable_http"
    );
    assert_eq!(
        settings()["mcp_servers"]["docs"]["startup_timeout_sec"],
        15.0
    );

    let ambiguous = r#"{"schema_version":1,"mcpServers":{},"mcp_servers":{"old":{"command":"echo"}}}"#;
    fs::write(&muse, ambiguous).unwrap();
    let warnings = sync_all().unwrap().warnings;
    assert!(warnings.iter().any(|w| w.agent_id == "muse-code" && w.code == "write_failed"));
    assert_eq!(fs::read_to_string(&muse).unwrap(), ambiguous);

    // An existing camelCase config keeps its spelling and unrelated fields.
    fs::write(&muse, r#"{"schema_version":1,"mcpServers":{"docs":{"type":"stdio","command":"old","cwd":"/docs","framing":"content_length"}}}"#).unwrap();
    let synced = sync_all().unwrap();
    assert!(synced.warnings.is_empty(), "{:?}", synced.warnings);
    assert!(settings().get("mcp_servers").is_none());
    let entry = &settings()["mcpServers"]["docs"];
    assert_eq!(entry["type"], "streamable-http");
    assert_eq!(entry["cwd"], "/docs");
    assert!(entry.get("command").is_none() && entry.get("framing").is_none());

    let previews = build_project_snippets(None, &saved.servers, &srv.agents);
    let preview = |id: &str| {
        parse_jsonc(&previews.iter().find(|p| p.agent_id == id).unwrap().content).unwrap()
    };
    assert_eq!(preview("amp")["amp.mcpServers"]["docs"]["url"], srv.url);
    assert_eq!(
        preview("muse-code")["mcpServers"]["docs"]["type"],
        "streamable-http"
    );
    assert!(preview("muse-code").get("schema_version").is_none());

    remove_server("docs").unwrap();
    assert!(settings()["mcpServers"].get("docs").is_none());
    assert!(
        parse_jsonc(&fs::read_to_string(amp).unwrap()).unwrap()["amp.mcpServers"]
            .get("docs")
            .is_none()
    );
}

#[test]
fn read_json_servers_decodes_claude_opencode_disabled_tools_and_paused_states() {
    let _sb = SandboxEnv::enter();
    let roots = McpPathRoots::from_env();

    // Claude with permissions.deny
    let claude = resolve_target_spec(&roots, "claude").unwrap();
    fs::create_dir_all(
        claude
            .claude_settings_path
            .as_ref()
            .unwrap()
            .parent()
            .unwrap(),
    )
    .unwrap();
    fs::write(
        &claude.primary_path,
        r#"{ "mcpServers": { "fs": { "command": "npx", "args": ["-y", "fs"] } } }"#,
    )
    .unwrap();
    fs::write(
        claude.claude_settings_path.as_ref().unwrap(),
        r#"{ "permissions": { "deny": ["mcp__fs__write_file", "Bash(rm:*)"] } }"#,
    )
    .unwrap();
    let claude_srvs = read_entries_from_target(&claude, &claude.primary_path).unwrap();
    assert_eq!(claude_srvs[0].disabled_tools, vec!["write_file"]);

    // OpenCode with tools.<srv>_<tool> = false and enabled: false
    let opencode = resolve_target_spec(&roots, "opencode").unwrap();
    fs::create_dir_all(opencode.primary_path.parent().unwrap()).unwrap();
    fs::write(
        &opencode.primary_path,
        r#"{ "mcp": { "mem": { "type": "local", "command": ["npx", "mem"], "enabled": false } }, "tools": { "mem_drop_db": false, "other_tool": true } }"#,
    )
    .unwrap();
    let oc_srvs = read_entries_from_target(&opencode, &opencode.primary_path).unwrap();
    assert!(oc_srvs[0].paused);
    assert_eq!(oc_srvs[0].disabled_tools, vec!["drop_db"]);

    let kiro = resolve_target_spec(&roots, "kiro").unwrap();
    fs::create_dir_all(kiro.primary_path.parent().unwrap()).unwrap();
    fs::write(
        &kiro.primary_path,
        r#"{"mcpServers":{"off":{"disabled":true,"command":"uvx"}}}"#,
    )
    .unwrap();
    let entries = read_entries_from_target(&kiro, &kiro.primary_path).unwrap();
    assert!(entries[0].paused);
    assert_eq!(entries[0].command, "uvx");
}
