//! 详情抽屉的事实与开关纯逻辑。

use crate::i18n::{t, tf, Locale};
use crate::pages::my_skills::filters::{SkillRecord, UpstreamChange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Link,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceValue {
    pub kind: SourceKind,
    pub value: String,
}

fn nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

fn is_http(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn normalize_source(value: &str) -> String {
    let mut v = value.trim().to_string();
    while v.ends_with('/') {
        v.pop();
    }
    while v.ends_with(".git") {
        v.truncate(v.len() - 4);
    }
    for prefix in ["https://", "http://", "ssh://", "git@"] {
        while v.starts_with(prefix) {
            v = v[prefix.len()..].to_string();
        }
    }
    v.replace(':', "/").to_lowercase()
}

fn covers(url: &str, source: &str) -> bool {
    let u = normalize_source(url);
    let s = normalize_source(source);
    if s.is_empty() {
        return false;
    }
    u == s || u.ends_with(&format!("/{s}")) || u.contains(&format!("/{s}/"))
}

/// `detail_facts.rs source_values`：HTTP(S) 地址在前，来源未被地址覆盖时再列。
pub fn source_values(git_url: &str, source: Option<&str>, name: &str) -> Vec<SourceValue> {
    let mut out = Vec::new();
    if let Some(git) = nonempty(git_url) {
        out.push(SourceValue {
            kind: if is_http(&git) { SourceKind::Link } else { SourceKind::Text },
            value: git,
        });
    }
    if let Some(extra) = source.and_then(nonempty)
        && extra != name
    {
        let covered = out.iter().any(|line| covers(&line.value, &extra));
        if !covered {
            out.push(SourceValue {
                kind: if is_http(&extra) { SourceKind::Link } else { SourceKind::Text },
                value: extra,
            });
        }
    }
    out
}

/// `detail_facts.rs shown_author`：作者已内含在某条来源里时不重复出现。
pub fn shown_author(author: Option<&str>, lines: &[SourceValue]) -> Option<String> {
    let raw = nonempty(author?)?;
    let handle = raw.trim_start_matches('@');
    if handle.is_empty() {
        return None;
    }
    let covered = lines
        .iter()
        .any(|line| covers(&line.value, &raw) || covers(&line.value, handle));
    if covered { None } else { Some(raw) }
}

/// `detail_facts.rs format_updated`：本地分钟精度；解析不了的原样保留。
pub fn format_updated(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match chrono::DateTime::parse_from_rfc3339(trimmed) {
        Ok(datetime) => Some(
            datetime
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string(),
        ),
        Err(_) => Some(trimmed.to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpstreamNote {
    Removed { source: String, folder: String },
    Renamed { from: String, to: String },
    LocalEdits { baseline_missing: bool },
}

fn display_source(skill: &SkillRecord) -> String {
    if let Some(source) = skill.source.as_deref().and_then(nonempty)
        && source != skill.name
    {
        return source;
    }
    nonempty(&skill.git_url).unwrap_or_default()
}

/// `detail_facts.rs upstream_note`。
pub fn upstream_note_of(skill: &SkillRecord, baseline_missing: bool) -> Option<UpstreamNote> {
    let change = skill.upstream_change.as_ref()?;
    Some(match change {
        UpstreamChange::Removed => UpstreamNote::Removed {
            source: display_source(skill),
            folder: skill.name.clone(),
        },
        UpstreamChange::IdentityChanged { upstream_name } => UpstreamNote::Renamed {
            from: skill.name.clone(),
            to: upstream_name.clone(),
        },
        UpstreamChange::LocalChanges { .. } => {
            UpstreamNote::LocalEdits { baseline_missing }
        }
    })
}

/// `detail_facts.rs wrap_long_token`：标点后插零宽断行点。
pub fn wrap_long_token(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        out.push(ch);
        if matches!(ch, '/' | '.' | '-' | '_') {
            out.push('\u{200b}');
        }
    }
    out
}

/// `chrome/detail.rs profile_is_linked`：链接按 id 或显示名匹配。
pub fn profile_is_linked(agent_id: &str, display_name: &str, links: &[String]) -> bool {
    links.iter().any(|link| link == agent_id || link == display_name)
}

/// `commands.rs master_switch_enable`。
pub fn master_switch_enable(pairs: &[(String, bool)]) -> Option<bool> {
    if pairs.is_empty() {
        return None;
    }
    Some(pairs.iter().any(|(_, linked)| !linked))
}

/// `commands.rs master_switch_agent_ids`：只动还没到位的行。
pub fn master_switch_agent_ids(pairs: &[(String, bool)], enable: bool) -> Vec<String> {
    pairs
        .iter()
        .filter(|(_, linked)| *linked != enable)
        .map(|(id, _)| id.clone())
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentLinkReport {
    pub total: usize,
    pub failed: usize,
    pub skipped: usize,
    pub canonical: usize,
}

/// `commands.rs toggle_listed_agents` 的通知组装。
pub fn batch_link_notice(locale: Locale, report: &AgentLinkReport) -> Option<String> {
    let total = report.total.to_string();
    if report.failed == 0 && report.skipped == 0 {
        if report.canonical == report.total && report.total > 0 {
            return Some(t(locale, "skillToggle.servedByCanonicalRoot").to_string());
        }
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if report.failed > 0 {
        let failed = report.failed.to_string();
        parts.push(tf(
            locale,
            "skillCards.batchTogglePartialFailed",
            &[("failed", &failed), ("total", &total)],
        ));
    }
    if report.skipped > 0 {
        let skipped = report.skipped.to_string();
        parts.push(tf(
            locale,
            "skillCards.batchTogglePartialSkipped",
            &[("skipped", &skipped), ("total", &total)],
        ));
    }
    Some(parts.join("\n"))
}

/// `skill_card/mod.rs toggle_skip_message`。
pub fn toggle_skip_message(locale: Locale, name: &str, code: &str, path: &str) -> String {
    if code == "canonical_root_agent" {
        return t(locale, "skillToggle.servedByCanonicalRoot").to_string();
    }
    if code == "modified_agent_copy" {
        return tf(locale, "skillToggle.skipModifiedCopyItem", &[("name", name), ("path", path)]);
    }
    if code == "foreign_link" {
        return tf(locale, "skillToggle.skipForeignLinkItem", &[("name", name), ("path", path)]);
    }
    tf(locale, "skillToggle.skipUnmanagedDirItem", &[("name", name), ("path", path)])
}

/// `detail_drawer.rs description_source`：原文描述优先。
pub fn description_source(skill: &SkillRecord) -> Option<String> {
    if let Some(raw) = nonempty(&skill.description) {
        return Some(raw);
    }
    skill
        .localized_description
        .as_deref()
        .and_then(nonempty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::my_skills::filters::SkillType;

    #[test]
    fn source_values_and_author_dedupe_and_cover() {
        let lines = source_values("https://github.com/a/b", Some("a/b"), "skill");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].kind, SourceKind::Link);
        let lines = source_values("", Some("git@github.com:a/b.git"), "skill");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].kind, SourceKind::Text);
        assert_eq!(shown_author(Some("@ann"), &lines), Some("@ann".to_string()));
        let covered = source_values("https://github.com/ann/repo", None, "s");
        assert_eq!(shown_author(Some("ann"), &covered), None);
    }

    #[test]
    fn updated_format_and_upstream_notes() {
        assert_eq!(format_updated("  "), None);
        assert_eq!(format_updated("not-a-date"), Some("not-a-date".to_string()));
        assert!(format_updated("2026-01-02T03:04:05Z").is_some());
        let mut skill = SkillRecord { name: "alpha".into(), ..Default::default() };
        skill.upstream_change = Some(UpstreamChange::Removed);
        skill.source = Some("src".into());
        assert_eq!(
            upstream_note_of(&skill, false),
            Some(UpstreamNote::Removed { source: "src".into(), folder: "alpha".into() })
        );
        skill.upstream_change = Some(UpstreamChange::IdentityChanged { upstream_name: "b".into() });
        assert_eq!(
            upstream_note_of(&skill, false),
            Some(UpstreamNote::Renamed { from: "alpha".into(), to: "b".into() })
        );
    }

    #[test]
    fn wrap_token_inserts_zwsp_and_link_helpers() {
        assert!(wrap_long_token("a/b").contains('\u{200b}'));
        assert!(profile_is_linked("a", "A", &["A".to_string()]));
        assert_eq!(master_switch_enable(&[]), None);
        assert_eq!(master_switch_enable(&[("a".into(), true)]), Some(false));
        assert_eq!(
            master_switch_agent_ids(&[("a".into(), true), ("b".into(), false)], true),
            vec!["b".to_string()]
        );
    }

    #[test]
    fn notices_and_description_source() {
        let report = AgentLinkReport { total: 2, failed: 1, skipped: 0, canonical: 0 };
        assert!(batch_link_notice(Locale::En, &report).unwrap().contains("1"));
        let all_canonical = AgentLinkReport { total: 2, canonical: 2, ..Default::default() };
        assert!(batch_link_notice(Locale::En, &all_canonical).is_some());
        assert!(toggle_skip_message(Locale::En, "n", "foreign_link", "/p").contains("/p"));
        let skill = SkillRecord { description: " d ".into(), ..Default::default() };
        assert_eq!(description_source(&skill), Some("d".to_string()));
        let local = SkillRecord { skill_type: SkillType::Local, ..Default::default() };
        assert_eq!(upstream_note_of(&local, false), None);
    }
}
