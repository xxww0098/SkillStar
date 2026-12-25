//! 扫描与导入走一遍：清单怎么排、「已导入」怎么认、导入重新读池子、落库的规矩、只读。
//!
//! 额度读取是注入的假上游：这里不碰网络。夹具是合成的（`tests/fixtures/pools/README.md`）。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{PoolSource, import, scan};
use crate::service::add_from_token_with;
use crate::store;
use crate::switch::PathRoots;
use crate::test_support::Sandbox;
use crate::usage::{Credentials, UsageError, UsageOutcome, UsageSnapshot};
use crate::{AccountError, AccountResult, AccountView, CredentialKind};

const CODEX: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/codex-plus.json");
const CLAUDE: &str =
    include_str!("../../tests/fixtures/pools/cli-proxy-api/claude-max.json");
const XAI: &str = include_str!("../../tests/fixtures/pools/cli-proxy-api/xai.json");
const EXPORT: &str = include_str!("../../tests/fixtures/pools/sub2api/export.json");

// ---------------------------------------------------------------------------
// Injected provider calls
// ---------------------------------------------------------------------------

fn snapshot() -> UsageSnapshot {
    UsageSnapshot {
        fetched_at: 1_700_000_000,
        windows: Vec::new(),
        plan: None,
        credits: None,
        error: None,
        gcp_tos: None,
        reset_credits: None,
        reset_credits_expires_at: None,
        reset_credit_kinds: None,
        subscription_expires_at: None,
        action: None,
        money_readings: Vec::new(),
    }
}

fn usage_ok(_agent: &str, creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    Ok(UsageOutcome {
        snapshot: snapshot(),
        tokens: creds.tokens.clone(),
        provider_state: None,
        identity: None,
    })
}

fn usage_rejects(_agent: &str, _creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    Err(UsageError::AuthRequired("401 unauthorized".to_string()))
}

fn usage_transient(_agent: &str, _creds: &Credentials) -> Result<UsageOutcome, UsageError> {
    Err(UsageError::Transient("429 too many requests".to_string()))
}

// ---------------------------------------------------------------------------
// A pool under the sandbox
// ---------------------------------------------------------------------------

fn codex_named(email: &str, suffix: &str) -> String {
    let mut codex: Value = serde_json::from_str(CODEX).expect("fixture");
    codex["email"] = json!(format!("{email}@example.com"));
    codex["account_id"] = json!(format!("acc-codex-{suffix}"));
    codex["access_token"] = json!(format!("at-codex-{suffix}"));
    codex["refresh_token"] = json!(format!("rt-codex-{suffix}"));
    codex.to_string()
}

/// 沙箱的 `~/.cli-proxy-api`：两个 Codex（文件名顺序与邮箱顺序相反）、一个 Claude、一个 Grok。
fn install(sandbox: &Sandbox) -> PathBuf {
    let dir = sandbox.tool_path(&[".cli-proxy-api"]);
    for (name, body) in [
        ("codex-zzz@example.com.json", codex_named("zzz", "zzz")),
        ("codex-aaa@example.com.json", codex_named("aaa", "aaa")),
        ("claude-claude@example.com.json", CLAUDE.to_string()),
        ("xai-grok@example.com.json", XAI.to_string()),
    ] {
        sandbox.write_file(&dir.join(name), body);
    }
    dir
}

fn scan_of(source: PoolSource, input: &str) -> super::PoolScan {
    scan(
        &PathRoots::from_env(),
        source,
        input,
        &store::index().expect("index"),
    )
    .expect("scan")
}

fn import_one(
    source: PoolSource,
    input: &str,
    key: &str,
    read_usage: crate::service::UsageRead,
) -> AccountResult<AccountView> {
    import(&PathRoots::from_env(), source, input, key, read_usage)
}

fn stored_tokens(id: &str) -> (String, Option<String>) {
    let tokens = store::get(id).expect("row").tokens().expect("tokens");
    (tokens.access_token, tokens.refresh_token)
}

fn snapshot_dir(dir: &Path) -> Vec<(String, Vec<u8>)> {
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
fn the_list_is_sorted_by_client_then_name() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let scanned = scan_of(PoolSource::CliProxyApi, "");
    let rows: Vec<(&str, &str, &str)> = scanned
        .candidates
        .iter()
        .map(|candidate| (candidate.agent.as_str(), candidate.label.as_str(), candidate.key.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("codex", "aaa@example.com", "codex-aaa@example.com.json"),
            ("codex", "zzz@example.com", "codex-zzz@example.com.json"),
            (
                "claude-code",
                "claude@example.com",
                "claude-claude@example.com.json"
            ),
            ("grok", "grok@example.com", "xai-grok@example.com.json"),
        ]
    );
    assert_eq!(scanned.source, PoolSource::CliProxyApi);
    assert!(scanned.skipped.is_empty());
}

#[test]
fn nothing_the_list_hands_over_carries_a_token() {
    let sandbox = Sandbox::new();
    install(&sandbox);

    let mut secrets = Vec::new();
    for body in [CODEX, CLAUDE, XAI, EXPORT] {
        collect_tokens(
            &serde_json::from_str(body).expect("fixture"),
            &mut secrets,
        );
    }
    assert!(secrets.len() >= 10, "the fixtures carry tokens to look for");

    let cli_proxy_api = scan_of(PoolSource::CliProxyApi, "");
    let sub2api = scan_of(PoolSource::Sub2Api, EXPORT);
    let json = format!(
        "{}{}",
        serde_json::to_string(&cli_proxy_api).expect("json"),
        serde_json::to_string(&sub2api).expect("json")
    );
    let debug = format!("{cli_proxy_api:?}{sub2api:?}");
    for secret in &secrets {
        assert!(!json.contains(secret), "the list hands over {secret}");
        assert!(!debug.contains(secret), "Debug prints {secret}");
    }

    // 桥读的那几个键。
    assert!(json.contains(r#""source":"cli-proxy-api""#));
    assert!(json.contains(r#""source":"sub2api""#));
    assert!(json.contains(r#""alreadyImported":false"#));
    assert!(json.contains(r#""credentialKind":"oauth""#));
    assert!(json.contains(r#""credentialKind":"api-key""#));
}

fn collect_tokens(document: &Value, out: &mut Vec<String>) {
    match document {
        Value::Object(fields) => {
            for (key, value) in fields {
                if matches!(
                    key.as_str(),
                    "access_token" | "refresh_token" | "id_token" | "api_key" | "session_token"
                ) && let Some(text) = value.as_str()
                    && !text.is_empty()
                {
                    out.push(text.to_string());
                }
                collect_tokens(value, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_tokens(item, out);
            }
        }
        _ => {}
    }
}

#[test]
fn the_list_names_what_the_library_already_holds() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    // 同一个邮箱、另一套令牌：按身份认出来。
    add_from_token_with(
        "claude-code",
        &json!({
            "access_token": "sk-ant-oat01-elsewhere",
            "refresh_token": "rt-elsewhere",
            "email": "claude@example.com"
        })
        .to_string(),
        usage_ok,
    )
    .expect("stored");
    // 另一个邮箱、同一个 refresh token：按指纹认出来。
    add_from_token_with(
        "codex",
        &json!({
            "access_token": "at-elsewhere",
            "refresh_token": "rt-codex-zzz",
            "email": "elsewhere@example.com"
        })
        .to_string(),
        usage_ok,
    )
    .expect("stored");

    let scanned = scan_of(PoolSource::CliProxyApi, "");
    let flagged: Vec<&str> = scanned
        .candidates
        .iter()
        .filter(|candidate| candidate.already_imported)
        .map(|candidate| candidate.label.as_str())
        .collect();
    assert_eq!(flagged, ["zzz@example.com", "claude@example.com"]);
}

#[test]
fn importing_marks_the_account_imported_on_the_next_scan() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();
    import_one(PoolSource::CliProxyApi, "", &key, usage_ok).expect("import");

    let scanned = scan_of(PoolSource::CliProxyApi, "");
    let flagged: Vec<&str> = scanned
        .candidates
        .iter()
        .filter(|candidate| candidate.already_imported)
        .map(|candidate| candidate.label.as_str())
        .collect();
    assert_eq!(flagged, ["aaa@example.com"]);
}

#[test]
fn importing_reads_the_pool_again() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();

    // 扫描之后池子自己续了期：落库的是池子此刻的那一套，不是扫描时的旧拷贝。
    let mut rotated: Value = serde_json::from_str(&codex_named("aaa", "aaa")).expect("fixture");
    rotated["access_token"] = json!("at-codex-rotated-in-the-pool");
    rotated["refresh_token"] = json!("rt-codex-rotated-in-the-pool");
    std::fs::write(
        dir.join("codex-aaa@example.com.json"),
        rotated.to_string(),
    )
    .expect("rewrite");

    let view = import_one(PoolSource::CliProxyApi, "", &key, usage_ok).expect("import");
    assert_eq!(
        stored_tokens(&view.id),
        (
            "at-codex-rotated-in-the-pool".to_string(),
            Some("rt-codex-rotated-in-the-pool".to_string())
        )
    );
    assert_eq!(view.agent, "codex");
    assert_eq!(view.email.as_deref(), Some("aaa@example.com"));
}

#[test]
fn a_key_that_is_gone_is_an_error_and_nothing_is_stored() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();
    std::fs::remove_file(dir.join(&key)).expect("remove");

    let error = import_one(PoolSource::CliProxyApi, "", &key, usage_ok).expect_err("gone");
    assert!(
        matches!(error, AccountError::Client(ref message) if message.contains("已经没有这一条")),
        "{error}"
    );
    assert!(store::index().expect("index").is_empty());
}

#[test]
fn a_sub2api_key_still_has_to_match_after_the_export_changed() {
    let _sandbox = Sandbox::new();
    let key = scan_of(PoolSource::Sub2Api, EXPORT).candidates[4].key.clone();
    assert_eq!(key, "4:opencode-go");
    // 同一份导出：找得到。
    import_one(PoolSource::Sub2Api, EXPORT, &key, usage_ok).expect("import");

    // 换了一次导出，账号顺序不同：第 4 条已经不是它，不当成它导进来。
    let mut payload: Value = serde_json::from_str(EXPORT).expect("fixture");
    let accounts = payload["accounts"].as_array_mut().expect("list");
    accounts.swap(0, 4);
    let error = import_one(
        PoolSource::Sub2Api,
        &payload.to_string(),
        &key,
        usage_ok,
    )
    .expect_err("moved");
    assert!(
        matches!(error, AccountError::Client(ref message) if message.contains("已经没有这一条")),
        "{error}"
    );
}

#[test]
fn an_account_the_provider_rejects_is_not_stored() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();
    let error = import_one(PoolSource::CliProxyApi, "", &key, usage_rejects)
        .expect_err("rejected");
    assert!(matches!(error, AccountError::AuthRequired(_)), "{error}");
    assert!(store::index().expect("index").is_empty());
}

#[test]
fn a_transient_failure_stores_it_without_a_snapshot() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();
    let view = import_one(PoolSource::CliProxyApi, "", &key, usage_transient)
        .expect("stored");
    assert!(view.usage.is_none());
    assert!(!view.requires_reauth);
    assert_eq!(store::index().expect("index").len(), 1);
}

#[test]
fn importing_twice_is_one_card() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let key = scan_of(PoolSource::CliProxyApi, "").candidates[0].key.clone();
    let first = import_one(PoolSource::CliProxyApi, "", &key, usage_ok).expect("import");
    let again = import_one(PoolSource::CliProxyApi, "", &key, usage_ok).expect("import");
    assert_eq!(again.id, first.id);
    assert_eq!(store::index().expect("index").len(), 1);
}

#[test]
fn importing_leaves_the_pool_as_it_was() {
    let sandbox = Sandbox::new();
    let dir = install(&sandbox);
    let before = snapshot_dir(&dir);
    for candidate in scan_of(PoolSource::CliProxyApi, "").candidates {
        import_one(PoolSource::CliProxyApi, "", &candidate.key, usage_ok).expect("import");
    }
    assert_eq!(store::index().expect("index").len(), 4);
    assert_eq!(snapshot_dir(&dir), before);
}

#[test]
fn an_opencode_api_key_is_stored_as_one() {
    let _sandbox = Sandbox::new();
    let view = import_one(PoolSource::Sub2Api, EXPORT, "4:opencode-go", usage_ok)
        .expect("import");
    assert_eq!(view.agent, "opencode");
    assert_eq!(view.credential_kind, CredentialKind::ApiKey);
    assert_eq!(
        stored_tokens(&view.id).0,
        "sub2api-opencode-synthetic-key-1"
    );
}

#[test]
fn a_claude_tier_rides_along_in_the_provider_state() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let key = "claude-claude@example.com.json";
    let view = import_one(PoolSource::CliProxyApi, "", key, usage_ok).expect("import");
    let state = store::get(&view.id)
        .expect("row")
        .provider_state()
        .expect("state");
    assert_eq!(state, Some(json!({ "plan": "max" })));
}

#[test]
fn the_source_spelling_round_trips() {
    for source in [PoolSource::CliProxyApi, PoolSource::Sub2Api] {
        assert_eq!(PoolSource::from_id(source.as_str()), Some(source));
        assert_eq!(
            serde_json::to_value(source).expect("json"),
            json!(source.as_str())
        );
    }
    assert_eq!(PoolSource::from_id("cli_proxy_api"), None);
    assert_eq!(PoolSource::from_id(""), None);
}

#[test]
fn a_tilde_expands_under_the_sandbox_and_anything_else_is_kept() {
    let sandbox = Sandbox::new();
    install(&sandbox);
    let roots = PathRoots::from_env();
    assert_eq!(
        super::expand_tilde(&roots, "~/.cli-proxy-api"),
        sandbox.tool_path(&[".cli-proxy-api"])
    );
    assert_eq!(
        super::expand_tilde(&roots, "~"),
        roots.tool_home().to_path_buf()
    );
    assert_eq!(
        super::expand_tilde(&roots, " /elsewhere/auth "),
        PathBuf::from("/elsewhere/auth")
    );
}
