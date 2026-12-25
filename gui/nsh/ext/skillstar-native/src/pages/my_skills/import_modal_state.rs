//! 载荷 DTO、进度键、Git 错误文案、
//! 源名与分享远端标签。

use std::collections::BTreeSet;

use crate::i18n::{t, Locale};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/import_modal_state.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub struct GitProgressEvent {
    pub phase: String,
    pub stage: Option<String>,
    pub skill: Option<String>,
    pub repository: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillRow {
    pub id: String,
    pub folder_path: String,
    pub description: String,
    pub already_installed: bool,
    pub installable: bool,
    pub internal: bool,
    pub frontmatter_issues: Vec<String>,
    pub yaml_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanView {
    pub short: String,
    pub repo_url: String,
    pub skills: Vec<SkillRow>,
    pub plugin: bool,
    pub cache_hit: bool,
    pub cached_at: Option<String>,
    pub preselected_skills: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareSkill {
    pub n: String,
    pub u: String,
    pub c: Option<String>,
    pub p: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareView {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub skills: Vec<ShareSkill>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareSkipped {
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareOutcome {
    pub requested: u32,
    pub existing: Vec<String>,
    pub installed: Vec<String>,
    pub skipped: Vec<ShareSkipped>,
    pub deck_created: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditEntry {
    pub name: String,
    pub result: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditRow {
    pub skill: String,
    pub audits: Vec<AuditEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Input,
    Scanning,
    Select,
    Installing,
    Completed,
    Failed,
    SharePreview,
    ShareInstalling,
    Pack,
}

impl Phase {
#[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Scanning => "scanning",
            Self::Select => "select",
            Self::Installing => "installing",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::SharePreview => "sharePreview",
            Self::ShareInstalling => "shareInstalling",
            Self::Pack => "pack",
        }
    }
}

/// `progressKey`：Preparing/Cancelled 先行，Running 里只有 Discovering 与
/// Materializing/Deploying 有专属文案，其余 gitRunning。
pub fn progress_key(phase: &str, stage: Option<&str>) -> &'static str {
    if phase == "preparing" {
        return "githubImportModal.gitPreparing";
    }
    if phase == "cancelled" {
        return "githubImportModal.gitCancelled";
    }
    if phase == "running" {
        if stage == Some("discovering") {
            return "githubImportModal.discovering";
        }
        if stage == Some("materializing") || stage == Some("deploying") {
            return "githubImportModal.materializing";
        }
    }
    "githubImportModal.gitRunning"
}

/// `gitErrorMessage`：已知传输码换可行动文案，其余原样透传。
pub fn git_error_message(locale: Locale, raw: &str) -> String {
    let table = [
        ("token_expired:", "mySkills.gitTokenExpired"),
        ("not_authenticated:", "mySkills.gitNotAuthenticated"),
        ("credential_unavailable:", "mySkills.gitCredentialUnavailable"),
        ("unauthorized:", "mySkills.gitUnauthorized"),
        ("app_not_installed:", "mySkills.gitAppNotInstalled"),
        ("network:", "mySkills.gitNetwork"),
        ("cancelled:", "mySkills.gitCancelled"),
        ("unsafe_remote:", "mySkills.gitUnsafeRemote"),
    ];
    for (marker, key) in table {
        if raw.contains(marker) {
            return t(locale, key).to_string();
        }
    }
    raw.to_string()
}

/// `deckNameFromSource`：去尾斜杠与 .git 后的最后一段。
pub fn deck_name_from_source(source: &str) -> String {
    let mut text = source.trim();
    while text.ends_with('/') {
        text = &text[..text.len() - 1];
    }
    if let Some(stripped) = text.strip_suffix(".git") {
        text = stripped;
    }
    text.rsplit('/').next().unwrap_or(text).to_string()
}

/// `shareRemoteLabel`：仅 https/ssh/scp-like 远端可标；标签 host/owner-repo。
pub fn share_remote_label(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_lowercase();
    let scp_like = !lower.contains("://") && trimmed.contains('@') && trimmed.contains(':');
    if !lower.starts_with("https://") && !lower.starts_with("ssh://") && !scp_like {
        return None;
    }
    let (authority, rest) = if scp_like {
        let at = trimmed.find('@')?;
        let colon = trimmed[at + 1..].find(':')? + at + 1;
        (&trimmed[..colon], &trimmed[colon + 1..])
    } else {
        let after = &trimmed[trimmed.find("://")? + 3..];
        match after.find(['/', '?', '#']) {
            Some(cut) => (&after[..cut], &after[cut..]),
            None => (after, ""),
        }
    };
    let host_no_user = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    let host = match host_no_user.rfind(':') {
        Some(colon)
            if host_no_user[colon + 1..]
                .chars()
                .all(|character| character.is_ascii_digit())
                && !host_no_user[colon + 1..].is_empty() =>
        {
            &host_no_user[..colon]
        }
        _ => host_no_user,
    };
    if host.is_empty() {
        return None;
    }
    let segments: Vec<String> = rest
        .split(['/', '?', '#'])
        .filter(|part| !part.is_empty())
        .map(|part| part.strip_suffix(".git").unwrap_or(part).to_string())
        .collect();
    if segments.len() < 2 {
        return None;
    }
    Some(format!(
        "{}/{}/{}",
        host.to_lowercase(),
        segments[segments.len() - 2],
        segments[segments.len() - 1]
    ))
}

/// 选择相过滤：query 对 id / description 小写包含。
pub fn filtered_skills(skills: &[SkillRow], query: &str) -> Vec<SkillRow> {
    let query = query.to_lowercase();
    skills
        .iter()
        .filter(|skill| {
            query.is_empty()
                || skill.id.to_lowercase().contains(&query)
                || skill.description.to_lowercase().contains(&query)
        })
        .cloned()
        .collect()
}

/// `scanWith` 成功后的预选集：explicit preselected（大小写不敏感、含
/// folderPath）优先，否则可批量且非 internal / 未安装。
pub fn preset_selection(scan: &ScanView) -> BTreeSet<String> {
    let explicit: BTreeSet<String> = scan
        .preselected_skills
        .iter()
        .map(|item| item.trim().to_lowercase())
        .filter(|item| !item.is_empty())
        .collect();
    let use_explicit = !explicit.is_empty();
    scan.skills
        .iter()
        .filter(|skill| {
            if !skill.installable {
                return false;
            }
            if use_explicit {
                explicit.contains(&skill.id.to_lowercase())
                    || explicit.contains(&skill.folder_path.to_lowercase())
            } else {
                !skill.internal && !skill.already_installed
            }
        })
        .map(|skill| skill.id.clone())
        .collect()
}

pub fn toggle_skill(selected: &mut BTreeSet<String>, id: &str) {
    if !selected.remove(id) {
        selected.insert(id.to_string());
    }
}

/// `toggleSelectAll`：fresh 优先，全选过时回退可安装集；allSelected 则全摘。
pub fn toggle_select_all(
    scan: &ScanView,
    filter_query: &str,
    selected: &mut BTreeSet<String>,
) {
    let filtered = filtered_skills(&scan.skills, filter_query);
    let fresh: Vec<&SkillRow> = filtered
        .iter()
        .filter(|skill| skill.installable && !skill.internal && !skill.already_installed)
        .collect();
    let selectable: Vec<&SkillRow> = if fresh.is_empty() {
        filtered
            .iter()
            .filter(|skill| skill.installable && !skill.internal)
            .collect()
    } else {
        fresh
    };
    if selectable.is_empty() {
        return;
    }
    let all_selected = selectable.iter().all(|skill| selected.contains(&skill.id));
    for skill in selectable {
        if all_selected {
            selected.remove(&skill.id);
        } else {
            selected.insert(skill.id.clone());
        }
    }
}

/// `selectAllInstallable`：全部可批量 id。
pub fn select_all_installable(scan: &ScanView) -> BTreeSet<String> {
    scan.skills
        .iter()
        .filter(|skill| skill.installable && !skill.internal)
        .map(|skill| skill.id.clone())
        .collect()
}

/// `installSelected` 的选中集：可安装且选中。
pub fn installable_picked<'a>(scan: &'a ScanView, selected: &BTreeSet<String>) -> Vec<&'a SkillRow> {
    scan.skills
        .iter()
        .filter(|skill| skill.installable && selected.contains(&skill.id))
        .collect()
}

/// `parseShare` 的已安装差集：原名回显、大小写不敏感去重。
pub fn share_existing_names(names: &[String], installed: &[String]) -> Vec<String> {
    let lower: BTreeSet<String> = installed
        .iter()
        .map(|name| name.trim().to_lowercase())
        .collect();
    let mut seen = BTreeSet::new();
    names
        .iter()
        .map(|name| name.trim())
        .filter(|name| {
            !name.is_empty() && lower.contains(&name.to_lowercase()) && seen.insert(name.to_lowercase())
        })
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_key_cases() {
        assert_eq!(progress_key("preparing", None), "githubImportModal.gitPreparing");
        assert_eq!(progress_key("cancelled", None), "githubImportModal.gitCancelled");
        assert_eq!(progress_key("running", Some("discovering")), "githubImportModal.discovering");
        assert_eq!(progress_key("running", Some("deploying")), "githubImportModal.materializing");
        assert_eq!(progress_key("running", Some("other")), "githubImportModal.gitRunning");
    }

    #[test]
    fn git_error_message_known_and_passthrough() {
        assert_ne!(git_error_message(Locale::En, "network: fail"), "network: fail");
        assert_eq!(git_error_message(Locale::En, "weird"), "weird");
        assert_eq!(deck_name_from_source(" https://x/o/repo.git/ "), "repo");
    }

    #[test]
    fn share_remote_label_formats_https_ssh_and_scp() {
        assert_eq!(share_remote_label("https://github.com/o/r.git"), Some("github.com/o/r".into()));
        assert_eq!(share_remote_label("ssh://git@github.com/o/r"), Some("github.com/o/r".into()));
        assert_eq!(share_remote_label("git@github.com:o/r.git"), Some("github.com/o/r".into()));
        assert_eq!(share_remote_label("https://github.com/o"), None);
        assert_eq!(share_remote_label("file:///tmp/r"), None);
    }

    fn row(id: &str, installable: bool, internal: bool, already: bool) -> SkillRow {
        SkillRow {
            id: id.into(),
            installable,
            internal,
            already_installed: already,
            ..Default::default()
        }
    }

    #[test]
    fn preset_selection_and_filtering() {
        let scan = ScanView {
            skills: vec![
                row("a", true, false, false),
                row("b", true, false, true),
                row("c", true, true, false),
                row("d", false, false, false),
            ],
            ..Default::default()
        };
        let preset = preset_selection(&scan);
        assert_eq!(preset.into_iter().collect::<Vec<_>>(), vec!["a".to_string()]);
        let explicit = ScanView {
            preselected_skills: vec!["D".into(), "b".into()],
            ..scan.clone()
        };
        assert_eq!(explicit.preselected_skills.len(), 2);
        assert!(preset_selection(&explicit).contains("b"));
        assert_eq!(filtered_skills(&scan.skills, "A").len(), 1);
    }

    #[test]
    fn selection_toggles_and_installable_picked() {
        let scan = ScanView {
            skills: vec![
                row("a", true, false, false),
                row("b", true, false, true),
                row("c", false, false, false),
            ],
            ..Default::default()
        };
        let mut selected = BTreeSet::new();
        toggle_skill(&mut selected, "a");
        assert!(selected.contains("a"));
        toggle_select_all(&scan, "", &mut selected);
        assert!(selected.is_empty());
        toggle_select_all(&scan, "", &mut selected);
        assert!(selected.contains("a") && !selected.contains("b"));
        let all = select_all_installable(&scan);
        assert_eq!(all, BTreeSet::from(["a".to_string(), "b".to_string()]));
        assert_eq!(installable_picked(&scan, &all).len(), 2);
    }

    #[test]
    fn share_existing_names_dedupes_case_insensitively() {
        let names = vec!["A".to_string(), "a".to_string(), " B ".to_string(), "".to_string()];
        let installed = vec!["a".to_string(), "b".to_string()];
        assert_eq!(share_existing_names(&names, &installed), vec!["A".to_string(), "B".to_string()]);
    }
}
