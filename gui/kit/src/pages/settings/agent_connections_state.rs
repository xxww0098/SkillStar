//! 设置「智能体」分区。

use std::collections::BTreeMap;

use serde_json::Value;

use crate::i18n::{tf, Locale};

pub const VISIBLE_AGENTS: usize = 10;
pub const SKIP_UNMANAGED_REAL_DIRECTORY: &str = "unmanaged_real_directory";
pub const SKIP_FOREIGN_LINK: &str = "foreign_link";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentProfileDto {
    pub id: String,
    pub display_name: String,
    pub icon: String,
    pub global_skills_dir: String,
    pub project_skills_rel: String,
    pub installed: bool,
    pub enabled: bool,
    pub synced_count: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedStateDto {
    pub active_skill_names: Vec<String>,
    pub suspended_skill_names: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedSkipDto {
    pub skill_name: String,
    pub code: String,
    pub path: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedFailureDto {
    pub skill_name: String,
    pub error: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ManagedAction {
    #[default]
    Paused,
    Restored,
}

impl ManagedAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::Restored => "restored",
        }
    }

    pub fn parse(value: &str) -> Self {
        if value == "restored" { Self::Restored } else { Self::Paused }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedReportDto {
    pub action: ManagedAction,
    pub state: ManagedStateDto,
    pub succeeded: Vec<String>,
    pub skipped: Vec<ManagedSkipDto>,
    pub failed: Vec<ManagedFailureDto>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentFilter {
    #[default]
    All,
    Enabled,
    Disabled,
}

impl AgentFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "enabled" => Self::Enabled,
            "disabled" => Self::Disabled,
            _ => Self::All,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeployMode {
    #[default]
    Symlink,
    Copy,
}

impl DeployMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Symlink => "symlink",
            Self::Copy => "copy",
        }
    }

    pub fn parse(value: &str) -> Self {
        if value == "copy" { Self::Copy } else { Self::Symlink }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeployModesDto {
    pub default_mode: DeployMode,
    pub overrides: BTreeMap<String, DeployMode>,
    pub disallow_junction: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReconcileModeReportDto {
    pub updated: u32,
    pub skipped_modified: u32,
    pub skipped_foreign: u32,
    pub failures: Vec<String>,
}

fn str_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

/// `asProfiles`：宽松 JSON → AgentProfileDto 列表。
pub fn as_profiles(value: &Value) -> Vec<AgentProfileDto> {
    let Some(rows) = value.as_array() else { return Vec::new() };
    rows.iter()
        .map(|item| AgentProfileDto {
            id: str_of(item.get("id")),
            display_name: str_of(item.get("display_name")),
            icon: str_of(item.get("icon")),
            global_skills_dir: str_of(item.get("global_skills_dir")),
            project_skills_rel: str_of(item.get("project_skills_rel")),
            installed: item.get("installed").and_then(Value::as_bool).unwrap_or(false),
            enabled: item.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            synced_count: item.get("synced_count").and_then(Value::as_f64).unwrap_or(0.0),
        })
        .collect()
}

pub fn as_managed_state(value: &Value) -> ManagedStateDto {
    ManagedStateDto {
        active_skill_names: string_list(value.get("active_skill_names")),
        suspended_skill_names: string_list(value.get("suspended_skill_names")),
    }
}

pub fn as_managed_report(value: &Value) -> ManagedReportDto {
    let skipped = value
        .get("skipped")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| ManagedSkipDto {
                    skill_name: str_of(row.get("skill_name")),
                    code: str_of(row.get("code")),
                    path: str_of(row.get("path")),
                    reason: str_of(row.get("reason")),
                })
                .collect()
        })
        .unwrap_or_default();
    let failed = value
        .get("failed")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| ManagedFailureDto {
                    skill_name: str_of(row.get("skill_name")),
                    error: str_of(row.get("error")),
                })
                .collect()
        })
        .unwrap_or_default();
    ManagedReportDto {
        action: ManagedAction::parse(value.get("action").and_then(Value::as_str).unwrap_or("")),
        state: value.get("state").map(as_managed_state).unwrap_or_default(),
        succeeded: string_list(value.get("succeeded")),
        skipped,
        failed,
    }
}

/// `managedTargetKeyOf`：去空白、斜杠归一、去尾斜杠。
pub fn managed_target_key_of(path: &str) -> String {
    path.trim().replace('\\', "/").trim_end_matches('/').to_string()
}

pub fn has_global_skills(profile: &AgentProfileDto) -> bool {
    !profile.global_skills_dir.is_empty()
}

/// `matchedAgents`：enabled 优先，query 匹配 display_name / id，再按 filter 过滤。
pub fn matched_agents(profiles: &[AgentProfileDto], query: &str, filter: AgentFilter) -> Vec<AgentProfileDto> {
    let mut ordered = profiles.to_vec();
    ordered.sort_by_key(|profile| !profile.enabled);
    let needle = query.trim().to_lowercase();
    let mut searched: Vec<AgentProfileDto> = if needle.is_empty() {
        ordered
    } else {
        ordered
            .into_iter()
            .filter(|profile| {
                profile.display_name.to_lowercase().contains(&needle)
                    || profile.id.to_lowercase().contains(&needle)
            })
            .collect()
    };
    searched.retain(|profile| match filter {
        AgentFilter::Enabled => profile.enabled,
        AgentFilter::Disabled => !profile.enabled,
        AgentFilter::All => true,
    });
    searched
}

/// `statusCounts`：[searched, enabled, disabled]。
pub fn status_counts(profiles: &[AgentProfileDto], query: &str) -> [usize; 3] {
    let needle = query.trim().to_lowercase();
    let searched: Vec<&AgentProfileDto> = profiles
        .iter()
        .filter(|profile| {
            needle.is_empty()
                || profile.display_name.to_lowercase().contains(&needle)
                || profile.id.to_lowercase().contains(&needle)
        })
        .collect();
    let enabled = searched.iter().filter(|profile| profile.enabled).count();
    [searched.len(), enabled, searched.len() - enabled]
}

pub fn home_prefix(path: &str, home: &str) -> String {
    if !home.is_empty() && path.starts_with(home) {
        format!("~{}", &path[home.len()..])
    } else {
        path.to_string()
    }
}

/// `displayPaths`：主目录 + （codex 专属）legacy `.agents/skills` 次行。
pub fn display_paths(profile: &AgentProfileDto, home: &str) -> Vec<String> {
    let primary = home_prefix(profile.global_skills_dir.trim(), home);
    if primary.is_empty() {
        return Vec::new();
    }
    if profile.id != "codex" {
        return vec![primary];
    }
    let legacy = home_prefix(&format!("{home}/.agents/skills"), home);
    if primary.to_lowercase() == legacy.to_lowercase() {
        vec![primary]
    } else {
        vec![primary, legacy]
    }
}

/// `sharedNames`：同 global 目录（归一后相等）的其它 profile display_name。
pub fn shared_names(profiles: &[AgentProfileDto], profile: &AgentProfileDto) -> Vec<String> {
    if !has_global_skills(profile) {
        return Vec::new();
    }
    let key = managed_target_key_of(&profile.global_skills_dir);
    profiles
        .iter()
        .filter(|candidate| {
            candidate.id != profile.id
                && has_global_skills(candidate)
                && managed_target_key_of(&candidate.global_skills_dir) == key
        })
        .map(|candidate| candidate.display_name.clone())
        .collect()
}

/// `sharedNamesByDir`：按归一目录 key 分组 display_name（空目录跳过）。
pub fn shared_names_by_dir(list: &[AgentProfileDto]) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for item in list {
        if !has_global_skills(item) {
            continue;
        }
        let key = managed_target_key_of(&item.global_skills_dir);
        map.entry(key).or_default().push(item.display_name.clone());
    }
    map
}

/// `visibleAgentRows`：过滤态全显，否则仅前 VISIBLE_AGENTS 行并返回 hidden 数。
pub fn visible_agent_rows(
    profiles: &[AgentProfileDto],
    query: &str,
    filter: AgentFilter,
    show_all: bool,
) -> (Vec<AgentProfileDto>, usize) {
    let matched = matched_agents(profiles, query, filter);
    let filter_active = !query.trim().is_empty() || filter != AgentFilter::All;
    let hidden = if filter_active { 0 } else { matched.len().saturating_sub(VISIBLE_AGENTS) };
    let shown = if filter_active || show_all { matched.len() } else { VISIBLE_AGENTS.min(matched.len()) };
    (matched[..shown].to_vec(), hidden)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeTone {
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentNotice {
    pub tone: NoticeTone,
    pub text: String,
    pub open_path: Option<String>,
}

/// `noticeFromReport`：把托管技能切换报告折成一条 toast 文案。
pub fn notice_from_report(locale: Locale, name: &str, report: &ManagedReportDto) -> AgentNotice {
    let failed = report.failed.len();
    let skipped = report.skipped.len();
    let total = report.succeeded.len() + skipped + failed;
    let paused = report.action == ManagedAction::Paused;
    let total_s = total.to_string();
    let failed_s = failed.to_string();
    let skipped_s = skipped.to_string();

    let mut details: Vec<String> = report
        .failed
        .iter()
        .take(3)
        .map(|failure| format!("{}: {}", failure.skill_name, failure.error))
        .collect();
    let hidden_failures = failed.saturating_sub(3);
    if hidden_failures > 0 {
        let count = hidden_failures.to_string();
        details.push(tf(locale, "settings.managedSkillsMoreFailures", &[("count", &count)]));
    }
    for skip in report.skipped.iter().take(3) {
        if skip.code == SKIP_UNMANAGED_REAL_DIRECTORY {
            details.push(tf(
                locale,
                "skillToggle.skipUnmanagedDirItem",
                &[("name", &skip.skill_name), ("path", &skip.path)],
            ));
        } else if skip.code == SKIP_FOREIGN_LINK {
            details.push(tf(
                locale,
                "skillToggle.skipForeignLinkItem",
                &[("name", &skip.skill_name), ("path", &skip.path)],
            ));
        } else if skip.reason.is_empty() {
            details.push(skip.skill_name.clone());
        } else {
            details.push(format!("{}: {}", skip.skill_name, skip.reason));
        }
    }
    let hidden_skips = skipped.saturating_sub(3);
    if hidden_skips > 0 {
        let count = hidden_skips.to_string();
        details.push(tf(locale, "settings.managedSkillsMoreSkipped", &[("count", &count)]));
    }
    let open_path = report
        .skipped
        .iter()
        .find(|skip| !skip.path.trim().is_empty())
        .map(|skip| skip.path.clone());

    let (tone, head) = if failed > 0 {
        let key = if paused && skipped > 0 {
            "settings.managedSkillsPausePartialMixed"
        } else if paused {
            "settings.managedSkillsPausePartialFailed"
        } else if skipped > 0 {
            "settings.managedSkillsRestorePartialMixed"
        } else {
            "settings.managedSkillsRestorePartialFailed"
        };
        (
            NoticeTone::Error,
            tf(
                locale,
                key,
                &[("failed", &failed_s), ("skipped", &skipped_s), ("total", &total_s)],
            ),
        )
    } else if skipped > 0 {
        let key = if paused {
            "settings.managedSkillsPausePartialSkipped"
        } else {
            "settings.managedSkillsRestorePartialSkipped"
        };
        (NoticeTone::Warning, tf(locale, key, &[("skipped", &skipped_s), ("total", &total_s)]))
    } else {
        let key = if paused {
            "settings.managedSkillsPaused"
        } else {
            "settings.managedSkillsRestored"
        };
        let count = report.succeeded.len().to_string();
        (NoticeTone::Success, tf(locale, key, &[("count", &count), ("name", name)]))
    };
    let text = if details.is_empty() { head } else { format!("{head} · {}", details.join(" · ")) };
    AgentNotice { tone, text, open_path }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile(id: &str, name: &str, enabled: bool, dir: &str) -> AgentProfileDto {
        AgentProfileDto {
            id: id.into(),
            display_name: name.into(),
            enabled,
            global_skills_dir: dir.into(),
            ..Default::default()
        }
    }

    #[test]
    fn matched_agents_orders_enabled_first_and_filters() {
        let profiles = vec![
            profile("b", "Beta", false, "/x"),
            profile("a", "Alpha", true, "/y"),
        ];
        let all = matched_agents(&profiles, "", AgentFilter::All);
        assert_eq!(all[0].id, "a");
        assert_eq!(matched_agents(&profiles, "beta", AgentFilter::All).len(), 1);
        assert_eq!(matched_agents(&profiles, "", AgentFilter::Enabled).len(), 1);
        assert_eq!(matched_agents(&profiles, "", AgentFilter::Disabled)[0].id, "b");
        assert_eq!(status_counts(&profiles, ""), [2, 1, 1]);
        assert_eq!(status_counts(&profiles, "alpha"), [1, 1, 0]);
    }

    #[test]
    fn display_paths_and_shared_names_follow_the_ts_helpers() {
        let codex = profile("codex", "Codex", true, " /home/u/.agents/skills ");
        assert_eq!(display_paths(&codex, "/home/u"), vec!["~/.agents/skills"]);
        let codex2 = profile("codex", "Codex", true, "/home/u/.codex/skills");
        assert_eq!(
            display_paths(&codex2, "/home/u"),
            vec!["~/.codex/skills", "~/.agents/skills"]
        );
        let other = profile("x", "X", true, "/home/u/.codex/skills/");
        let group = vec![codex2.clone(), other.clone()];
        assert_eq!(shared_names(&group, &codex2), vec!["X"]);
        let map = shared_names_by_dir(&group);
        assert_eq!(map.get("/home/u/.codex/skills").map(Vec::len), Some(2));
        assert_eq!(managed_target_key_of(" a\\b// "), "a/b");
        assert_eq!(home_prefix("/home/u/x", "/home/u"), "~/x");
    }

    #[test]
    fn notice_from_report_success_and_failure_shapes() {
        let ok = ManagedReportDto {
            action: ManagedAction::Paused,
            succeeded: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        let notice = notice_from_report(Locale::En, "Claude", &ok);
        assert_eq!(notice.tone, NoticeTone::Success);
        assert!(notice.text.contains("Claude"));
        assert!(notice.open_path.is_none());
        let bad = ManagedReportDto {
            action: ManagedAction::Restored,
            failed: vec![ManagedFailureDto { skill_name: "s".into(), error: "boom".into() }],
            skipped: vec![ManagedSkipDto { skill_name: "t".into(), code: SKIP_FOREIGN_LINK.into(), path: "/p".into(), reason: String::new() }],
            ..Default::default()
        };
        let notice = notice_from_report(Locale::En, "Claude", &bad);
        assert_eq!(notice.tone, NoticeTone::Error);
        assert_eq!(notice.open_path.as_deref(), Some("/p"));
        assert!(notice.text.contains(" · "));
    }

    #[test]
    fn as_profiles_and_managed_report_parse_lenient_json() {
        let profiles = as_profiles(&json!([{ "id": "a", "display_name": "A", "enabled": true, "synced_count": 3 }]));
        assert_eq!(profiles[0].id, "a");
        assert_eq!(profiles[0].synced_count, 3.0);
        let report = as_managed_report(&json!({ "action": "restored", "succeeded": ["s"], "failed": [{ "skill_name": "f", "error": "e" }] }));
        assert_eq!(report.action, ManagedAction::Restored);
        assert_eq!(report.failed[0].error, "e");
    }
}
