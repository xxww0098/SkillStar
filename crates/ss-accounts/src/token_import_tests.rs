//! Pasted-credential parsing: the shapes people actually paste, and the
//! identity hints the tokens carry.

use sha2::Digest;

use crate::token_import;
use crate::test_support::jwt_with_claims;

#[test]
fn a_bare_token_is_the_whole_credential() {
    let imported = token_import::parse("codex", "  at-bare  ").expect("parse");
    assert_eq!(imported.tokens.access_token, "at-bare");
    assert_eq!(imported.tokens.refresh_token, None);
    assert_eq!(imported.tokens.token_type, "Bearer");
    assert_eq!(imported.identity.account_id, None);
}

#[test]
fn snake_case_json_is_read() {
    let payload = serde_json::json!({
        "access_token": "at-1",
        "refresh_token": "rt-1",
        "id_token": "id-1",
        "expires_at": 1_800_000_000_i64,
        "email": "dev@example.com",
        "account_id": "acc-1"
    })
    .to_string();
    let imported = token_import::parse("codex", &payload).expect("parse");
    assert_eq!(imported.tokens.access_token, "at-1");
    assert_eq!(imported.tokens.refresh_token.as_deref(), Some("rt-1"));
    assert_eq!(imported.tokens.id_token.as_deref(), Some("id-1"));
    assert_eq!(imported.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(imported.identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(imported.identity.account_id.as_deref(), Some("acc-1"));
    assert_eq!(imported.identity.display_name.as_deref(), Some("dev@example.com"));
}

#[test]
fn camel_case_json_is_read_too() {
    let payload = serde_json::json!({
        "accessToken": "at-2",
        "refreshToken": "rt-2",
        "expiresAt": 1_800_000_000_000_i64,
        "cachedEmail": "dev@example.com"
    })
    .to_string();
    let imported = token_import::parse("cursor", &payload).expect("parse");
    assert_eq!(imported.tokens.access_token, "at-2");
    assert_eq!(imported.tokens.refresh_token.as_deref(), Some("rt-2"));
    // Milliseconds become the unix seconds the OAuth module carries.
    assert_eq!(imported.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(imported.identity.email.as_deref(), Some("dev@example.com"));
}

#[test]
fn a_nested_session_object_is_descended_into() {
    let payload = serde_json::json!({
        "OPENAI_API_KEY": null,
        "tokens": {
            "access_token": "at-3",
            "refresh_token": "rt-3",
            "account_id": "acc-3"
        }
    })
    .to_string();
    let imported = token_import::parse("codex", &payload).expect("parse");
    assert_eq!(imported.tokens.access_token, "at-3");
    assert_eq!(imported.identity.account_id.as_deref(), Some("acc-3"));
}

#[test]
fn the_tokens_fill_in_the_identity_the_paste_left_out() {
    let id_token = jwt_with_claims(serde_json::json!({
        "email": "dev@example.com",
        "exp": 1_800_000_000_i64,
        "https://api.openai.com/auth": { "chatgpt_account_id": "acc-from-token" }
    }));
    let payload = serde_json::json!({ "access_token": "at-4", "id_token": id_token }).to_string();
    let imported = token_import::parse("codex", &payload).expect("parse");
    assert_eq!(imported.identity.account_id.as_deref(), Some("acc-from-token"));
    assert_eq!(imported.identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(imported.tokens.expires_at, None, "the access token carries no exp");

    let cursor_token = jwt_with_claims(serde_json::json!({ "sub": "user_01|auth-77" }));
    let imported = token_import::parse("cursor", &cursor_token).expect("parse");
    assert_eq!(imported.identity.account_id.as_deref(), Some("auth-77"));
}

#[test]
fn the_go_keyring_json_of_antigravity_is_read() {
    // 桌面端钥匙串载荷：会话嵌在 "token" 里，到期时间是 RFC3339。
    let payload = serde_json::json!({
        "token": {
            "access_token": "at-ag",
            "token_type": "Bearer",
            "refresh_token": "rt-ag",
            "expiry": "2027-01-15T08:00:00.000000Z"
        },
        "auth_method": "consumer"
    })
    .to_string();
    let imported = token_import::parse("antigravity", &payload).expect("parse");
    assert_eq!(imported.tokens.access_token, "at-ag");
    assert_eq!(imported.tokens.refresh_token.as_deref(), Some("rt-ag"));
    assert_eq!(imported.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(imported.tokens.token_type, "Bearer");
}

#[test]
fn a_keychain_value_is_unwrapped_before_it_is_parsed() {
    use base64::Engine;
    let payload = serde_json::json!({
        "token": {
            "access_token": "at-keychain",
            "refresh_token": "rt-keychain",
            "expiry": "2027-01-15T08:00:00Z"
        },
        "auth_method": "consumer"
    })
    .to_string();
    let wrapped = format!(
        "go-keyring-base64:{}",
        base64::engine::general_purpose::STANDARD.encode(&payload)
    );
    let imported = token_import::parse("antigravity", &wrapped).expect("parse");
    assert_eq!(imported.tokens.access_token, "at-keychain");
    assert_eq!(imported.tokens.refresh_token.as_deref(), Some("rt-keychain"));
    assert_eq!(imported.tokens.expires_at, Some(1_800_000_000));

    let broken = token_import::parse("antigravity", "go-keyring-base64:not base64!!");
    assert!(matches!(broken, Err(crate::AccountError::Client(_))));
}

#[test]
fn an_antigravity_paste_keeps_its_email_and_never_echoes_the_tokens() {
    let payload = serde_json::json!({
        "access_token": "at-ag",
        "refresh_token": "rt-ag",
        "email": "dev@example.com"
    })
    .to_string();
    let imported = token_import::parse("antigravity", &payload).expect("parse");
    assert_eq!(imported.identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(imported.identity.display_name.as_deref(), Some("dev@example.com"));
    let printed = format!("{imported:?}");
    assert!(!printed.contains("at-ag"), "{printed}");
    assert!(!printed.contains("rt-ag"), "{printed}");
}

#[test]
fn a_paste_without_an_access_token_is_refused() {
    let error = token_import::parse("codex", r#"{"refresh_token":"rt-only"}"#).expect_err("no token");
    assert!(matches!(error, crate::AccountError::Client(_)));
    let error = token_import::parse("codex", "   ").expect_err("empty paste");
    assert!(matches!(error, crate::AccountError::Client(_)));
    assert!(token_import::parse("codex", "{not json").is_err());
}

#[test]
fn the_debug_form_never_prints_a_token() {
    let imported = token_import::parse("codex", "at-secret-value").expect("parse");
    let printed = format!("{imported:?}");
    assert!(!printed.contains("at-secret-value"), "{printed}");
}

#[test]
fn safe_storage_ciphertext_is_refused_as_access_token_and_stripped_from_refresh() {
    let err = token_import::parse("cursor", "cursor-safe-storage:v1:encrypted").expect_err("ciphertext");
    assert!(matches!(err, crate::AccountError::Client(_)));

    let payload = serde_json::json!({
        "accessToken": "plain-cursor-jwt",
        "refreshToken": "cursor-safe-storage:v1:encrypted-rt",
        "email": "dev@example.com"
    })
    .to_string();
    let imported = token_import::parse("cursor", &payload).expect("plain access with stripped refresh");
    assert_eq!(imported.tokens.access_token, "plain-cursor-jwt");
    assert_eq!(imported.tokens.refresh_token, None);
}

#[test]
fn zcode_paste_unwraps_enc_v1_and_extracts_jwt_and_provider_state() {
    let _sandbox = crate::test_support::Sandbox::new();
    let roots = crate::switch::paths::PathRoots::from_env();
    let key = crate::switch::zcode_store::credential_key(
        &roots.home,
        &crate::switch::zcode_store::current_username(),
    );
    let seal = |plain: &str| crate::switch::zcode_store::seal(&key, plain).expect("seal");
    let jwt = crate::test_support::jwt_with_claims(serde_json::json!({
        "sub": "u-bigmodel",
        "email": "big@example.com",
        "exp": 1_800_000_000_i64
    }));

    let credentials_payload = serde_json::json!({
        "oauth:active_provider": seal("bigmodel"),
        "oauth:bigmodel:access_token": seal("at-big"),
        "oauth:bigmodel:refresh_token": seal("rt-big"),
        "oauth:bigmodel:user_info": seal(r#"{"id":"u-bigmodel","username":"Big User","email":"big@example.com"}"#),
        "zcodejwttoken": seal(&jwt)
    })
    .to_string();

    let imported = token_import::parse("zcode", &credentials_payload).expect("zcode credentials");
    assert_eq!(imported.tokens.access_token, "at-big");
    assert_eq!(imported.tokens.refresh_token.as_deref(), Some("rt-big"));
    assert_eq!(imported.tokens.id_token.as_deref(), Some(jwt.as_str()));
    assert_eq!(imported.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(imported.identity.account_id.as_deref(), Some("u-bigmodel"));
    assert_eq!(imported.identity.email.as_deref(), Some("big@example.com"));
    assert_eq!(
        imported.provider_state,
        Some(serde_json::json!({ "provider": "bigmodel" }))
    );

    // Direct enc:v1 sealed JSON string + flat JWT-only JSON also work.
    let sealed_json = seal(&serde_json::json!({
        "provider": "zai",
        "zcodejwttoken": jwt
    })
    .to_string());
    let imported_sealed = token_import::parse("zcode", &sealed_json).expect("sealed json");
    assert_eq!(imported_sealed.tokens.id_token.as_deref(), Some(jwt.as_str()));
    assert_eq!(
        imported_sealed.provider_state,
        Some(serde_json::json!({ "provider": "zai" }))
    );
}

/// 与本机导入同一口径：bigmodel 的业务令牌取关联账号那条，登录腿的排后。
#[test]
fn zcode_paste_prefers_the_linked_bigmodel_token() {
    let _sandbox = crate::test_support::Sandbox::new();
    let roots = crate::switch::paths::PathRoots::from_env();
    let key = crate::switch::zcode_store::credential_key(
        &roots.home,
        &crate::switch::zcode_store::current_username(),
    );
    let seal = |plain: &str| crate::switch::zcode_store::seal(&key, plain).expect("seal");
    let credentials_payload = serde_json::json!({
        "oauth:active_provider": seal("bigmodel"),
        "oauth:bigmodel:access_token": seal("at-login"),
        "oauth:bigmodel:user_info": seal(r#"{"id":"u-bigmodel","username":"Big User"}"#),
        "oauth:linked_bigmodel": seal(
            r#"{"userId":"u-bigmodel","customerId":"u-bigmodel","accessToken":"at-linked"}"#
        ),
        "zcodejwttoken": seal("jwt-1")
    })
    .to_string();

    let imported = token_import::parse("zcode", &credentials_payload).expect("zcode credentials");
    assert_eq!(imported.tokens.access_token, "at-linked");
    assert_eq!(imported.identity.account_id.as_deref(), Some("u-bigmodel"));
}

/// 官方 4.x 的 enc:v2（env 源）：按托管密钥解。
#[test]
fn zcode_paste_unwraps_enc_v2_env_with_the_managed_secret() {
    let _sandbox = crate::test_support::Sandbox::new();
    let secret = "managed-secret-0123456789abcdef";
    // SAFETY: test code; the test env lock is held, so environment writes are serialised.
    unsafe { std::env::set_var("ZCODE_CREDENTIAL_SECRET", secret) };
    let key: [u8; 32] = sha2::Sha256::digest(secret.as_bytes()).into();
    let seal = |plain: &str| crate::switch::zcode_store::seal_v2("env", &key, plain).expect("seal");
    let jwt = jwt_with_claims(serde_json::json!({ "sub": "u-zai", "exp": 1_800_000_000_i64 }));

    let credentials_payload = serde_json::json!({
        "oauth:active_provider": seal("zai"),
        "oauth:zai:access_token": seal("at-zai"),
        "zcodejwttoken": seal(&jwt)
    })
    .to_string();
    let imported = token_import::parse("zcode", &credentials_payload).expect("v2 env");
    assert_eq!(imported.tokens.access_token, "at-zai");
    assert_eq!(imported.tokens.id_token.as_deref(), Some(jwt.as_str()));

    let sealed_json = seal(
        &serde_json::json!({ "provider": "zai", "zcodejwttoken": jwt }).to_string(),
    );
    let imported_sealed = token_import::parse("zcode", &sealed_json).expect("sealed json");
    assert_eq!(imported_sealed.tokens.id_token.as_deref(), Some(jwt.as_str()));
}

/// os 源的密文拿不到钥匙串密钥时（测试沙箱里必然如此）：报错，不把密文当令牌。
#[test]
fn a_zcode_v2_os_paste_without_its_key_is_refused_not_read_as_a_token() {
    let _sandbox = crate::test_support::Sandbox::new();
    let sealed = crate::switch::zcode_store::seal_v2("os", &[7_u8; 32], "at-linked").expect("seal");

    let error = token_import::parse("zcode", &sealed).expect_err("no key");
    assert!(matches!(error, crate::AccountError::Client(_)), "got {error:?}");
    let payload = serde_json::json!({
        "oauth:active_provider": sealed,
        "oauth:bigmodel:access_token": sealed
    })
    .to_string();
    let error = token_import::parse("zcode", &payload).expect_err("no key");
    assert!(matches!(error, crate::AccountError::Client(_)), "got {error:?}");
}

#[test]
fn devin_desktop_paste_accepts_api_key_variants_and_preserves_api_server_url() {
    let camel = serde_json::json!({
        "apiKey": "sk-devin-1",
        "apiServerUrl": "https://server.devin.local",
        "email": "devin@example.com"
    })
    .to_string();
    let parsed_camel = token_import::parse("devin-desktop", &camel).expect("camel");
    assert_eq!(parsed_camel.tokens.access_token, "sk-devin-1");
    assert_eq!(parsed_camel.identity.email.as_deref(), Some("devin@example.com"));
    assert_eq!(
        parsed_camel.provider_state,
        Some(serde_json::json!({ "api_server_url": "https://server.devin.local" }))
    );

    let snake = serde_json::json!({
        "api_key": "sk-devin-2",
        "api_server_url": "https://api.codeium.com"
    })
    .to_string();
    let parsed_snake = token_import::parse("devin-desktop", &snake).expect("snake");
    assert_eq!(parsed_snake.tokens.access_token, "sk-devin-2");
    assert_eq!(
        parsed_snake.provider_state,
        Some(serde_json::json!({ "api_server_url": "https://api.codeium.com" }))
    );

    let session = serde_json::json!({
        "sessionToken": "devin-session-token$abc",
        "api_server_url": "https://server.codeium.com",
        "devinWebappHost": "app.devin.ai",
        "devin_api_url": "https://api.devin.ai"
    })
    .to_string();
    let parsed_session = token_import::parse("devin-desktop", &session).expect("session");
    assert_eq!(parsed_session.tokens.access_token, "devin-session-token$abc");
    assert_eq!(
        parsed_session.provider_state,
        Some(serde_json::json!({
            "api_server_url": "https://server.codeium.com",
            "devin_api_url": "https://api.devin.ai",
            "devin_webapp_host": "app.devin.ai"
        }))
    );
}

#[test]
fn grok_paste_keeps_json_metadata_and_rejects_bare_opaque_tokens() {
    let err = token_import::parse("grok", "xai-opaque-bare-token").expect_err("reject opaque grok");
    assert!(matches!(err, crate::AccountError::Client(_)));

    let scoped = serde_json::json!({
        "https://auth.x.ai::custom-client": {
            "key": "grok-at",
            "refresh_token": "grok-rt",
            "email": "grok@example.com",
            "user_id": "grok-user-1",
            "first_name": "Ada",
            "last_name": "Lovelace",
            "expires_at": "2027-01-15T08:00:00Z"
        }
    })
    .to_string();
    let parsed = token_import::parse("grok", &scoped).expect("grok auth.json");
    assert_eq!(parsed.tokens.access_token, "grok-at");
    assert_eq!(parsed.tokens.refresh_token.as_deref(), Some("grok-rt"));
    assert_eq!(parsed.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(parsed.identity.email.as_deref(), Some("grok@example.com"));
    assert_eq!(parsed.identity.account_id.as_deref(), Some("grok-user-1"));
    assert_eq!(parsed.identity.display_name.as_deref(), Some("Ada Lovelace"));

    // A bare JWT with claims carries metadata and is accepted.
    let jwt = crate::test_support::jwt_with_claims(serde_json::json!({
        "email": "jwt@x.ai",
        "sub": "u-jwt",
        "exp": 1_800_000_000_i64
    }));
    let parsed_jwt = token_import::parse("grok", &jwt).expect("grok jwt");
    assert_eq!(parsed_jwt.identity.email.as_deref(), Some("jwt@x.ai"));
    assert_eq!(parsed_jwt.identity.account_id.as_deref(), Some("u-jwt"));
}

#[test]
fn kiro_paste_preserves_idc_provider_state_fields() {
    let payload = serde_json::json!({
        "accessToken": "at-kiro",
        "refreshToken": "rt-kiro",
        "email": "kiro@example.com",
        "userId": "user-kiro-1",
        "region": "eu-west-1",
        "startUrl": "https://d-123.awsapps.com/start",
        "profileArn": "arn:aws:codewhisperer:eu-west-1:1:profile/K1",
        "clientId": "cid-1",
        "clientSecret": "csec-1"
    })
    .to_string();
    let parsed = token_import::parse("kiro", &payload).expect("kiro paste");
    assert_eq!(parsed.tokens.access_token, "at-kiro");
    assert_eq!(parsed.identity.email.as_deref(), Some("kiro@example.com"));
    assert_eq!(parsed.identity.account_id.as_deref(), Some("user-kiro-1"));
    let state = crate::oauth::agents::kiro::KiroState::parse(parsed.provider_state.as_ref());
    assert_eq!(state.region.as_deref(), Some("eu-west-1"));
    assert_eq!(
        state.start_url.as_deref(),
        Some("https://d-123.awsapps.com/start")
    );
    assert_eq!(
        state.profile_arn.as_deref(),
        Some("arn:aws:codewhisperer:eu-west-1:1:profile/K1")
    );
    assert_eq!(state.client_id.as_deref(), Some("cid-1"));
    assert_eq!(state.client_secret.as_deref(), Some("csec-1"));
}

#[test]
fn workbuddy_paste_reads_the_client_file_the_token_reply_and_a_bare_token() {
    // 客户端的登录文件（凭据保护关闭时）：令牌在 `auth`，账号在旁边的 `account`。
    let client_file = serde_json::json!({
        "auth": {
            "accessToken": "at-wb",
            "refreshToken": "rt-wb",
            "tokenType": "Bearer",
            "domain": "www.workbuddy.cn",
            "expiresAt": 1_800_000_000_000_i64,
            "refreshExpiresAt": 1_800_000_000_000_i64
        },
        "account": {
            "uid": "uid-wb",
            "nickname": "小王",
            "phoneNumber": "13800000000"
        },
        "accounts": [{ "uid": "uid-wb" }]
    })
    .to_string();
    let parsed = token_import::parse("workbuddy", &client_file).expect("client file");
    assert_eq!(parsed.tokens.access_token, "at-wb");
    assert_eq!(parsed.tokens.refresh_token.as_deref(), Some("rt-wb"));
    assert_eq!(parsed.tokens.expires_at, Some(1_800_000_000), "expiresAt arrives in milliseconds");
    assert_eq!(parsed.identity.account_id.as_deref(), Some("uid-wb"));
    assert_eq!(parsed.identity.display_name.as_deref(), Some("小王"));
    assert_eq!(parsed.identity.email, None, "a WorkBuddy account has no email to show");
    assert_eq!(
        parsed.provider_state,
        Some(serde_json::json!({ "uid": "uid-wb", "domain": "www.workbuddy.cn" }))
    );

    // 换票回答（登录与刷新同形）：只有令牌与域名，没有账号块。
    let reply = serde_json::json!({
        "accessToken": "at-wb-2",
        "refreshToken": "rt-wb-2",
        "expiresIn": 2_419_200,
        "tokenType": "Bearer",
        "domain": "www.workbuddy.cn"
    })
    .to_string();
    let parsed = token_import::parse("workbuddy", &reply).expect("token reply");
    assert_eq!(parsed.tokens.access_token, "at-wb-2");
    assert_eq!(
        parsed.provider_state,
        Some(serde_json::json!({ "domain": "www.workbuddy.cn" }))
    );

    // 裸令牌就是 JWT：账号 id 取自它的 `sub`——WorkBuddy 的 access token 里这一项就是
    // uid（2026-12-06 真机核对），与浏览器登录进来的同一个账号落在同一行。不知道域名，
    // 额度请求自己退回端点的域名。
    let bare = jwt_with_claims(serde_json::json!({ "sub": "uid-from-jwt" }));
    let parsed = token_import::parse("workbuddy", &format!(" {bare} ")).expect("bare token");
    assert_eq!(parsed.tokens.access_token, bare);
    assert_eq!(parsed.identity.account_id.as_deref(), Some("uid-from-jwt"));
    assert_eq!(parsed.provider_state, None, "no domain in a bare token");

    // 不是 JWT 的裸令牌认不出账号：照常收下，账号 id 留空。
    let parsed = token_import::parse("workbuddy", " at-wb-3 ").expect("bare token");
    assert_eq!(parsed.tokens.access_token, "at-wb-3");
    assert_eq!(parsed.identity.account_id, None);
    assert_eq!(parsed.provider_state, None);
}

#[test]
fn a_pasted_workbuddy_file_is_opened_with_the_client_s_key_or_says_it_cannot() {
    // 客户端开着凭据保护时的登录文件：受保护字段是信封。本机读得到主密钥就开，读不到就
    // 如实说——沙箱里没有客户端可读。
    let mut sealed = serde_json::json!({
        "auth": {
            "accessToken": "at-wb",
            "refreshToken": "rt-wb",
            "tokenType": "Bearer",
            "domain": "www.workbuddy.cn",
            "expiresAt": 1_800_000_000_000_i64
        },
        "account": {
            "uid": "uid-wb",
            "nickname": "小王",
            "phoneNumber": "13800000000"
        }
    });
    crate::switch::workbuddy_store::protect(
        &mut sealed,
        &crate::switch::workbuddy_build::AtRestKey::from_secret("the installed client's secret"),
    )
    .expect("seal");
    assert!(crate::switch::workbuddy::is_sealed(&sealed["auth"]["accessToken"]));

    // 读得到主密钥：和明文文件一样导入，昵称也读得出来。
    let key = crate::switch::workbuddy_build::AtRestKey::from_secret("the installed client's secret");
    let mut opened = sealed.clone();
    crate::switch::workbuddy::open_pasted_with(&mut opened, Some(&key)).expect("opened");
    let parsed = token_import::parse_json("workbuddy", &opened).expect("client file");
    assert_eq!(parsed.tokens.access_token, "at-wb");
    assert_eq!(parsed.identity.display_name.as_deref(), Some("小王"));

    // 读不到主密钥：如实说，信封里的东西不进报错。
    let _sandbox = crate::test_support::Sandbox::new();
    let error = token_import::parse("workbuddy", &sealed.to_string()).expect_err("sealed");
    assert!(matches!(error, crate::AccountError::Client(_)), "{error:?}");
    let message = error.to_string();
    assert!(message.contains("$wbEncrypted"), "{message}");
    assert!(message.contains("解不开"), "{message}");
    assert!(message.contains("OAuth 授权"), "{message}");
    assert!(
        !message.contains("at-wb") && !message.contains("小王"),
        "the envelope never reaches the message: {message}"
    );
}

#[test]
fn an_opencode_paste_is_a_key_or_a_login_whichever_the_client_stored() {
    use crate::CredentialKind;
    use crate::oauth::Identity;

    // 裸字符串是一枚 API key（官方的另一种认证方式）：不过期、不刷新，也没有账号是谁。
    let bare = token_import::parse("opencode", "  oc_sk_pasted_0001  ").expect("parse");
    assert_eq!(bare.credential_kind, CredentialKind::ApiKey);
    assert_eq!(bare.tokens.access_token, "oc_sk_pasted_0001");
    assert_eq!((bare.tokens.refresh_token, bare.tokens.expires_at), (None, None));
    assert_eq!(bare.identity, Identity::default());
    assert!(bare.provider_state.is_none());

    // 官方 `credential` 表里的一行。粘贴的 JSON 里多带了会话字段也不算：key 不是一套会话。
    let row = token_import::parse(
        "opencode",
        r#"{"type":"key","key":" oc_sk_row_0001 ","refresh":"rt-ignored","expires":1800003600000}"#,
    )
    .expect("parse");
    assert_eq!(row.credential_kind, CredentialKind::ApiKey);
    assert_eq!(row.tokens.access_token, "oc_sk_row_0001", "trimmed");
    assert_eq!((row.tokens.refresh_token, row.tokens.expires_at), (None, None));
    assert!(row.provider_state.is_none());

    // 设备授权的那一行：官方记毫秒，身份与组织在 `metadata` 里。
    let login = token_import::parse(
        "opencode",
        r#"{"type":"oauth","methodID":"device","access":"at-1","refresh":"rt-1","expires":1800003600000,"metadata":{"server":"https://opencode.ai/console","accountID":"user-1","email":"dev@example.com","orgID":"org-1","orgName":"Default"}}"#,
    )
    .expect("parse");
    assert_eq!(login.credential_kind, CredentialKind::OAuth);
    assert_eq!(login.tokens.access_token, "at-1");
    assert_eq!(login.tokens.refresh_token.as_deref(), Some("rt-1"));
    assert_eq!(login.tokens.expires_at, Some(1_800_003_600), "milliseconds become seconds");
    assert_eq!(login.identity.account_id.as_deref(), Some("user-1"));
    assert_eq!(login.identity.email.as_deref(), Some("dev@example.com"));
    let state = login.provider_state.expect("the organisation travels with the login");
    assert_eq!(state["org_id"], "org-1");
    assert_eq!(state["org_name"], "Default");
}

#[test]
fn an_opencode_paste_reads_the_older_clients_files_too() {
    use crate::CredentialKind;

    // 旧版 `auth.json`：凭据挂在 integration 名下，key 的种类写作 `api` 或 `wellknown`。
    for payload in [
        r#"{"opencode":{"type":"api","key":"oc_sk_old_api_0001"}}"#,
        r#"{"opencode-go":{"type":"key","key":"oc_sk_old_go_0001"}}"#,
        r#"{"opencode":{"type":"wellknown","token":"oc_sk_old_wk_0001"}}"#,
        r#"{"opencode-go":{"type":"wellknown","token":"oc_sk_old_wk2_0001"}}"#,
    ] {
        let imported = token_import::parse("opencode", payload).unwrap_or_else(|error| {
            panic!("{payload}: {error}")
        });
        assert_eq!(imported.credential_kind, CredentialKind::ApiKey, "{payload}");
        assert!(imported.tokens.access_token.starts_with("oc_sk_old_"), "{payload}");
        assert_eq!(imported.tokens.refresh_token, None, "{payload}");
    }
    // 旧版的登录没有 `type`：那一条按 OAuth 读。
    let legacy_login = token_import::parse(
        "opencode",
        r#"{"opencode":{"access":"at-old","refresh":"rt-old","expires":1800003600000,"email":"dev@example.com"}}"#,
    )
    .expect("parse");
    assert_eq!(legacy_login.credential_kind, CredentialKind::OAuth);
    assert_eq!(legacy_login.tokens.access_token, "at-old");
    assert_eq!(legacy_login.tokens.expires_at, Some(1_800_003_600));
    assert_eq!(legacy_login.identity.email.as_deref(), Some("dev@example.com"));

    // 没贴全的一套令牌按 OAuth 读。别的种类、空对象、只有 refresh 都不算凭据（裸字符串则
    // 与其他 agent 一样一律当 key，key 的长相不去猜）。
    let partial = token_import::parse("opencode", r#"{"access_token":"at-loose","refresh_token":"rt-loose"}"#)
        .expect("parse");
    assert_eq!(partial.credential_kind, CredentialKind::OAuth);
    assert_eq!(partial.tokens.refresh_token.as_deref(), Some("rt-loose"));
    for payload in [
        r#"{"type":"external","methodID":"env"}"#,
        "{}",
        r#"{"type":"key"}"#,
        r#"{"type":"oauth","refresh":"rt-only"}"#,
        r#"{"refresh":"rt-only"}"#,
    ] {
        let error = token_import::parse("opencode", payload).expect_err(payload);
        assert!(
            matches!(error, crate::AccountError::Client(_)),
            "{payload}: {error:?}"
        );
    }
}
