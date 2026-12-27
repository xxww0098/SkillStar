//! BM25 recall over installed skills and local learnings, plus neighbor boost.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ss_core::infra::error::AppError;
use ss_core::types::parse_skill_content;

use super::store::{self, RecallEvent};

const K1: f32 = 1.2;
const B: f32 = 0.75;
const NEIGHBOR_BOOST: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallKind {
    Skill,
    Learning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallHit {
    pub kind: RecallKind,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub score: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_name: Option<String>,
}

struct Doc {
    kind: RecallKind,
    id: String,
    title: String,
    snippet: String,
    skill_name: Option<String>,
    tokens: Vec<String>,
    neighbors: Vec<String>,
}

pub fn recall(query: &str, limit: usize, now: DateTime<Utc>) -> Result<Vec<RecallHit>, AppError> {
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 50);
    let docs = corpus()?;
    if docs.is_empty() {
        return Ok(Vec::new());
    }

    let scored = score_docs(&tokens, &docs);
    let hits: Vec<RecallHit> = scored
        .into_iter()
        .take(limit)
        .map(|(doc, score)| RecallHit {
            kind: doc.kind,
            id: doc.id.clone(),
            title: doc.title.clone(),
            snippet: doc.snippet.clone(),
            score,
            skill_name: doc.skill_name.clone(),
        })
        .collect();

    if !hits.is_empty() {
        store::mutate(|store| {
            for hit in &hits {
                store.recall_events.push(RecallEvent {
                    id: hit.id.clone(),
                    kind: hit.kind,
                    at: now,
                });
            }
            Ok(())
        })?;
    }

    Ok(hits)
}

/// BM25 over installed skills only. Does not read or write `state/team.json`.
pub struct InstalledSkillHit {
    pub id: String,
    pub title: String,
    pub snippet: String,
    /// Frontmatter-only description (empty if absent, never the SKILL.md body).
    pub description: String,
    pub score: f32,
}

#[derive(Clone)]
struct CachedSkillDoc {
    id: String,
    snippet: String,
    description: String,
    doc_len: f32,
    tf: HashMap<String, usize>,
}

struct CachedSkillCorpus {
    hub_dir: std::path::PathBuf,
    local_dir: std::path::PathBuf,
    /// Sorted `(name, is_local, len, mtime_nanos)` fingerprint of every SKILL.md.
    fingerprint: Vec<(String, bool, u64, u128)>,
    docs: Vec<CachedSkillDoc>,
    avgdl: f32,
    df: HashMap<String, usize>,
}

static SKILL_CORPUS_CACHE: std::sync::LazyLock<
    std::sync::RwLock<Option<CachedSkillCorpus>>,
> = std::sync::LazyLock::new(|| std::sync::RwLock::new(None));

fn skill_file_stamp(path: &std::path::Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime_nanos = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((meta.len(), mtime_nanos))
}

type SkillFingerprintScan = (Vec<(String, bool, u64, u128)>, Vec<(String, std::path::PathBuf)>);

fn scan_skill_fingerprint(
    hub_dir: &std::path::Path,
    local_dir: &std::path::Path,
) -> SkillFingerprintScan {
    let mut seen: std::collections::BTreeMap<String, (bool, std::path::PathBuf, u64, u128)> =
        std::collections::BTreeMap::new();
    for (is_local, root) in [(false, hub_dir), (true, local_dir)] {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || crate::content::validate_skill_name(&name).is_err() {
                continue;
            }
            if seen.contains_key(&name) {
                continue;
            }
            let skill_md = entry.path().join("SKILL.md");
            if let Some((len, mtime_nanos)) = skill_file_stamp(&skill_md) {
                seen.insert(name, (is_local, skill_md, len, mtime_nanos));
            }
        }
    }
    let mut fp = Vec::with_capacity(seen.len());
    let mut files = Vec::with_capacity(seen.len());
    for (name, (is_local, path, len, mtime_nanos)) in seen {
        fp.push((name.clone(), is_local, len, mtime_nanos));
        files.push((name, path));
    }
    (fp, files)
}

fn load_cached_skill_corpus<T>(f: impl FnOnce(&CachedSkillCorpus) -> T) -> T {
    let hub_dir = ss_core::infra::paths::hub_skills_dir();
    let local_dir = ss_core::infra::paths::local_skills_dir();
    let (fp, files) = scan_skill_fingerprint(&hub_dir, &local_dir);
    if let Ok(guard) = SKILL_CORPUS_CACHE.read()
        && let Some(cached) = guard.as_ref()
        && cached.hub_dir == hub_dir
        && cached.local_dir == local_dir
        && cached.fingerprint == fp
    {
        return f(cached);
    }

    let mut docs = Vec::with_capacity(files.len());
    let mut df: HashMap<String, usize> = HashMap::new();
    let mut total_tokens = 0usize;
    for (name, path) in files {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let parsed = parse_skill_content(name.clone(), raw);
        let description = parsed.description.clone().unwrap_or_default();
        let body = parsed.content.trim();
        let snippet = if description.is_empty() {
            snippet_of(body)
        } else {
            description.clone()
        };
        let weighted = format!("{name} {name} {name} {name} {description} {description} {body}");
        let tokens = tokenize(&weighted);
        total_tokens += tokens.len();
        let mut tf: HashMap<String, usize> = HashMap::new();
        for tok in tokens {
            *tf.entry(tok).or_insert(0) += 1;
        }
        for tok in tf.keys() {
            *df.entry(tok.clone()).or_insert(0) += 1;
        }
        let doc_len = tf.values().sum::<usize>() as f32;
        docs.push(CachedSkillDoc {
            id: name,
            snippet,
            description,
            doc_len,
            tf,
        });
    }
    let avgdl = total_tokens as f32 / (docs.len() as f32).max(1.0);
    let corpus = CachedSkillCorpus {
        hub_dir,
        local_dir,
        fingerprint: fp,
        docs,
        avgdl,
        df,
    };
    let out = f(&corpus);
    if let Ok(mut guard) = SKILL_CORPUS_CACHE.write() {
        *guard = Some(corpus);
    }
    out
}

pub fn search_installed_skills(
    query: &str,
    limit: usize,
) -> Result<Vec<InstalledSkillHit>, AppError> {
    let tokens = tokenize(query);
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 12);
    let mut unique_query: Vec<&str> = Vec::with_capacity(tokens.len());
    let mut seen: HashSet<&str> = HashSet::with_capacity(tokens.len());
    for token in &tokens {
        if seen.insert(token.as_str()) {
            unique_query.push(token.as_str());
        }
    }
    Ok(load_cached_skill_corpus(|corpus| {
        if corpus.docs.is_empty() {
            return Vec::new();
        }
        let n_docs = corpus.docs.len() as f32;
        let idfs: Vec<(&str, f32)> = unique_query
            .iter()
            .filter_map(|&term| {
                let n = *corpus.df.get(term)? as f32;
                let idf = ((n_docs - n + 0.5) / (n + 0.5) + 1.0).ln();
                Some((term, idf))
            })
            .collect();
        if idfs.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(&CachedSkillDoc, f32)> = Vec::new();
        for doc in &corpus.docs {
            if doc.doc_len == 0.0 {
                continue;
            }
            let norm = K1 * (1.0 - B + B * (doc.doc_len / corpus.avgdl.max(1.0)));
            let mut score = 0.0f32;
            for &(term, idf) in &idfs {
                if let Some(&count) = doc.tf.get(term) {
                    let term_tf = count as f32;
                    score += idf * (term_tf * (K1 + 1.0)) / (term_tf + norm);
                }
            }
            if score > 0.0 {
                hits.push((doc, score));
            }
        }
        hits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        hits.into_iter()
            .take(limit)
            .map(|(doc, score)| InstalledSkillHit {
                id: doc.id.clone(),
                title: doc.id.clone(),
                snippet: doc.snippet.clone(),
                description: doc.description.clone(),
                score,
            })
            .collect()
    }))
}

/// Fast existence check for one skill name without scanning all installed skills.
pub fn is_skill_installed(name: &str) -> bool {
    if crate::content::validate_skill_name(name).is_err() {
        return false;
    }
    ss_core::infra::paths::hub_skills_dir()
        .join(name)
        .join("SKILL.md")
        .is_file()
        || ss_core::infra::paths::local_skills_dir()
            .join(name)
            .join("SKILL.md")
            .is_file()
}

pub(crate) fn tokenize(query: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut latin = String::new();
    let mut cjk: Vec<char> = Vec::new();

    let flush_latin = |latin: &mut String, tokens: &mut Vec<String>| {
        if latin.is_empty() {
            return;
        }
        let lowered = latin.to_ascii_lowercase();
        latin.clear();
        if lowered.len() < 2 || is_stopword(&lowered) {
            return;
        }
        tokens.push(lowered);
    };
    let flush_cjk = |cjk: &mut Vec<char>, tokens: &mut Vec<String>| {
        if cjk.is_empty() {
            return;
        }
        for ch in cjk.iter() {
            tokens.push(ch.to_string());
        }
        for window in cjk.windows(2) {
            tokens.push(format!("{}{}", window[0], window[1]));
        }
        cjk.clear();
    };

    for ch in query.chars() {
        if ch.is_ascii_alphanumeric() {
            flush_cjk(&mut cjk, &mut tokens);
            latin.push(ch);
        } else if is_cjk(ch) {
            flush_latin(&mut latin, &mut tokens);
            cjk.push(ch);
        } else {
            flush_latin(&mut latin, &mut tokens);
            flush_cjk(&mut cjk, &mut tokens);
        }
    }
    flush_latin(&mut latin, &mut tokens);
    flush_cjk(&mut cjk, &mut tokens);
    tokens
}

fn is_cjk(ch: char) -> bool {
    matches!(ch,
        '\u{4e00}'..='\u{9fff}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{f900}'..='\u{faff}'
    )
}

fn is_stopword(token: &str) -> bool {
    matches!(
        token,
        "a" | "an" | "the" | "and" | "or" | "of" | "to" | "for" | "in" | "on" | "is" | "it" | "at"
    )
}

fn skill_docs() -> Result<Vec<Doc>, AppError> {
    Ok(load_cached_skill_corpus(|corpus| {
        corpus
            .docs
            .iter()
            .map(|doc| {
                let mut tokens = Vec::new();
                for (tok, &count) in &doc.tf {
                    for _ in 0..count {
                        tokens.push(tok.clone());
                    }
                }
                Doc {
                    kind: RecallKind::Skill,
                    id: doc.id.clone(),
                    title: doc.id.clone(),
                    snippet: doc.snippet.clone(),
                    skill_name: Some(doc.id.clone()),
                    tokens,
                    neighbors: Vec::new(),
                }
            })
            .collect()
    }))
}

fn corpus() -> Result<Vec<Doc>, AppError> {
    let mut docs = skill_docs()?;
    let store = store::load()?;
    let mut neighbors: HashMap<String, HashSet<String>> = HashMap::new();
    for learning in &store.learnings {
        if let Some(skill) = learning.skill_name.as_ref() {
            neighbors
                .entry(learning.id.clone())
                .or_default()
                .insert(skill.clone());
            neighbors
                .entry(skill.clone())
                .or_default()
                .insert(learning.id.clone());
        }
        let tags = learning.tags.join(" ");
        let weighted = format!(
            "{} {} {} {tags} {}",
            learning.title, learning.title, learning.title, learning.body
        );
        docs.push(Doc {
            kind: RecallKind::Learning,
            id: learning.id.clone(),
            title: learning.title.clone(),
            snippet: snippet_of(&learning.body),
            skill_name: learning.skill_name.clone(),
            tokens: tokenize(&weighted),
            neighbors: learning.skill_name.clone().into_iter().collect(),
        });
    }

    for doc in &mut docs {
        if let Some(set) = neighbors.get(&doc.id) {
            doc.neighbors.extend(set.iter().cloned());
        }
    }
    Ok(docs)
}

pub fn installed_skill_names() -> Vec<String> {
    let mut names = std::collections::BTreeSet::new();
    for root in [
        ss_core::infra::paths::hub_skills_dir(),
        ss_core::infra::paths::local_skills_dir(),
    ] {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if crate::content::validate_skill_name(&name).is_err() {
                continue;
            }
            if entry.path().join("SKILL.md").is_file() {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

fn snippet_of(text: &str) -> String {
    let flat: String = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = flat.chars();
    let taken: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn score_docs<'a>(query: &[String], docs: &'a [Doc]) -> Vec<(&'a Doc, f32)> {
    let n_docs = docs.len() as f32;
    let avgdl = docs.iter().map(|doc| doc.tokens.len() as f32).sum::<f32>() / n_docs.max(1.0);

    let mut df: HashMap<&str, usize> = HashMap::new();
    for doc in docs {
        let unique: HashSet<&str> = doc.tokens.iter().map(String::as_str).collect();
        for token in unique {
            *df.entry(token).or_insert(0) += 1;
        }
    }

    let mut lexical: Vec<(&Doc, f32)> = docs
        .iter()
        .filter_map(|doc| {
            let score = bm25(query, &doc.tokens, avgdl, n_docs, &df);
            (score > 0.0).then_some((doc, score))
        })
        .collect();

    let matched_ids: HashSet<&str> = lexical.iter().map(|(doc, _)| doc.id.as_str()).collect();
    for (doc, score) in &mut lexical {
        if doc
            .neighbors
            .iter()
            .any(|neighbor| matched_ids.contains(neighbor.as_str()))
        {
            *score += NEIGHBOR_BOOST;
        }
    }

    let admitted: HashSet<&str> = lexical.iter().map(|(doc, _)| doc.id.as_str()).collect();
    for doc in docs {
        if admitted.contains(doc.id.as_str()) {
            continue;
        }
        if doc
            .neighbors
            .iter()
            .any(|neighbor| matched_ids.contains(neighbor.as_str()))
        {
            lexical.push((doc, NEIGHBOR_BOOST));
        }
    }

    lexical.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    lexical
}

fn bm25(
    query: &[String],
    doc_tokens: &[String],
    avgdl: f32,
    n_docs: f32,
    df: &HashMap<&str, usize>,
) -> f32 {
    if doc_tokens.is_empty() {
        return 0.0;
    }
    let mut tf: HashMap<&str, usize> = HashMap::new();
    for token in doc_tokens {
        *tf.entry(token.as_str()).or_insert(0) += 1;
    }
    let doc_len = doc_tokens.len() as f32;
    let mut score = 0.0;
    let mut seen = HashSet::new();
    for term in query {
        if !seen.insert(term.as_str()) {
            continue;
        }
        let term_tf = *tf.get(term.as_str()).unwrap_or(&0) as f32;
        if term_tf == 0.0 {
            continue;
        }
        let n = *df.get(term.as_str()).unwrap_or(&0) as f32;
        let idf = ((n_docs - n + 0.5) / (n + 0.5) + 1.0).ln();
        let denom = term_tf + K1 * (1.0 - B + B * (doc_len / avgdl.max(1.0)));
        score += idf * (term_tf * (K1 + 1.0)) / denom;
    }
    score
}
