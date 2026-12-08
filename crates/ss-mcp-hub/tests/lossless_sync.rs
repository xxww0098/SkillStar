#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

mod common;

use common::{SandboxEnv, assert_preserved_encoding, stdio_server};
use ss_core::infra::paths::mcp_backups_dir;
use ss_mcp_hub::edit::file::{read_lossless, write_lossless_with_backup};
use ss_mcp_hub::edit::jsonc::{parse_jsonc, patch_json_path};
use ss_mcp_hub::edit::toml_lossless::patch_toml_entry;
use ss_mcp_hub::formats::read_entries_from_target;
use ss_mcp_hub::library::{
    get_snapshot, import_found_server, remove_found_server, remove_server, save_server,
    set_server_paused, sync_all, toggle_server_agent,
};
use ss_mcp_hub::model::{
    ConflictStrategy, McpServer, StoreInstallRequest, Transport,
};
use ss_mcp_hub::probe::check_server;
use ss_mcp_hub::store::{featured::featured_servers, install_store_server, query_store};
use ss_mcp_hub::targets::{
    McpPathRoots, build_project_snippets, builtin_targets, project_targets,
    resolve_target_spec,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use tempfile::TempDir;

#[test]
fn jsonc_editor_preserves_comments_trailing_commas_custom_fields_and_siblings() {
    let sb = SandboxEnv::enter();
    let cursor_path = sb.home().join(".cursor/mcp.json");
    fs::create_dir_all(cursor_path.parent().unwrap()).unwrap();
    let initial = r#"{
  // User top comment
  "otherSetting": true,
  "mcpServers": {
    /* keep user custom entry */
    "user-custom": {
      "command": "echo",
      "args": ["hello"], // inline comment
    },
    "managed": {
      "command": "old-cmd",
      "timeout": 90,
      "autoApprove": ["ping"]
    }
  }
}
"#;
    fs::write(&cursor_path, initial).unwrap();

    // Update managed entry (also changing transport to http to prove stale owned keys disappear while `timeout`/`autoApprove` survive!)
    let srv = McpServer {
        name: "managed".into(),
        transport: Transport::Http,
        url: "https://example.com/mcp".into(),
        headers: BTreeMap::from([("Authorization".into(), "Bearer ${TOKEN}".into())]),
        agents: vec!["grok-build-desktop".into()],
        ..Default::default()
    };
    let snap = save_server(srv, None, ConflictStrategy::Replace).unwrap();
    assert!(snap.warnings.is_empty(), "warnings: {:?}", snap.warnings);

    let after = fs::read_to_string(&cursor_path).unwrap();
    assert!(after.contains("// User top comment"), "{after}");
    assert!(after.contains("/* keep user custom entry */"), "{after}");
    assert!(after.contains("// inline comment"), "{after}");
    assert!(after.contains("\"otherSetting\": true"), "{after}");
    assert!(after.contains("\"timeout\": 90"), "{after}");
    assert!(after.contains("\"autoApprove\""), "{after}");
    assert!(after.contains("${env:TOKEN}"), "Grok Build should use ${{env:VAR}}: {after}");

    let parsed = parse_jsonc(&after).unwrap();
    let m_obj = parsed["mcpServers"]["managed"].as_object().unwrap();
    assert!(m_obj.get("command").is_none(), "stale stdio key removed");
    assert_eq!(m_obj["url"], "https://example.com/mcp");

    let desktop = resolve_target_spec(&McpPathRoots::from_env(), "grok-build-desktop").unwrap();
    let servers = read_entries_from_target(&desktop, &cursor_path).unwrap();
    let managed = servers.iter().find(|s| s.name == "managed").unwrap();
    assert_eq!(managed.headers["Authorization"], "Bearer ${TOKEN}");

    // Re-syncing identical state produces zero extra backups and zero edits
    let backup_dir = mcp_backups_dir();
    let count_before = fs::read_dir(&backup_dir).unwrap().count();
    sync_all().unwrap();
    let count_after = fs::read_dir(&backup_dir).unwrap().count();
    assert_eq!(count_before, count_after, "no-op sync must not create backup");

    // Removing managed server deletes ONLY `managed` while leaving `user-custom` + comments + valid JSONC intact
    remove_server("managed").unwrap();
    let final_str = fs::read_to_string(&cursor_path).unwrap();
    assert!(final_str.contains("// User top comment"));
    assert!(final_str.contains("\"user-custom\""));
    assert!(!final_str.contains("\"managed\""));
    let final_parsed = parse_jsonc(&final_str).unwrap();
    assert!(final_parsed["mcpServers"]["user-custom"].is_object());
}

/// BOM and CRLF survive a read-modify-write of a plain file on every platform.
#[test]
fn bom_crlf_preserved_across_writes() {
    let _sb = SandboxEnv::enter();
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("mcp.json");

    let mut initial_bytes = Vec::from(b"\xEF\xBB\xBF".as_slice());
    initial_bytes.extend_from_slice(b"{\r\n  \"mcpServers\": {}\r\n}\r\n");
    fs::write(&path, &initial_bytes).unwrap();

    let (_, text, pres, _) = read_lossless(&path).unwrap().unwrap();
    assert!(pres.has_bom);
    assert!(pres.crlf);
    let patched = patch_json_path(
        &text,
        &["mcpServers"],
        "demo",
        Some(&serde_json::json!({ "command": "npx" })),
    )
    .unwrap();
    assert!(write_lossless_with_backup(&path, Some(&initial_bytes), &patched, &pres).unwrap());

    assert_preserved_encoding(&fs::read(&path).unwrap());
}

/// Symlinks are a unix property of the lossless editor: the write goes to the
/// link's target and the link stays a link. Windows needs a privilege to create
/// one, so the plain-file case above is what runs there.
#[cfg(unix)]
#[test]
fn bom_crlf_and_symlink_preserved_across_writes() {
    let _sb = SandboxEnv::enter();
    let dir = TempDir::new().unwrap();
    let real_file = dir.path().join("real_mcp.json");
    let link_path = dir.path().join("symlink_mcp.json");

    let mut initial_bytes = Vec::from(b"\xEF\xBB\xBF".as_slice());
    initial_bytes.extend_from_slice(b"{\r\n  \"mcpServers\": {}\r\n}\r\n");
    fs::write(&real_file, &initial_bytes).unwrap();
    std::os::unix::fs::symlink(&real_file, &link_path).unwrap();

    let (_, text, pres, resolved) = read_lossless(&link_path).unwrap().unwrap();
    assert!(pres.has_bom);
    assert!(pres.crlf);
    assert_eq!(
        fs::canonicalize(&resolved).unwrap(),
        fs::canonicalize(&real_file).unwrap()
    );

    let patched = patch_json_path(
        &text,
        &["mcpServers"],
        "demo",
        Some(&serde_json::json!({ "command": "npx" })),
    )
    .unwrap();
    let changed = write_lossless_with_backup(&link_path, Some(&initial_bytes), &patched, &pres).unwrap();
    assert!(changed);
    assert!(
        fs::symlink_metadata(&link_path)
            .unwrap()
            .file_type()
            .is_symlink(),
        "symlink must stay a symlink"
    );
    assert_preserved_encoding(&fs::read(&real_file).unwrap());
}

#[test]
fn toml_codex_lossless_preserves_projects_comments_and_ignores_bundled_runtimes() {
    let sb = SandboxEnv::enter();
    let codex_path = sb.home().join(".codex/config.toml");
    fs::create_dir_all(codex_path.parent().unwrap()).unwrap();
    let initial = r#"# Codex top comment
model = "gpt-5"

[projects."/Users/me/repo"]
trust_level = "trusted"

[mcp_servers.cua]
command = "/Applications/Codex.app/Contents/Resources/cua_node/bin/node"

[mcp_servers.alpha]
command = "old"
startup_timeout_sec = 45.0
custom_codex_note = "keep me"
"#;
    fs::write(&codex_path, initial).unwrap();

    let mut srv = McpServer {
        name: "alpha".into(),
        transport: Transport::Http,
        url: "https://mcp.example.com".into(),
        headers: BTreeMap::from([
            ("Authorization".into(), "Bearer ${AUTH_TOKEN}".into()),
            ("X-Env-Header".into(), "${HEADER_ENV}".into()),
            ("X-Static".into(), "plain".into()),
        ]),
        disabled_tools: vec!["dangerous_tool".into()],
        agents: vec!["codex".into()],
        ..Default::default()
    };
    save_server(srv.clone(), None, ConflictStrategy::Replace).unwrap();

    let after = fs::read_to_string(&codex_path).unwrap();
    assert!(after.contains("# Codex top comment"), "{after}");
    assert!(after.contains("[projects.\"/Users/me/repo\"]"), "{after}");
    assert!(after.contains("trust_level = \"trusted\""), "{after}");
    assert!(after.contains("custom_codex_note = \"keep me\""), "{after}");
    assert!(!after.contains("startup_timeout_sec"), "{after}");
    assert!(after.contains("bearer_token_env_var = \"AUTH_TOKEN\""), "{after}");
    assert!(after.contains("X-Env-Header = \"HEADER_ENV\""), "{after}");
    assert!(after.contains("disabled_tools = [\"dangerous_tool\"]"), "{after}");

    // Writing an explicit startup_timeout_sec sets it, and clearing it removes it again.
    srv.startup_timeout_sec = Some(60.0);
    save_server(srv.clone(), Some("alpha"), ConflictStrategy::Replace).unwrap();
    let with_timeout = fs::read_to_string(&codex_path).unwrap();
    assert!(with_timeout.contains("startup_timeout_sec = 60"), "{with_timeout}");

    srv.startup_timeout_sec = None;
    save_server(srv, Some("alpha"), ConflictStrategy::Replace).unwrap();
    let cleared_timeout = fs::read_to_string(&codex_path).unwrap();
    assert!(!cleared_timeout.contains("startup_timeout_sec"), "{cleared_timeout}");
    assert!(cleared_timeout.contains("custom_codex_note = \"keep me\""), "{cleared_timeout}");

    // Bundled `cua_node` server must not show up as unmanaged foundServer
    let snap = get_snapshot().unwrap();
    assert!(!snap.found.iter().any(|f| f.server.name == "cua"));

    // Untoggling removes ONLY alpha while leaving [projects.*] and `cua` intact
    toggle_server_agent("alpha", "codex", false).unwrap();
    let trimmed = fs::read_to_string(&codex_path).unwrap();
    assert!(trimmed.contains("[projects.\"/Users/me/repo\"]"));
    assert!(trimmed.contains("[mcp_servers.cua]"));
    assert!(!trimmed.contains("[mcp_servers.alpha]"));

    let _ = patch_toml_entry;
}

#[test]
fn pause_discovery_tools_off_and_supported_client_roundtrips() {
    let sb = SandboxEnv::enter();

    // Pre-seed an unmanaged Claude Code server.
    let claude_path = sb.home().join(".claude.json");
    fs::write(&claude_path, r#"{ "mcpServers": { "legacy-tool": { "command": "uvx", "args": ["mcp-server-git"] } } }"#).unwrap();

    // Create unrelated user Deny in Claude settings
    let settings_path = sb.home().join(".claude/settings.json");
    fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
    fs::write(&settings_path, r#"{ "permissions": { "deny": ["Bash(rm -rf:*)"] } }"#).unwrap();

    let snap = get_snapshot().unwrap();
    assert!(snap.found.iter().any(|f| f.agent_id == "claude" && f.server.name == "legacy-tool"));

    // Import into library
    let snap = import_found_server("claude", "legacy-tool", ConflictStrategy::Replace).unwrap();
    assert!(snap.found.is_empty());

    // Update disabled tools and pause/resume
    let mut updated = snap.servers[0].clone();
    updated.disabled_tools = vec!["dangerous_exec".into()];
    updated.agents = vec!["claude".into(), "opencode".into()];
    save_server(updated, None, ConflictStrategy::Replace).unwrap();

    let settings_txt = fs::read_to_string(&settings_path).unwrap();
    assert!(settings_txt.contains("Bash(rm -rf:*)"), "user deny kept");
    assert!(settings_txt.contains("mcp__legacy-tool__dangerous_exec"));

    // Paused removes server from claude.json without losing library entry
    set_server_paused("legacy-tool", true).unwrap();
    let claude_paused = fs::read_to_string(&claude_path).unwrap();
    assert!(!claude_paused.contains("\"legacy-tool\""));
    assert_eq!(get_snapshot().unwrap().servers.len(), 1);

    // Resume restores it
    set_server_paused("legacy-tool", false).unwrap();
    let claude_resumed = fs::read_to_string(&claude_path).unwrap();
    assert!(claude_resumed.contains("\"legacy-tool\""));

    // Unmanaged remove-found removes entry with backup
    let ghost_path = sb.home().join(".workbuddy/mcp.json");
    fs::create_dir_all(ghost_path.parent().unwrap()).unwrap();
    fs::write(&ghost_path, r#"{ "mcpServers": { "ghost": { "command": "echo" } } }"#).unwrap();
    let snap = remove_found_server("workbuddy", "ghost").unwrap();
    assert!(!snap.found.iter().any(|f| f.server.name == "ghost"));
    assert!(!fs::read_to_string(&ghost_path).unwrap().contains("\"ghost\""));

    let dsh_dir = sb.home().join(".dsh");
    fs::create_dir_all(dsh_dir.join("profiles/work")).unwrap();
    fs::write(
        dsh_dir.join("config.yaml"),
        "---\n- insert:\n    - id: user-plugin\n      name: \"user/other\"\n",
    )
    .unwrap();
    fs::write(dsh_dir.join("profiles/work/cordis.patch.yml"), "---\n").unwrap();

    let roots = McpPathRoots::from_env();
    let all_ids: Vec<String> = builtin_targets(&roots).into_iter().map(|t| t.id).collect();
    let universal = stdio_server("mem", &all_ids.iter().map(String::as_str).collect::<Vec<_>>());
    let snap_all = save_server(universal, None, ConflictStrategy::Replace).unwrap();
    assert!(
        snap_all.warnings.is_empty(),
        "stdio server must sync cleanly to every supported client: {:?}",
        snap_all.warnings
    );

    for target in builtin_targets(&roots) {
        let entries = read_entries_from_target(&target, &target.primary_path).unwrap();
        let managed = entries.iter().find(|s| s.name == "mem").unwrap_or_else(|| panic!("missing mem for {}", target.id));
        assert_eq!(managed.command, "npx", "{}", target.id);
    }

    // Verify DSH: the server's one row lands in the home layer, which reaches every
    // profile. config.yaml, which DSH no longer reads, and the profile patch stay as they are.
    let dsh_after = fs::read_to_string(dsh_dir.join("cordis.patch.yml")).unwrap();
    assert!(dsh_after.contains("- insert: # skillstar"), "{dsh_after}");
    assert!(dsh_after.contains("!!js process.env.MY_API_TOKEN"), "{dsh_after}");
    let legacy = fs::read_to_string(dsh_dir.join("config.yaml")).unwrap();
    assert!(
        legacy.contains("user/other") && !legacy.contains("skillstar"),
        "{legacy}"
    );
    assert_eq!(
        fs::read_to_string(dsh_dir.join("profiles/work/cordis.patch.yml")).unwrap(),
        "---\n"
    );

    // Verify agy alias toggle routes cleanly to `antigravity`
    toggle_server_agent("mem", "agy", false).unwrap();
    let agy_spec = resolve_target_spec(&roots, "antigravity").unwrap();
    let agy_entries = read_entries_from_target(&agy_spec, &agy_spec.primary_path).unwrap();
    assert!(!agy_entries.iter().any(|s| s.name == "mem"));

    // Verify SSE rejection warning on no-sse formats (e.g. DSH & Codex)
    let sse_srv = McpServer {
        name: "events".into(),
        transport: Transport::Sse,
        url: "https://events.example.com/sse".into(),
        agents: vec!["claude".into(), "codex".into(), "dsh".into()],
        ..Default::default()
    };
    let snap_sse = save_server(sse_srv, None, ConflictStrategy::Replace).unwrap();
    assert!(snap_sse.warnings.iter().any(|w| w.agent_id == "codex" && w.code == "unsupported_sse"));
    assert!(snap_sse.warnings.iter().any(|w| w.agent_id == "dsh" && w.code == "unsupported_sse"));

    // Every supported project format has a preview.
    let snippets = build_project_snippets(None, &snap_sse.servers, &[]);
    assert_eq!(snippets.len(), project_targets().len());
    assert!(snippets.iter().any(|s| s.agent_id == "codex" && s.content.contains("[mcp_servers.mem]")));
    assert!(!snippets.iter().any(|s| s.agent_id == "gemini"));

}

#[tokio::test]
async fn paste_store_and_stdio_probe_work_end_to_end() {
    // `_sb` keeps the sandbox alive; `_` would drop it at once.
    let _sb = SandboxEnv::enter();

    // 1. Curated featured list & offline snapshot pass schema/uniqueness/template invariants
    let featured = featured_servers();
    assert!(!featured.is_empty());
    let mut featured_ids = BTreeSet::new();
    let mut featured_names = BTreeSet::new();
    for item in &featured {
        assert!(!item.id.trim().is_empty());
        assert!(!item.id.starts_with("magpie-"));
        assert!(featured_ids.insert(item.id.clone()), "duplicate featured id: {}", item.id);
        assert!(featured_names.insert(item.name.clone()), "duplicate featured name: {}", item.name);
        ss_mcp_hub::env_refs::validate_server(&item.template)
            .unwrap_or_else(|e| panic!("invalid featured template '{}': {e}", item.id));
    }

    let snapshot_items = ss_mcp_hub::store::snapshot::search_snapshot("", 500);
    assert!(!snapshot_items.is_empty());
    for item in &snapshot_items {
        ss_mcp_hub::env_refs::validate_server(&item.template)
            .unwrap_or_else(|e| panic!("invalid snapshot template '{}': {e}", item.id));
    }

    // 2. Offline store query searches both featured and embedded market_servers.json snapshot
    let res = query_store("playwright", false, 20).await.unwrap();
    assert!(!res.online_used);
    assert!(res.items.iter().any(|i| i.id == "playwright"));

    let snap_res = query_store("browser-use", false, 20).await.unwrap();
    assert!(snap_res.items.iter().any(|i| i.id.contains("browser-use")));

    // Install store item with header input formatting (`Bearer {}`)
    let gh_item = featured.iter().find(|i| i.id == "github").unwrap().clone();
    let mut values = BTreeMap::new();
    values.insert("Authorization".into(), "ghp_test123".into());
    let snap = install_store_server(StoreInstallRequest {
        item: gh_item,
        name: Some("my-github".into()),
        values,
        agents: vec!["claude".into()],
    })
    .unwrap();
    let installed = snap.servers.iter().find(|s| s.name == "my-github").unwrap();
    assert_eq!(
        installed.headers.get("Authorization").map(String::as_str),
        Some("Bearer ghp_test123")
    );

    // 3. Adaptive paste parsing (CLI & JSONC)
    let cli = ss_mcp_hub::parse_pasted_config(
        "claude mcp add -t http -H \"Authorization: Bearer x\" linear https://mcp.linear.app/mcp",
    )
    .unwrap();
    assert_eq!(cli.servers[0].name, "linear");
    assert_eq!(cli.servers[0].transport, Transport::Http);

    // 4. Live stdio probe over piped subprocess if `python3` or `sh` is present
    #[cfg(unix)]
    if which::which("sh").is_ok() {
        let mock_srv = McpServer {
            name: "mock-stdio".into(),
            transport: Transport::Stdio,
            command: "sh".into(),
            args: vec![
                "-c".into(),
                concat!(
                    "while IFS= read -r line; do ",
                    "case \"$line\" in ",
                    "*\\\"initialize\\\"*) printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2024-11-05\",\"serverInfo\":{\"name\":\"mock-srv\",\"version\":\"0.1.0\"}}}' ;; ",
                    "*\\\"tools/list\\\"*) printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"ping\",\"description\":\"Ping pong\"}]}}' ; break ;; ",
                    "esac; ",
                    "done"
                )
                .into(),
            ],
            ..Default::default()
        };
        let chk = check_server(&mock_srv).await;
        assert!(chk.ok, "probe failed: {:?}", chk.error);
        assert_eq!(chk.server_name, "mock-srv");
        assert_eq!(chk.tools.len(), 1);
        assert_eq!(chk.tools[0].name, "ping");
    }
}

#[test]
fn transport_change_withdraws_incompatible_agent_without_leaving_ghost_entry() {
    let sb = SandboxEnv::enter();
    let roots = McpPathRoots::from_env();
    // Pick a `no-sse` target inside sandbox (e.g. codex, which supports http & stdio, not sse)
    let codex_spec = resolve_target_spec(&roots, "codex").unwrap();
    fs::create_dir_all(codex_spec.primary_path.parent().unwrap()).unwrap();

    let srv = stdio_server("switch-test", &["codex"]);
    save_server(srv, None, ConflictStrategy::Replace).unwrap();
    let before_entries = read_entries_from_target(&codex_spec, &codex_spec.primary_path).unwrap();
    assert!(before_entries.iter().any(|s| s.name == "switch-test"));

    // Switching transport to SSE makes `codex` unsupported (`no-sse`):
    // sync must withdraw old stdio entry from config.toml instead of leaving a ghost entry.
    let updated = McpServer {
        name: "switch-test".into(),
        transport: Transport::Sse,
        url: "https://sse.example.com/events".into(),
        agents: vec!["codex".into()],
        ..Default::default()
    };
    let snap = save_server(updated, Some("switch-test"), ConflictStrategy::Replace).unwrap();
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.agent_id == "codex" && w.code == "unsupported_sse"),
        "expected unsupported_sse warning: {:?}",
        snap.warnings
    );

    let after_entries = read_entries_from_target(&codex_spec, &codex_spec.primary_path).unwrap();
    assert!(
        !after_entries.iter().any(|s| s.name == "switch-test"),
        "stale stdio entry remained on disk: {after_entries:?}"
    );
    assert!(
        !snap
            .found
            .iter()
            .any(|f| f.agent_id == "codex" && f.server.name == "switch-test"),
        "ghost unmanaged entry appeared in found: {:?}",
        snap.found
    );
    let _ = sb;
}

#[test]
fn opencode_can_clear_its_managed_tool_disables() {
    let _sb = SandboxEnv::enter();
    let spec = resolve_target_spec(&McpPathRoots::from_env(), "opencode").unwrap();
    let mut srv = stdio_server("tool-filter-srv", &["opencode"]);
    srv.disabled_tools = vec!["dangerous_exec".into()];
    save_server(srv.clone(), None, ConflictStrategy::Replace).unwrap();
    let settings = || parse_jsonc(&fs::read_to_string(&spec.primary_path).unwrap()).unwrap();
    assert_eq!(settings()["tools"]["tool-filter-srv_dangerous_exec"], false);

    srv.disabled_tools.clear();
    save_server(srv, Some("tool-filter-srv"), ConflictStrategy::Replace).unwrap();
    assert!(
        settings()["tools"]
            .get("tool-filter-srv_dangerous_exec")
            .is_none()
    );
}

#[test]
fn backups_list_and_restore_handles_absent_file_and_existing_content() {
    let sb = SandboxEnv::enter();
    let claude_path = sb.home().join(".claude.json");
    assert!(!claude_path.exists());

    // First write creates `.absent.bak` before creating `.claude.json`
    let srv1 = stdio_server("first-srv", &["claude"]);
    save_server(srv1, None, ConflictStrategy::Replace).unwrap();
    assert!(claude_path.exists());

    let backups = ss_mcp_hub::list_backups(None).unwrap();
    assert!(!backups.is_empty(), "expected at least one backup entry");
    let absent_bak = backups
        .iter()
        .find(|b| {
            !b.existed
                && b.target_path
                    .as_deref()
                    .map(|p| std::path::Path::new(p) == claude_path)
                    .unwrap_or(false)
        })
        .expect("expected absent marker backup for newly created .claude.json");

    // Second write backs up the prior `.claude.json` content
    let first_disk = fs::read_to_string(&claude_path).unwrap();
    let srv2 = stdio_server("second-srv", &["claude"]);
    save_server(srv2, None, ConflictStrategy::Replace).unwrap();
    assert!(fs::read_to_string(&claude_path).unwrap().contains("second-srv"));

    let backups2 = ss_mcp_hub::list_backups(None).unwrap();
    let canon_claude = fs::canonicalize(&claude_path).unwrap();
    let latest_non_absent = backups2
        .iter()
        .find(|b| {
            b.existed
                && b.target_path
                    .as_deref()
                    .map(|p| {
                        let pb = std::path::PathBuf::from(p);
                        fs::canonicalize(&pb).unwrap_or(pb) == canon_claude
                    })
                    .unwrap_or(false)
        })
        .unwrap_or_else(|| {
            panic!("expected content backup before second write; backups2={backups2:#?}")
        });

    let restored_prev = ss_mcp_hub::restore_backup(&latest_non_absent.id, None).unwrap();
    assert!(!restored_prev.removed_new_file);
    assert_eq!(fs::read_to_string(&claude_path).unwrap(), first_disk);

    // Restoring the `.absent.bak` removes `.claude.json` back to its pre-creation state
    let restored_absent = ss_mcp_hub::restore_backup(&absent_bak.id, None).unwrap();
    assert!(restored_absent.removed_new_file);
    assert!(!claude_path.exists());
}
