//! ZCode 额度：zcode.z.ai 的账号资料与计费余额 + 上游的用户信息与配额上限。
//!
//! 一次读取走两条授权通道，各管各的：
//!
//! * **JWT 通道**（令牌交换换出的 `zcodejwttoken`，账号的长期身份，没有过期时间）：
//!   GET https://zcode.z.ai/api/v1/oauth/profile 与
//!   GET https://zcode.z.ai/api/v1/zcode-plan/billing/balance?app_version=…
//!   （Start Plan 的余额）。两者都必须带 X-Device-Mid——少了它服务端回 400 /
//!   业务码 3001。
//! * **业务通道**（上游的访问令牌：bigmodel 取关联账号带来的那条，其次登录腿的）：
//!   zai → GET https://chat.z.ai/api/oauth/userinfo（Bearer）；
//!   bigmodel → GET https://open.bigmodel.cn/api/biz/customer/getCustomerInfo
//!   （Authorization 直接是令牌）；以及 GET {上游}/api/monitor/usage/quota/limit
//!   （Coding Plan 的 `data.limits[]`）。
//!
//! 两条通道至少一条读回身份就算成功：业务令牌过期不该连累 JWT 还能读的余额，
//! JWT 失效也不该连累业务令牌还能读的配额。两条都没读回身份时才报错，先听
//! "凭据没了"，再听"上游忙"。例外：身份读回了、两张额度表却都是空的、配额上限
//! 又被拒——卡上没数字就是没读成，照样报错。
//!
//! 没搬的：MCP 用量窗口（/api/v1/mcp/usage），只影响一条附加窗口。
//! 重置卡读 `coding-plan/reset/status` 的数量与过期时刻（5 小时与周两类分开记，另给合计）；
//! 花掉一张在 [`crate::reset_card::zcode`]，只有用户点的时候才发生。
//! 订阅到期时刻另读一次 `GET {root}/api/biz/subscription/list`（生效订阅的
//! `nextRenewTime`，本期付到何时），同样是加分项；上一次读到的日期还没过就沿用，
//! 不再多打一次（`Credentials::subscription_expires_at`）。

use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::oauth::agents::zcode::{APP_VERSION, provider_of};
use crate::usage::credentials::{Credentials, UsageOutcome};
use crate::usage::error::{UsageError, UsageResult};
use crate::usage::snapshot::UsageSnapshot;

use super::parse;
use super::zcode_parse;

const ZAI_USERINFO: &str = "https://chat.z.ai/api/oauth/userinfo";
const BIGMODEL_CUSTOMER: &str = "https://open.bigmodel.cn/api/biz/customer/getCustomerInfo";
const ZCODE_PROFILE: &str = "https://zcode.z.ai/api/v1/oauth/profile";
const BILLING: &str = "https://zcode.z.ai/api/v1/zcode-plan/billing/balance";
const ZAI_QUOTA: &str = "https://api.z.ai/api/monitor/usage/quota/limit";
const BIGMODEL_QUOTA: &str = "https://open.bigmodel.cn/api/monitor/usage/quota/limit";

const PROFILE_LABEL: &str = "zcode profile";
const IDENTITY_LABEL: &str = "zcode identity";
const BILLING_LABEL: &str = "zcode billing";
const LIMITS_LABEL: &str = "zcode quota limit";
/// 重置卡状态表（这里读）；花掉一张打同一前缀下的 `reset/use`（[`crate::reset_card::zcode`]）。
pub(crate) const RESET_STATUS_URL: &str = "https://zcode.z.ai/api/v1/coding-plan/reset/status";
pub(crate) const RESET_LABEL: &str = "zcode coding-plan reset";
const ZAI_SUBSCRIPTIONS: &str = "https://api.z.ai/api/biz/subscription/list";
const BIGMODEL_SUBSCRIPTIONS: &str = "https://open.bigmodel.cn/api/biz/subscription/list";
const SUBSCRIPTION_LABEL: &str = "zcode subscription list";

static FALLBACK_DEVICE_MID: OnceLock<String> = OnceLock::new();

/// Read the ZCode quota for one account.
pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome> {
    let reading = super::tokens_for_read("zcode", creds)?;
    let now = super::unix_now();
    let jwt = reading
        .tokens
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let access_token = reading.tokens.access_token.trim();
    if jwt.is_none() && access_token.is_empty() {
        return Err(UsageError::AuthRequired(
            "ZCode 没有可用的凭据，请重新登录".to_string(),
        ));
    }
    let provider = provider_of(
        reading
            .provider_state
            .as_ref()
            .or(creds.provider_state.as_ref()),
    )
    .map_err(|error| UsageError::Unreadable(error.to_string()))?;
    let has_business = !access_token.is_empty();

    let channels = Channels {
        identity: jwt.map(fetch_identity_profile),
        business: has_business.then(|| fetch_profile(provider, access_token)),
        // 余额是加分项（仅 Start Plan 有内容）：JWT 缺失或端点抖动时，照样读 quota/limit。
        billing: jwt.and_then(|jwt| fetch_billing(jwt).ok()),
        limits: has_business.then(|| fetch_limits(provider, access_token)),
        // 重置卡同样是加分项：两把令牌都在才读得动，读不到不连累额度。
        resets: jwt
            .filter(|_| has_business)
            .and_then(|jwt| {
                fetch_reset_status(jwt, access_token)
                    .map_err(|error| {
                        tracing::debug!(
                            target: "accounts",
                            error = %error,
                            "zcode reset-card status failed"
                        );
                        error
                    })
                    .ok()
            }),
    };
    let (profile, mut snapshot) = assemble(channels, now)?;
    // 本期付到何时同样是加分项：读不到就没有到期日，不连累额度。上一次读到的日期
    // 还没过就原样沿用、不再多打一次接口；过了才每读一次都再问（见
    // `super::subscription_end_at`）。
    snapshot.subscription_expires_at = super::subscription_end_at(creds.subscription_expires_at, now, || {
        has_business
            .then(|| fetch_subscription_end(provider, access_token))
            .flatten()
    });
    let identity = crate::oauth::agents::zcode::identity_of(&reading.tokens, Some(&profile));
    Ok(UsageOutcome {
        snapshot,
        tokens: reading.tokens,
        provider_state: reading.provider_state,
        identity: Some(identity),
    })
}

/// 一次读取里各授权通道拿回的结果。没有可用令牌的通道不试（None）。
pub(crate) struct Channels {
    /// JWT 通道的账号资料：zcode.z.ai 的 `/api/v1/oauth/profile`。
    pub(crate) identity: Option<UsageResult<Value>>,
    /// 业务通道的用户信息：上游的 userinfo / getCustomerInfo。
    pub(crate) business: Option<UsageResult<Value>>,
    /// JWT 通道的计费余额，加分项（仅 Start Plan 有内容）；读失败不报错。
    pub(crate) billing: Option<Value>,
    /// 业务通道的配额上限，加分项（Coding Plan 的 `data.limits[]`）。
    pub(crate) limits: Option<UsageResult<Value>>,
    /// 重置卡状态（zcode.z.ai 的 `coding-plan/reset/status`），加分项；读失败不报错。
    pub(crate) resets: Option<Value>,
}

/// 把各通道的结果合成快照，并决定这次读取算不算失败。
///
/// * 身份：业务通道的优先（老账号的 account_id / 显示名口径来自那里，不随通道变），
///   其次 JWT 通道的。两条都没读回身份才算失败。
/// * 额度：余额与配额上限哪条有内容用哪条。身份读回了、两张额度表却都是空的、
///   配额上限又被拒：仍然报错——卡上没数字就是没读成，别交一张空卡。有数字、
///   只是配额上限被拒：照常成功，`snapshot.error` 里说明缺的是哪一半。
pub(crate) fn assemble(channels: Channels, now: i64) -> UsageResult<(Value, UsageSnapshot)> {
    let Channels {
        identity,
        business,
        billing,
        limits,
        resets,
    } = channels;
    let identity = identity.map(|result| result.map(|value| identity_profile(&value)));

    let profile = business
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .cloned()
        .or_else(|| {
            identity
                .as_ref()
                .and_then(|result| result.as_ref().ok())
                .cloned()
        });
    let Some(profile) = profile else {
        return Err(pick_error(
            identity.and_then(|result| result.err()),
            business.and_then(|result| result.err()),
        ));
    };

    let (limits, limits_err) = match limits {
        Some(Ok(value)) => (Some(value), None),
        Some(Err(error)) => (None, Some(error)),
        None => (None, None),
    };
    let mut snapshot =
        zcode_parse::snapshot_from(&profile, billing.as_ref(), limits.as_ref(), resets.as_ref(), now);
    // 配额上限没读回来，而这轮又什么都没读到：让那次失败说话。
    if snapshot.windows.is_empty() && snapshot.plan.is_none() {
        if let Some(error) = limits_err {
            if matches!(
                error,
                UsageError::AuthRequired(_) | UsageError::Transient(_)
            ) {
                return Err(error);
            }
            if billing.is_none() {
                return Err(error);
            }
        }
        return Ok((profile, snapshot));
    }
    // 数字读到了，只是业务通道被拒（余额来自 JWT 通道）：照常交出去，但在卡上说明
    // 哪一半没读到，别让人以为 Coding Plan 的额度是用满了。
    if let Some(UsageError::AuthRequired(detail)) = limits_err {
        snapshot.error = Some(format!(
            "业务令牌被上游拒绝，Coding Plan 的配额没读到：{detail}"
        ));
    }
    Ok((profile, snapshot))
}

/// 两条通道都没把身份读回来时报哪一个：先听"凭据没了"，再听"上游忙"，最后才是
/// 形状问题。
fn pick_error(identity: Option<UsageError>, business: Option<UsageError>) -> UsageError {
    let rank = |error: &UsageError| match error {
        UsageError::AuthRequired(_) => 0,
        UsageError::Transient(_) => 1,
        _ => 2,
    };
    identity
        .into_iter()
        .chain(business)
        .reduce(|worst, error| {
            if rank(&error) < rank(&worst) {
                error
            } else {
                worst
            }
        })
        .unwrap_or_else(|| {
            UsageError::Unreadable("zcode: no credential channel was attempted".to_string())
        })
}

/// JWT 通道的账号资料里能当身份用的部分：`data.user`。带 `data.bigmodel.customer_id`
/// 时按业务侧 `customerNumber` 的口径记，account_id 不随通道变。
pub(crate) fn identity_profile(value: &Value) -> Value {
    let mut user = value
        .pointer("/data/user")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(customer_id) = value
        .pointer("/data/bigmodel/customer_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        user.entry("customerNumber")
            .or_insert_with(|| json!(customer_id));
    }
    Value::Object(user)
}

fn fetch_profile(provider: &str, access_token: &str) -> UsageResult<Value> {
    let (url, authorization) = if provider == "zai" {
        (ZAI_USERINFO, format!("Bearer {access_token}"))
    } else {
        (BIGMODEL_CUSTOMER, access_token.to_string())
    };
    let headers = [
        ("Authorization", authorization),
        ("Accept", "application/json".to_string()),
    ];
    let answer = super::http_get(PROFILE_LABEL, url, &headers)?;
    if !(200..300).contains(&answer.status) {
        return Err(super::classify_status(
            PROFILE_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    parse_body(PROFILE_LABEL, &answer.body)
}

/// JWT 通道的账号资料：官方客户端刷新资料走的就是它，只认 JWT。
fn fetch_identity_profile(jwt: &str) -> UsageResult<Value> {
    let answer = super::http_get(IDENTITY_LABEL, ZCODE_PROFILE, &zcode_headers(jwt))?;
    if !(200..300).contains(&answer.status) {
        return Err(super::classify_status(
            IDENTITY_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    parse_body(IDENTITY_LABEL, &answer.body)
}

/// zcode.z.ai 认的那套请求头：JWT + 客户端标识。
fn zcode_headers(jwt: &str) -> [(&'static str, String); 5] {
    [
        ("Authorization", format!("Bearer {jwt}")),
        ("Accept", "application/json".to_string()),
        ("User-Agent", format!("ZCode/{APP_VERSION}")),
        ("Referer", "https://zcode.z.ai".to_string()),
        ("X-Device-Mid", device_mid()),
    ]
}

fn fetch_billing(jwt: &str) -> UsageResult<Value> {
    let url = format!("{BILLING}?app_version={APP_VERSION}");
    let answer = super::http_get(BILLING_LABEL, &url, &zcode_headers(jwt))?;
    if !(200..300).contains(&answer.status) {
        return Err(super::classify_status(
            BILLING_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    parse_body(BILLING_LABEL, &answer.body)
}

fn fetch_limits(provider: &str, access_token: &str) -> UsageResult<Value> {
    let url = if provider == "zai" {
        ZAI_QUOTA
    } else {
        BIGMODEL_QUOTA
    };
    let headers = [
        ("Authorization", format!("Bearer {access_token}")),
        ("Accept", "application/json".to_string()),
    ];
    let answer = super::http_get(LIMITS_LABEL, url, &headers)?;
    if !(200..300).contains(&answer.status) {
        return Err(super::classify_status(
            LIMITS_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    parse_body(LIMITS_LABEL, &answer.body)
}

/// 重置卡状态：zcode.z.ai 的 `coding-plan/reset/status`，只读。
///
/// 官方客户端认两把钥匙：zcode 的 JWT 放 `Authorization`，上游业务令牌放
/// `X-Bigmodel-Authorization`，另带 `Bigmodel-Target-Type`（个人订阅）。读这张表不动
/// 任何状态；花掉一张是同一套请求头打 `…/reset/use`（[`crate::reset_card::zcode`]）。
fn fetch_reset_status(jwt: &str, access_token: &str) -> UsageResult<Value> {
    let headers = reset_headers(jwt, access_token);
    let answer = super::http_get(RESET_LABEL, RESET_STATUS_URL, &headers)?;
    if !(200..300).contains(&answer.status) {
        return Err(super::classify_status(
            RESET_LABEL,
            answer.status,
            &answer.body,
        ));
    }
    parse_body(RESET_LABEL, &answer.body)
}

/// 重置卡那一族接口认的请求头：状态表与花卡共用（个人订阅）。
pub(crate) fn reset_headers(jwt: &str, access_token: &str) -> [(&'static str, String); 5] {
    [
        ("Authorization", format!("Bearer {jwt}")),
        ("X-Bigmodel-Authorization", access_token.to_string()),
        ("Bigmodel-Target-Type", "PERSONAL".to_string()),
        ("Accept", "application/json".to_string()),
        ("User-Agent", format!("ZCode/{APP_VERSION}")),
    ]
}

/// 本期付到何时：`GET {root}/api/biz/subscription/list`，业务令牌鉴权（与
/// `getCustomerInfo` 同一种写法：令牌直接放 `Authorization`）。读法在
/// [`zcode_parse::subscription_expires_at`]。
fn fetch_subscription_end(provider: &str, access_token: &str) -> Option<i64> {
    let url = if provider == "zai" {
        ZAI_SUBSCRIPTIONS
    } else {
        BIGMODEL_SUBSCRIPTIONS
    };
    let headers = [
        ("Authorization", access_token.to_string()),
        ("Accept", "application/json".to_string()),
    ];
    let answer = super::http_get(SUBSCRIPTION_LABEL, url, &headers).ok()?;
    if !(200..300).contains(&answer.status) {
        return None;
    }
    let value: Value = serde_json::from_str(&answer.body).ok()?;
    check_envelope(SUBSCRIPTION_LABEL, &value).ok()?;
    zcode_parse::subscription_expires_at(&value)
}

fn parse_body(label: &str, body: &str) -> UsageResult<Value> {
    let value: Value = serde_json::from_str(body).map_err(|error| {
        UsageError::Unreadable(format!(
            "{label}: cannot parse the response: {error}: {}",
            parse::snippet(body)
        ))
    })?;
    check_envelope(label, &value)?;
    Ok(value)
}

pub(crate) fn check_envelope(label: &str, value: &Value) -> UsageResult<()> {
    let code = value.get("code");
    let is_auth = code.is_some_and(|c| c.as_i64() == Some(401) || c.as_str() == Some("401"));
    let code_ok = match code {
        None => true,
        Some(c) => {
            c.as_i64() == Some(0)
                || c.as_i64() == Some(200)
                || c.as_str() == Some("0")
                || c.as_str() == Some("200")
        }
    };
    let success_false = value.get("success").and_then(Value::as_bool) == Some(false);
    if !is_auth && code_ok && !success_false {
        return Ok(());
    }
    let msg = parse::text_in(value, &["msg", "message"])
        .or_else(|| code.map(|c| c.to_string()))
        .unwrap_or_else(|| "success=false".to_string());
    let detail = format!("{label}: {msg}");
    if is_auth {
        Err(UsageError::AuthRequired(detail))
    } else {
        Err(UsageError::Unreadable(detail))
    }
}

/// X-Device-Mid：先读官方客户端自己写在 telemetry-state.json 里的 deviceMid，
/// 读不到就用本进程自己铸一个 UUID。
///
/// 自铸的 UUID 只在进程内复用，不落到磁盘。服务端只检查有没有带这个头。
fn device_mid() -> String {
    read_official_device_mid().unwrap_or_else(|| {
        FALLBACK_DEVICE_MID
            .get_or_init(|| uuid::Uuid::new_v4().to_string())
            .clone()
    })
}

fn read_official_device_mid() -> Option<String> {
    let path =
        crate::switch::paths::zcode_telemetry_path(&crate::switch::paths::PathRoots::from_env());
    let body = std::fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&body).ok()?;
    let text = value.get("deviceMid")?.as_str()?.trim();
    uuid::Uuid::parse_str(text).ok().map(|id| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::TokenSet;

    #[test]
    fn a_read_without_a_token_asks_for_a_new_login() {
        let creds = Credentials {
            tokens: TokenSet::default(),
            account_id: None,
            provider_state: None,
            needs_identity: false,
            subscription_expires_at: None,
        };
        let error = fetch(&creds).expect_err("no token");
        assert!(
            matches!(error, UsageError::AuthRequired(_)),
            "got {error:?}"
        );
    }

    #[test]
    fn the_device_mid_is_always_a_uuid() {
        let _sandbox = crate::test_support::Sandbox::new();
        let mid = device_mid();
        assert!(uuid::Uuid::parse_str(&mid).is_ok(), "{mid}");
        // 同一进程内稳定复用。
        assert_eq!(mid, device_mid());
    }

    #[test]
    fn parse_body_checks_business_envelope_codes() {
        assert!(parse_body("test", r#"{"code":200,"success":true,"data":{}}"#).is_ok());
        assert!(parse_body("test", r#"{"sub":"u1","name":"alice"}"#).is_ok());
        let auth =
            parse_body("test", r#"{"code":401,"msg":"expired","success":false}"#).expect_err("401");
        assert!(matches!(auth, UsageError::AuthRequired(_)), "got {auth:?}");
        let fail = parse_body("test", r#"{"code":200,"success":false,"msg":"denied"}"#)
            .expect_err("success=false");
        assert!(matches!(fail, UsageError::Unreadable(_)), "got {fail:?}");
    }

    // -----------------------------------------------------------------------
    // 两条通道的合成（纯函数，不起网络）
    // -----------------------------------------------------------------------

    /// JWT 通道的账号资料：`/api/v1/oauth/profile` 的形状。
    fn jwt_profile() -> Value {
        json!({
            "code": 0,
            "data": {
                "user": { "user_id": "u-1", "name": "alice" },
                "bigmodel": { "customer_id": "u-1" }
            }
        })
    }

    /// 业务通道的用户信息：getCustomerInfo 的形状。
    fn business_profile() -> Value {
        json!({ "code": 200, "data": { "customerNumber": "u-1", "customerName": "alice" } })
    }

    fn billing() -> Value {
        json!({
            "code": 0,
            "data": {
                "plans": [{ "name": "GLM Coding Max", "status": "active" }],
                "balances": [{ "show_name": "5 小时额度", "total_units": 100, "used_units": 25 }]
            }
        })
    }

    fn limits() -> Value {
        json!({
            "code": 200,
            "data": {
                "level": "max",
                "limits": [{ "type": "CREDIT_LIMIT", "unit": 3, "number": 5, "percentage": 80 }]
            }
        })
    }

    /// 重置卡状态：`coding-plan/reset/status` 的形状，`expire_at` 是毫秒。
    fn reset_status() -> Value {
        json!({
            "code": 0,
            "data": {
                "available_five_hour_resets": [{ "expire_at": 1_797_955_199_000_i64 }],
                "available_week_resets": [
                    { "expire_at": 1_797_955_199_000_i64 },
                    { "expire_at": 1_798_387_199_000_i64 },
                    { "expire_at": 1_796_000_000_000_i64 }
                ],
                "has_unread_history": false
            }
        })
    }

    fn rejected(what: &str) -> UsageResult<Value> {
        Err(UsageError::AuthRequired(what.to_string()))
    }

    #[test]
    fn an_expired_business_token_keeps_the_jwt_balance_readable() {
        let (profile, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(rejected("登录状态已过期")),
                billing: Some(billing()),
                limits: Some(rejected("登录状态已过期")),
                resets: None,
            },
            7,
        )
        .expect("the JWT channel still reads");
        // 身份退到 JWT 通道：account_id 仍是业务侧的 customerNumber 口径。
        assert_eq!(profile["customerNumber"], "u-1");
        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.plan.as_deref(), Some("GLM Coding Max"));
        assert_eq!(snapshot.fetched_at, 7);
    }

    #[test]
    fn a_dead_jwt_keeps_the_business_quota_readable() {
        let (profile, snapshot) = assemble(
            Channels {
                identity: Some(rejected("jwt revoked")),
                business: Some(Ok(business_profile())),
                billing: None,
                limits: Some(Ok(limits())),
                resets: None,
            },
            7,
        )
        .expect("the business channel still reads");
        assert_eq!(profile, business_profile());
        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.windows[0].key, "five_hour");
        assert_eq!(snapshot.plan.as_deref(), Some("max"));
    }

    #[test]
    fn a_jwt_only_session_reads_the_balance() {
        let (profile, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: None,
                billing: Some(billing()),
                limits: None,
                resets: None,
            },
            7,
        )
        .expect("a session without a business token");
        assert_eq!(profile["user_id"], "u-1");
        assert_eq!(snapshot.windows.len(), 1);
    }

    #[test]
    fn the_business_profile_wins_when_both_channels_read() {
        let (profile, _) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(Ok(business_profile())),
                billing: Some(billing()),
                limits: Some(Ok(limits())),
                resets: None,
            },
            7,
        )
        .expect("both channels");
        assert_eq!(profile, business_profile(), "the established spelling wins");
    }

    #[test]
    fn both_channels_rejected_reports_reauth_first_then_transient() {
        let error = assemble(
            Channels {
                identity: Some(Err(UsageError::Transient("timeout".to_string()))),
                business: Some(rejected("登录状态已过期")),
                billing: None,
                limits: None,
                resets: None,
            },
            7,
        )
        .expect_err("both dead");
        assert!(
            matches!(error, UsageError::AuthRequired(_)),
            "got {error:?}"
        );

        let error = assemble(
            Channels {
                identity: Some(Err(UsageError::Unreadable("shape".to_string()))),
                business: Some(Err(UsageError::Transient("503".to_string()))),
                billing: None,
                limits: None,
                resets: None,
            },
            7,
        )
        .expect_err("both dead");
        assert!(matches!(error, UsageError::Transient(_)), "got {error:?}");
    }

    /// 身份读回了、两张额度表却都是空的、配额上限又被拒：卡上没数字就是没读成。
    #[test]
    fn an_identity_with_no_numbers_and_a_rejected_limit_is_still_a_failure() {
        let error = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(rejected("登录状态已过期")),
                billing: Some(json!({ "code": 0, "data": { "balances": [] } })),
                limits: Some(rejected("登录状态已过期")),
                resets: None,
            },
            7,
        )
        .expect_err("nothing to show");
        assert!(
            matches!(error, UsageError::AuthRequired(_)),
            "got {error:?}"
        );
    }

    /// 读回了余额，只是业务通道被拒：成功，但卡上说明 Coding Plan 的配额没读到。
    #[test]
    fn a_rejected_business_token_leaves_a_note_next_to_the_jwt_balance() {
        let (_, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(rejected("登录状态已过期")),
                billing: Some(billing()),
                limits: Some(rejected("登录状态已过期")),
                resets: None,
            },
            7,
        )
        .expect("the balance is still worth showing");
        assert_eq!(snapshot.windows.len(), 1);
        let note = snapshot.error.as_deref().expect("a note");
        assert!(
            note.contains("Coding Plan") && note.contains("登录状态已过期"),
            "{note}"
        );

        // 配额上限只是抖动：不留话。
        let (_, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(Err(UsageError::Transient("503".to_string()))),
                billing: Some(billing()),
                limits: Some(Err(UsageError::Transient("503".to_string()))),
                resets: None,
            },
            7,
        )
        .expect("the balance is still worth showing");
        assert_eq!(snapshot.error, None);
    }

    #[test]
    fn an_empty_quota_for_a_healthy_account_is_not_an_error() {
        let (_, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(Ok(business_profile())),
                billing: Some(json!({ "code": 0, "data": { "balances": [] } })),
                limits: Some(Ok(json!({ "code": 200, "data": { "limits": [] } }))),
                resets: None,
            },
            7,
        )
        .expect("a free account reads fine");
        assert!(snapshot.windows.is_empty());
        assert_eq!(snapshot.plan, None);
    }

    #[test]
    fn the_jwt_profile_is_narrowed_to_the_identity_fields() {
        let narrowed = identity_profile(&jwt_profile());
        assert_eq!(narrowed["user_id"], "u-1");
        assert_eq!(
            narrowed["customerNumber"], "u-1",
            "the business-side spelling"
        );
        // 已经带 customerNumber 的不被 bigmodel.customer_id 覆盖。
        let own = json!({
            "data": {
                "user": { "customerNumber": "c-own", "user_id": "u-9" },
                "bigmodel": { "customer_id": "c-other" }
            }
        });
        assert_eq!(identity_profile(&own)["customerNumber"], "c-own");
        // 没有 user 也没有 customer_id：空对象。
        assert_eq!(identity_profile(&json!({ "code": 0 })), json!({}));
    }

    /// 重置卡状态跟着额度一起走：读到了就带上合计、最快过期时刻与按类的明细，读不到
    /// 就没有那一行。
    #[test]
    fn the_reset_cards_ride_along_with_the_quota() {
        let (_, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(Ok(business_profile())),
                billing: None,
                limits: Some(Ok(limits())),
                resets: Some(reset_status()),
            },
            1_796_557_336,
        )
        .expect("both channels");
        assert_eq!(snapshot.reset_credits, Some(3));
        assert_eq!(snapshot.reset_credits_expires_at, Some(1_797_955_199));
        // 一类一条，每张卡自己的到期时刻都跟着额度走。
        let split: Vec<(&str, u64, Vec<i64>)> = snapshot
            .reset_credit_kinds
            .iter()
            .flat_map(|kinds| kinds.iter())
            .map(|kind| {
                (
                    kind.key.as_str(),
                    kind.count,
                    kind.expires_at_per_card.clone(),
                )
            })
            .collect();
        assert_eq!(
            split,
            [
                ("five_hour", 1, vec![1_797_955_199]),
                ("week", 2, vec![1_797_955_199, 1_798_387_199]),
            ]
        );

        // 重置卡端点抖动：额度照常交出去，卡上不写数量（不是 0）。
        let (_, snapshot) = assemble(
            Channels {
                identity: Some(Ok(jwt_profile())),
                business: Some(Ok(business_profile())),
                billing: None,
                limits: Some(Ok(limits())),
                resets: None,
            },
            1_796_557_336,
        )
        .expect("a missing reset status is not a failure");
        assert_eq!(snapshot.reset_credits, None);
        assert_eq!(snapshot.reset_credits_expires_at, None);
        assert_eq!(snapshot.reset_credit_kinds, None);
    }
}
