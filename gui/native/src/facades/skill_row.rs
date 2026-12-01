//! Fields shared by installed-skill and marketplace rows in the native bridge.

use serde_json::{Map, Value, json};
use ss_core::{translation, types::Skill};

pub(super) fn fields(
    skill: &Skill,
    config: Option<&translation::TranslationConfig>,
) -> Map<String, Value> {
    let mut fields = Map::from_iter([
        ("name".into(), skill.name.as_str().into()),
        ("description".into(), skill.description.as_str().into()),
        ("skillType".into(), json!(skill.skill_type)),
        ("stars".into(), skill.stars.into()),
        ("installed".into(), skill.installed.into()),
        ("updateAvailable".into(), skill.update_available.into()),
        ("lastUpdated".into(), skill.last_updated.as_str().into()),
        ("gitUrl".into(), skill.git_url.as_str().into()),
    ]);
    if let Some(text) = translation::localized_description(skill, config) {
        fields.insert("localizedDescription".into(), text.into());
    }
    if let Some(author) = &skill.author {
        fields.insert("author".into(), author.as_str().into());
    }
    if let Some(rank) = skill.rank {
        fields.insert("rank".into(), rank.into());
    }
    if let Some(source) = &skill.source {
        fields.insert("source".into(), source.as_str().into());
    }
    fields
}
