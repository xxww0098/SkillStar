//! 设置「翻译」分区。
#![allow(
    dead_code,
    reason = "宽松 JSON 解析层（asConfig/asLanguages）按 Kit translation_state 落盘；nsh 桥传 typed DTO，这一层只有单测在用（钉住默认开关语义、语言行过滤与错误类映射）"
)]

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TranslationEngine {
    #[default]
    Machine,
    Llm,
}

impl TranslationEngine {
    pub fn parse(value: &str) -> Self {
        if value == "llm" { Self::Llm } else { Self::Machine }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslationConfigDto {
    pub engine: TranslationEngine,
    pub translate_descriptions: bool,
    pub translate_skill_md: bool,
    pub reader_display_mode: ss_core::translation::ReaderDisplayMode,
    pub description_choices: BTreeMap<String, bool>,
    pub reader_theme: String,
    pub target_lang: String,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_model_pinned: bool,
}

impl Default for TranslationConfigDto {
    fn default() -> Self {
        Self {
            engine: TranslationEngine::Machine,
            translate_descriptions: true,
            translate_skill_md: true,
            reader_display_mode: ss_core::translation::ReaderDisplayMode::Replace,
            description_choices: BTreeMap::new(),
            reader_theme: "quote".to_string(),
            target_lang: "zh-CN".to_string(),
            llm_base_url: String::new(),
            llm_model: String::new(),
            llm_model_pinned: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslationLanguageRow {
    pub code: String,
    pub label: String,
}

fn str_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

/// `asConfig`：读不到开关字段时不能收成 false（域默认是开）。
pub fn as_config(value: &Value) -> TranslationConfigDto {
    let mut choices = BTreeMap::new();
    if let Some(map) = value.get("description_choices").and_then(Value::as_object) {
        for (name, choice) in map {
            choices.insert(name.clone(), choice.as_bool() == Some(true));
        }
    }
    let default = TranslationConfigDto::default();
    TranslationConfigDto {
        engine: value.get("engine").and_then(Value::as_str).map(TranslationEngine::parse).unwrap_or_default(),
        translate_descriptions: !matches!(value.get("translate_descriptions"), Some(Value::Bool(false))),
        translate_skill_md: !matches!(value.get("translate_skill_md"), Some(Value::Bool(false))),
        reader_display_mode: match value.get("reader_display_mode").and_then(Value::as_str) {
            Some("bilingual") => ss_core::translation::ReaderDisplayMode::Bilingual,
            _ => ss_core::translation::ReaderDisplayMode::Replace,
        },
        description_choices: choices,
        reader_theme: value
            .get("reader_theme")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or(default.reader_theme),
        target_lang: value
            .get("target_lang")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or(default.target_lang),
        llm_base_url: str_of(value.get("llm_base_url")),
        llm_model: str_of(value.get("llm_model")),
        llm_model_pinned: value.get("llm_model_pinned").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// `asLanguages`：非法行被丢弃。
pub fn as_languages(value: &Value) -> Vec<TranslationLanguageRow> {
    let Some(rows) = value.as_array() else { return Vec::new() };
    rows.iter()
        .filter_map(|row| {
            Some(TranslationLanguageRow {
                code: row.get("code")?.as_str()?.to_string(),
                label: row.get("label")?.as_str()?.to_string(),
            })
        })
        .collect()
}

/// `targetSelectedIndex`：精确码优先，旧方言码 starts_with 落基础语言；找不到 0。
pub fn target_selected_index(target: &str, languages: &[TranslationLanguageRow]) -> usize {
    languages
        .iter()
        .position(|language| target == language.code || target.starts_with(&language.code))
        .unwrap_or(0)
}

/// `pullErrorMessage` 的错误类 → i18n key 映射（未知类静默 None）。
pub fn pull_error_key(error: &str) -> Option<&'static str> {
    match error {
        "missing_base" => Some("settings.tranLlmBaseUrlHint"),
        "missing_key" => Some("settings.tranLlmModelNoKey"),
        "empty" => Some("settings.tranLlmModelNone"),
        "status" => Some("settings.tranLlmModelStatus"),
        "request" => Some("settings.tranLlmModelFailed"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_config_defaults_missing_switches_to_true_and_reads_choices() {
        let cfg = as_config(&json!({}));
        assert_eq!(cfg.engine, TranslationEngine::Machine);
        assert!(cfg.translate_descriptions);
        assert!(cfg.translate_skill_md);
        assert_eq!(cfg.reader_display_mode, ss_core::translation::ReaderDisplayMode::Replace);
        assert_eq!(cfg.reader_theme, "quote");
        assert_eq!(cfg.target_lang, "zh-CN");
        let cfg = as_config(&json!({
            "engine": "llm", "translate_descriptions": false,
            "reader_display_mode": "bilingual",
            "description_choices": { "a": true, "b": false },
            "reader_theme": "plain", "target_lang": "en", "llm_base_url": "http://x", "llm_model": "m", "llm_model_pinned": true
        }));
        assert_eq!(cfg.engine, TranslationEngine::Llm);
        assert!(!cfg.translate_descriptions);
        assert_eq!(cfg.reader_display_mode, ss_core::translation::ReaderDisplayMode::Bilingual);
        assert_eq!(cfg.description_choices.get("a"), Some(&true));
        assert_eq!(cfg.description_choices.get("b"), Some(&false));
        assert!(cfg.llm_model_pinned);
    }

    #[test]
    fn as_languages_and_target_selected_index_match_the_ts_helpers() {
        let langs = as_languages(&json!([
            { "code": "zh-CN", "label": "简体中文" },
            { "code": "en", "label": "English" },
            { "bad": 1 }
        ]));
        assert_eq!(langs.len(), 2);
        assert_eq!(target_selected_index("zh-CN", &langs), 0);
        assert_eq!(target_selected_index("en-US", &langs), 1);
        assert_eq!(target_selected_index("xx", &langs), 0);
    }

    #[test]
    fn pull_error_key_maps_all_five_error_classes() {
        assert_eq!(pull_error_key("missing_base"), Some("settings.tranLlmBaseUrlHint"));
        assert_eq!(pull_error_key("missing_key"), Some("settings.tranLlmModelNoKey"));
        assert_eq!(pull_error_key("empty"), Some("settings.tranLlmModelNone"));
        assert_eq!(pull_error_key("status"), Some("settings.tranLlmModelStatus"));
        assert_eq!(pull_error_key("request"), Some("settings.tranLlmModelFailed"));
        assert_eq!(pull_error_key("other"), None);
    }
}
