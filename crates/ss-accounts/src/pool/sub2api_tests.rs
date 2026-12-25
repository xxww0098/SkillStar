//! sub2api 账号导出的读取：各家的字段映射、过期时刻的几种写法、带不进来的分类。
//!
//! 夹具是照 sub2api 源码合成的（`tests/fixtures/pools/README.md`），没见过真实文件。

use serde_json::json;

use crate::pool::{PoolEntry, PoolRead, PoolSkipReason};
use crate::switch::PathRoots;
use crate::test_support::Sandbox;
use crate::{AccountError, AccountResult, Agent, CredentialKind};

const EXPORT: &str = include_str!("../../tests/fixtures/pools/sub2api/export.json");

/// 2026-12-19T11:00:00Z：夹具里每一份的过期时刻。
const EXPIRY: i64 = 1_797_678_000;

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
fn every_platform_with_a_client_lands_on_its_agent_with_its_fields() {
    let _sandbox = Sandbox::new();
    let read = read(EXPORT).expect("read");
    assert_eq!(read.entries.len(), 5);

    let claude = entry(&read, Agent::ClaudeCode);
    assert_eq!(claude.key, "0:claude-max");
    assert_eq!(claude.origin, "claude-max");
    assert_eq!(
        claude.imported.tokens.access_token,
        "sk-ant-oat01-sub2api-claude-synthetic-1"
    );
    assert_eq!(
        claude.imported.tokens.refresh_token.as_deref(),
        Some("rt-sub2api-claude-synthetic-1")
    );
    // 这一家把过期时刻写成 unix 秒的字符串，邮箱在 extra 里。
    assert_eq!(claude.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        claude.imported.identity.email.as_deref(),
        Some("claude-sub2api@example.com")
    );
    assert_eq!(claude.plan, None);

    let codex = entry(&read, Agent::Codex);
    assert_eq!(codex.key, "1:codex-pro");
    // 这一家写 RFC 3339。
    assert_eq!(codex.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        codex.imported.identity.account_id.as_deref(),
        Some("acc-sub2api-codex-1")
    );
    assert_eq!(
        codex.imported.identity.email.as_deref(),
        Some("codex-sub2api@example.com")
    );
    assert!(codex.imported.tokens.id_token.is_some());
    assert_eq!(codex.plan.as_deref(), Some("pro"));

    let antigravity = entry(&read, Agent::Antigravity);
    assert_eq!(antigravity.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        antigravity.imported.provider_state,
        Some(json!({ "project_id": "sub2api-synthetic-project-1" }))
    );
    assert_eq!(
        antigravity.imported.identity.email.as_deref(),
        Some("antigravity-sub2api@example.com")
    );

    let grok = entry(&read, Agent::Grok);
    assert_eq!(grok.imported.tokens.expires_at, Some(EXPIRY));
    assert_eq!(
        grok.imported.identity.account_id.as_deref(),
        Some("xai-sub-sub2api-1")
    );
    assert_eq!(
        grok.imported.identity.email.as_deref(),
        Some("grok-sub2api@example.com")
    );

    // OpenCode Go 的 API key：那一种凭据不过期、不刷新。
    let opencode = entry(&read, Agent::Opencode);
    assert_eq!(opencode.key, "4:opencode-go");
    assert_eq!(opencode.imported.credential_kind, CredentialKind::ApiKey);
    assert_eq!(
        opencode.imported.tokens.access_token,
        "sub2api-opencode-synthetic-key-1"
    );
    assert_eq!(opencode.imported.tokens.expires_at, None);
    assert_eq!(opencode.imported.tokens.refresh_token, None);
}

#[test]
fn what_cannot_be_imported_is_counted_with_its_type() {
    let _sandbox = Sandbox::new();
    let read = read(EXPORT).expect("read");
    let skipped: Vec<(PoolSkipReason, &str, &str)> = read
        .skipped
        .iter()
        .map(|skipped| {
            (
                skipped.reason,
                skipped.origin.as_str(),
                skipped.detail.as_str(),
            )
        })
        .collect();
    assert_eq!(
        skipped,
        [
            // 只够推理的令牌：读不了额度。
            (
                PoolSkipReason::UnsupportedKind,
                "claude-setup-token",
                "anthropic/setup-token"
            ),
            (PoolSkipReason::UnsupportedAgent, "gemini", "gemini/oauth"),
            // 供应商平台的 API key：SkillStar 没有对应的客户端。
            (
                PoolSkipReason::UnsupportedAgent,
                "kimi-key",
                "kimi/apikey"
            ),
            (PoolSkipReason::Unreadable, "codex-broken", "没有 access_token"),
        ]
    );
}

#[test]
fn the_download_the_envelope_and_a_bare_list_all_read() {
    let _sandbox = Sandbox::new();
    let payload: serde_json::Value = serde_json::from_str(EXPORT).expect("fixture");
    let reference = read(EXPORT).expect("read");

    // 从接口直接存下来的响应：连信封一起。
    let enveloped = json!({ "code": 0, "message": "success", "data": payload }).to_string();
    let from_envelope = read(&enveloped).expect("envelope");
    assert_eq!(from_envelope.entries.len(), reference.entries.len());
    assert_eq!(from_envelope.skipped.len(), reference.skipped.len());

    // 只要账号的那一段。
    let bare = payload["accounts"].to_string();
    let from_bare = read(&bare).expect("bare list");
    assert_eq!(from_bare.entries.len(), reference.entries.len());

    // 单个账号。
    let single = payload["accounts"][0].to_string();
    let from_single = read(&single).expect("single account");
    assert_eq!(from_single.entries.len(), 1);
    assert_eq!(from_single.entries[0].key, "0:claude-max");

    // 前后空白与换行不影响把它认成 JSON。
    let padded = format!("\n{}\n", EXPORT);
    assert_eq!(read(&padded).expect("padded").entries.len(), 5);
}

#[test]
fn anything_else_is_refused_with_a_plain_message() {
    let _sandbox = Sandbox::new();
    let not_export = read("{\"hello\": 1}").expect_err("not an export");
    assert!(
        matches!(not_export, AccountError::Client(ref message) if message.contains("不是 sub2api 导出的账号数据")),
        "{not_export}"
    );
    let not_json = read("{not json").expect_err("not json");
    assert!(
        matches!(not_json, AccountError::Client(ref message) if message.contains("这不是一份 JSON")),
        "{not_json}"
    );
    let empty = read("  ").expect_err("empty");
    assert!(
        matches!(empty, AccountError::Client(ref message) if message.contains("填 sub2api 导出文件的路径")),
        "{empty}"
    );
}

#[test]
fn a_file_is_read_by_path_and_a_missing_one_says_so() {
    let sandbox = Sandbox::new();
    let path = sandbox
        .tool_path(&["Downloads", "sub2api-account-20261220-0200.json"]);
    sandbox.write_file(&path, EXPORT);
    let from_path = read(&path.display().to_string()).expect("read");
    assert_eq!(from_path.entries.len(), 5);

    let tilde = read("~/Downloads/sub2api-account-20261220-0200.json").expect("tilde");
    assert_eq!(tilde.entries.len(), 5);

    let missing = read(&sandbox.root().join("nowhere.json").display().to_string())
        .expect_err("missing");
    assert!(
        matches!(missing, AccountError::Client(ref message) if message.contains("找不到 sub2api 的导出文件")),
        "{missing}"
    );
}

#[test]
fn the_email_is_found_wherever_sub2api_put_it() {
    let _sandbox = Sandbox::new();
    let account = |credentials: serde_json::Value, extra: Option<serde_json::Value>| {
        let mut account = json!({
            "name": "grok",
            "platform": "grok",
            "type": "oauth",
            "credentials": credentials,
        });
        if let Some(extra) = extra {
            account["extra"] = extra;
        }
        account
    };
    let cases = [
        (
            json!({ "access_token": "at-1", "email": "in-credentials@example.com" }),
            None,
            "in-credentials@example.com",
        ),
        (
            json!({ "access_token": "at-2", "email_address": "snake@example.com" }),
            None,
            "snake@example.com",
        ),
        (
            json!({ "access_token": "at-3" }),
            Some(json!({ "email_address": "in-extra@example.com" })),
            "in-extra@example.com",
        ),
        (
            json!({ "access_token": "at-4" }),
            Some(json!({ "email": "short@example.com" })),
            "short@example.com",
        ),
    ];
    for (credentials, extra, expected) in cases {
        let read = read(&account(credentials, extra).to_string()).expect("read");
        assert_eq!(
            read.entries[0].imported.identity.email.as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn an_account_without_a_platform_or_credentials_is_unreadable() {
    let _sandbox = Sandbox::new();
    let export = json!({
        "accounts": [
            { "name": "no-platform", "type": "oauth", "credentials": { "access_token": "at" } },
            { "name": "no-credentials", "platform": "openai", "type": "oauth" },
            "not an object",
        ]
    })
    .to_string();
    let read = read(&export).expect("read");
    assert!(read.entries.is_empty());
    let skipped: Vec<(&str, &str)> = read
        .skipped
        .iter()
        .map(|skipped| (skipped.origin.as_str(), skipped.detail.as_str()))
        .collect();
    assert_eq!(
        skipped,
        [
            ("no-platform", "没有 platform，认不出是哪家的账号"),
            ("no-credentials", "没有 credentials"),
            ("#3", "不是 JSON 对象"),
        ]
    );
}

#[test]
fn a_number_expiry_reads_the_same_as_a_string_one() {
    let _sandbox = Sandbox::new();
    let export = json!({
        "accounts": [
            {
                "name": "numbers",
                "platform": "antigravity",
                "type": "oauth",
                "credentials": {
                    "access_token": "ya29.n",
                    "refresh_token": "rt",
                    "expires_at": EXPIRY,
                    "email": "n@example.com"
                }
            },
            {
                "name": "milliseconds",
                "platform": "grok",
                "type": "oauth",
                "credentials": {
                    "access_token": "at-m",
                    "refresh_token": "rt",
                    "expires_at": EXPIRY * 1000,
                    "email": "m@example.com"
                }
            }
        ]
    })
    .to_string();
    let read = read(&export).expect("read");
    assert_eq!(read.entries.len(), 2);
    for entry in &read.entries {
        assert_eq!(entry.imported.tokens.expires_at, Some(EXPIRY));
    }
}
