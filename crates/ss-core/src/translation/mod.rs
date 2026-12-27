//! Translate skill copy into the language chosen in Settings.
//! Simplified Chinese is the default.
//!
//! Machine translation uses Google. LLM translation uses the OpenAI-compatible
//! endpoint (`llm_base_url`), model id (`llm_model`), and manually entered API
//! key (`secrets/translation/api_key`) configured in Settings → Translation.
//! The shell asks for missing strings; it does not call the network itself.
//!
//! That key is the only bearer the LLM path ever sends. Translation never
//! borrows an account's OAuth token: this crate has no account dependency, and
//! the GUI bridge does not ask `ss-accounts` for an LLM credential (D-126).

mod cache;
mod config;
mod engine;
mod models;
mod themes;

pub use cache::{lookup, remember, remember_many, warm_cache};
pub use config::{
    DEFAULT_LLM_URL, DEFAULT_TARGET, Engine, LlmAuth, ReaderDisplayMode, TRANSLATION_LANGUAGES,
    TranslationConfig, TranslationLanguage, canonical_target, description_choice,
    descriptions_blocked, descriptions_enabled, load_api_key, load_config, save_api_key,
    save_config, set_description_choice, set_description_choices, translation_language,
};
pub use models::{ModelListError, list_models};
pub use themes::{DEFAULT_READER, Theme, reader_themes};

/// One finished translation. Failures are omitted so the caller can retry later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub source: String,
    pub text: String,
}

/// One batch. HTTP 400 sets [`FillReport::rejection`] and skips the rest of the queue.
#[derive(Clone, Debug, Default)]
pub struct FillReport {
    pub done: Vec<Translation>,
    pub rejection: Option<ModelRejection>,
}

/// The configured model refused the chat request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRejection {
    pub model: String,
    pub detail: String,
}

/// Resolve an existing skill translation or its configured description-cache entry.
pub fn localized_description(
    skill: &crate::types::Skill,
    config: Option<&TranslationConfig>,
) -> Option<String> {
    if let Some(text) = &skill.localized_description {
        return Some(text.clone());
    }
    let cfg = config?;
    let enabled = cfg
        .description_choices
        .get(&skill.name)
        .copied()
        .unwrap_or(cfg.translate_descriptions);
    if !enabled {
        return None;
    }
    let target = canonical_target(&cfg.target_lang);
    if !needs_translation(&skill.description, target) {
        return None;
    }
    lookup(&skill.description, target)
}

/// The language Settings currently translates into.
pub fn active_target() -> &'static str {
    config::active_target_code()
}

/// Text that is not already in `target`. An unknown target is never translated.
///
/// zh-CN / zh-TW share Han characters. A short marker list separates them.
/// ponytail: not a converter; shared-only Han stays put.
pub fn needs_translation(text: &str, target: &str) -> bool {
    if translation_language(target).is_none() {
        return false;
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    if target == "zh-CN" && contains_any(trimmed, TRADITIONAL_ONLY) {
        return true;
    }
    if target == "zh-TW" && contains_any(trimmed, SIMPLIFIED_ONLY) {
        return true;
    }
    let counts = letter_counts(trimmed);
    let (home, foreign) = match target {
        "en" => (counts.latin, counts.han + counts.kana + counts.hangul),
        "ja" => (counts.kana, counts.latin + counts.han + counts.hangul),
        "ko" => (counts.hangul, counts.latin + counts.han + counts.kana),
        _ => (counts.han, counts.latin + counts.kana + counts.hangul),
    };
    home == 0 || (foreign > 0 && home * 2 < foreign)
}

const SIMPLIFIED_ONLY: &str = "这说们为会时过发对现经还问后样从构应国产";
const TRADITIONAL_ONLY: &str = "這說們為會時過發對現經還問後樣從構應國產";

struct LetterCounts {
    latin: usize,
    han: usize,
    kana: usize,
    hangul: usize,
}

fn letter_counts(text: &str) -> LetterCounts {
    let mut counts = LetterCounts {
        latin: 0,
        han: 0,
        kana: 0,
        hangul: 0,
    };
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            counts.latin += 1;
        } else if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
            counts.han += 1;
        } else if ('\u{3040}'..='\u{30ff}').contains(&ch) {
            counts.kana += 1;
        } else if ('\u{ac00}'..='\u{d7af}').contains(&ch) {
            counts.hangul += 1;
        }
    }
    counts
}

fn contains_any(text: &str, markers: &str) -> bool {
    text.chars().any(|ch| markers.contains(ch))
}

enum Attempt {
    Ready(Translation),
    Rejected(String),
    Miss,
}

/// Translate `sources` that are not already cached. Writes each success before returning.
///
/// The first HTTP 400 stops the rest of this batch. Already-cached items are returned in
/// [`FillReport::done`] without hitting the network. Two consecutive fully failed chunks stop
/// the rest of the batch so an offline proxy does not stall remaining items.
pub async fn fill(sources: Vec<String>, target: &str, auth: LlmAuth) -> FillReport {
    const MACHINE_CONCURRENCY: usize = 2;
    const LLM_CONCURRENCY: usize = 4;
    const MAX_CONSECUTIVE_EMPTY_CHUNKS: usize = 2;

    if translation_language(target).is_none() {
        return FillReport::default();
    }
    let config = load_config().unwrap_or_default();
    let mut done = Vec::new();
    let mut pending = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for source in sources {
        if !seen.insert(source.clone()) {
            continue;
        }
        if let Some(text) = lookup(&source, target) {
            done.push(Translation { source, text });
            continue;
        }
        if !needs_translation(&source, target) {
            continue;
        }
        pending.push(source);
    }
    let concurrency = match config.engine {
        Engine::Machine => MACHINE_CONCURRENCY,
        Engine::Llm => LLM_CONCURRENCY,
    };
    let mut rejection_detail = None;
    let mut consecutive_empty_chunks = 0usize;
    for chunk in pending.chunks(concurrency) {
        let mut tasks = Vec::new();
        for source in chunk {
            let source = source.clone();
            let target = target.to_string();
            let config = config.clone();
            let auth = auth.clone();
            tasks.push(tokio::spawn(async move {
                match engine::translate_text(&source, &target, &config, &auth).await {
                    Ok(text) => Attempt::Ready(Translation { source, text }),
                    Err(error) => {
                        if let Some(detail) = engine::llm_rejection_detail(&error) {
                            if detail.is_empty() {
                                tracing::warn!("translation failed: {error:#}");
                            } else {
                                tracing::warn!("translation failed: {error:#}: {detail}");
                            }
                            Attempt::Rejected(detail)
                        } else {
                            tracing::warn!("translation failed: {error:#}");
                            Attempt::Miss
                        }
                    }
                }
            }));
        }
        let mut chunk_ready = Vec::new();
        for task in tasks {
            match task.await {
                Ok(Attempt::Ready(item)) => {
                    chunk_ready.push(item);
                }
                Ok(Attempt::Rejected(detail)) if rejection_detail.is_none() => {
                    rejection_detail = Some(detail);
                }
                Ok(Attempt::Rejected(_) | Attempt::Miss) | Err(_) => {}
            }
        }
        if !chunk_ready.is_empty() {
            consecutive_empty_chunks = 0;
            remember_many(
                chunk_ready
                    .iter()
                    .map(|item| (item.source.as_str(), item.text.as_str())),
                target,
            );
            done.extend(chunk_ready);
        } else {
            consecutive_empty_chunks += 1;
            if rejection_detail.is_none()
                && consecutive_empty_chunks >= MAX_CONSECUTIVE_EMPTY_CHUNKS
            {
                break;
            }
        }
        if rejection_detail.is_some() {
            break;
        }
    }
    FillReport {
        done,
        rejection: rejection_detail.map(|detail| ModelRejection {
            model: config.llm_model.trim().to_string(),
            detail,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{Engine, LlmAuth, Translation, TranslationConfig, fill, needs_translation, remember, save_config};
    use tempfile::TempDir;

    #[test]
    fn english_needs_chinese_and_chinese_does_not() {
        assert!(needs_translation("Build desktop apps.", "zh-CN"));
        assert!(!needs_translation("构建桌面应用", "zh-CN"));
        assert!(!needs_translation("Build desktop apps.", "en"));
        assert!(needs_translation("构建桌面应用", "en"));
        assert!(needs_translation("Build desktop apps.", "ja"));
        assert!(!needs_translation("これはテストです", "ja"));
        assert!(needs_translation("这是一个技能", "zh-TW"));
        assert!(!needs_translation("這是一個技能", "zh-TW"));
        assert!(needs_translation("這是一個技能", "zh-CN"));
        assert!(!needs_translation("   ", "zh-CN"));
        assert!(!needs_translation("Build desktop apps.", "klingon"));
    }

    #[test]
    fn fill_returns_cached_entries_and_deduplicates_sources() {
        let _guard = crate::config::test_env_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = TempDir::new().unwrap();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
        }

        save_config(&TranslationConfig {
            engine: Engine::Machine,
            ..TranslationConfig::default()
        })
        .unwrap();
        remember("Hello", "zh-CN", "你好");

        let report = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(fill(
                vec!["Hello".into(), "Hello".into(), "你好".into()],
                "zh-CN",
                LlmAuth::default(),
            ));

        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::remove_var("SKILLSTAR_DATA_DIR");
        }

        assert_eq!(
            report.done,
            vec![Translation {
                source: "Hello".into(),
                text: "你好".into(),
            }]
        );
        assert!(report.rejection.is_none());
    }
}
