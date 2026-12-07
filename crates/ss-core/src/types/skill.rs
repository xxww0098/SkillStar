use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SkillCategory {
    Hot,
    Popular,
    Rising,
    New,
    None,
}

impl std::fmt::Display for SkillCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkillCategory::Hot => write!(f, "Hot"),
            SkillCategory::Popular => write!(f, "Popular"),
            SkillCategory::Rising => write!(f, "Rising"),
            SkillCategory::New => write!(f, "New"),
            SkillCategory::None => write!(f, ""),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SkillType {
    #[default]
    Hub,
    Local,
}

/// Something about a Skill's upstream that needs the user, found by an update
/// check or an update attempt.
///
/// `kind` is a tag so the shape can grow other upstream events later without
/// the UI having to guess from which optional fields are set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpstreamChange {
    /// The tracked source no longer ships the Skill at its installed path.
    Removed {
        /// Non-colliding `<name>.local` candidate, so the "keep a local copy"
        /// exit can be offered without another round trip.
        suggested_local_name: String,
        /// The Skill the source appears to have renamed or moved this one
        /// into, when one was found at the tracked revision.
        successor: Option<UpstreamSuccessor>,
    },
    /// Upstream changed the frontmatter `name`; the installed Skill was left
    /// as is and following the rename is the user's decision.
    IdentityChanged { upstream_name: String },
    /// An update is available but the canonical content no longer matches
    /// what SkillStar installed (`baseline_missing`: it was installed before
    /// SkillStar recorded baselines, or by another tool, so that cannot be
    /// proven). The background auto-updater leaves it alone; a manual update
    /// still overwrites it.
    LocalChanges { baseline_missing: bool },
}

/// Where a removed Skill went, as far as the tracked revision tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpstreamSuccessor {
    pub skill_id: String,
    /// Repository-relative folder at the tracked revision.
    pub folder_path: String,
    pub description: String,
    /// `git diff -M` similarity (0–100) of the two `SKILL.md` files, or `None`
    /// when the match came from an identical frontmatter `name` instead.
    pub similarity: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub localized_description: Option<String>,
    #[serde(default)]
    pub skill_type: SkillType,
    pub stars: u32,
    pub installed: bool,
    pub update_available: bool,
    /// What the tracked source did with this Skill since it was installed,
    /// when that is something other than an ordinary content update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream_change: Option<UpstreamChange>,
    pub last_updated: String,
    pub git_url: String,
    pub tree_hash: Option<String>,
    pub category: SkillCategory,
    pub author: Option<String>,
    pub topics: Vec<String>,
    pub agent_links: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
}

impl Skill {
    pub fn from_skills_sh(
        name: String,
        description: String,
        stars: u32,
        author: String,
        git_url: String,
    ) -> Self {
        let mut skill = Self {
            name,
            description,
            localized_description: None,
            skill_type: SkillType::Hub,
            stars,
            installed: false,
            update_available: false,
            upstream_change: None,
            last_updated: chrono::Utc::now().to_rfc3339(),
            git_url,
            tree_hash: None,
            category: SkillCategory::None,
            source: Some(author.clone()),
            author: Some(author),
            topics: Vec::new(),
            agent_links: Some(Vec::new()),
            rank: None,
            called: None,
        };
        skill.classify();
        skill
    }

    pub fn classify(&mut self) {
        if self.stars > 500 {
            self.category = SkillCategory::Hot;
        } else if self.stars > 100 {
            self.category = SkillCategory::Popular;
        } else if self.stars > 10 {
            self.category = SkillCategory::Rising;
        } else if self.stars > 0 {
            self.category = SkillCategory::New;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficialPublisher {
    pub name: String,
    pub repo: String,
    pub repo_count: u32,
    pub skill_count: u32,
    pub url: String,
}

pub fn extract_github_source_from_url(url: &str) -> Option<String> {
    let lower = url.to_lowercase();
    let prefix = "https://github.com/";
    if !lower.starts_with(prefix) {
        return None;
    }

    let rest = &url[prefix.len()..];
    let clean = rest.trim_end_matches(".git").trim_end_matches('/');
    if clean.contains('/') {
        Some(clean.to_string())
    } else {
        None
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SkillContent {
    pub name: String,
    pub description: Option<String>,
    pub triggers: Vec<String>,
    pub scopes: Vec<String>,
    #[serde(rename = "allowed-tools")]
    pub allowed_tools: Vec<String>,
    pub content: String,
}

#[derive(Debug, Default, Deserialize)]
struct YamlFrontmatter {
    description: Option<String>,
    triggers: Option<Vec<String>>,
    scopes: Option<Vec<String>>,
    #[serde(rename = "allowed-tools")]
    allowed_tools: Option<Vec<String>>,
}

/// Byte range of the YAML between two unindented delimiter lines in SKILL.md.
#[derive(Debug, PartialEq, Eq)]
pub enum SkillFrontmatter {
    Missing,
    Unterminated,
    Yaml(std::ops::Range<usize>),
}

#[must_use]
pub fn skill_frontmatter(content: &str) -> SkillFrontmatter {
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut lines = text.split_inclusive('\n');
    let Some(open) = lines.next().filter(|line| line.trim_end() == "---") else {
        return SkillFrontmatter::Missing;
    };
    let start = content.len() - text.len() + open.len();
    let mut end = start;
    for line in lines {
        if line.trim_end() == "---" {
            return SkillFrontmatter::Yaml(start..end);
        }
        end += line.len();
    }
    SkillFrontmatter::Unterminated
}

#[must_use]
pub fn parse_skill_content(name: String, full_content: String) -> SkillContent {
    let frontmatter = match skill_frontmatter(&full_content) {
        SkillFrontmatter::Yaml(range) => {
            serde_yaml::from_str(&full_content[range]).unwrap_or_default()
        }
        _ => YamlFrontmatter::default(),
    };

    SkillContent {
        name,
        description: frontmatter.description,
        triggers: frontmatter.triggers.unwrap_or_default(),
        scopes: frontmatter.scopes.unwrap_or_default(),
        allowed_tools: frontmatter.allowed_tools.unwrap_or_default(),
        content: full_content,
    }
}

pub fn extract_skill_description(skill_dir: &Path) -> String {
    let skill_md = skill_dir.join("SKILL.md");
    let full_content = match std::fs::read_to_string(&skill_md) {
        Ok(content) => content,
        Err(_) => return extract_description_from_readme(skill_dir).unwrap_or_default(),
    };

    let header = match skill_frontmatter(&full_content) {
        SkillFrontmatter::Yaml(range) => Some(&full_content[range]),
        SkillFrontmatter::Unterminated => full_content.split_once('\n').map(|(_, rest)| rest),
        SkillFrontmatter::Missing => None,
    };
    if let Some(header) = header {
        let mut in_description_block = false;
        let mut description_lines = Vec::new();

        for line in header.lines() {
            let trimmed = line.trim();

            if in_description_block {
                if line.starts_with(' ') || line.starts_with('\t') {
                    if !trimmed.is_empty() {
                        description_lines.push(trimmed.to_string());
                    }
                    continue;
                }

                if !description_lines.is_empty() {
                    return description_lines.join(" ").trim().to_string();
                }
                in_description_block = false;
            }

            if let Some(rest) = trimmed.strip_prefix("description:") {
                let value = rest.trim().trim_matches('"').trim_matches('\'');
                if value.is_empty() || value.starts_with('>') || value.starts_with('|') {
                    in_description_block = true;
                    continue;
                }

                return value.to_string();
            }
        }

        if !description_lines.is_empty() {
            return description_lines.join(" ").trim().to_string();
        }
    }

    for line in full_content.lines().take(120) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("description:") {
            let description = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            if !description.is_empty() {
                return description;
            }
        }
    }

    extract_description_from_readme(skill_dir).unwrap_or_default()
}

fn extract_description_from_readme(skill_dir: &Path) -> Option<String> {
    const README_NAMES: &[&str] = &["README.md", "readme.md", "README.MD", "Readme.md"];

    for readme_name in README_NAMES {
        let readme_path = skill_dir.join(readme_name);
        let content = match std::fs::read_to_string(&readme_path) {
            Ok(content) => content,
            Err(_) => continue,
        };

        let mut in_code_block = false;
        let mut paragraph: Vec<String> = Vec::new();

        for raw_line in content.lines() {
            let line = raw_line.trim();

            if line.starts_with("```") {
                in_code_block = !in_code_block;
                continue;
            }
            if in_code_block {
                continue;
            }

            if line.is_empty() {
                if !paragraph.is_empty() {
                    break;
                }
                continue;
            }

            if line.starts_with('#')
                || line.starts_with("![")
                || line.starts_with("[![")
                || line.contains("shields.io")
                || line.starts_with("<img")
            {
                continue;
            }

            paragraph.push(line.to_string());
            if paragraph.len() >= 3 {
                break;
            }
        }

        if !paragraph.is_empty() {
            return Some(paragraph.join(" "));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_skill_from_stars() {
        let skill = Skill::from_skills_sh(
            "demo".into(),
            "desc".into(),
            150,
            "publisher".into(),
            "https://github.com/acme/demo.git".into(),
        );

        assert_eq!(skill.category, SkillCategory::Popular);
        assert_eq!(skill.source.as_deref(), Some("publisher"));
    }

    #[test]
    fn parse_skill_content_reads_frontmatter() {
        let content = parse_skill_content(
            "demo".into(),
            "---\ndescription: test\ntriggers:\n  - one\nscopes:\n  - local\nallowed-tools:\n  - bash\n---\nbody".into(),
        );

        assert_eq!(content.description.as_deref(), Some("test"));
        assert_eq!(content.triggers, vec!["one"]);
        assert_eq!(content.scopes, vec!["local"]);
        assert_eq!(content.allowed_tools, vec!["bash"]);
    }

    #[test]
    fn skill_content_keeps_inline_and_indented_triple_hyphens() {
        let raw = "\u{feff}---\r\ndescription: \"before---after\"\r\nscopes:\r\n  - |\r\n    ---\r\n---\r\nbody";
        let parsed = parse_skill_content("demo".into(), raw.into());
        assert_eq!(parsed.description.as_deref(), Some("before---after"));
        assert_eq!(parsed.scopes, ["---\n"]);
        assert_eq!(parsed.content, raw);
    }
}
