//! SKILL.md frontmatter parse and diagnostics.
//!
//! Aligned with the [agentskills.io specification](https://agentskills.io):
//! `name` and `description` are required, and `description` drives agent
//! triggering. A skill without a string `name` or `description` is not valid.
//!
//! The split is deliberately two-tier, mirroring the ecosystem:
//! - **Blocking** issues make a skill un-installable. These are the fields an
//!   agent actually consumes (`description`) or names that exceed the spec cap.
//! - **Advisory** issues (`name` missing — callers typically fall back to the
//!   directory name — or not kebab-case) are reported but never block.

use serde::{Deserialize, Serialize};
use ss_core::types::skill::{SkillFrontmatter, skill_frontmatter};
use std::path::Path;

/// Spec cap for `name` (agentskills.io: 1–64 chars).
pub const MAX_NAME_CHARS: usize = 64;
/// Spec cap for `description` (agentskills.io: 1–1024 chars).
pub const MAX_DESCRIPTION_CHARS: usize = 1024;
/// Manifest size guard, shared with discovery (single source of truth).
pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

/// Stable snake_case issue code, serialized to the frontend so the UI can
/// map codes to localized labels without mirroring the enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrontmatterIssue {
    /// SKILL.md missing, unreadable, or larger than the manifest cap.
    UnreadableManifest,
    /// Content does not start with a `---` frontmatter block.
    MissingFrontmatter,
    /// Frontmatter YAML could not be parsed.
    MalformedFrontmatter,
    /// `name` absent (advisory — SkillStar falls back to the directory name).
    MissingName,
    /// `name` longer than [`MAX_NAME_CHARS`].
    NameTooLong,
    /// `name` is not kebab-case (advisory — many real skills use other forms).
    NameNotKebabCase,
    /// `description` absent or empty — required by the Agent Skills spec.
    MissingDescription,
    /// `description` parsed as a non-string YAML value.
    DescriptionNotString,
    /// `description` longer than [`MAX_DESCRIPTION_CHARS`].
    DescriptionTooLong,
}

impl FrontmatterIssue {
    /// Machine-stable code for the frontend (snake_case).
    pub fn as_code(self) -> &'static str {
        match self {
            Self::UnreadableManifest => "unreadable_manifest",
            Self::MissingFrontmatter => "missing_frontmatter",
            Self::MalformedFrontmatter => "malformed_frontmatter",
            Self::MissingName => "missing_name",
            Self::NameTooLong => "name_too_long",
            Self::NameNotKebabCase => "name_not_kebab_case",
            Self::MissingDescription => "missing_description",
            Self::DescriptionNotString => "description_not_string",
            Self::DescriptionTooLong => "description_too_long",
        }
    }

    /// Issues that make a skill un-installable / un-exportable.
    pub fn is_blocking(self) -> bool {
        matches!(
            self,
            Self::UnreadableManifest
                | Self::MalformedFrontmatter
                | Self::NameTooLong
                | Self::MissingDescription
                | Self::DescriptionNotString
        )
    }

    /// Human-readable reason for CLI/error surfacing.
    pub fn describe(self) -> &'static str {
        match self {
            Self::UnreadableManifest => "SKILL.md is missing, unreadable, or exceeds 1 MiB",
            Self::MissingFrontmatter => "SKILL.md has no YAML frontmatter block",
            Self::MalformedFrontmatter => "SKILL.md frontmatter is not valid YAML",
            Self::MissingName => "frontmatter has no `name` (falls back to the directory name)",
            Self::NameTooLong => "frontmatter `name` exceeds 64 characters (Agent Skills spec cap)",
            Self::NameNotKebabCase => {
                "frontmatter `name` is not kebab-case (lowercase letters, digits, hyphens)"
            }
            Self::MissingDescription => {
                "frontmatter `description` is missing — agents use it to decide when to trigger the skill"
            }
            Self::DescriptionNotString => "frontmatter `description` must be a string",
            Self::DescriptionTooLong => {
                "frontmatter `description` exceeds 1024 characters (Agent Skills spec cap)"
            }
        }
    }
}

/// Parsed frontmatter plus the issues found in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontmatterReport {
    pub name: Option<String>,
    pub description: Option<String>,
    pub issues: Vec<FrontmatterIssue>,
    /// YAML diagnostic with line numbers relative to SKILL.md.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yaml_error: Option<String>,
    /// metadata.internal was the boolean true. Advisory only: the skill stays
    /// installable, but wildcard and non-interactive bulk install skip it
    /// unless the caller names it.
    #[serde(default)]
    pub internal: bool,
}

impl FrontmatterReport {
    /// No blocking issues — the skill may be installed/exported.
    pub fn is_installable(&self) -> bool {
        !self.issues.iter().any(|issue| issue.is_blocking())
    }

    /// The first blocking issue, with YAML syntax errors taking priority.
    pub fn first_blocking(&self) -> Option<FrontmatterIssue> {
        [
            FrontmatterIssue::MalformedFrontmatter,
            FrontmatterIssue::MissingDescription,
            FrontmatterIssue::DescriptionNotString,
            FrontmatterIssue::NameTooLong,
            FrontmatterIssue::UnreadableManifest,
        ]
        .into_iter()
        .find(|candidate| self.issues.contains(candidate))
    }
}

/// Raw frontmatter values before rule evaluation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ParsedFrontmatter {
    pub name: Option<String>,
    pub description: Option<String>,
    /// The frontmatter declared a `description` key whose value is not a
    /// string (YAML number/boolean/etc.). Distinct from "absent".
    pub description_not_string: bool,
    /// The raw YAML parse error, if the frontmatter could not be parsed.
    pub yaml_error: Option<String>,
    /// Whether the file even had a frontmatter block.
    pub has_frontmatter: bool,
    /// metadata.internal was the boolean true. The string "true" does not count.
    pub internal: bool,
}

/// Parse the `---`-delimited frontmatter of a SKILL.md file, tolerantly.
///
/// This is the single parsing implementation used by both discovery and
/// validation, so the id derivation and the quality report never disagree.
pub(crate) fn parse_frontmatter(content: &str) -> ParsedFrontmatter {
    let yaml = match skill_frontmatter(content) {
        SkillFrontmatter::Missing => return ParsedFrontmatter::default(),
        SkillFrontmatter::Unterminated => return unterminated_frontmatter(),
        // Include the opening fence's newline so diagnostics use file line numbers.
        SkillFrontmatter::Yaml(range) => &content[range.start - 1..range.end],
    };

    if yaml.trim().is_empty() {
        return ParsedFrontmatter {
            has_frontmatter: true,
            ..Default::default()
        };
    }

    parse_simple_scalar_frontmatter(yaml).unwrap_or_else(|| parse_yaml_frontmatter(yaml))
}

fn unterminated_frontmatter() -> ParsedFrontmatter {
    ParsedFrontmatter {
        name: None,
        description: None,
        description_not_string: false,
        yaml_error: Some("missing closing `---` for frontmatter opened at line 1".to_string()),
        has_frontmatter: true,
        internal: false,
    }
}

/// Fast path for the common SKILL.md shape: unquoted `name:` / `description:`
/// scalars. Anything that might be a YAML non-string, multiline, quoted, or
/// nested value falls through to [`parse_yaml_frontmatter`] so issue codes
/// stay identical.
fn parse_simple_scalar_frontmatter(yaml: &str) -> Option<ParsedFrontmatter> {
    let mut name = None;
    let mut description = None;

    for line in yaml.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            return None;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (key, value) = trimmed.split_once(':')?;
        let key = key.trim();
        if key.is_empty() || key.chars().any(|ch| ch.is_whitespace()) {
            return None;
        }
        let value = value.trim();
        if looks_like_yaml_non_string(value) {
            return None;
        }
        match key {
            "name" => name = Some(value.to_string()),
            "description" => description = Some(value.to_string()),
            _ => {}
        }
    }

    Some(ParsedFrontmatter {
        name,
        description,
        description_not_string: false,
        yaml_error: None,
        has_frontmatter: true,
        internal: false,
    })
}

fn looks_like_yaml_non_string(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let first = value.as_bytes()[0];
    if matches!(
        first,
        b'|' | b'>' | b'[' | b'{' | b'&' | b'*' | b'!' | b'\'' | b'"' | b'%' | b'?'
    ) {
        return true;
    }
    if value.contains(": ") || value.contains('#') || value.contains('\n') {
        return true;
    }
    match value.len() {
        1 if matches!(value, "~" | "y" | "Y" | "n" | "N") => true,
        2 if value.eq_ignore_ascii_case("on") || value.eq_ignore_ascii_case("no") => true,
        3 if value.eq_ignore_ascii_case("off") || value.eq_ignore_ascii_case("yes") => true,
        4 if value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("null") => true,
        5 if value.eq_ignore_ascii_case("false") => true,
        _ => yaml_plain_scalar_is_number(value),
    }
}

fn yaml_plain_scalar_is_number(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    if bytes.first().is_some_and(|b| *b == b'+' || *b == b'-') {
        index = 1;
    }
    if index >= bytes.len() {
        return false;
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    let mut saw_exp = false;
    for &byte in &bytes[index..] {
        match byte {
            b'0'..=b'9' => saw_digit = true,
            b'.' if !saw_dot && !saw_exp => saw_dot = true,
            b'e' | b'E' if !saw_exp && saw_digit => saw_exp = true,
            b'+' | b'-' if saw_exp => {}
            _ => return false,
        }
    }
    saw_digit
}

fn parse_yaml_frontmatter(yaml: &str) -> ParsedFrontmatter {
    #[derive(Deserialize)]
    struct Frontmatter {
        name: Option<String>,
        #[serde(default)]
        description: Option<serde_yaml::Value>,
        #[serde(default)]
        metadata: Option<serde_yaml::Value>,
    }

    match serde_yaml::from_str::<Frontmatter>(yaml) {
        Ok(fm) => {
            let (description, description_not_string) = match fm.description {
                Some(serde_yaml::Value::String(value)) => (Some(value), false),
                Some(_) => (None, true),
                None => (None, false),
            };
            ParsedFrontmatter {
                name: fm.name.map(|name| name.trim().to_string()),
                description: description.map(|desc| desc.trim().to_string()),
                description_not_string,
                yaml_error: None,
                has_frontmatter: true,
                internal: fm.metadata.as_ref().is_some_and(metadata_internal_flag),
            }
        }
        Err(error) => {
            let diagnostic = if error.location().is_some() {
                error.to_string()
            } else {
                format!("{error} (frontmatter starts at line 2)")
            };
            ParsedFrontmatter {
                yaml_error: Some(diagnostic),
                has_frontmatter: true,
                ..Default::default()
            }
        }
    }
}

/// Only the boolean true counts. A string "true" must not hide a skill.
fn metadata_internal_flag(metadata: &serde_yaml::Value) -> bool {
    let serde_yaml::Value::Mapping(map) = metadata else {
        return false;
    };
    map.iter().any(|(key, value)| {
        key.as_str() == Some("internal") && matches!(value, serde_yaml::Value::Bool(true))
    })
}

/// Inspect a skill directory's `SKILL.md` and report frontmatter issues.
///
/// Reads at most [`MAX_MANIFEST_BYTES`]; an oversized/unreadable file yields
/// [`FrontmatterIssue::UnreadableManifest`] rather than failing hard.
pub fn inspect_skill_frontmatter(skill_dir: &Path) -> FrontmatterReport {
    let skill_md = skill_dir.join("SKILL.md");
    let Ok(metadata) = std::fs::symlink_metadata(&skill_md) else {
        return FrontmatterReport {
            name: None,
            description: None,
            issues: vec![FrontmatterIssue::UnreadableManifest],
            yaml_error: None,
            internal: false,
        };
    };
    if !metadata.file_type().is_file() || metadata.len() > MAX_MANIFEST_BYTES {
        return FrontmatterReport {
            name: None,
            description: None,
            issues: vec![FrontmatterIssue::UnreadableManifest],
            yaml_error: None,
            internal: false,
        };
    }
    let Ok(content) = std::fs::read_to_string(&skill_md) else {
        return FrontmatterReport {
            name: None,
            description: None,
            issues: vec![FrontmatterIssue::UnreadableManifest],
            yaml_error: None,
            internal: false,
        };
    };

    inspect_skill_frontmatter_content(&content)
}

/// Same report as [`inspect_skill_frontmatter`] for a `SKILL.md` that is not
/// on disk — e.g. read straight out of a Git object for a revision that has
/// not been checked out yet.
pub fn inspect_skill_frontmatter_content(content: &str) -> FrontmatterReport {
    let parsed = parse_frontmatter(content);
    if let Some(error) = parsed.yaml_error {
        let issue = FrontmatterIssue::MalformedFrontmatter;
        return FrontmatterReport {
            name: None,
            description: None,
            issues: vec![issue],
            yaml_error: Some(format!("{}: {error}", issue.describe())),
            internal: false,
        };
    }

    let mut issues = Vec::new();
    if !parsed.has_frontmatter {
        issues.push(FrontmatterIssue::MissingFrontmatter);
    }

    match &parsed.name {
        None => issues.push(FrontmatterIssue::MissingName),
        Some(name) => {
            if name.chars().count() > MAX_NAME_CHARS {
                issues.push(FrontmatterIssue::NameTooLong);
            } else if !is_kebab_case(name) {
                issues.push(FrontmatterIssue::NameNotKebabCase);
            }
        }
    }

    match &parsed.description {
        None if parsed.description_not_string => {
            issues.push(FrontmatterIssue::DescriptionNotString);
        }
        None => issues.push(FrontmatterIssue::MissingDescription),
        Some(description) if description.is_empty() => {
            issues.push(FrontmatterIssue::MissingDescription);
        }
        Some(description) => {
            if description.chars().count() > MAX_DESCRIPTION_CHARS {
                issues.push(FrontmatterIssue::DescriptionTooLong);
            }
        }
    }

    FrontmatterReport {
        name: parsed.name,
        description: parsed.description,
        issues,
        yaml_error: None,
        internal: parsed.internal,
    }
}

fn is_kebab_case(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    let mut previous = first;
    for c in chars {
        if !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return false;
        }
        if c == '-' && previous == '-' {
            return false;
        }
        previous = c;
    }
    !name.ends_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_skill(dir: &std::path::Path, content: &str) -> std::path::PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join("SKILL.md");
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn valid_skill_has_no_issues() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(
            dir.path(),
            "---\nname: my-skill\ndescription: Does a useful thing when asked\n---\n\n# Body\n",
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        assert!(report.is_installable());
    }

    #[test]
    fn missing_description_blocks_install() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(dir.path(), "---\nname: my-skill\n---\n\n# Body\n");
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::MissingDescription)
        );
        assert!(!report.is_installable());
    }

    #[test]
    fn bare_skill_md_blocks_and_reports_missing_fields() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(dir.path(), "# No frontmatter at all\n");
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::MissingFrontmatter)
        );
        assert!(report.issues.contains(&FrontmatterIssue::MissingName));
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::MissingDescription)
        );
        assert!(!report.is_installable());
    }

    #[test]
    fn missing_name_is_advisory_only() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(
            dir.path(),
            "---\ndescription: A valid description\n---\n\n# Body\n",
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.issues.contains(&FrontmatterIssue::MissingName));
        // Documented fallback: id derives from the directory name, so this
        // stays advisory.
        assert!(report.is_installable());
    }

    #[test]
    fn non_string_description_blocks() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(dir.path(), "---\nname: my-skill\ndescription: 12345\n---\n");
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::DescriptionNotString)
        );
        assert!(!report.is_installable());
    }

    #[test]
    fn oversized_description_is_advisory() {
        let dir = tempfile::tempdir().unwrap();
        let long = "x".repeat(MAX_DESCRIPTION_CHARS + 1);
        write_skill(
            dir.path(),
            &format!("---\nname: my-skill\ndescription: {long}\n---\n"),
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::DescriptionTooLong)
        );
        assert!(report.is_installable());
    }

    #[test]
    fn angle_brackets_in_description_are_allowed() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(
            dir.path(),
            "---\nname: vercel-react-view-transitions\ndescription: Uses the `<ViewTransition>` component\n---\n",
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        assert!(report.is_installable());
    }

    #[test]
    fn oversize_name_blocks_but_non_kebab_is_advisory() {
        let dir = tempfile::tempdir().unwrap();
        let long_name = "a".repeat(MAX_NAME_CHARS + 1);
        write_skill(
            dir.path(),
            &format!("---\nname: {long_name}\ndescription: ok\n---\n"),
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.issues.contains(&FrontmatterIssue::NameTooLong));
        assert!(!report.is_installable());

        let dir2 = tempfile::tempdir().unwrap();
        write_skill(
            dir2.path(),
            "---\nname: MySkill_Name\ndescription: ok\n---\n",
        );
        let report2 = inspect_skill_frontmatter(dir2.path());
        assert!(report2.issues.contains(&FrontmatterIssue::NameNotKebabCase));
        assert!(report2.is_installable());
    }

    #[test]
    fn only_a_whole_delimiter_line_closes_frontmatter() {
        let header = "---\r\nname: demo\r\ndescription: \"before---after\"\r\n";
        let report = inspect_skill_frontmatter_content(&format!("{header}---"));
        assert!(report.is_installable(), "{:?}", report.issues);
        assert_eq!(report.description.as_deref(), Some("before---after"));
        for invalid in [header.to_owned(), format!("{header}---suffix\n")] {
            let report = inspect_skill_frontmatter_content(&invalid);
            assert_eq!(report.issues, [FrontmatterIssue::MalformedFrontmatter]);
            let error = report.yaml_error.unwrap();
            assert!(error.contains("missing closing `---`"), "{error}");
            assert!(error.contains("line 1"), "{error}");
        }
        let missing = inspect_skill_frontmatter_content("---not-a-fence\nname: demo\n---\n");
        assert!(
            missing
                .issues
                .contains(&FrontmatterIssue::MissingFrontmatter)
        );
    }

    #[test]
    fn malformed_yaml_blocks() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(dir.path(), "---\nname: [unclosed\n---\n");
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::MalformedFrontmatter)
        );
        assert!(!report.is_installable());
    }

    #[test]
    fn oversized_or_missing_manifest_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let report = inspect_skill_frontmatter(dir.path());
        assert!(
            report
                .issues
                .contains(&FrontmatterIssue::UnreadableManifest)
        );
        assert!(!report.is_installable());
    }

    #[test]
    fn kebab_case_rules() {
        for (name, expected) in [
            ("my-skill", true),
            ("my_skill", false),
            ("MySkill", false),
            ("my skill", false),
            ("-leading", false),
            ("trailing-", false),
            ("double--dash", false),
            ("123", true),
            ("a1-b2", true),
        ] {
            assert_eq!(is_kebab_case(name), expected, "name {name:?}");
        }
    }

    #[test]
    fn bom_prefixed_frontmatter_is_a_valid_skill() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(
            dir.path(),
            "\u{feff}---\nname: demo-skill\ndescription: Works with a BOM\n---\n",
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        assert_eq!(report.name.as_deref(), Some("demo-skill"));
        assert!(!report.internal);
    }

    #[test]
    fn metadata_internal_true_is_flagged_without_blocking() {
        let dir = tempfile::tempdir().unwrap();
        write_skill(
            dir.path(),
            "---\nname: hidden\ndescription: Helper\nmetadata:\n  internal: true\n---\n",
        );
        let report = inspect_skill_frontmatter(dir.path());
        assert!(report.internal);
        assert!(report.is_installable(), "{:?}", report.issues);
    }

    #[test]
    fn metadata_internal_string_does_not_hide_the_skill() {
        let report = inspect_skill_frontmatter_content(
            "---\nname: shown\ndescription: Helper\nmetadata:\n  internal: \"true\"\n---\n",
        );
        assert!(!report.internal);
        assert!(report.is_installable(), "{:?}", report.issues);
    }
}
