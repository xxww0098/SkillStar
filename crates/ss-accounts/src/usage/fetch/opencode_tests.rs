//! OpenCode 额度读取里不发网络的那几样的测试：余额的退避、请求头、网关地址。
//! 答复的解析在 `opencode_parse_tests.rs`。

use super::*;

const NOW: i64 = 1_800_000_000;

fn credits() -> crate::usage::Credits {
    crate::usage::Credits {
        label: "Zen".to_string(),
        remaining: Some(1.0),
        unlimited: false,
        unit: crate::usage::UsageUnit::UsdCents,
    }
}

#[test]
fn a_refused_balance_is_not_asked_again_for_a_day() {
    let mut state = OpencodeState::default();
    assert!(!zen_is_backed_off(&state, NOW), "never refused: ask");

    zen_state_after(&mut state, &ZenReading::Refused, NOW);
    assert_eq!(state.zen_denied_at, Some(NOW));
    assert!(zen_is_backed_off(&state, NOW + 60));
    assert!(zen_is_backed_off(&state, NOW + ZEN_RETRY_SECS - 1));
    assert!(
        !zen_is_backed_off(&state, NOW + ZEN_RETRY_SECS),
        "a day later the balance is asked for again"
    );
    // 时钟往回拨（记下的时刻在未来）不当成还在退避。
    assert!(!zen_is_backed_off(&state, NOW - 3600));

    // 读到余额就把日子清掉；上游忙什么都不改。
    zen_state_after(&mut state, &ZenReading::Balance(credits()), NOW + 10);
    assert_eq!(state.zen_denied_at, None);
    zen_state_after(&mut state, &ZenReading::Unavailable, NOW + 20);
    assert_eq!(state.zen_denied_at, None);
}

#[test]
fn an_empty_credential_is_rejected_before_any_request() {
    let error = fetch(&Credentials {
        tokens: crate::oauth::TokenSet::default(),
        credential_kind: CredentialKind::ApiKey,
        ..Credentials::default()
    })
    .expect_err("nothing to authenticate with");
    assert!(matches!(error, UsageError::AuthRequired(_)), "got {error:?}");
    assert!(error.to_string().contains("重新粘贴 API key"), "{error}");
}

fn headers_of(headers: &[(impl AsRef<str>, String)]) -> Vec<(&str, &str)> {
    headers
        .iter()
        .map(|(name, value)| (name.as_ref(), value.as_str()))
        .collect()
}

#[test]
fn a_login_names_its_organisation_and_a_key_does_not() {
    assert_eq!(
        headers_of(&go_headers("at-1", Some("org-1"))),
        [
            ("Authorization", "Bearer at-1"),
            ("Accept", "application/json"),
            ("x-opencode-org-id", "org-1"),
        ]
    );
    // API key 不带组织：实测带不带都是 200，官方客户端给没有组织的 key 压根不发这个头。
    assert_eq!(
        headers_of(&go_headers("oc_sk_1", None)),
        [("Authorization", "Bearer oc_sk_1"), ("Accept", "application/json")]
    );
    // 空白的组织 id 不当成有组织。
    assert_eq!(go_headers("at-1", Some("  ")).len(), 2);
}

#[test]
fn console_requests_carry_the_console_s_own_organisation_header() {
    // 两族的头不同名：网关是 `x-opencode-org-id`，Console 自己是 `x-org-id`。
    assert_eq!(
        headers_of(&console_headers("at-1", Some("org-1"))),
        [
            ("Authorization", "Bearer at-1"),
            ("Accept", "application/json"),
            ("x-org-id", "org-1"),
        ]
    );
    assert_eq!(console_headers("at-1", None).len(), 2);
}

#[test]
fn the_go_endpoint_is_the_console_s_origin() {
    assert_eq!(
        gateway_origin("https://opencode.ai/console"),
        "https://opencode.ai"
    );
    assert_eq!(
        gateway_origin("https://console.example/open"),
        "https://console.example"
    );
    // 地址解不出 origin 时退回官方网关。
    assert_eq!(gateway_origin("not a url"), "https://opencode.ai");
}

#[test]
fn the_private_state_of_this_read_round_trips() {
    let state = OpencodeState {
        org_id: Some("org-1".to_string()),
        org_name: None,
        zen_denied_at: Some(NOW),
    };
    let value = state.to_value();
    assert_eq!(OpencodeState::from_value(Some(&value)), state);
}

/// 真机只读探针（默认不跑）：本机 OpenCode 客户端凭据库里「当前」的那一行，经真实的读取链路
/// 读一遍额度——读本机库（只读）、按凭据种类走端点、拿回身份。客户端升级后跑一次
/// （`cargo test -p ss-accounts --locked the_real_credential_on_this_machine -- --ignored
/// --nocapture`），就知道
/// 行的形状与端点还认不认得。只发 GET，不用 refresh token，不写账号库；不打印 key、令牌与
/// 账号标识，只说有没有、多长。
#[test]
#[ignore = "reads this machine's real OpenCode credential database and asks the provider"]
fn the_real_credential_on_this_machine_reads_its_quota() {
    let roots = crate::switch::paths::PathRoots::from_env();
    let local = crate::switch::opencode::read(&roots)
        .expect("the real database opens")
        .expect("a credential on this machine");
    eprintln!(
        "kind: {:?}; access token length: {}; refresh token present: {}; expires_at: {:?}; the row names an account: {}",
        local.credential_kind,
        local.tokens.access_token.len(),
        local.tokens.refresh_token.is_some(),
        local.tokens.expires_at,
        local.identity.account_id.is_some()
    );

    let creds = Credentials {
        tokens: local.tokens.clone(),
        account_id: local.identity.account_id.clone(),
        provider_state: local.provider_state.clone(),
        needs_identity: true,
        credential_kind: local.credential_kind,
        ..Credentials::default()
    };
    let outcome = fetch(&creds).expect("the real credential reads its quota");
    for window in &outcome.snapshot.windows {
        eprintln!(
            "window {} ({}) remaining {}% resets_at {:?}",
            window.key, window.label, window.remaining_percent, window.resets_at
        );
    }
    eprintln!(
        "credits: {:?}",
        outcome
            .snapshot
            .credits
            .as_ref()
            .map(|credits| (credits.label.as_str(), credits.remaining))
    );
    let zen_denied = outcome
        .provider_state
        .as_ref()
        .and_then(|state| state.get("zen_denied_at"))
        .is_some();
    eprintln!("the balance was refused on this read: {zen_denied}");
    // API key 读不到订阅状态：两样都是空的，卡片的右上角与左下角都不显示。
    eprintln!(
        "plan: {:?}; subscription_expires_at: {:?}",
        outcome.snapshot.plan, outcome.snapshot.subscription_expires_at
    );
    if let Some(identity) = outcome.identity {
        eprintln!(
            "identity learned: display name present: {} ({} chars); email present: {}; account id present: {} ({} chars)",
            identity.display_name.is_some(),
            identity.display_name.as_deref().map(str::len).unwrap_or(0),
            identity.email.is_some(),
            identity.account_id.is_some(),
            identity.account_id.as_deref().map(str::len).unwrap_or(0)
        );
    }
}

/// 真机只读探针（默认不跑）：账号库里本机真实的 OpenCode 账号，经真实的读取链路读一遍，
/// 看档位与付到的期限是不是跟着额度一起回来。上游换了答复的形状后跑一次
/// （`cargo test -p ss-accounts --locked the_real_accounts_on_this_machine -- --ignored
/// --nocapture`）。
///
/// 只发 GET，不写账号库：账号库直接按文件读，不走会顺手把名字改回去的
/// [`crate::store::get`]。不打印令牌与账号标识，档位与期限照实打印。令牌临近过期的那几分钟
/// 里生产代码会先刷新令牌，而这里读到的新令牌没人存回去，所以那时不读、只说明。
#[test]
#[ignore = "reads this machine's real OpenCode accounts and asks the provider"]
fn the_real_accounts_on_this_machine_read_their_tier_and_term() {
    let index: serde_json::Value = serde_json::from_slice(
        &std::fs::read(crate::store::index_path()).expect("the account index"),
    )
    .expect("the index is JSON");
    let ids: Vec<String> = index
        .as_array()
        .expect("the index is a list")
        .iter()
        .filter(|entry| entry.get("agent").and_then(serde_json::Value::as_str) == Some(login::AGENT_ID))
        .filter_map(|entry| entry.get("id").and_then(serde_json::Value::as_str).map(str::to_string))
        .collect();
    assert!(!ids.is_empty(), "no OpenCode account in the account store on this machine");

    let now = super::super::unix_now();
    for (position, id) in ids.iter().enumerate() {
        let record = std::fs::read(crate::store::record_path(id)).expect("the account record");
        let account: crate::record::Account =
            serde_json::from_slice(&record).expect("the record is JSON");
        let tokens = account.tokens().expect("the tokens decrypt on this machine");
        if tokens.needs_refresh(now, super::super::REFRESH_SKEW_SECONDS) {
            eprintln!(
                "account #{}: skipped, its token is inside the refresh window (expires_at {:?})",
                position + 1,
                tokens.expires_at
            );
            continue;
        }
        let credentials = Credentials {
            tokens,
            credential_kind: account.credential_kind,
            account_id: account.account_id.clone(),
            provider_state: account.provider_state().expect("the state decrypts"),
            // 身份不归这一次读验证：不问 `/api/user`。
            needs_identity: false,
            ..Credentials::default()
        };
        let outcome = fetch(&credentials).expect("the real account reads its quota");
        eprintln!(
            "account #{} ({:?}): plan {:?}; subscription_expires_at {:?}; windows {}; credits {}",
            position + 1,
            credentials.credential_kind,
            outcome.snapshot.plan,
            outcome.snapshot.subscription_expires_at,
            outcome.snapshot.windows.len(),
            outcome.snapshot.credits.is_some()
        );
        // 对照：应用上一次读取写进索引的期限，与这一次读到的应该是同一刻。
        let stored = index
            .as_array()
            .expect("the index is a list")
            .iter()
            .find(|entry| entry.get("id").and_then(serde_json::Value::as_str) == Some(id.as_str()))
            .and_then(|entry| entry.pointer("/usage/subscriptionExpiresAt"))
            .and_then(serde_json::Value::as_i64);
        eprintln!("          the index's last stored subscriptionExpiresAt: {stored:?}");
    }
}
