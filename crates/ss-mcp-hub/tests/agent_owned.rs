//! Servers an agent bundles and runs for itself, Codex's Computer Use among
//! them. For that agent SkillStar neither discovers, writes, withdraws nor
//! routes one, and lets go of what an earlier version had adopted.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

#[allow(dead_code, reason = "each test file uses a different part of the shared fixtures")]
mod common;

use common::SandboxEnv;
use ss_core::infra::paths::{mcp_backups_dir, mcp_library_path, mcp_router_config_path};
use ss_mcp_hub::model::{AppliedAgentLedger, ConflictStrategy, LibraryFile, McpServer, Transport};
use ss_mcp_hub::targets::{McpPathRoots, builtin_targets};
use ss_mcp_hub::{
    McpHubError, formats::read_entries_from_target, get_snapshot, import_found_server,
    remove_found_server, remove_server, save_server, set_server_agents_delta, sync_all,
    toggle_server_agent,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const ROUTER_PORT: u16 = 27316;

/// Where the Computer Use bundle lives once Codex has set up shop in `codex_dir`.
fn computer_use_command(codex_dir: &Path) -> String {
    codex_dir
        .join("computer-use/Codex Computer Use.app/Contents/SharedSupport/SkyComputerUseClient.app/Contents/MacOS/SkyComputerUseClient")
        .to_string_lossy()
        .into_owned()
}

/// Escape a value for a TOML basic string. A Windows path's `\U` is otherwise
/// read as a unicode escape and the fixture stops parsing.
fn toml_basic(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other if other.is_control() => {
                escaped.push_str(&format!("\\u{:04X}", other as u32));
            }
            other => escaped.push(other),
        }
    }
    escaped
}

fn computer_use(codex_dir: &Path, agents: &[&str]) -> McpServer {
    McpServer {
        name: "computer-use".into(),
        transport: Transport::Stdio,
        command: computer_use_command(codex_dir),
        args: vec!["mcp".into()],
        agents: agents.iter().map(|agent| (*agent).into()).collect(),
        ..Default::default()
    }
}

/// The entry Codex writes for it in `config.toml`, in the order Codex writes it.
fn codex_entry(codex_dir: &Path) -> String {
    format!(
        "[mcp_servers.computer-use]\nargs = [\"mcp\"]\ncommand = \"{}\"\n",
        toml_basic(&computer_use_command(codex_dir))
    )
}

/// An older SkillStar's `library.json`: adopted servers and the entries it claimed.
fn seed_library(servers: Vec<McpServer>, applied: BTreeMap<String, AppliedAgentLedger>) -> String {
    let path = mcp_library_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let raw = serde_json::to_string_pretty(&LibraryFile {
        version: 1,
        servers,
        applied,
    })
    .unwrap();
    fs::write(&path, &raw).unwrap();
    raw
}

fn claimed(agent: &str, names: &[&str]) -> BTreeMap<String, AppliedAgentLedger> {
    BTreeMap::from([(
        agent.to_string(),
        AppliedAgentLedger {
            mcp: names.iter().map(|name| name.to_string()).collect(),
            tools_off: BTreeMap::new(),
        },
    )])
}

fn read_library() -> LibraryFile {
    serde_json::from_str(&fs::read_to_string(mcp_library_path()).unwrap()).unwrap()
}

fn backup_count() -> usize {
    fs::read_dir(mcp_backups_dir())
        .map(|entries| entries.count())
        .unwrap_or(0)
}

fn router_config(enabled: bool) {
    let path = mcp_router_config_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        format!("{{\"enabled\":{enabled},\"port\":{ROUTER_PORT}}}"),
    )
    .unwrap();
}

fn names(servers: &[McpServer]) -> Vec<&str> {
    servers.iter().map(|srv| srv.name.as_str()).collect()
}

#[test]
fn codex_computer_use_is_neither_found_nor_adoptable_nor_removable() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    let codex = codex_dir.join("config.toml");
    fs::create_dir_all(&codex_dir).unwrap();
    let own = format!(
        "# Codex top comment\nmodel = \"gpt-5\"\n\n{}\n[mcp_servers.alpha]\ncommand = \"npx\"\nargs = [\"-y\", \"alpha-mcp\"]\n\n[mcp_servers.sky]\ncommand = \"node\"\nargs = [\"{}\"]\n",
        codex_entry(&codex_dir),
        toml_basic(
            &codex_dir
                .join("computer-use/Codex Computer Use.app/Contents/Resources/server.js")
                .to_string_lossy(),
        )
    );
    fs::write(&codex, &own).unwrap();
    // The same name run by the user elsewhere is theirs to manage: the path decides.
    fs::write(
        sb.home().join(".claude.json"),
        r#"{"mcpServers":{"computer-use":{"command":"npx","args":["y"]}}}"#,
    )
    .unwrap();

    let snap = get_snapshot().unwrap();
    let found: Vec<(&str, &str)> = snap
        .found
        .iter()
        .map(|found| (found.agent_id.as_str(), found.server.name.as_str()))
        .collect();
    assert_eq!(found, vec![("codex", "alpha"), ("claude", "computer-use")]);

    // Nothing to adopt: the entry Codex runs itself is not among the found ones.
    let err = import_found_server("codex", "computer-use", ConflictStrategy::Replace).unwrap_err();
    assert!(matches!(err, McpHubError::NotFound(_)), "{err}");

    // "Remove found" names an entry, so it can name this one. It is refused.
    let err = remove_found_server("codex", "computer-use").unwrap_err();
    assert!(
        matches!(err, McpHubError::AgentOwnedInternal { ref agent, .. } if agent == "codex"),
        "{err}"
    );
    let err = remove_found_server("codex", "sky").unwrap_err();
    assert!(
        matches!(err, McpHubError::AgentOwnedInternal { .. }),
        "{err}"
    );
    assert_eq!(fs::read_to_string(&codex).unwrap(), own);

    // The same name elsewhere is the user's entry: there it goes.
    remove_found_server("claude", "computer-use").unwrap();
    let claude: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(sb.home().join(".claude.json")).unwrap()).unwrap();
    assert!(claude["mcpServers"].get("computer-use").is_none());
    assert_eq!(fs::read_to_string(&codex).unwrap(), own);
}

#[test]
fn codex_home_moves_the_bundle_with_the_config() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join("codex-elsewhere");
    fs::create_dir_all(&codex_dir).unwrap();
    fs::write(codex_dir.join("config.toml"), codex_entry(&codex_dir)).unwrap();
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe { std::env::set_var("CODEX_HOME", &codex_dir) };

    let roots = McpPathRoots::from_env();
    let spec = builtin_targets(&roots)
        .into_iter()
        .find(|spec| spec.id == "codex")
        .unwrap();
    let found: Vec<String> = get_snapshot()
        .unwrap()
        .found
        .into_iter()
        .map(|found| found.server.name)
        .collect();

    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe { std::env::remove_var("CODEX_HOME") };
    assert_eq!(spec.primary_path, codex_dir.join("config.toml"));
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_adopted_computer_use_is_let_go_of_and_the_file_stays() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    let codex = codex_dir.join("config.toml");
    fs::create_dir_all(&codex_dir).unwrap();
    let own = format!(
        "# Codex top comment\nmodel = \"gpt-5\"\n\n{}",
        codex_entry(&codex_dir)
    );
    fs::write(&codex, &own).unwrap();
    let seeded = seed_library(
        vec![computer_use(&codex_dir, &["codex"])],
        claimed("codex", &["computer-use"]),
    );

    // The page's first load already shows what the next sync settles on, and writes nothing.
    let snap = get_snapshot().unwrap();
    assert!(snap.servers.is_empty());
    assert!(snap.found.is_empty());
    assert_eq!(fs::read_to_string(mcp_library_path()).unwrap(), seeded);
    assert_eq!(fs::read_to_string(&codex).unwrap(), own);
    let backups = backup_count();

    let snap = sync_all().unwrap();
    assert!(snap.servers.is_empty());
    assert!(snap.found.is_empty(), "{:?}", snap.found);
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(
        fs::read_to_string(&codex).unwrap(),
        own,
        "the entry is Codex's to keep"
    );
    assert_eq!(
        backup_count(),
        backups,
        "nothing changed, so nothing was backed up"
    );
    let library = read_library();
    assert!(library.servers.is_empty());
    assert!(
        library.applied.is_empty(),
        "the ledger no longer claims the entry"
    );
}

#[test]
fn a_routed_computer_use_goes_back_to_itself_before_it_is_let_go_of() {
    let sb = SandboxEnv::enter();
    // The router is on: left alone, this server would stay routed and every call logged.
    router_config(true);
    let codex_dir = sb.home().join(".codex");
    let codex = codex_dir.join("config.toml");
    fs::create_dir_all(&codex_dir).unwrap();
    fs::write(
        &codex,
        "# Codex top comment\n\n[mcp_servers.computer-use]\nurl = \"http://127.0.0.1:27316/mcp/codex\"\n",
    )
    .unwrap();
    let mut routed = computer_use(&codex_dir, &["codex"]);
    routed.route = true;
    seed_library(vec![routed], claimed("codex", &["computer-use"]));

    let snap = sync_all().unwrap();
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert!(snap.servers.is_empty());

    let after = fs::read_to_string(&codex).unwrap();
    assert!(after.contains("# Codex top comment"), "{after}");
    assert!(
        !after.contains("127.0.0.1"),
        "no longer the router's endpoint: {after}"
    );
    let roots = McpPathRoots::from_env();
    let spec = builtin_targets(&roots)
        .into_iter()
        .find(|spec| spec.id == "codex")
        .unwrap();
    let entries = read_entries_from_target(&spec, &codex).unwrap();
    assert_eq!(names(&entries), vec!["computer-use"]);
    assert_eq!(entries[0].transport, Transport::Stdio);
    assert_eq!(entries[0].command, computer_use_command(&codex_dir));
    assert_eq!(entries[0].args, vec!["mcp".to_string()]);
    assert!(read_library().applied.is_empty());
}

#[test]
fn an_entry_that_cannot_be_put_back_stays_until_it_can() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    let codex = codex_dir.join("config.toml");
    fs::create_dir_all(&codex_dir).unwrap();
    // Not TOML: what sits in the file cannot be told apart from the router's endpoint.
    let broken = "model = \"gpt-5\"\n[mcp_servers.computer-use\ncommand = \"broken\"\n";
    fs::write(&codex, broken).unwrap();
    seed_library(
        vec![computer_use(&codex_dir, &["codex"])],
        claimed("codex", &["computer-use"]),
    );

    let snap = sync_all().unwrap();
    assert_eq!(
        names(&snap.servers),
        vec!["computer-use"],
        "kept until it can be let go of cleanly"
    );
    assert!(
        snap.warnings
            .iter()
            .any(|warning| warning.code == "write_failed"),
        "{:?}",
        snap.warnings
    );
    assert_eq!(
        fs::read_to_string(&codex).unwrap(),
        broken,
        "a file that does not parse is not touched"
    );

    fs::write(&codex, codex_entry(&codex_dir)).unwrap();
    let snap = sync_all().unwrap();
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert!(snap.servers.is_empty());
    assert!(read_library().applied.is_empty());
}

#[test]
fn computer_use_keeps_the_agents_that_do_not_bundle_it() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    let codex = codex_dir.join("config.toml");
    fs::create_dir_all(&codex_dir).unwrap();
    let own = codex_entry(&codex_dir);
    fs::write(&codex, &own).unwrap();
    let mut applied = claimed("codex", &["computer-use"]);
    applied.extend(claimed("claude", &["computer-use"]));
    seed_library(
        vec![computer_use(&codex_dir, &["claude", "codex"])],
        applied,
    );

    let snap = sync_all().unwrap();
    assert!(snap.warnings.is_empty(), "{:?}", snap.warnings);
    assert_eq!(names(&snap.servers), vec!["computer-use"]);
    assert_eq!(snap.servers[0].agents, vec!["claude".to_string()]);
    assert!(snap.found.is_empty(), "{:?}", snap.found);

    // Claude's entry is SkillStar's, written as for any other server.
    // Compare the decoded command. `Value::to_string` escapes `\`, so a
    // quoted raw Windows path never matches the JSON text.
    let claude = |config: &str| -> serde_json::Value {
        let json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(sb.home().join(config)).unwrap()).unwrap();
        json["mcpServers"]["computer-use"]["command"].clone()
    };
    assert_eq!(
        claude(".claude.json"),
        serde_json::Value::String(computer_use_command(&codex_dir))
    );
    // Codex's is Codex's.
    assert_eq!(fs::read_to_string(&codex).unwrap(), own);
    let library = read_library();
    assert_eq!(
        library.applied["claude"].mcp,
        BTreeSet::from(["computer-use".to_string()])
    );
    assert!(!library.applied.contains_key("codex"));

    // Deleting the library server withdraws it from Claude and leaves Codex's entry alone.
    remove_server("computer-use").unwrap();
    assert_eq!(claude(".claude.json"), serde_json::Value::Null);
    assert_eq!(fs::read_to_string(&codex).unwrap(), own);
}

#[test]
fn handing_codex_its_own_server_is_refused() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    seed_library(vec![computer_use(&codex_dir, &["claude"])], BTreeMap::new());
    let refusal = |err: &McpHubError| matches!(err, McpHubError::AgentOwnedInternal { agent, .. } if agent == "codex");

    let err = toggle_server_agent("computer-use", "codex", true).unwrap_err();
    assert!(refusal(&err), "{err}");
    let err =
        set_server_agents_delta("computer-use", vec!["claude".into(), "codex".into()]).unwrap_err();
    assert!(refusal(&err), "{err}");
    let err = save_server(
        computer_use(&codex_dir, &["codex"]),
        None,
        ConflictStrategy::Replace,
    )
    .unwrap_err();
    assert!(refusal(&err), "{err}");
    let err = save_server(
        computer_use(&codex_dir, &["codex"]),
        Some("computer-use"),
        ConflictStrategy::Replace,
    )
    .unwrap_err();
    assert!(refusal(&err), "{err}");
    assert!(
        !codex_dir.join("config.toml").exists(),
        "nothing reached Codex"
    );
    assert_eq!(read_library().servers[0].agents, vec!["claude".to_string()]);

    // The agents that do not bundle it are picked as for any other server.
    let delta =
        set_server_agents_delta("computer-use", vec!["claude".into(), "opencode".into()]).unwrap();
    assert_eq!(
        delta.servers[0].agents,
        vec!["claude".to_string(), "opencode".to_string()]
    );
}

/// A found entry adopted into a same-named library definition under `keep`
/// hands the agent that definition, which must not be one it runs itself.
#[test]
fn adopting_into_a_bundled_definition_is_refused() {
    let sb = SandboxEnv::enter();
    let codex_dir = sb.home().join(".codex");
    fs::create_dir_all(&codex_dir).unwrap();
    // Codex runs a server of that name from somewhere else: an ordinary found entry.
    fs::write(
        codex_dir.join("config.toml"),
        "[mcp_servers.computer-use]\ncommand = \"npx\"\nargs = [\"y\"]\n",
    )
    .unwrap();
    seed_library(vec![computer_use(&codex_dir, &["claude"])], BTreeMap::new());

    let err = import_found_server("codex", "computer-use", ConflictStrategy::Keep).unwrap_err();
    assert!(
        matches!(err, McpHubError::AgentOwnedInternal { ref agent, .. } if agent == "codex"),
        "{err}"
    );
    assert_eq!(read_library().servers[0].agents, vec!["claude".to_string()]);

    // `replace` swaps in the found definition, which is not Codex's own, so it goes through.
    let snap = import_found_server("codex", "computer-use", ConflictStrategy::Replace).unwrap();
    assert_eq!(snap.servers[0].command, "npx");
    assert_eq!(
        snap.servers[0].agents,
        vec!["claude".to_string(), "codex".to_string()]
    );
}

/// Letting go of a pair must not take a server that merely has no agent left.
#[test]
fn a_server_with_no_agent_at_all_stays_in_the_library() {
    let _sb = SandboxEnv::enter();
    seed_library(
        vec![McpServer {
            name: "unassigned".into(),
            transport: Transport::Stdio,
            command: "npx".into(),
            args: vec!["-y".into(), "unassigned-mcp".into()],
            ..Default::default()
        }],
        BTreeMap::new(),
    );

    assert_eq!(names(&get_snapshot().unwrap().servers), vec!["unassigned"]);
    assert_eq!(names(&sync_all().unwrap().servers), vec!["unassigned"]);
}
