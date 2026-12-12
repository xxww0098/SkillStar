//! 请求头与回答信封的离线测试：信封怎么读、三态怎么分、参数校验失败点名什么。

use serde_json::{Value, json};

use super::*;

#[test]
fn the_token_travels_in_its_own_header() {
    let headers = account_headers("  token  ");
    assert_eq!(headers[0], ("x-dsh-auth-token", "token".to_string()));
    assert_eq!(headers[1], ("Accept", "application/json".to_string()));
    assert!(
        !headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("user-agent")),
        "the gateway lets a request with no User-Agent through, and blocks script ones"
    );
}

#[test]
fn the_login_calls_name_a_platform_the_exchange_step_insists_on() {
    // 平台只认官方客户端的三个取值；Linux 不在那张表上，报官方客户端没有桌面平台时报的那个。
    assert_eq!(platform_header("macos"), "desktop-mac");
    assert_eq!(platform_header("windows"), "desktop-win");
    assert_eq!(platform_header("linux"), "web");

    let headers = login_headers();
    assert_eq!(
        headers.len(),
        2,
        "the platform insists on the platform alone: {headers:?}"
    );
    assert!(
        headers.contains(&(
            "x-client-platform",
            platform_header(std::env::consts::OS).to_string()
        )),
        "{headers:?}"
    );
    // 官方客户端另报的版本号、语言与时区不带：那是它的身份，平台也不要求。
    assert!(!headers.iter().any(|(name, _)| {
        name.starts_with("x-client-") && *name != "x-client-platform"
            || name.eq_ignore_ascii_case("user-agent")
    }));
}

// ---------------------------------------------------------------------------
// 信封
// ---------------------------------------------------------------------------

fn refused_at(label: &str, status: u16, body: &str, authenticated: bool) -> OAuthError {
    data_of(label, &decode(status, body), authenticated).expect_err("refused")
}

#[test]
fn a_successful_answer_is_its_biz_data() {
    // 真实回答的信封（tests/fixtures/deepseek/user_summary_live.json 的外壳）。
    let data = data_of(
        "label",
        &decode(
            200,
            r#"{"code":0,"msg":"","data":{"biz_code":0,"biz_msg":"","biz_data":{"x":1},"biz_toast":null},"toast":null}"#,
        ),
        true,
    )
    .expect("data");
    assert_eq!(data, json!({ "x": 1 }));
    // 没给 biz_data 的成功回答是 Null，由读它的人判定形状。
    assert_eq!(
        data_of("label", &decode(200, r#"{"code":0,"data":{"biz_code":0}}"#), true)
            .expect("data"),
        Value::Null
    );
    // 别的 2xx 也算成功。
    assert!(
        data_of(
            "label",
            &decode(201, r#"{"code":0,"data":{"biz_code":0,"biz_data":{}}}"#),
            false
        )
        .is_ok()
    );
}

#[test]
fn an_expired_login_is_401_or_code_40003_on_a_request_that_carried_the_token() {
    for (status, body) in [
        (401, ""),
        (401, r#"{"code":401,"msg":"unauthorized"}"#),
        (
            200,
            r#"{"code":40003,"msg":"login expired","data":null}"#,
        ),
    ] {
        let error = refused_at("DeepSeek users/current", status, body, true);
        assert!(
            matches!(error, OAuthError::AuthRequired(ref message) if message.starts_with("DeepSeek users/current")),
            "{status} {body}: got {error:?}"
        );
        // 没带令牌的请求（登录的几步）遇上同样的回答只是被拒，不牵连任何已存的账号。
        let anonymous = refused_at("DeepSeek auth_init", status, body, false);
        assert!(
            matches!(anonymous, OAuthError::Rejected(_)),
            "{status} {body}: got {anonymous:?}"
        );
    }
}

#[test]
fn a_busy_platform_is_transient_and_anything_else_is_a_refusal() {
    // 网关拦下脚本 UA 时回的页面。
    let blocked = "<html><head><title>Error - Request Blocked</title></head></html>";
    let error = refused_at("label", 429, blocked, true);
    assert!(
        matches!(error, OAuthError::Transient(_)),
        "{error:?}"
    );
    for status in [500, 502, 503, 599] {
        assert!(
            matches!(
                refused_at("label", status, "", true),
                OAuthError::Transient(_)
            ),
            "{status}"
        );
    }

    let forbidden = refused_at("label", 403, blocked, true);
    assert!(
        matches!(forbidden, OAuthError::Rejected(ref message) if message.contains("HTTP 403")),
        "{forbidden:?}"
    );
    assert!(matches!(
        refused_at("label", 404, "", true),
        OAuthError::Rejected(_)
    ));
    // 不带令牌的请求回 401 是这一次被拒。
    assert!(matches!(
        refused_at("label", 401, "", false),
        OAuthError::Rejected(_)
    ));
}

#[test]
fn a_business_code_that_is_not_zero_is_a_refusal_even_inside_a_2xx() {
    let top = refused_at("label", 200, r#"{"code":500,"msg":"busy"}"#, true);
    assert!(
        matches!(top, OAuthError::Rejected(ref message) if message == "label: code 500: busy"),
        "{top:?}"
    );
    let biz = refused_at(
        "label",
        200,
        r#"{"code":0,"data":{"biz_code":40001,"biz_msg":" bad request "}}"#,
        true,
    );
    assert!(
        matches!(biz, OAuthError::Rejected(ref message) if message == "label: biz_code 40001: bad request"),
        "{biz:?}"
    );
    // 一个没给说明的码也报得出。
    let terse = refused_at("label", 200, r#"{"code":7,"data":null}"#, true);
    assert!(
        matches!(terse, OAuthError::Rejected(ref message) if message == "label: code 7"),
        "{terse:?}"
    );
    let quiet = refused_at("label", 200, r#"{"code":0,"data":{"biz_code":9}}"#, true);
    assert!(
        matches!(quiet, OAuthError::Rejected(ref message) if message == "label: biz_code 9"),
        "{quiet:?}"
    );
}

#[test]
fn a_reply_that_is_not_the_envelope_is_a_refusal_not_a_zero_balance() {
    for (status, body, fragment) in [
        (
            200,
            "<html>blocked</html>",
            "not a {code, msg, data} envelope",
        ),
        (200, "", "not a {code, msg, data} envelope"),
        (200, "[]", "not a {code, msg, data} envelope"),
        (
            200,
            r#"{"code":0}"#,
            "not a {biz_code, biz_data} envelope",
        ),
        (
            200,
            r#"{"code":0,"data":null}"#,
            "not a {biz_code, biz_data} envelope",
        ),
        (
            200,
            r#"{"code":0,"data":{"biz_code":"0"}}"#,
            "not a {biz_code, biz_data} envelope",
        ),
        (
            200,
            r#"{"code":"0","data":{"biz_code":0}}"#,
            "not a {code, msg, data} envelope",
        ),
    ] {
        let error = refused_at("label", status, body, true);
        assert!(
            matches!(error, OAuthError::Rejected(ref message) if message.contains(fragment)),
            "{status} {body}: got {error:?}"
        );
    }
}

#[test]
fn a_body_that_is_not_json_still_reports_its_status() {
    let blocked = decode(429, "<html>");
    assert_eq!(blocked.status, 429);
    assert_eq!(blocked.code, None);
    assert_eq!(blocked.msg, None);
    assert_eq!(blocked.data, Value::Null);
    assert!(blocked.invalid.is_empty());
    let parsed = decode(
        200,
        r#"{"code":40003,"msg":" x ","data":{"biz_code":1,"biz_msg":" why "}}"#,
    );
    assert_eq!(parsed.code, Some(40003));
    assert_eq!(parsed.msg.as_deref(), Some(" x "));
    assert_eq!(parsed.data.get("biz_code"), Some(&json!(1)));
    assert!(parsed.invalid.is_empty());
}

// ---------------------------------------------------------------------------
// 参数校验失败（HTTP 422）
// ---------------------------------------------------------------------------

/// 换票那一步在报错里的名字，与登录腿里的那一个相同。
const EXCHANGE_LABEL: &str = "DeepSeek auth_exchange";
/// 真实的参数校验失败（2026-12-12 实测：换票没带 `x-client-platform`，界面上登录停在
/// 「HTTP 422」的那一次）。
const EXCHANGE_WITHOUT_PLATFORM: &str =
    include_str!("../../../tests/fixtures/deepseek/exchange_without_platform.json");
/// 真实的换票被拒（同一个请求带上 `desktop-mac`，授权码是编的）。
const EXCHANGE_INVALID_CODE: &str =
    include_str!("../../../tests/fixtures/deepseek/exchange_invalid_code.json");

#[test]
fn a_refused_exchange_names_the_field_the_platform_missed() {
    // 422 不是信封：平台在正文里点名缺的那一项，报错跟着点出来。
    let error = refused_at(EXCHANGE_LABEL, 422, EXCHANGE_WITHOUT_PLATFORM, false);
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message == "DeepSeek auth_exchange: HTTP 422: header.x-client-platform"),
        "{error:?}"
    );
}

#[test]
fn a_dead_code_is_refused_by_the_business_code() {
    // 带上平台头之后同一个请求进了业务层：授权码无效是 2xx 里的一层业务码，不再卡在 422。
    let error = refused_at(EXCHANGE_LABEL, 200, EXCHANGE_INVALID_CODE, false);
    assert!(
        matches!(error, OAuthError::Rejected(ref message) if message == "DeepSeek auth_exchange: biz_code 1: INVALID_CODE"),
        "{error:?}"
    );
}

#[test]
fn only_a_plain_field_location_is_named() {
    assert_eq!(
        decode(422, EXCHANGE_WITHOUT_PLATFORM).invalid,
        ["header.x-client-platform"]
    );
    // 别的形状、带空白或非 ASCII 的值不抄进报错：报错停在它本来会说的那几句上。
    for (body, expected) in [
        (r#"{"detail":[{"loc":["body",0,"code"]}]}"#, "label: HTTP 422"),
        (r#"{"detail":[{"loc":"has a space"}]}"#, "label: HTTP 422"),
        (r#"{"detail":[{"loc":"含中文"}]}"#, "label: HTTP 422"),
        (r#"{"detail":"header.x-client-platform"}"#, "label: HTTP 422"),
        (r#"{"detail":[{"msg":"field required"}]}"#, "label: HTTP 422"),
        // 是信封的回答照旧带上它的业务码，只是没有字段可点。
        (
            r#"{"code":0,"data":{"biz_code":0,"biz_data":{}}}"#,
            "label: HTTP 422 code 0",
        ),
        ("<html>blocked</html>", "label: HTTP 422"),
    ] {
        let error = refused_at("label", 422, body, false);
        assert!(
            matches!(error, OAuthError::Rejected(ref message) if message == expected),
            "{body}: {error:?}"
        );
    }
    // 字段路径不长；点名的条数再多，报错里也只留前八条。
    let located = |location: String| {
        format!(r#"{{"detail":[{{"loc":"{location}"}}]}}"#)
    };
    assert_eq!(
        decode(422, &located("a".repeat(64))).invalid,
        ["a".repeat(64)]
    );
    assert!(decode(422, &located("a".repeat(65))).invalid.is_empty());
    let nine = (0..9)
        .map(|index| format!(r#"{{"loc":"field{index}"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        decode(422, &format!(r#"{{"detail":[{nine}]}}"#)).invalid.len(),
        8
    );
}
