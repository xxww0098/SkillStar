//! 设置「网络诊断」。

use serde_json::Value;

use crate::i18n::{t, Locale};
use crate::pages::settings::parts::StatusTone;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostCheckDto {
    pub id: String,
    pub label: String,
    pub url: String,
    /// "ok" | "fail" | "skip"。
    pub status: String,
    pub latency_ms: Option<u32>,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiagnosisDto {
    pub proxy_enabled: bool,
    pub proxy_type: Option<String>,
    pub checks: Vec<HostCheckDto>,
    pub recommendations: Vec<String>,
}

/// `asHostCheck`：缺 status 默认 "skip"。
pub fn as_host_check(value: &Value) -> HostCheckDto {
    HostCheckDto {
        id: value.get("id").and_then(Value::as_str).unwrap_or_default().to_string(),
        label: value.get("label").and_then(Value::as_str).unwrap_or_default().to_string(),
        url: value.get("url").and_then(Value::as_str).unwrap_or_default().to_string(),
        status: value
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("skip")
            .to_string(),
        latency_ms: value.get("latency_ms").and_then(Value::as_u64).map(|n| n as u32),
        detail: value.get("detail").and_then(Value::as_str).map(str::to_string),
    }
}

pub fn as_diagnosis(value: &Value) -> DiagnosisDto {
    DiagnosisDto {
        proxy_enabled: value.get("proxy_enabled").and_then(Value::as_bool).unwrap_or(false),
        proxy_type: value.get("proxy_type").and_then(Value::as_str).map(str::to_string),
        checks: value
            .get("checks")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().map(as_host_check).collect())
            .unwrap_or_default(),
        recommendations: value
            .get("recommendations")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
    }
}

/// `recommendationKey`：机器键 → i18n key；未知键原样透传。
pub fn recommendation_key(key: &str) -> String {
    match key {
        "enable_github_mirrors" => "settings.networkDoctorRecEnableMirrors".to_string(),
        "enable_proxy" => "settings.networkDoctorRecEnableProxy".to_string(),
        "use_socks5h" => "settings.networkDoctorRecUseSocks5h".to_string(),
        "check_proxy_reachability" => "settings.networkDoctorRecCheckProxy".to_string(),
        "use_marketplace_wrap" => "settings.networkDoctorRecMarketplaceWrap".to_string(),
        "all_github_paths_blocked" => "settings.networkDoctorRecAllBlocked".to_string(),
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckTone {
    pub tone: StatusTone,
    pub label: String,
}

/// `checkTone`：ok 显示延迟毫秒，fail 显示 fail，其余 neutral 显示原 status。
pub fn check_tone(check: &HostCheckDto) -> CheckTone {
    match check.status.as_str() {
        "ok" => CheckTone {
            tone: StatusTone::Ok,
            label: check
                .latency_ms
                .map(|ms| format!("{ms}ms"))
                .unwrap_or_else(|| "ok".to_string()),
        },
        "fail" => CheckTone { tone: StatusTone::Danger, label: "fail".to_string() },
        _ => CheckTone { tone: StatusTone::Neutral, label: check.status.clone() },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoctorSummaryBadge {
    pub tone: StatusTone,
    pub icon: &'static str,
    pub mono: bool,
    pub text: String,
}

/// `summaryBadge`：error → danger；无 checks → done；否则 okCount/total + tone/icon。
pub fn summary_badge(
    locale: Locale,
    error: Option<&str>,
    checks: &[HostCheckDto],
) -> DoctorSummaryBadge {
    if error.is_some() {
        return DoctorSummaryBadge {
            tone: StatusTone::Danger,
            icon: "xCircle",
            mono: false,
            text: t(locale, "common.failed").to_string(),
        };
    }
    if checks.is_empty() {
        return DoctorSummaryBadge {
            tone: StatusTone::Ok,
            icon: "checkCircle",
            mono: false,
            text: t(locale, "common.done").to_string(),
        };
    }
    let ok_count = checks.iter().filter(|item| item.status == "ok").count();
    let fail_count = checks.iter().filter(|item| item.status == "fail").count();
    let (tone, icon) = if fail_count == 0 {
        (StatusTone::Ok, "checkCircle")
    } else if ok_count == 0 {
        (StatusTone::Danger, "xCircle")
    } else {
        (StatusTone::Warn, "alertTriangle")
    };
    DoctorSummaryBadge {
        tone,
        icon,
        mono: true,
        text: format!("{ok_count}/{}", checks.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_diagnosis_and_host_check_parse_lenient_json() {
        let value = json!({
            "proxy_enabled": true,
            "proxy_type": "socks5h",
            "checks": [{ "id": "a", "label": "A", "url": "u", "status": "ok", "latency_ms": 12 }],
            "recommendations": ["enable_proxy", 3]
        });
        let diag = as_diagnosis(&value);
        assert!(diag.proxy_enabled);
        assert_eq!(diag.checks.len(), 1);
        assert_eq!(diag.checks[0].latency_ms, Some(12));
        assert_eq!(diag.recommendations, vec!["enable_proxy".to_string()]);
        let bare = as_host_check(&json!({ "id": "x" }));
        assert_eq!(bare.status, "skip");
        assert_eq!(bare.latency_ms, None);
    }

    #[test]
    fn recommendation_key_and_check_tone_match_the_ts_helpers() {
        assert_eq!(recommendation_key("enable_proxy"), "settings.networkDoctorRecEnableProxy");
        assert_eq!(recommendation_key("unknown_thing"), "unknown_thing");
        let ok = HostCheckDto { status: "ok".into(), latency_ms: Some(33), ..Default::default() };
        let tone = check_tone(&ok);
        assert_eq!(tone.tone, StatusTone::Ok);
        assert_eq!(tone.label, "33ms");
        let fail = HostCheckDto { status: "fail".into(), ..Default::default() };
        assert_eq!(check_tone(&fail).tone, StatusTone::Danger);
        let skip = HostCheckDto { status: "skip".into(), ..Default::default() };
        assert_eq!(check_tone(&skip).tone, StatusTone::Neutral);
    }

    #[test]
    fn summary_badge_handles_error_empty_ok_and_mixed_checks() {
        let err = summary_badge(Locale::En, Some("boom"), &[]);
        assert_eq!(err.tone, StatusTone::Danger);
        let empty = summary_badge(Locale::En, None, &[]);
        assert_eq!(empty.tone, StatusTone::Ok);
        assert_eq!(empty.icon, "checkCircle");
        let checks = vec![
            HostCheckDto { status: "ok".into(), ..Default::default() },
            HostCheckDto { status: "fail".into(), ..Default::default() },
        ];
        let mixed = summary_badge(Locale::En, None, &checks);
        assert_eq!(mixed.tone, StatusTone::Warn);
        assert_eq!(mixed.icon, "alertTriangle");
        assert_eq!(mixed.text, "1/2");
        assert!(mixed.mono);
    }
}
