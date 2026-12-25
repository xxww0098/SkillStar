//! CLIProxyAPI 凭据目录的读取：每家的字段映射、带不进来的分类、只读。
//!
//! 夹具是照 CPA 源码合成的（`tests/fixtures/pools/README.md`），没见过真实文件。

use std::path::{Path, PathBuf};

use serde_json::json;

use super::MAX_FILE_BYTES;
use crate::pool::{PoolEntry, PoolRead, PoolSkipReason};
use crate::switch::PathRoots;
use crate::test_support::Sandbox;
use crate::{AccountResult, Agent, CredentialKind};

const CODEX: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/codex-plus.json");
const CLAUDE: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/claude-max.json");
const ANTIGRAVITY: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/antigravity-pro.json");
const XAI: &str = include_str!("../../tests/fixtures/pools/cli-proxy-api/xai.json");
const DEVIN: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/devin-user.json");
const GEMINI: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/gemini.json");
const KIMI: &str = include_str!("../../tests/fixtures/pools/cli-proxy-api/kimi.json");

/// 2026-12-19T11:00:00Z：夹具里每一份的过期时刻。
const EXPIRY: i64 = 1_797_678_000;
const CODEX_FILE: &str = "codex-codex@example.com.json";

/// 七份凭据落在沙箱的 `~/.cli-proxy-api`，文件名照 CPA 自己的起法。
fn install(sandbox: &Sandbox) -> PathBuf {
    let dir = sandbox.tool_path(&[".cli-proxy-api"]);
    for (name, body) in [
        (CODEX_FILE, CODEX),
        ("claude-claude@example.com.json", CLAUDE),
        (
            "antigravity-antigravity@example.com.json",
            ANTIGRAVITY,
        ),
        ("xai-grok@example.com.json", XAI),
        ("devin-synthetic-user.json", DEVIN),
        ("gemini-gemini@example.com.json", GEMINI),
        ("kimi-kimi@example.com.json", KIMI),
    ] {
        sandbox.write_file(&dir.join(name), body);
    }
    dir
}

fn read(input: &str) -> AccountResult<PoolRead> {
    super::read(&PathRoots::from_env(), input)
}

fn entry(read: &PoolRead, agent: Agent) -> &PoolEntry {
    read.entries
        .iter()
        .find(|entry| entry.agent == agent)
        .expect("an entry for the agent")
}

#[test]
fn every_type_with_a_client_lands_on_its_agent_with_its_fields() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let read = read("").expect("read");

    let codex = entry(&read, Agent::Codex);
    assert_eq!(codex.key, CODEX_FILE);
    assert_eq!(codex.origin, CODEX_FILE);
    assert_eq!(codex.imported.credential_kind, CredentialKind::OAuth);
    let codex_fixture: serde_json::Value = serde_json::from_str(CODEX).expect("fixture");
    assert_eq!(
        codex.imported.tokens.access_token,
        codex_fixture["access_token"].as_str().expect("access token")
    );
    assert_eq!(
        codex.imported.tokens.refresh_token.as_deref(),
        Some("rt-codex-synthetic-1")
    );
    assert_eq!(
        codex.imported.tokens.id_token.as_deref(),
        codex_fixture["id_token"].as_str()
    );
    assert_eq!(codex.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        codex.imported.identity.email.as_deref(),
        Some("codex@example.com")
    );
    assert_eq!(
        codex.imported.identity.account_id.as_deref(),
        Some("acc-codex-1")
    );
    assert_eq!(codex.plan.as_deref(), Some("plus"));
    assert_eq!(codex.imported.identity.plan, None, "档位归额度读取");

    // 这一家读额度只认 provider_state 里的档位。
    let claude = entry(&read, Agent::ClaudeCode);
    assert_eq!(
        claude.imported.provider_state,
        Some(json!({ "plan": "max" }))
    );
    assert_eq!(claude.plan.as_deref(), Some("max"));
    assert_eq!(claude.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        claude.imported.identity.email.as_deref(),
        Some("claude@example.com")
    );
    assert_eq!(claude.imported.tokens.id_token, None);

    let antigravity = entry(&read, Agent::Antigravity);
    assert_eq!(
        antigravity.imported.provider_state,
        Some(json!({ "project_id": "synthetic-project-1" }))
    );
    assert_eq!(antigravity.plan.as_deref(), Some("g1-pro-tier"));
    assert_eq!(
        antigravity.imported.identity.email.as_deref(),
        Some("antigravity@example.com")
    );

    let grok = entry(&read, Agent::Grok);
    assert_eq!(
        grok.imported.identity.account_id.as_deref(),
        Some("xai-sub-1")
    );
    assert_eq!(
        grok.imported.identity.email.as_deref(),
        Some("grok@example.com")
    );
    assert!(grok.imported.tokens.id_token.is_some());

    // CPA 的 devin 是 CLI 的 session token：没有 refresh，也没有过期时刻。
    let devin = entry(&read, Agent::DevinDesktop);
    assert_eq!(
        devin.imported.tokens.access_token,
        "devin-session-token$synthetic-1"
    );
    assert_eq!(devin.imported.tokens.refresh_token, None);
    assert_eq!(devin.imported.tokens.expires_at, None);
    assert_eq!(
        devin.imported.identity.display_name.as_deref(),
        Some("synthetic-user")
    );
    assert_eq!(
        devin.imported.identity.email.as_deref(),
        Some("devin@example.com")
    );
    assert_eq!(
        devin.imported.provider_state,
        Some(json!({ "api_server_url": "https://server.codeium.com" }))
    );
    assert_eq!(devin.plan.as_deref(), Some("free"));
}

#[test]
fn types_without_a_client_are_counted_not_imported() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let read = read("").expect("read");
    assert_eq!(read.entries.len(), 5);
    let skipped: Vec<(PoolSkipReason, &str)> = read
        .skipped
        .iter()
        .map(|skipped| (skipped.reason, skipped.detail.as_str()))
        .collect();
    assert_eq!(
        skipped,
        [
            (PoolSkipReason::UnsupportedAgent, "gemini"),
            (PoolSkipReason::UnsupportedAgent, "kimi"),
        ]
    );
}

#[test]
fn unreadable_files_are_counted_and_do_not_stop_the_directory() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    sandbox.write_file(&dir.join("zz-broken.json"), "{ not json");
    sandbox.write_file(
        &dir.join("zz-no-token.json"),
        json!({ "type": "codex", "email": "a@example.com" }).to_string(),
    );
    sandbox.write_file(
        &dir.join("zz-no-type.json"),
        json!({ "access_token": "at-x" }).to_string(),
    );
    // 不是 .json 的不读；子目录不递归。
    sandbox.write_file(&dir.join("notes.txt"), CODEX);
    sandbox.write_file(&dir.join("nested").join("codex.json"), CODEX);

    let read = read("").expect("read");
    assert_eq!(read.entries.len(), 5);
    let unreadable: Vec<&str> = read
        .skipped
        .iter()
        .filter(|skipped| skipped.reason == PoolSkipReason::Unreadable)
        .map(|skipped| skipped.detail.as_str())
        .collect();
    assert_eq!(
        unreadable,
        [
            "不是合法的 JSON",
            "没有 access_token",
            "没有 type，认不出是哪家的凭据",
        ]
    );
}

#[test]
fn a_missing_directory_says_where_it_looked() {
    let sandbox = Sandbox::new();
    let error = read("").expect_err("no directory yet");
    let message = error.to_string();
    assert!(message.contains("找不到 CLIProxyAPI 的账号目录"), "{message}");
    // 空输入落在沙箱的 ~/.cli-proxy-api：测试从不碰真实的那个。
    assert!(
        message.contains(&sandbox.tool_path(&[".cli-proxy-api"]).display().to_string()),
        "{message}"
    );
}

#[test]
fn a_single_file_is_read_on_its_own() {
    let sandbox = Sandbox::new();
    let path = sandbox.root().join("downloaded").join("codex-remote.json");
    sandbox.write_file(&path, CODEX);
    let read = read(&path.display().to_string()).expect("read");
    assert_eq!(read.entries.len(), 1);
    assert_eq!(read.entries[0].key, "codex-remote.json");
    assert!(read.skipped.is_empty());
}

#[test]
fn a_tilde_path_resolves_under_the_tool_home() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let read = read(" ~/.cli-proxy-api ").expect("read");
    assert_eq!(read.entries.len(), 5);
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .expect("list")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.file_name().expect("name").to_string_lossy().into_owned(),
                std::fs::read(&path).expect("read"),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn reading_never_writes_to_the_directory() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let before = snapshot(&dir);
    let read = read("").expect("read");
    assert_eq!(read.entries.len(), 5);
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn an_oversized_file_is_skipped_not_read() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    sandbox.write_file(
        &dir.join("zz-huge.json"),
        " ".repeat(MAX_FILE_BYTES as usize + 1),
    );
    let pool = read("").expect("read");
    assert_eq!(pool.entries.len(), 5);
    let huge = pool
        .skipped
        .iter()
        .find(|skipped| skipped.origin == "zz-huge.json")
        .expect("skipped");
    assert_eq!(huge.reason, PoolSkipReason::Unreadable);
}

#[test]
fn an_identity_the_file_leaves_out_is_read_from_the_tokens() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let mut codex: serde_json::Value = serde_json::from_str(CODEX).expect("fixture");
    let fields = codex.as_object_mut().expect("object");
    fields.remove("email");
    fields.remove("account_id");
    fields.remove("expired");
    sandbox.write_file(&dir.join(CODEX_FILE), codex.to_string());

    let read = read("").expect("read");
    let codex = entry(&read, Agent::Codex);
    assert_eq!(
        codex.imported.identity.email.as_deref(),
        Some("codex@example.com")
    );
    assert_eq!(
        codex.imported.identity.account_id.as_deref(),
        Some("acc-codex-1")
    );
    // 文件没写 expired 时，令牌自己的 exp 顶上。
    assert_eq!(codex.imported.tokens.expires_at, Some(EXPIRY));
}

#[test]
fn a_devin_record_is_read_from_either_token_field() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let mut devin: serde_json::Value = serde_json::from_str(DEVIN).expect("fixture");
    devin.as_object_mut().expect("object").remove("api_key");
    sandbox.write_file(&dir.join("devin-synthetic-user.json"), devin.to_string());
    let first = read("").expect("read");
    assert_eq!(
        entry(&first, Agent::DevinDesktop)
            .imported
            .tokens
            .access_token,
        "devin-session-token$synthetic-1"
    );

    devin.as_object_mut().expect("object").remove("session_token");
    sandbox.write_file(&dir.join("devin-synthetic-user.json"), devin.to_string());
    let read = read("").expect("read");
    assert_eq!(read.entries.len(), 4);
    let devin = read
        .skipped
        .iter()
        .find(|skipped| skipped.origin == "devin-synthetic-user.json")
        .expect("skipped");
    assert_eq!(devin.reason, PoolSkipReason::Unreadable);
    assert_eq!(devin.detail, "没有 api_key");
}

#[test]
fn the_type_is_matched_without_regard_to_case() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let mut claude: serde_json::Value = serde_json::from_str(CLAUDE).expect("fixture");
    claude["type"] = json!("Claude");
    sandbox.write_file(&dir.join("claude-claude@example.com.json"), claude.to_string());
    let read = read("").expect("read");
    assert_eq!(read.entries.len(), 5);
    assert_eq!(read.skipped.len(), 2);
}

#[test]
fn an_antigravity_record_without_a_project_carries_no_state() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let mut antigravity: serde_json::Value =
        serde_json::from_str(ANTIGRAVITY).expect("fixture");
    antigravity.as_object_mut().expect("object").remove("project_id");
    sandbox.write_file(
        &dir.join("antigravity-antigravity@example.com.json"),
        antigravity.to_string(),
    );
    let read = read("").expect("read");
    assert_eq!(
        entry(&read, Agent::Antigravity).imported.provider_state,
        None
    );
}
