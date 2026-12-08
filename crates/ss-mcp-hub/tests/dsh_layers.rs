//! DeepSeek Harness composes patch layers, each profile's own under a home layer
//! that reaches every profile. These tests pin how the hub writes, finds and takes
//! over MCP rows across them (D-123).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

mod common;

use common::{SandboxEnv, assert_preserved_encoding, stdio_server};
use ss_mcp_hub::AppliedAgentLedger;
use ss_mcp_hub::edit::file::read_lossless;
use ss_mcp_hub::library::{
    get_snapshot, import_found_server, read_library_unlocked, remove_found_server, remove_server,
    save_server, sync_all, write_library_unlocked,
};
use ss_mcp_hub::model::{ConflictStrategy, McpFormat, McpServer, SyncWarning, Transport};
use ss_mcp_hub::targets::{BuiltInTargetSpec, McpPathRoots, resolve_target_spec};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const HEADER: &str = "\
# Your patch layer for this dsh profile, applied after every bundle layer:
# a top-level YAML array of loader patch entries.
";

/// A row in magpie's current layout: its marker is an indented comment on the entry's second line.
fn magpie_row(id: &str, server: &str, remote: bool) -> String {
    let transport = if remote {
        "        transport: \"streamable-http\"\n        url: https://mcp.context7.com/mcp\n"
    } else {
        "        transport: \"stdio\"\n        command: /usr/local/bin/server\n        args: []\n"
    };
    format!(
        "\
- insert:
    # magpie
    - id: {id}
      name: \"@deepseek-ai/dsh-mcp-client\"
      config:
        serverName: \"{server}\"
{transport}"
    )
}

/// A row as `dsh mcp add` writes it: one row per entry, single quotes, no marker.
fn native_row(id: &str, server: &str) -> String {
    format!(
        "\
- insert:
    - id: {id}
      name: '@deepseek-ai/dsh-mcp-client'
      config:
        serverName: {server}
        transport: stdio
        command: /usr/local/bin/server
"
    )
}

fn found_names(snapshot: &ss_mcp_hub::LibrarySnapshot) -> Vec<String> {
    snapshot
        .found
        .iter()
        .filter(|f| f.agent_id == "dsh")
        .map(|f| f.server.name.clone())
        .collect()
}

fn shadowed(snapshot: &ss_mcp_hub::LibrarySnapshot) -> Vec<&SyncWarning> {
    snapshot
        .warnings
        .iter()
        .filter(|w| w.code == "managed_row_shadowed")
        .collect()
}

#[test]
fn dsh_target_puts_the_home_layer_on_top_and_writes_there_alone() {
    let sb = SandboxEnv::enter();
    let home = |rel: &str| sb.home().join(".dsh").join(rel);
    fs::create_dir_all(home("profiles/desktop")).unwrap();
    fs::create_dir_all(home("profiles/headless")).unwrap();
    fs::write(home("profiles/desktop/cordis.patch.yml"), "---\n").unwrap();
    fs::write(home("profiles/headless/cordis.patch.yml"), "---\n").unwrap();
    fs::write(home("config.yaml"), "---\n").unwrap();

    let dsh = resolve_target_spec(&McpPathRoots::from_env(), "dsh").unwrap();

    let desktop = home("profiles/desktop/cordis.patch.yml");
    let headless = home("profiles/headless/cordis.patch.yml");
    assert_eq!(dsh.primary_path, home("cordis.patch.yml"));
    assert_eq!(
        dsh.also_paths,
        vec![desktop.clone(), headless.clone(), home("config.yaml")]
    );
    assert!(dsh.installed);
    // A layered target writes its home layer alone; any other target writes every file.
    assert_eq!(dsh.write_paths(), vec![dsh.primary_path.as_path()]);
    let flat = BuiltInTargetSpec {
        format: McpFormat::Claude,
        ..dsh
    };
    assert_eq!(
        flat.write_paths(),
        vec![
            flat.primary_path.as_path(),
            desktop.as_path(),
            headless.as_path(),
            home("config.yaml").as_path(),
        ]
    );

    // The home layer alone makes DSH a target; a retired config.yaml that is gone stays unlisted.
    let bare = TempDir::new().unwrap();
    fs::create_dir_all(bare.path().join(".dsh")).unwrap();
    fs::write(bare.path().join(".dsh/cordis.patch.yml"), HEADER).unwrap();
    let bare = resolve_target_spec(
        &McpPathRoots::from_sandbox(bare.path().to_path_buf()),
        "dsh",
    )
    .unwrap();
    assert!(bare.also_paths.is_empty());
    assert!(bare.installed);
}

#[test]
fn remove_found_clears_dsh_rows_from_every_layer_whatever_wrote_them() {
    let sb = SandboxEnv::enter();
    let home_layer = sb.home().join(".dsh/cordis.patch.yml");
    let desktop = sb.home().join(".dsh/profiles/desktop/cordis.patch.yml");
    let headless = sb.home().join(".dsh/profiles/headless/cordis.patch.yml");
    fs::create_dir_all(desktop.parent().unwrap()).unwrap();
    fs::create_dir_all(headless.parent().unwrap()).unwrap();
    let hmr = "# 本地插件目录热链\n- id: hmr\n  name: \"@deepseek-ai/dsh-hmr\"\n\n";
    let memory = magpie_row("magpie-mcp-codebase-memory", "codebase-memory-mcp", false);
    let agent = magpie_row("magpie-mcp-agent-desktop", "agent-desktop", false);
    let kaze = native_row("kaze-browser", "kaze");
    fs::write(
        &desktop,
        format!(
            "{HEADER}{hmr}{memory}{agent}{}",
            magpie_row("magpie-mcp-context7", "context7", true)
        ),
    )
    .unwrap();
    // The second profile is magpie's older layout, saved by an editor that writes a BOM and CRLF.
    let headless_lf = format!(
        "{HEADER}- insert: # magpie\n    - id: magpie-mcp-context7\n      name: \"@deepseek-ai/dsh-mcp-client\"\n      config:\n        serverName: \"context7\"\n        transport: \"streamable-http\"\n        url: https://mcp.context7.com/mcp\n"
    );
    let mut headless_bytes = Vec::from(b"\xEF\xBB\xBF".as_slice());
    headless_bytes.extend_from_slice(headless_lf.replace('\n', "\r\n").as_bytes());
    fs::write(&headless, &headless_bytes).unwrap();
    // The home layer sits over every profile. It is read first, and a server it
    // shares with a profile is listed once.
    let home_before = format!(
        "{HEADER}{kaze}{}",
        native_row("mcp-agent-desktop", "agent-desktop")
    );
    fs::write(&home_layer, &home_before).unwrap();

    let snap = get_snapshot().unwrap();
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(
        found_names(&snap),
        ["kaze", "agent-desktop", "codebase-memory-mcp", "context7"]
    );
    let context7 = snap
        .found
        .iter()
        .find(|f| f.server.name == "context7")
        .unwrap();
    assert_eq!(context7.server.transport, Transport::Http);
    assert_eq!(context7.server.url, "https://mcp.context7.com/mcp");

    let snap = remove_found_server("dsh", "context7").unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(
        found_names(&snap),
        ["kaze", "agent-desktop", "codebase-memory-mcp"]
    );
    // Rows around a removed one keep their bytes, and so does a layer that never held it.
    assert_eq!(
        fs::read_to_string(&desktop).unwrap(),
        format!("{HEADER}{hmr}{memory}{agent}")
    );
    assert_preserved_encoding(&fs::read(&headless).unwrap());
    assert_eq!(read_lossless(&headless).unwrap().unwrap().1, HEADER);
    assert_eq!(fs::read_to_string(&home_layer).unwrap(), home_before);

    // The home layer goes with the entry: otherwise DSH keeps loading the server from there.
    let snap = remove_found_server("dsh", "agent-desktop").unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(found_names(&snap), ["kaze", "codebase-memory-mcp"]);
    assert_eq!(
        fs::read_to_string(&desktop).unwrap(),
        format!("{HEADER}{hmr}{memory}")
    );
    assert_eq!(
        fs::read_to_string(&home_layer).unwrap(),
        format!("{HEADER}{kaze}")
    );
    // Each rewritten file was backed up before it changed.
    let backups = ss_mcp_hub::list_backups(None).unwrap();
    assert_eq!(backups.len(), 4, "{backups:?}");
}

#[test]
fn remove_found_reports_an_entry_it_could_not_remove() {
    let sb = SandboxEnv::enter();
    let patch = sb.home().join(".dsh/profiles/desktop/cordis.patch.yml");
    fs::create_dir_all(patch.parent().unwrap()).unwrap();
    let original = String::from(
        "- insert: [{id: a, name: '@deepseek-ai/dsh-mcp-client', config: {serverName: stuck}}]\n",
    );
    fs::write(&patch, &original).unwrap();

    let snap = remove_found_server("dsh", "stuck").unwrap();

    // Still listed, so no caller can read this as a removal.
    assert_eq!(found_names(&snap), ["stuck"]);
    assert_eq!(
        snap.warnings
            .iter()
            .map(|w| w.code.as_str())
            .collect::<Vec<_>>(),
        ["remove_failed"]
    );
    assert!(snap.warnings[0].message.contains("one row per line"));
    assert_eq!(fs::read_to_string(&patch).unwrap(), original);
    assert!(ss_mcp_hub::list_backups(None).unwrap().is_empty());
}

#[test]
fn adopting_a_dsh_row_leaves_one_row_of_the_name_in_the_home_layer() {
    let sb = SandboxEnv::enter();
    let dsh = sb.home().join(".dsh");
    let patch = dsh.join("profiles").join("desktop").join("cordis.patch.yml");
    fs::create_dir_all(patch.parent().unwrap()).unwrap();
    let bravo = magpie_row("magpie-mcp-bravo", "bravo", false);
    fs::write(
        &patch,
        format!(
            "{HEADER}{bravo}{}",
            magpie_row("magpie-mcp-context7", "context7", true)
        ),
    )
    .unwrap();

    let snap = import_found_server("dsh", "context7", ConflictStrategy::Replace).unwrap();

    let adopted = snap.servers.iter().find(|s| s.name == "context7").unwrap();
    assert_eq!(adopted.transport, Transport::Http);
    assert_eq!(adopted.url, "https://mcp.context7.com/mcp");
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(found_names(&snap), ["bravo"]);
    // The row taken over is replaced by one row in the home layer, which reaches every
    // profile. It keeps the row's id, so a patch keyed by that id still lands on it.
    let home = fs::read_to_string(dsh.join("cordis.patch.yml")).unwrap();
    assert!(
        home.contains("- insert: # skillstar\n    - id: magpie-mcp-context7\n"),
        "{home}"
    );
    assert!(home.contains("        transport: streamable-http\n"));
    assert_eq!(
        home.matches("serverName: \"context7\"").count(),
        1,
        "{home}"
    );
    let after = fs::read_to_string(&patch).unwrap();
    assert!(!after.contains("context7"), "{after}");
    assert!(after.contains(&bravo));
    // DSH does not read config.yaml, so nothing is written there any more.
    assert!(!dsh.join("config.yaml").exists());

    // Withdrawing takes back exactly the row SkillStar wrote.
    let snap = remove_server("context7").unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(found_names(&snap), ["bravo"]);
    assert_eq!(
        fs::read_to_string(dsh.join("cordis.patch.yml")).unwrap(),
        ""
    );
    assert_eq!(fs::read_to_string(&patch).unwrap(), after);
}

#[test]
fn a_managed_dsh_server_is_written_once_and_migrates_from_the_old_paths() {
    let sb = SandboxEnv::enter();
    let dsh = sb.home().join(".dsh");
    let profile = dsh.join("profiles/work/cordis.patch.yml");
    let home_layer = dsh.join("cordis.patch.yml");
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    // What older SkillStar versions left behind: the same `# skillstar` row in
    // config.yaml and in every profile patch.
    let old_row = "- insert: # skillstar\n    - id: skillstar-mcp-mem\n      name: \"@deepseek-ai/dsh-mcp-client\"\n      config:\n        serverName: \"mem\"\n        transport: stdio\n        command: \"npx\"\n";
    fs::write(dsh.join("config.yaml"), format!("---\n{old_row}")).unwrap();
    fs::write(&profile, old_row).unwrap();
    let mut lib = read_library_unlocked().unwrap();
    lib.servers.push(stdio_server("mem", &["dsh"]));
    lib.applied.insert(
        "dsh".into(),
        AppliedAgentLedger {
            mcp: BTreeSet::from(["mem".to_string()]),
            tools_off: BTreeMap::new(),
        },
    );
    write_library_unlocked(&lib).unwrap();

    let snap = get_snapshot().unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert!(found_names(&snap).is_empty());
    let target = snap.agents.iter().find(|a| a.id == "dsh").unwrap();
    assert_eq!(Path::new(&target.config_path), home_layer);

    // One sync leaves a single row, in the home layer, and takes the old ones away.
    let snap = sync_all().unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    let home = fs::read_to_string(&home_layer).unwrap();
    assert!(
        home.contains("- insert: # skillstar\n    - id: skillstar-mcp-mem\n"),
        "{home}"
    );
    assert!(home.contains("!!js process.env.MY_API_TOKEN"), "{home}");
    assert_eq!(
        fs::read_to_string(dsh.join("config.yaml")).unwrap(),
        "---\n"
    );
    assert_eq!(fs::read_to_string(&profile).unwrap(), "");
    let applied = read_library_unlocked()
        .unwrap()
        .applied
        .remove("dsh")
        .unwrap();
    assert_eq!(applied.mcp, BTreeSet::from(["mem".to_string()]));

    // A second sync finds everything where it belongs and writes nothing.
    let backups = ss_mcp_hub::list_backups(None).unwrap().len();
    sync_all().unwrap();
    assert_eq!(ss_mcp_hub::list_backups(None).unwrap().len(), backups);
}

#[test]
fn rows_another_tool_writes_back_are_reported_until_a_sync_takes_them_over() {
    let sb = SandboxEnv::enter();
    let dsh = sb.home().join(".dsh");
    let patch = dsh.join("profiles").join("desktop").join("cordis.patch.yml");
    fs::create_dir_all(patch.parent().unwrap()).unwrap();
    fs::write(&patch, HEADER).unwrap();
    let context7 = McpServer {
        name: "context7".into(),
        transport: Transport::Http,
        url: "https://mcp.context7.com/mcp".into(),
        agents: vec!["dsh".into()],
        ..Default::default()
    };
    save_server(context7, None, ConflictStrategy::Replace).unwrap();
    assert!(get_snapshot().unwrap().warnings.is_empty());

    // magpie starts and registers the server again, in a profile patch.
    let written_back = format!(
        "{HEADER}{}",
        magpie_row("magpie-mcp-context7", "context7", true)
    );
    fs::write(&patch, &written_back).unwrap();

    let snap = get_snapshot().unwrap();

    // Not "unmanaged": the name is the managed server's. It is a collision, and it is reported.
    assert!(found_names(&snap).is_empty());
    let shadowed = shadowed(&snap);
    assert_eq!(shadowed.len(), 1, "{:?}", snap.warnings);
    assert_eq!(shadowed[0].agent_id, "dsh");
    assert_eq!(Path::new(&shadowed[0].path), patch);
    assert!(
        shadowed[0].message.contains("'context7'"),
        "{}",
        shadowed[0].message
    );

    // One sync makes SkillStar's row the only one again.
    let snap = sync_all().unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(fs::read_to_string(&patch).unwrap(), HEADER);
    let home = fs::read_to_string(dsh.join("cordis.patch.yml")).unwrap();
    assert_eq!(
        home.matches("serverName: \"context7\"").count(),
        1,
        "{home}"
    );
    assert!(get_snapshot().unwrap().warnings.is_empty());

    // Withdrawing takes back SkillStar's own row and only that one. A row written back
    // since is not SkillStar's to remove, so the server stays and reads as unmanaged.
    fs::write(&patch, &written_back).unwrap();

    let snap = remove_server("context7").unwrap();

    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(
        fs::read_to_string(dsh.join("cordis.patch.yml")).unwrap(),
        ""
    );
    assert_eq!(fs::read_to_string(&patch).unwrap(), written_back);
    assert_eq!(found_names(&snap), ["context7"]);
}
