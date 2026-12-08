//! Persistent translation cache.
//!
//! Entries are rebuildable from the source text and the current engine, so
//! the file lives under `cache/`. The in-memory map reloads when the data
//! root changes, which is what tests do.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::config;

#[derive(Default, Serialize, Deserialize)]
struct File {
    entries: HashMap<String, String>,
}

struct Store {
    root: PathBuf,
    entries: HashMap<String, String>,
}

static MEMORY: Mutex<Option<Store>> = Mutex::new(None);

fn with_store<T>(body: impl FnOnce(&mut Store) -> T) -> T {
    let mut guard = MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = crate::infra::paths::data_root();
    // A store for another data root is replaced the same way a missing one is.
    let store = match guard.as_mut() {
        Some(store) if store.root == root => store,
        _ => guard.insert(Store::load(root)),
    };
    body(store)
}

#[cfg(not(test))]
fn cache_writer_tx() -> &'static std::sync::mpsc::Sender<(PathBuf, HashMap<String, String>)> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<(PathBuf, HashMap<String, String>)>> =
        std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(PathBuf, HashMap<String, String>)>();
        if let Err(error) = std::thread::Builder::new()
            .name("ss-translation-cache-writer".to_string())
            .spawn(move || {
                while let Ok((mut path, mut entries)) = rx.recv() {
                    while let Ok((next_path, next_entries)) = rx.try_recv() {
                        if next_path == path {
                            entries = next_entries;
                        } else {
                            write_cache_file(&path, entries);
                            path = next_path;
                            entries = next_entries;
                        }
                    }
                    write_cache_file(&path, entries);
                }
            }) {
            tracing::warn!("could not start the translation cache writer thread: {error}");
        }
        tx
    })
}

fn write_cache_file(path: &std::path::Path, entries: HashMap<String, String>) {
    let file = File { entries };
    let Ok(content) = serde_json::to_string(&file) else {
        return;
    };
    if let Err(error) = crate::infra::fs_ops::atomic_write(path, content.as_bytes()) {
        tracing::warn!("failed to write translation cache: {error}");
    }
}

impl Store {
    fn load(root: PathBuf) -> Self {
        let path = crate::infra::paths::translation_cache_path();
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<File>(&text).ok())
            .map(|file| file.entries)
            .unwrap_or_default();
        Self { root, entries }
    }

    fn save(&self) {
        let path = crate::infra::paths::translation_cache_path();
        let entries = self.entries.clone();
        #[cfg(not(test))]
        {
            if let Err(err) = cache_writer_tx().send((path, entries)) {
                let (path, entries) = err.0;
                write_cache_file(&path, entries);
            }
        }
        #[cfg(test)]
        {
            write_cache_file(&path, entries);
        }
    }
}

fn active_cache_key(source: &str, target: &str) -> String {
    format!("{}\u{1e}{source}", config::scope_for_active(target))
}

/// Pre-load the persistent translation cache into memory (intended for
/// background startup so the first UI lookup never stalls on disk JSON I/O).
pub fn warm_cache() {
    with_store(|_| {});
}

pub fn lookup(source: &str, target: &str) -> Option<String> {
    let key = active_cache_key(source, target);
    with_store(|store| store.entries.get(&key).cloned())
}

pub fn remember(source: &str, target: &str, translated: &str) {
    let key = active_cache_key(source, target);
    with_store(|store| {
        store.entries.insert(key, translated.to_string());
        store.save();
    });
}

/// Insert a batch of translated entries under one lock and schedule one
/// coalesced cache write instead of rewriting the full JSON file per entry.
pub fn remember_many<'a>(items: impl IntoIterator<Item = (&'a str, &'a str)>, target: &str) {
    let scope = config::scope_for_active(target);
    let pairs: Vec<(String, String)> = items
        .into_iter()
        .map(|(source, translated)| (format!("{scope}\u{1e}{source}"), translated.to_string()))
        .collect();
    if pairs.is_empty() {
        return;
    }
    with_store(|store| {
        for (key, value) in pairs {
            store.entries.insert(key, value);
        }
        store.save();
    });
}

#[cfg(test)]
mod tests {
    use super::{lookup, remember};
    use crate::translation::config::{Engine, TranslationConfig, save_config};
    use tempfile::TempDir;

    #[test]
    fn remembered_text_survives_a_reload_of_the_same_root() {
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
        assert_eq!(lookup("Hello", "zh-CN").as_deref(), Some("你好"));
        assert!(lookup("Hello", "en").is_none());

        {
            let mut guard = super::MEMORY
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
        }
        assert_eq!(lookup("Hello", "zh-CN").as_deref(), Some("你好"));

        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::remove_var("SKILLSTAR_DATA_DIR");
        }
    }

    #[test]
    fn remember_many_persists_batch_and_warm_cache_loads_it() {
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
        super::remember_many([("One", "一"), ("Two", "二")], "zh-CN");
        {
            let mut guard = super::MEMORY
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = None;
        }
        super::warm_cache();
        assert_eq!(lookup("One", "zh-CN").as_deref(), Some("一"));
        assert_eq!(lookup("Two", "zh-CN").as_deref(), Some("二"));

        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::remove_var("SKILLSTAR_DATA_DIR");
        }
    }
}
