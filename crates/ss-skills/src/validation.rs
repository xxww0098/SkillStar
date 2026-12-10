//! SKILL.md frontmatter inspection and the shared install-path gate.

mod frontmatter;

use std::path::Path;

pub use frontmatter::{
    FrontmatterIssue, FrontmatterReport, MAX_DESCRIPTION_CHARS, MAX_MANIFEST_BYTES, MAX_NAME_CHARS,
    inspect_skill_frontmatter, inspect_skill_frontmatter_content,
};

/// Blocking check used by the repo-install path and bundle export/import.
///
/// Returns a single actionable reason naming the skill directory.
pub fn ensure_installable(skill_dir: &Path) -> Result<(), String> {
    let report = inspect_skill_frontmatter(skill_dir);
    if let Some(error) = report.yaml_error {
        return Err(error);
    }
    match report.first_blocking() {
        Some(issue) => Err(format!(
            "SKILL.md is not a valid skill: {}",
            issue.describe()
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_description_blocks_install() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path()).unwrap();
        fs::write(
            dir.path().join("SKILL.md"),
            "---\nname: my-skill\n---\n\n# Body\n",
        )
        .unwrap();
        let error = ensure_installable(dir.path()).unwrap_err();
        assert!(error.contains("description"), "{error}");
    }
}
