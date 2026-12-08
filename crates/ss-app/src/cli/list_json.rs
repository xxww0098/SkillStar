//! JSON rows for skillstar list --json.
//!
//! Field names match the skills CLI list output. scope "local" is SkillStar's
//! authored-skill scope; hub skills use "global". agents lists display names
//! of Agents where SkillStar owns a deployment. Agents that read the canonical
//! root directly are omitted because they have no per-skill deployment.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedSkillJson {
    pub name: String,
    pub path: String,
    pub scope: String,
    pub agents: Vec<String>,
    pub source: Option<String>,
    #[serde(rename = "sourceUrl")]
    pub source_url: Option<String>,
    #[serde(rename = "sourceType")]
    pub source_type: Option<String>,
    pub deploy: String,
}

/// Normalise one row of `list --json`: agents sorted and de-duplicated, and
/// blank optional columns left out.
pub fn listed_skill_json(mut row: ListedSkillJson) -> ListedSkillJson {
    row.agents.sort();
    row.agents.dedup();
    row.source = nonempty(row.source.as_deref());
    row.source_url = nonempty(row.source_url.as_deref());
    row.source_type = nonempty(row.source_type.as_deref());
    row
}

fn nonempty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::{ListedSkillJson, listed_skill_json};

    #[test]
    fn list_json_keeps_upstream_field_names() {
        let row = listed_skill_json(ListedSkillJson {
            name: "demo".into(),
            path: "/skills/demo".into(),
            scope: "global".into(),
            agents: vec![
                "Codex".to_string(),
                "Claude Code".to_string(),
                "Codex".to_string(),
            ],
            source: Some("owner/repo".into()),
            source_url: Some("https://github.com/owner/repo.git".into()),
            source_type: Some("github".into()),
            deploy: "dir".into(),
        });
        let json = serde_json::to_value(&row).unwrap();
        assert_eq!(json["name"], "demo");
        assert_eq!(json["sourceUrl"], "https://github.com/owner/repo.git");
        assert_eq!(json["sourceType"], "github");
        assert_eq!(json["agents"], serde_json::json!(["Claude Code", "Codex"]));
        assert!(json.get("source_url").is_none());
    }
}
