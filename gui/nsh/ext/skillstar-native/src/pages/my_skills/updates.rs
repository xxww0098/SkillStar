//! 更新批次的纯映射与节流判定。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::i18n::{t, tf, Locale};
use crate::pages::my_skills::filters::{SkillRecord, SkillType, UpstreamChange};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateResult {
    pub name: String,
    pub agent_link_failures: Vec<String>,
    pub projects_updated: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateFailure {
    pub name: String,
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdentityChange {
    pub name: String,
    pub upstream_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedEntry {
    pub name: String,
}

/// update_skills 桥返回的报告（facade update_report_json 的 TS 形状）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateReport {
    pub updated: Vec<UpdateResult>,
    pub failed: Vec<UpdateFailure>,
    pub skipped: Vec<String>,
    pub channel_managed: Vec<NamedEntry>,
    pub identity_changed: Vec<IdentityChange>,
    pub not_updatable: Vec<String>,
    pub projects_updated: Vec<String>,
    pub project_failures: Vec<String>,
}

/// `updates.rs report_needs_attention`。
pub fn report_needs_attention(report: &UpdateReport) -> bool {
    !report.failed.is_empty()
        || !report.skipped.is_empty()
        || !report.identity_changed.is_empty()
        || !report.channel_managed.is_empty()
        || !report.not_updatable.is_empty()
        || !report.project_failures.is_empty()
        || report.updated.iter().any(|result| !result.agent_link_failures.is_empty())
}

/// `updates.rs report_lines`：一次批次更新的全部行。
pub fn report_lines(report: &UpdateReport, locale: Locale) -> Vec<String> {
    let updated = report.updated.len();
    let failed = report.failed.len();
    let mut lines: Vec<String> = Vec::new();
    if failed == 0 {
        if updated > 0 {
            let count = updated.to_string();
            lines.push(tf(locale, "mySkills.batchUpdateSuccess", &[("count", &count)]));
        }
    } else {
        let success = updated.to_string();
        let failed_count = failed.to_string();
        lines.push(tf(
            locale,
            "mySkills.batchUpdatePartial",
            &[("success", &success), ("failed", &failed_count)],
        ));
        for failure in &report.failed {
            lines.push(format!("{}: {}", failure.name, failure.error));
        }
    }
    if !report.skipped.is_empty() {
        let names = report.skipped.join(", ");
        lines.push(tf(locale, "mySkills.updateSkippedToast", &[("names", &names)]));
    }
    for change in &report.identity_changed {
        lines.push(tf(
            locale,
            "mySkills.updateIdentityChanged",
            &[("name", &change.name), ("upstream", &change.upstream_name)],
        ));
    }
    if !report.channel_managed.is_empty() {
        let count = report.channel_managed.len().to_string();
        lines.push(tf(locale, "mySkills.batchUpdateChannelManaged", &[("count", &count)]));
    }
    if !report.not_updatable.is_empty() {
        let names = report.not_updatable.join(", ");
        lines.push(tf(locale, "mySkills.updateNotUpdatable", &[("names", &names)]));
    }
    let link_failures: Vec<String> = report
        .updated
        .iter()
        .flat_map(|result| result.agent_link_failures.iter().cloned())
        .collect();
    if !link_failures.is_empty() {
        lines.push(format!(
            "{} {}",
            t(locale, "mySkills.agentRelinkFailed"),
            link_failures.join(", ")
        ));
    }
    if !report.projects_updated.is_empty() {
        let names = report.projects_updated.join(", ");
        lines.push(tf(locale, "projects.copiesUpdated", &[("names", &names)]));
    }
    if !report.project_failures.is_empty() {
        lines.push(format!(
            "{} {}",
            t(locale, "mySkills.updateProjectFailed"),
            report.project_failures.join(", ")
        ));
    }
    lines
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeTone {
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportNotification {
    pub tone: NoticeTone,
    pub message: String,
    pub pinned: bool,
    pub action_label_key: Option<&'static str>,
}

/// `updates.rs report_notification`：空报告返回 None（一条也不弹）。
pub fn report_notification(report: &UpdateReport, locale: Locale) -> Option<ReportNotification> {
    let lines = report_lines(report, locale);
    if lines.is_empty() {
        return None;
    }
    let updated = report.updated.len();
    let failed = report.failed.len();
    let has_project_failures = !report.project_failures.is_empty();
    let tone = if failed > 0 && updated == 0 {
        NoticeTone::Error
    } else if !report_needs_attention(report) && updated > 0 {
        NoticeTone::Success
    } else {
        NoticeTone::Warning
    };
    Some(ReportNotification {
        tone,
        message: lines.join("
"),
        pinned: has_project_failures,
        action_label_key: if has_project_failures {
            Some("mySkills.handleProjectCopies")
        } else {
            None
        },
    })
}

/// `updates.rs skill_update_in_flight`。
pub fn skill_update_in_flight(
    skill: &SkillRecord,
    busy: Option<&str>,
    updating_batch: &BTreeSet<String>,
) -> bool {
    let Some(busy) = busy else {
        return false;
    };
    if busy == "update_all" || busy == "batch_update" || busy == skill.name {
        return updating_batch.contains(&skill.name);
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettledUpdateOutcome {
    Updated,
    Removed,
    IdentityChanged,
    Unchanged,
}

impl SettledUpdateOutcome {
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    fn parse(text: &str) -> Option<Self> {
        match text {
            "updated" => Some(Self::Updated),
            "removed" => Some(Self::Removed),
            "identity_changed" => Some(Self::IdentityChanged),
            "unchanged" => Some(Self::Unchanged),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct SettledUpdate {
    pub name: String,
    pub outcome: SettledUpdateOutcome,
}

/// 解析 updateSkills 回调的单项结果；缺省或未知结果保守按 unchanged 处理。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_settled_update_event(value: &Value) -> Option<SettledUpdate> {
    let name = value.get("name").and_then(Value::as_str)?;
    if name.is_empty() {
        return None;
    }
    let outcome = value
        .get("outcome")
        .and_then(Value::as_str)
        .and_then(SettledUpdateOutcome::parse)
        .unwrap_or(SettledUpdateOutcome::Unchanged);
    Some(SettledUpdate { name: name.to_string(), outcome })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpstreamProblemKind {
    Removed,
    IdentityChanged,
}

/// 结合本批已落定的即时结果与快照里的上游状态，计算卡面/抽屉的阻塞问题牌。
pub fn effective_upstream_problem(
    skill: &SkillRecord,
    settled_updates: Option<&BTreeMap<String, SettledUpdateOutcome>>,
) -> Option<UpstreamProblemKind> {
    if skill.skill_type == SkillType::Local {
        return None;
    }
    if let Some(settled) = settled_updates.and_then(|map| map.get(&skill.name)) {
        match settled {
            SettledUpdateOutcome::Removed => return Some(UpstreamProblemKind::Removed),
            SettledUpdateOutcome::IdentityChanged => {
                return Some(UpstreamProblemKind::IdentityChanged)
            }
            _ => {}
        }
    }
    match &skill.upstream_change {
        Some(UpstreamChange::Removed) => Some(UpstreamProblemKind::Removed),
        Some(UpstreamChange::IdentityChanged { .. }) => Some(UpstreamProblemKind::IdentityChanged),
        _ => None,
    }
}

/// 是否展示单卡/抽屉的更新按钮。
pub fn show_skill_update_action(
    skill: &SkillRecord,
    settled_updates: Option<&BTreeMap<String, SettledUpdateOutcome>>,
) -> bool {
    if skill.skill_type == SkillType::Local {
        return false;
    }
    if effective_upstream_problem(skill, settled_updates).is_some() {
        return false;
    }
    if settled_updates.and_then(|map| map.get(&skill.name))
        == Some(&SettledUpdateOutcome::Updated)
    {
        return false;
    }
    skill.update_available
}

/// `updates.rs arm_batch_update` 的准入判定。
pub fn can_arm_batch(names: &[String], busy: Option<&str>) -> bool {
    !names.is_empty() && busy.is_none()
}

/// `updates.rs BACKGROUND_CHECK_INTERVAL`：两次后台检查的最小间隔。
pub const BACKGROUND_CHECK_INTERVAL_MS: i64 = 30 * 60 * 1000;

/// `updates.rs maybe_check_updates`。
pub fn should_background_check(
    skills: &[SkillRecord],
    last_check_at: Option<i64>,
    now_ms: i64,
    busy: Option<&str>,
) -> bool {
    let has_upstream = skills.iter().any(|skill| skill.skill_type != SkillType::Local);
    let due = last_check_at.is_none_or(|last| now_ms - last >= BACKGROUND_CHECK_INTERVAL_MS);
    has_upstream && due && busy.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_with_success() -> UpdateReport {
        UpdateReport {
            updated: vec![UpdateResult { name: "a".into(), ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn report_lines_and_notification_cover_success_and_failure() {
        let success = report_with_success();
        assert!(!report_needs_attention(&success));
        let lines = report_lines(&success, Locale::En);
        assert_eq!(lines.len(), 1);
        let notice = report_notification(&success, Locale::En).expect("notice");
        assert_eq!(notice.tone, NoticeTone::Success);
        assert!(!notice.pinned);
        assert!(report_notification(&UpdateReport::default(), Locale::En).is_none());

        let failure = UpdateReport {
            failed: vec![UpdateFailure { name: "x".into(), error: "boom".into() }],
            project_failures: vec!["p".into()],
            ..Default::default()
        };
        assert!(report_needs_attention(&failure));
        let notice = report_notification(&failure, Locale::En).expect("notice");
        assert_eq!(notice.tone, NoticeTone::Error);
        assert!(notice.pinned);
        assert!(notice.message.contains("x: boom"));
        assert_eq!(notice.action_label_key, Some("mySkills.handleProjectCopies"));
    }

    #[test]
    fn settled_events_and_update_action_logic() {
        let event = parse_settled_update_event(&serde_json::json!({ "name": "a", "outcome": "removed" }));
        assert_eq!(event.unwrap().outcome, SettledUpdateOutcome::Removed);
        assert!(parse_settled_update_event(&serde_json::json!({ "name": "" })).is_none());
        let fallback = parse_settled_update_event(&serde_json::json!({ "name": "a" }));
        assert_eq!(fallback.unwrap().outcome, SettledUpdateOutcome::Unchanged);

        let mut skill = SkillRecord {
            name: "a".into(),
            update_available: true,
            ..Default::default()
        };
        assert!(show_skill_update_action(&skill, None));
        let mut settled = BTreeMap::new();
        settled.insert("a".to_string(), SettledUpdateOutcome::Updated);
        assert!(!show_skill_update_action(&skill, Some(&settled)));
        skill.upstream_change = Some(UpstreamChange::Removed);
        assert_eq!(effective_upstream_problem(&skill, None), Some(UpstreamProblemKind::Removed));
    }

    #[test]
    fn in_flight_arm_batch_and_background_check() {
        let skill = SkillRecord { name: "a".into(), ..Default::default() };
        let batch: BTreeSet<String> = ["a".to_string()].into_iter().collect();
        assert!(skill_update_in_flight(&skill, Some("update_all"), &batch));
        assert!(!skill_update_in_flight(&skill, None, &batch));
        assert!(!skill_update_in_flight(&skill, Some("other"), &batch));
        assert!(can_arm_batch(&["a".to_string()], None));
        assert!(!can_arm_batch(&[], None));
        assert!(!can_arm_batch(&["a".to_string()], Some("busy")));

        let upstream = vec![SkillRecord { skill_type: SkillType::Hub, ..Default::default() }];
        assert!(should_background_check(&upstream, None, 0, None));
        assert!(!should_background_check(&upstream, Some(0), 1000, None));
        assert!(should_background_check(&upstream, Some(0), BACKGROUND_CHECK_INTERVAL_MS, None));
        assert!(!should_background_check(&upstream, None, 0, Some("busy")));
    }
}
