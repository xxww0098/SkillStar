//! Antigravity 额度解析与路由：夹具驱动纯解析，路由与分类各自成测。

use serde_json::json;

use super::*;
use crate::oauth::TokenSet;
use crate::usage::credentials::Credentials;
use crate::usage::error::UsageError;
use crate::usage::snapshot::UsageUnit;

/// 真机响应的原样形状（2026-12-13，Google AI Ultra；只换了升级链接里的邮箱）。
/// 付费档的 `availableCredits` 只有一类积分与「单次至少扣多少」，**没有 `creditAmount`**：
/// 当天三个付费档（Ultra、Ultra Lite、Pro 试用）都是这个形状，所以卡上没有积分那一行。
const LOAD_ASSIST: &str =
    include_str!("../../../tests/fixtures/antigravity/load_code_assist.json");
/// 合成的，**不是真实返回**：账号自己的资源项目、当前档带 `usesGcpTos: false`，与几类
/// 带余额的积分。真实回答里项目是占位项目 `aicode-consumers`、积分没有余额，这几条
/// 分支只有它钉。积分那一块照官方客户端内嵌的服务定义（`Credits.credit_type` /
/// `credit_amount` / `minimum_credit_amount_for_usage`）写；定义里 `CreditType` 只有
/// `GOOGLE_ONE_AI` 一种，多条多类是照「重复字段」的可能形状留的，没有真实样本。
const LOAD_ASSIST_SYNTHETIC: &str =
    include_str!("../../../tests/fixtures/antigravity/load_code_assist_synthetic.json");
pub(super) const LOAD_ASSIST_NO_PROJECT: &str =
    include_str!("../../../tests/fixtures/antigravity/load_code_assist_no_project.json");
pub(super) const QUOTA_SUMMARY: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary.json");
/// 真机响应的原样形状（2026-12-06，Ultra 5X）：Gemini 组在前，第三方模型组在后。
pub(super) const QUOTA_SUMMARY_TWO_GROUPS: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary_two_groups.json");
/// 真机响应的原样形状（2026-12-13，Google AI Ultra，周额度用尽）：5 小时那一桶带
/// `disabled: true`，份额照给 1。
pub(super) const QUOTA_SUMMARY_WEEKLY_EXHAUSTED: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary_weekly_exhausted.json");
pub(super) const AVAILABLE_MODELS: &str =
    include_str!("../../../tests/fixtures/antigravity/available_models.json");
/// 真机响应的原样形状（2026-12-08）。纯免费账号：`paidTier` 就是 `free-tier`
/// （Antigravity Starter Quota），项目是消费者占位项目 `aicode-consumers`。
pub(super) const LOAD_ASSIST_STARTER: &str =
    include_str!("../../../tests/fixtures/antigravity/load_code_assist_starter_quota.json");
/// 真机响应的原样形状（2026-12-08）。待验证的账号：一档都没有，原因在
/// `ineligibleTiers` 里（链接里的令牌换成了 `REDACTED`）。
pub(super) const LOAD_ASSIST_VALIDATION: &str =
    include_str!("../../../tests/fixtures/antigravity/load_code_assist_validation_required.json");
pub(super) const QUOTA_SUMMARY_STARTER: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary_starter_quota.json");
/// 同一个纯免费账号：请求体不带占位项目时上游的回答，也就是卡上那句误导的来源。
pub(super) const REFUSED_WITHOUT_PROJECT: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary_refused_without_project.json");
/// 待验证的账号就算带着占位项目去问，拿回来的也只是同一个原因。
const REFUSED_FOR_VALIDATION: &str =
    include_str!("../../../tests/fixtures/antigravity/quota_summary_refused_validation_required.json");

fn json_of(body: &str) -> serde_json::Value {
    serde_json::from_str(body).expect("fixture must be JSON")
}

fn windows_of(body: &str) -> Vec<crate::usage::UsageWindow> {
    parse_ag::usage_windows(&parse_ag::summary_windows(&json_of(body)))
}

#[test]
fn a_captured_load_code_assist_reports_the_paid_tier_and_no_credit_balance() {
    // 真机 2026-12-13（Google AI Ultra）。
    let load = interpret_load(200, LOAD_ASSIST).expect("fixture must parse");
    assert_eq!(load.plan.as_deref(), Some("g1-ultra-tier"), "paidTier.id wins");
    assert_eq!(load.gcp_tos, None, "neither the current nor the default tier carries `usesGcpTos`");
    assert_eq!(load.blocked, None, "the account holds a tier");
    assert_eq!(
        load.onboard_tier.as_deref(),
        Some("free-tier"),
        "the default allowed tier is the one to onboard with"
    );
    // 占位项目不是账号自己的资源项目，但额度端点要按它问。
    assert_eq!(load.project, None);
    assert_eq!(load.serving_project.as_deref(), Some("aicode-consumers"));
    assert!(
        load.credits.is_none(),
        "the entry names the credit type and what one use costs at least, but carries no balance: {:?}",
        load.credits
    );
}

#[test]
fn a_synthetic_answer_with_a_resource_project_and_credited_entries_parses() {
    // 合成夹具：真实回答里没有资源项目，也没有带余额的积分（见常量的说明）。
    let load = interpret_load(200, LOAD_ASSIST_SYNTHETIC).expect("fixture must parse");
    assert_eq!(load.plan.as_deref(), Some("PRO"), "paidTier.id wins and keeps its case");
    assert_eq!(load.gcp_tos, Some(false));
    assert_eq!(load.project.as_deref(), Some("projects/antigravity-demo"));
    assert_eq!(load.onboard_tier.as_deref(), Some("free-tier"));

    let credits = load.credits.expect("two credited entries");
    assert_eq!(credits.remaining, Some(30.0), "25 + 5, the amount-less entry is not a zero");
    assert_eq!(credits.label, "积分", "several credit types collapse to one label");
    assert_eq!(credits.unit, UsageUnit::Count);
    assert!(!credits.unlimited);
}

#[test]
fn a_single_credit_type_names_the_credits_row() {
    let value = json!({
        "paidTier": {
            "id": "ULTRA",
            "availableCredits": [{ "creditType": "GOOGLE_ONE_AI", "creditAmount": "12.5" }]
        }
    });
    let credits = parse_ag::credits(&value).expect("one credited entry");
    assert_eq!(credits.label, "GOOGLE_ONE_AI");
    assert_eq!(credits.remaining, Some(12.5));

    let none = json!({ "paidTier": { "id": "ULTRA", "availableCredits": [] } });
    assert!(parse_ag::credits(&none).is_none(), "no credited entry means no row");
}

#[test]
fn the_quota_is_asked_about_the_project_load_code_assist_named() {
    // 真机 2026-12-08：纯免费账号。占位项目仍然不是账号自己的资源项目……
    let starter = interpret_load(200, LOAD_ASSIST_STARTER).expect("fixture must parse");
    assert_eq!(starter.project, None, "nothing to cache, to route by, or to stop onboarding for");
    assert_eq!(starter.blocked, None, "the account holds a tier");
    assert_eq!(starter.plan.as_deref(), Some("free-tier"));
    // ……但额度端点要按它问：不带它，上游回的是「没有 license」（#3501）。
    assert_eq!(starter.serving_project.as_deref(), Some("aicode-consumers"));
    let refused = crate::usage::fetch::classify_status(SUMMARY_LABEL, 403, REFUSED_WITHOUT_PROJECT);
    assert!(matches!(refused, UsageError::Unreadable(_)), "{refused:?}");
    let shown = refused.to_string();
    assert!(
        shown.starts_with("usage unavailable: antigravity retrieveUserQuotaSummary: HTTP 403")
            && shown.contains("You do not have a valid license of this product")
            && shown.contains("(#3501)"),
        "{shown}"
    );

    // 一个账号自己的项目：两种读法给同一个答案。
    let own = interpret_load(200, LOAD_ASSIST_SYNTHETIC).expect("fixture must parse");
    assert_eq!(own.serving_project, own.project);
    assert_eq!(own.serving_project.as_deref(), Some("projects/antigravity-demo"));

    // 纯免费账号的汇总只有一周一个窗口：上游没给 5h 的，不替它补。
    let windows = windows_of(QUOTA_SUMMARY_STARTER);
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].label, "Gemini Models · Weekly");
    assert_eq!(windows[0].remaining_percent, 100.0);
    assert_eq!(windows[0].resets_at, Some(1_797_268_454), "2026-12-14T17:14:14Z");
}

#[test]
fn an_account_that_holds_no_tier_is_reported_with_the_providers_reason_and_link() {
    // 真机 2026-12-08：待验证的账号。
    let load = interpret_load(200, LOAD_ASSIST_VALIDATION).expect("fixture must parse");
    let blocked = load.blocked.expect("the account is ineligible");
    assert_eq!(blocked.reason_code, "VALIDATION_REQUIRED");
    assert_eq!(
        blocked.message,
        "Your current account is not eligible for Antigravity. Verify your account to continue.\n\nAlternatively, try signing in with another personal Google account."
    );
    let action = blocked.action.as_ref().expect("the provider linked to the step");
    assert_eq!(action.label, "Verify your account");
    assert!(
        action.url.starts_with("https://accounts.google.com/v3/signin/continue?plt=REDACTED&continue="),
        "{}",
        action.url
    );
    assert_eq!(
        blocked.refusal().to_string(),
        "usage unavailable: antigravity: VALIDATION_REQUIRED: Your current account is not eligible for Antigravity. Verify your account to continue.\n\nAlternatively, try signing in with another personal Google account."
    );
    // 就算带着占位项目去问额度，拿回来的也只是同一个原因：所以不去问。
    let again: serde_json::Value = serde_json::from_str(REFUSED_FOR_VALIDATION).expect("fixture");
    let info = &again["error"]["details"][0];
    assert_eq!(info["reason"], json!("VALIDATION_REQUIRED"));
    assert_eq!(info["metadata"]["validation_url_link_text"], json!("Verify your account"));
    assert!(info["metadata"]["validation_url"].as_str().unwrap().starts_with("https://accounts.google.com/v3/signin/continue?plt=REDACTED&continue="));

    // 手里有档的账号不算：这时的 ineligibleTiers 只是在说别的档为什么用不了。
    for holding in [
        json!({ "currentTier": { "id": "g1-pro-tier" }, "ineligibleTiers": [{ "reasonCode": "X", "reasonMessage": "y" }] }),
        json!({ "paidTier": { "id": "g1-ultra-lite-tier" }, "ineligibleTiers": [{ "reasonCode": "X", "reasonMessage": "y" }] }),
        json!({ "ineligibleTiers": [] }),
        json!({ "ineligibleTiers": "not a list" }),
        json!({ "ineligibleTiers": [{ "tierId": "free-tier" }] }),
        json!({ "allowedTiers": [{ "id": "standard-tier", "isDefault": true }] }),
    ] {
        assert_eq!(parse_ag::blocked_reason(&holding), None, "{holding}");
    }
    // 写成 null 的档位等于没有；原因缺句话时退回短的那句，再没有就用原因码。
    let nulled = json!({ "currentTier": null, "ineligibleTiers": [{ "reasonCode": "R", "validationErrorMessage": "short" }] });
    assert_eq!(parse_ag::blocked_reason(&nulled).expect("blocked").message, "short");
    let bare = json!({ "ineligibleTiers": [{ "reasonCode": "R" }] });
    let bare = parse_ag::blocked_reason(&bare).expect("blocked");
    assert_eq!((bare.message.as_str(), bare.action.as_ref()), ("R", None));
}

#[test]
fn a_gcp_tos_account_without_a_project_onboards_first() {
    let load = interpret_load(200, LOAD_ASSIST_NO_PROJECT).expect("fixture must parse");
    assert_eq!(load.project, None);
    assert_eq!(load.gcp_tos, Some(true), "currentTier.usesGcpTos is the ToS marker");
    assert_eq!(load.onboard_tier.as_deref(), Some("standard-tier"));
    assert_eq!(
        load.plan.as_deref(),
        Some("standard-tier"),
        "currentTier.id stands in for the plan"
    );
}

#[test]
fn project_ids_are_strings_or_named_objects() {
    for value in [
        json!("projects/alpha"),
        json!({ "id": "projects/alpha" }),
        json!({ "projectId": "projects/alpha" }),
        json!({ "project_id": "projects/alpha" }),
        json!({ "name": "projects/alpha" }),
    ] {
        let response = json!({ "cloudaicompanionProject": value });
        assert_eq!(
            parse_ag::response_project(&response).as_deref(),
            Some("projects/alpha"),
            "{value}"
        );
        assert_eq!(parse_ag::serving_project(&response).as_deref(), Some("projects/alpha"));
    }
    for blank in [json!("  "), json!(7), json!({})] {
        let response = json!({ "cloudaicompanionProject": blank });
        assert_eq!(parse_ag::response_project(&response), None, "{blank}");
        assert_eq!(parse_ag::serving_project(&response), None, "{blank}");
    }

    // The three response slots, in priority order.
    let response = json!({
        "project": { "id": "projects/from-project" },
        "cloudaicompanionProjectId": "projects/from-id"
    });
    assert_eq!(
        parse_ag::response_project(&response).as_deref(),
        Some("projects/from-project")
    );
    let object_form = json!({ "cloudaicompanionProject": { "projectId": "projects/object" } });
    assert_eq!(
        parse_ag::response_project(&object_form).as_deref(),
        Some("projects/object")
    );
}

#[test]
fn the_plan_falls_back_through_the_tier_chain() {
    assert_eq!(
        parse_ag::plan_name(&json!({
            "paidTier": { "id": "ULTRA" },
            "currentTier": { "id": "free-tier" },
            "allowedTiers": [{ "id": "legacy-tier", "isDefault": true }]
        })),
        Some("ULTRA".to_string())
    );
    assert_eq!(
        parse_ag::plan_name(&json!({
            "currentTier": { "id": "g1-pro-tier" },
            "allowedTiers": [{ "id": "legacy-tier", "isDefault": true }]
        })),
        Some("g1-pro-tier".to_string())
    );
    assert_eq!(
        parse_ag::plan_name(&json!({
            "allowedTiers": [{ "id": "legacy-tier" }, { "id": "default-tier", "isDefault": true }]
        })),
        Some("default-tier".to_string())
    );
    assert_eq!(
        parse_ag::plan_name(&json!({ "allowedTiers": [{ "id": "first-tier" }] })),
        Some("first-tier".to_string())
    );
    assert_eq!(parse_ag::plan_name(&json!({})), None, "a missing tier is not FREE");
}

#[test]
fn a_missing_tier_keeps_the_last_confirmed_plan() {
    assert_eq!(
        parse_ag::confirmed_plan(None, Some("G1-ULTRA-TIER")).as_deref(),
        Some("G1-ULTRA-TIER")
    );
    assert_eq!(
        parse_ag::confirmed_plan(Some("free-tier".to_string()), Some("G1-ULTRA-TIER")).as_deref(),
        Some("free-tier"),
        "a tier the provider did return replaces the previous one"
    );
    assert_eq!(
        parse_ag::confirmed_plan(None, Some("FREE")),
        None,
        "the invented FREE placeholder is not a confirmed plan"
    );
    assert_eq!(parse_ag::confirmed_plan(None, None), None);
    assert_eq!(parse_ag::confirmed_plan(Some("  ".to_string()), Some("PRO")).as_deref(), Some("PRO"));
}

#[test]
fn summary_buckets_become_percent_windows_with_grouped_labels() {
    let windows = windows_of(QUOTA_SUMMARY);
    assert_eq!(windows.len(), 3, "the fraction-less hint bucket is not a window");

    let five_hour = &windows[0];
    assert_eq!(five_hour.key, "gemini-5h");
    assert_eq!(five_hour.label, "Gemini Models · 5h", "the suffix is not a name");
    assert_eq!(five_hour.remaining_percent, 75.0);
    assert_eq!(five_hour.used, Some(25.0), "remainingFraction is what is left");
    assert_eq!(five_hour.total, Some(100.0));
    assert_eq!(five_hour.unit, UsageUnit::Percent);
    assert_eq!(five_hour.resets_at, Some(1_767_243_600), "2026-01-01T05:00:00Z");

    assert_eq!(windows[1].label, "Gemini Models · Weekly");
    assert_eq!(windows[1].remaining_percent, 40.0);

    assert_eq!(windows[2].label, "Claude and GPT models · 5h");
    assert_eq!(windows[2].remaining_percent, 25.0, "\"25%\" is a fraction too");
    assert_eq!(windows[2].resets_at, None);
}

#[test]
fn summary_buckets_strip_limit_suffix_and_compact_period_names() {
    let payload = json!({
        "groups": [
            {
                "displayName": "Gemini Models",
                "buckets": [
                    { "bucketId": "gemini-weekly", "displayName": "Weekly Limit", "remainingFraction": 0.63 },
                    { "bucketId": "gemini-5h", "displayName": "Five Hour Limit", "remainingFraction": 0.84 }
                ]
            },
            {
                "displayName": "Claude and GPT models",
                "buckets": [
                    { "bucketId": "claude-weekly", "displayName": "Weekly Limit", "remainingFraction": 0.99 },
                    { "bucketId": "claude-5h", "displayName": "Five Hour Limit", "remainingFraction": 1.0 }
                ]
            }
        ]
    });
    let windows = parse_ag::usage_windows(&parse_ag::summary_windows(&payload));
    let labels: Vec<&str> = windows.iter().map(|window| window.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "Gemini Models · Weekly",
            "Gemini Models · 5h",
            "Claude and GPT models · Weekly",
            "Claude and GPT models · 5h",
        ]
    );
}

#[test]
fn a_captured_summary_keeps_the_gemini_group_ahead_of_the_third_party_one() {
    let windows = windows_of(QUOTA_SUMMARY_TWO_GROUPS);
    let labels: Vec<&str> = windows
        .iter()
        .map(|window| window.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "Gemini Models · Weekly",
            "Gemini Models · 5h",
            "Claude and GPT models · Weekly",
            "Claude and GPT models · 5h",
        ],
        "the stacked status words of `Weekly Limit Remaining` are all stripped"
    );

    let by_key = |key: &str| {
        windows
            .iter()
            .find(|window| window.key == key)
            .expect("window")
    };
    let gemini_weekly = by_key("gemini-weekly");
    assert_eq!(gemini_weekly.remaining_percent, 89.0, "0.8913524 rounds to 89");
    assert_eq!(gemini_weekly.used, Some(11.0));
    assert_eq!(gemini_weekly.resets_at, Some(1_767_571_200), "2026-01-05T00:00:00Z");

    let gemini_5h = by_key("gemini-5h");
    assert_eq!(gemini_5h.remaining_percent, 88.0, "0.8836952 rounds to 88");
    assert_eq!(gemini_5h.resets_at, Some(1_767_243_600), "2026-01-01T05:00:00Z");

    // 没动过的桶没有 resetTime：不编一个重置时间。
    for untouched in ["3p-weekly", "3p-5h"] {
        let window = by_key(untouched);
        assert_eq!(window.remaining_percent, 100.0);
        assert_eq!(window.resets_at, None, "{untouched}");
    }
}

#[test]
fn a_captured_weekly_exhausted_summary_marks_the_five_hour_bucket_as_out_of_force() {
    // 真机 2026-12-13（Google AI Ultra，周额度用尽）：上游照给 5 小时那一桶满额，另加
    // `disabled: true`——它说的是「周额度用尽，5 小时限额此刻不适用」，不是说还能用。
    let windows = windows_of(QUOTA_SUMMARY_WEEKLY_EXHAUSTED);
    let labels: Vec<&str> = windows
        .iter()
        .map(|window| window.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "Gemini Models · Weekly",
            "Gemini Models · 5h",
            "Claude and GPT models · Weekly",
            "Claude and GPT models · 5h",
        ]
    );

    let five_hour = &windows[1];
    assert!(
        five_hour.disabled,
        "the bucket the provider disabled is a window that is out of force"
    );
    assert_eq!(
        five_hour.remaining_percent, 100.0,
        "the share is copied as given; the flag is what makes the row disabled"
    );
    assert_eq!(five_hour.resets_at, Some(1_797_147_459), "2026-12-13T07:37:39Z");
    assert_eq!(five_hour.key, "gemini-5h");

    let weekly = &windows[0];
    assert!(!weekly.disabled);
    assert_eq!(weekly.remaining_percent, 0.0, "the weekly bucket is the one that ran out");
    assert_eq!(weekly.resets_at, Some(1_797_398_779), "2026-12-16T05:26:19Z");
    for in_force in [&windows[2], &windows[3]] {
        assert!(!in_force.disabled, "{}", in_force.label);
    }

    // 别的写法没见过，不当停用：那一位只在真机上见过布尔 `true`。
    for other in [json!("true"), json!(1), json!(null)] {
        let payload = json!({
            "groups": [{
                "displayName": "Gemini Models",
                "buckets": [{ "bucketId": "gemini-5h", "remainingFraction": 0.5, "disabled": other }]
            }]
        });
        let parsed = parse_ag::usage_windows(&parse_ag::summary_windows(&payload));
        assert_eq!(parsed.len(), 1, "{other}");
        assert!(!parsed[0].disabled, "{other}");
    }
}

#[test]
fn a_name_that_is_only_a_status_word_is_kept() {
    let payload = json!({
        "groups": [{
            "displayName": "Gemini Models",
            "buckets": [
                { "bucketId": "odd", "displayName": "Limit", "remainingFraction": 0.5 },
                { "bucketId": "blank", "displayName": "   ", "remainingFraction": 0.5 }
            ]
        }]
    });
    let labels: Vec<String> = parse_ag::usage_windows(&parse_ag::summary_windows(&payload))
        .into_iter()
        .map(|window| window.label)
        .collect();
    assert_eq!(labels, vec!["Gemini Models · Limit", "Gemini Models"]);
}

#[test]
fn model_rows_need_a_displayable_name_and_a_fraction() {
    let windows = parse_ag::usage_windows(&parse_ag::model_windows(&json_of(AVAILABLE_MODELS)));
    // serde_json keeps object keys sorted, so the rows arrive in model-id order.
    let keys: Vec<&str> = windows.iter().map(|window| window.key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "claude-sonnet-4-6",
            "gemini-3-pro-high",
            "gpt-oss-120b-medium",
            "imagen-4"
        ],
        "chat_editor is not a model and a reset time alone is not a quota"
    );
    let by_key = |key: &str| {
        windows
            .iter()
            .find(|window| window.key == key)
            .expect("window")
    };

    let gemini = by_key("gemini-3-pro-high");
    assert_eq!(gemini.label, "Gemini 3 Pro (high)");
    assert_eq!(gemini.remaining_percent, 50.0);
    assert_eq!(gemini.used, Some(50.0));
    assert_eq!(gemini.resets_at, Some(1_767_243_600));

    assert_eq!(
        by_key("claude-sonnet-4-6").remaining_percent,
        13.0,
        "0.125 rounds to 13% remaining"
    );
    assert_eq!(
        by_key("gpt-oss-120b-medium").label, "gpt-oss-120b-medium",
        "no display name means the model id is the label"
    );
    assert_eq!(by_key("gpt-oss-120b-medium").remaining_percent, 100.0);
    assert_eq!(by_key("imagen-4").label, "Imagen 4");
}

#[test]
fn routing_prefers_the_override_then_prod_only_for_a_project_account() {
    assert_eq!(
        select_base_url(Some(" https://proxy.example/ "), true, Some("projects/alpha")),
        "https://proxy.example"
    );
    assert_eq!(
        select_base_url(Some("   "), true, Some("projects/alpha")),
        PROD_BASE_URL
    );
    assert_eq!(select_base_url(None, true, Some("projects/alpha")), PROD_BASE_URL);
    assert_eq!(
        select_base_url(None, true, None),
        DAILY_BASE_URL,
        "a GCP ToS account without a project still reads from daily"
    );
    assert_eq!(select_base_url(None, false, Some("projects/alpha")), DAILY_BASE_URL);
}

#[test]
fn load_failures_use_the_shared_classification() {
    assert!(matches!(
        interpret_load(401, ""),
        Err(UsageError::AuthRequired(_))
    ));
    for status in [429, 500, 502, 503] {
        let error = interpret_load(status, "").expect_err("must fail");
        assert!(error.is_transient(), "{status} must stay retryable");
    }
    let rejected = interpret_load(400, "bad request").expect_err("must fail");
    assert!(matches!(rejected, UsageError::Unreadable(_)), "{rejected:?}");
    assert!(is_bad_request(&rejected));

    let missing = interpret_load(404, "no such method").expect_err("must fail");
    assert!(is_endpoint_missing(&missing), "{missing:?}");

    let junk = interpret_load(200, "<html></html>").expect_err("HTML is not loadCodeAssist");
    assert!(matches!(junk, UsageError::Unreadable(_)));
    assert!(!junk.is_transient());
}

#[test]
fn only_a_bad_request_clears_the_cached_project() {
    assert!(is_bad_request(&UsageError::Unreadable(
        "antigravity loadCodeAssist: HTTP 400 {\"error\":\"Bad Request\"}".to_string()
    )));
    assert!(!is_bad_request(&UsageError::Transient("boom".to_string())));
    assert!(!is_bad_request(&UsageError::AuthRequired("gone".to_string())));
    assert!(!is_bad_request(&UsageError::Unreadable(
        "antigravity loadCodeAssist: HTTP 403 forbidden".to_string()
    )));
}

#[test]
fn the_metadata_reports_the_ide_identity() {
    let identity = metadata(Some("projects/alpha"));
    assert_eq!(identity["ideName"], json!("antigravity"));
    assert_eq!(identity["ideType"], json!("ANTIGRAVITY"));
    assert_eq!(identity["ideVersion"], json!(IDE_VERSION));
    assert_eq!(identity["pluginVersion"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(identity["updateChannel"], json!("stable"));
    assert_eq!(identity["pluginType"], json!("GEMINI"));
    assert_eq!(identity["duetProject"], json!("projects/alpha"));
    assert!(
        identity["platform"]
            .as_str()
            .expect("platform is a string")
            .contains('_'),
        "{identity}"
    );
    assert!(metadata(None).get("duetProject").is_none());

    let body = load_code_assist_body(Some("projects/alpha"));
    assert_eq!(body["mode"], json!("FULL_ELIGIBILITY_CHECK"));
    assert_eq!(body["cloudaicompanionProject"], json!("projects/alpha"));
    assert!(load_code_assist_body(None).get("cloudaicompanionProject").is_none());
}

#[test]
fn provider_state_caches_the_project_and_the_tos_flag() {
    let state = provider_state(Some("projects/alpha"), Some(true), true);
    assert_eq!(cached_project(&state).as_deref(), Some("projects/alpha"));
    assert_eq!(cached_gcp_tos(&state), Some(true));
    assert!(
        state.get("onboard_attempted").is_none(),
        "a project makes another onboard unnecessary"
    );

    let without_tos = provider_state(Some("projects/alpha"), Some(false), false);
    assert_eq!(without_tos, json!({ "project_id": "projects/alpha" }));

    let empty = provider_state(None, None, false);
    assert_eq!(empty, json!({}), "an empty state clears a stale project");
    assert_eq!(cached_project(&empty), None);

    let attempted = provider_state(None, None, true);
    assert_eq!(attempted, json!({ "onboard_attempted": true }));
    assert!(cached_onboard_attempted(&attempted));
}

#[test]
fn onboard_runs_once_until_the_cached_project_is_rejected() {
    assert!(should_onboard(None, false, false, Some("free-tier")));
    assert!(
        !should_onboard(None, true, false, Some("free-tier")),
        "a remembered attempt stays off the refresh path"
    );
    assert!(
        should_onboard(None, true, true, Some("free-tier")),
        "a rejected cached project may try once more"
    );
    assert!(!should_onboard(Some("projects/alpha"), false, false, Some("free-tier")));
    assert!(!should_onboard(None, false, false, None));
    assert!(!should_onboard(None, false, false, Some("  ")));
}

#[test]
fn onboard_user_steps_are_read_to_the_operation_name_and_the_project() {
    assert_eq!(
        onboard_step(&json!({ "name": "operations/onboard-1", "done": false })).expect("pending"),
        OnboardStep::Pending("operations/onboard-1".to_string())
    );
    assert_eq!(
        onboard_step(&json!({
            "done": true,
            "response": { "cloudaicompanionProject": { "id": "projects/onboarded" } }
        }))
        .expect("done"),
        OnboardStep::Done(Some("projects/onboarded".to_string()))
    );
    assert_eq!(
        onboard_step(&json!({ "done": true })).expect("done"),
        OnboardStep::Done(None)
    );
    let error = onboard_step(&json!({ "done": false })).expect_err("no operation name");
    assert!(matches!(error, UsageError::Unreadable(_)), "{error:?}");
}

#[test]
fn an_expired_access_token_is_never_traded_for_a_new_one() {
    let creds = Credentials {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: TokenSet {
            access_token: "at-expired".to_string(),
            refresh_token: Some("rt-1".to_string()),
            expires_at: Some(super::super::unix_now() - 60),
            token_type: "Bearer".to_string(),
            ..TokenSet::default()
        },
        account_id: None,
        provider_state: None,
        needs_identity: false,
        subscription_expires_at: None,
    };
    let error = fetch(&creds).expect_err("no quota read without a live token");
    // 不是 AuthRequired：凭据还在，只是这里不兑换 refresh token。
    assert!(matches!(error, UsageError::Unreadable(_)), "{error:?}");
    assert!(error.to_string().contains("已过期"), "{error}");
}

#[test]
fn quota_read_enriches_missing_identity_without_making_it_required() {
    use std::io::{BufRead, BufReader, Read, Write};

    let _sandbox = crate::test_support::Sandbox::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("local server");
    let base = Some(format!("http://{}", listener.local_addr().unwrap()));
    let server = std::thread::spawn(move || {
        for _ in 0..6 {
            let (stream, _) = listener.accept().expect("request");
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let body = if line.contains(LOAD_CODE_ASSIST_PATH) {
                LOAD_ASSIST_SYNTHETIC
            } else {
                assert!(line.contains(QUOTA_SUMMARY_PATH), "{line}");
                QUOTA_SUMMARY
            };
            let mut content_length = 0;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    content_length = value.trim().parse().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; content_length]).unwrap();
            write!(
                reader.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(), body
            )
            .unwrap();
        }
    });
    let mut creds = Credentials {
        credential_kind: crate::CredentialKind::OAuth,
        tokens: TokenSet {
            access_token: "at-test".to_string(),
            ..TokenSet::default()
        },
        account_id: None,
        provider_state: None,
        needs_identity: true,
        subscription_expires_at: None,
    };
    let result = fetch_from(&creds, base.clone(), |token| {
        assert_eq!(token, "at-test");
        crate::oauth::agents::antigravity::identity_from_userinfo(&json!({
            "name": "Google User", "email": "user@example.com"
        }))
        .ok()
    })
    .expect("quota and identity");
    assert_eq!(
        result.identity.unwrap().display_name.as_deref(),
        Some("Google User")
    );
    assert!(!result.snapshot.windows.is_empty());

    creds.needs_identity = false;
    let known = fetch_from(&creds, base.clone(), |_| panic!("identity is already known"))
        .expect("quota without lookup");
    assert!(known.identity.is_none());

    creds.needs_identity = true;
    let unavailable =
        fetch_from(&creds, base, |_| None).expect("quota survives failed userinfo");
    assert!(unavailable.identity.is_none());
    assert!(!unavailable.snapshot.windows.is_empty());
    server.join().expect("server");
}

#[test]
fn the_user_agent_names_a_current_official_cli_build() {
    let agent = user_agent();
    assert_eq!(
        agent,
        format!(
            "antigravity/cli/1.5.25 (aidev_client; os_type={}; arch={}; cl=1012564305)",
            os_name(),
            arch_name()
        ),
        "the server reads a client without `antigravity/<client>/<version>` and a recent `cl=` as legacy, and drops the Gemini group"
    );
    let names: Vec<&str> = headers("at-1").iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Authorization", "User-Agent", "Content-Type"]);
    assert_eq!(headers("at-1")[0].1, "Bearer at-1");
}

#[test]
fn a_junk_summary_body_is_unreadable_not_transient() {
    let summary = parse_ag::summary_windows(&json_of(r#"{"groups":"not a list"}"#));
    assert!(summary.is_empty());
    let models = parse_ag::model_windows(&json_of(r#"{"models":[1,2]}"#));
    assert!(models.is_empty());
}
