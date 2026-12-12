//! Antigravity 额度读取的流程：一台本地 Cloud Code 按 access token 分场景回答，
//! 钉住「问哪个项目、在哪一步停下、失败时带走什么」。解析见 `antigravity_tests`。
//!
//! 2026-12-08 真机上的四种账号，夹具是各自回答的原样形状：`at-starter` 是纯免费档，
//! `at-blocked` 一档都没有，`at-once` / `at-licensed` 是没有项目的 GCP ToS 账号，
//! 两者只差在记录里有没有「建过了」。另外两个只为重置卡：`at-banked` 的汇总带着
//! 合成的重置卡（真实账号里没出现过，见 `antigravity_reset_tests`），`at-legacy` 的
//! 端点不支持汇总、退回模型明细。

use serde_json::json;

use super::antigravity_tests::{
    AVAILABLE_MODELS, LOAD_ASSIST_NO_PROJECT, LOAD_ASSIST_STARTER, LOAD_ASSIST_VALIDATION,
    QUOTA_SUMMARY_STARTER, QUOTA_SUMMARY_TWO_GROUPS, REFUSED_WITHOUT_PROJECT,
};
use super::*;
use crate::oauth::TokenSet;
use crate::usage::credentials::Credentials;
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::UsageOutcome;


/// 一台本地 Cloud Code：按 access token、路径与请求体回答，并收下每个请求。
struct CloudCode {
    base: String,
    requests: std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>,
}

impl CloudCode {
    fn start(reply: impl Fn(&str, &str, &str) -> (u16, String) + Send + 'static) -> Self {
        use std::io::Write;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("local server");
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let Some((token, path, body)) = read_request(&mut stream) else {
                    continue;
                };
                let (status, answer) = reply(&token, &path, &body);
                log.lock().unwrap().push((token, path, body));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    reason(status),
                    answer.len()
                );
            }
        });
        Self { base, requests }
    }

    /// 这个 access token 发来的请求：路径与请求体，按先后次序。
    fn requests(&self, token: &str) -> Vec<(String, String)> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(by, _, _)| by == token)
            .map(|(_, path, body)| (path.clone(), body.clone()))
            .collect()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        _ => "Internal Server Error",
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<(String, String, String)> {
    use std::io::{BufRead, BufReader, Read};

    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_string();
    let (mut token, mut length) = (String::new(), 0usize);
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
        let header = line.to_ascii_lowercase();
        if let Some(value) = header.strip_prefix("authorization: bearer ") {
            token = value.trim().to_string();
        }
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some((token, path, String::from_utf8(body).ok()?))
}

/// 真实的汇总加上合成的重置卡。到期时刻写在 2100 年：这一条走的是真时钟。
fn banked_summary() -> String {
    let mut summary: serde_json::Value =
        serde_json::from_str(QUOTA_SUMMARY_TWO_GROUPS).expect("fixture must be JSON");
    summary["bankedResets"] = json!([
        {
            "resetId": "reset-5h",
            "displayLabel": "Gemini quota reset",
            "expireTime": "2100-01-02T00:00:00Z",
            "claimable": true,
            "remainingCount": 2,
            "bucketIds": ["gemini-5h"]
        },
        {
            "resetId": "reset-week",
            "displayLabel": "Gemini quota reset",
            "expireTime": "2100-01-09T00:00:00Z",
            "claimable": false,
            "ineligibleReason": 1,
            "remainingCount": 1,
            "bucketIds": ["gemini-weekly"]
        }
    ]);
    summary.to_string()
}

fn cloud_code_reply(token: &str, path: &str, body: &str) -> (u16, String) {
    let asks = |needle: &str| path.contains(needle);
    let text = |status: u16, body: &str| (status, body.to_string());
    if asks(LOAD_CODE_ASSIST_PATH) {
        return match token {
            "at-blocked" => text(200, LOAD_ASSIST_VALIDATION),
            "at-starter" => text(200, LOAD_ASSIST_STARTER),
            _ => text(200, LOAD_ASSIST_NO_PROJECT),
        };
    }
    if asks(ONBOARD_USER_PATH) {
        // 建项在真机上给不给项目这里不关心；只有「已经试过」和「一档都没有」的两个不该来问。
        return match token {
            "at-licensed" | "at-blocked" => text(500, r#"{"error":"must not be asked"}"#),
            _ => text(400, r#"{"error":{"code":400,"message":"no project to create"}}"#),
        };
    }
    if asks(QUOTA_SUMMARY_PATH) {
        // 真机 2026-12-08：纯免费账号只有带着占位项目才是 200。
        return match (token, body.contains(r#""project":"aicode-consumers""#)) {
            ("at-banked", _) => text(200, &banked_summary()),
            ("at-legacy", _) => text(404, r#"{"error":{"code":404,"message":"no such endpoint"}}"#),
            ("at-starter", true) => text(200, QUOTA_SUMMARY_STARTER),
            _ => text(403, REFUSED_WITHOUT_PROJECT),
        };
    }
    if asks(AVAILABLE_MODELS_PATH) {
        return match token {
            "at-legacy" => text(200, AVAILABLE_MODELS),
            _ => text(500, r#"{"error":"must not be asked"}"#),
        };
    }
    (500, "{}".to_string())
}

fn read_quota(server: &CloudCode, token: &str, state: Option<serde_json::Value>) -> UsageResult<UsageOutcome> {
    fetch_from(
        &Credentials {
            credential_kind: crate::CredentialKind::OAuth,
            tokens: TokenSet {
                access_token: token.to_string(),
                ..TokenSet::default()
            },
            account_id: None,
            provider_state: state,
            needs_identity: false,
            subscription_expires_at: None,
        },
        Some(server.base.clone()),
        |_| None,
    )
}

#[test]
fn a_free_account_is_asked_about_the_placeholder_project_and_reads() {
    let server = CloudCode::start(cloud_code_reply);

    // 新加的纯免费账号：还没有任何记录下来的状态。
    let read = read_quota(&server, "at-starter", None).expect("the starter quota reads");
    let labels: Vec<&str> = read
        .snapshot
        .windows
        .iter()
        .map(|window| window.label.as_str())
        .collect();
    assert_eq!(labels, ["Gemini Models · Weekly"]);
    assert_eq!(read.snapshot.plan.as_deref(), Some("free-tier"));
    // 真实的汇总里没有 `bankedResets`：读到了，是 0 张，不是没读到。
    assert_eq!(read.snapshot.reset_credits, Some(0));
    assert_eq!(read.snapshot.reset_credits_expires_at, None);
    assert_eq!(read.snapshot.reset_credit_kinds, Some(Vec::new()));
    assert_eq!(
        read.provider_state,
        Some(json!({ "onboard_attempted": true })),
        "the placeholder is not a project of its own, so onboarding was tried once"
    );
    let requests = server.requests("at-starter");
    let paths: Vec<String> = requests.iter().map(|(path, _)| path.clone()).collect();
    assert!(paths[0].contains(LOAD_CODE_ASSIST_PATH), "{paths:?}");
    assert!(paths[1].contains(ONBOARD_USER_PATH), "{paths:?}");
    assert!(
        requests[1].1.contains(r#""tierId":"free-tier""#),
        "{}",
        requests[1].1
    );
    assert!(
        paths[2].contains(QUOTA_SUMMARY_PATH) && paths.len() == 3,
        "{paths:?}"
    );
    assert_eq!(requests[2].1, r#"{"project":"aicode-consumers"}"#);
}

#[test]
fn banked_resets_travel_with_the_summary_and_only_with_it() {
    let server = CloudCode::start(cloud_code_reply);

    let read = read_quota(&server, "at-banked", None).expect("the quota reads");
    assert_eq!(read.snapshot.reset_credits, Some(3));
    // 2100-01-02T00:00:00Z。
    assert_eq!(read.snapshot.reset_credits_expires_at, Some(4_102_531_200));
    let kinds = read.snapshot.reset_credit_kinds.expect("the breakdown");
    assert_eq!(kinds.len(), 2);
    assert_eq!(kinds[0].key, "five_hour");
    assert_eq!(kinds[0].count, 2);
    assert_eq!(kinds[1].key, "week");
    assert_eq!(kinds[1].count, 1);

    // 端点不支持汇总、退回模型明细的那一次：没有重置卡可读，留空而不是写成 0 张。
    let read = read_quota(&server, "at-legacy", None).expect("the fallback reads");
    assert!(!read.snapshot.windows.is_empty());
    assert_eq!(read.snapshot.reset_credits, None);
    assert_eq!(read.snapshot.reset_credits_expires_at, None);
    assert_eq!(read.snapshot.reset_credit_kinds, None);
    let requests = server.requests("at-legacy");
    let paths: Vec<&String> = requests.iter().map(|(path, _)| path).collect();
    // 建项 → 汇总（404）→ 模型明细，没有别的请求。
    assert_eq!(paths.len(), 4, "{paths:?}");
    assert!(
        paths[2].contains(QUOTA_SUMMARY_PATH) && paths[3].contains(AVAILABLE_MODELS_PATH),
        "{paths:?}"
    );
}

#[test]
fn an_ineligible_account_stops_at_load_and_reports_the_step() {
    let server = CloudCode::start(cloud_code_reply);

    let error = read_quota(&server, "at-blocked", None).expect_err("no quota to read");
    assert!(
        matches!(error, UsageError::ActionRequired { .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "usage unavailable: antigravity: VALIDATION_REQUIRED: Your current account is not eligible for Antigravity. Verify your account to continue.\n\nAlternatively, try signing in with another personal Google account."
    );
    let action = error.action().expect("the provider linked to the step");
    assert_eq!(action.label, "Verify your account");
    let requests = server.requests("at-blocked");
    assert_eq!(requests.len(), 1, "no onboarding and no quota request: {requests:?}");
    assert!(requests[0].0.contains(LOAD_CODE_ASSIST_PATH));
}

#[test]
fn a_failed_read_hands_back_the_attempt_so_the_record_remembers_it() {
    let server = CloudCode::start(cloud_code_reply);
    // 这个夹具是 GCP ToS 账号：读到了 ToS 标记，它也是这一次学到的。
    let attempted = json!({ "is_gcp_tos": true, "onboard_attempted": true });

    // 没有项目的账号建项不成、额度也被拒：这次学到的「建过了」要跟着失败走。
    let error = read_quota(&server, "at-once", None).expect_err("no quota without a project");
    match &error {
        UsageError::Learned { error, provider_state } => {
            assert!(
                matches!(error.as_ref(), UsageError::Unreadable(reason) if reason.contains("retrieveUserQuotaSummary: HTTP 403")),
                "{error}"
            );
            assert_eq!(provider_state, &attempted);
        }
        other => panic!("the attempt must travel with the failure: {other:?}"),
    }
    let requests = server.requests("at-once");
    assert_eq!(requests.len(), 3, "{requests:?}");

    // 记录里已经有了「建过了」：不再建项，也没有新东西可学，错误原样往上走。
    let error = read_quota(&server, "at-licensed", Some(attempted)).expect_err("still refused");
    assert!(matches!(error, UsageError::Unreadable(_)), "{error:?}");
    assert_eq!(error.learned_state(), None);
    let requests = server.requests("at-licensed");
    let paths: Vec<&String> = requests.iter().map(|(path, _)| path).collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(paths[0].contains(LOAD_CODE_ASSIST_PATH) && paths[1].contains(QUOTA_SUMMARY_PATH));
}
