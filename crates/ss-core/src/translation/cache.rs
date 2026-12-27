//! Persistent translation cache.
//!
//! Entries are rebuildable from the source text and the current engine, so
//! the file lives under `cache/`. The in-memory map reloads when the data
//! root changes, which is what tests do.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use super::config;

#[derive(Default, Serialize, Deserialize)]
struct File {
    entries: HashMap<String, String>,
}

struct Store {
    root: PathBuf,
    /// Nested map `scope -> (source -> translated)` for zero-alloc lookups.
    by_scope: HashMap<String, HashMap<String, String>>,
}

static MEMORY: RwLock<Option<Store>> = RwLock::new(None);

fn with_store_read<T>(body: impl FnOnce(&Store) -> T) -> T {
    let root = crate::infra::paths::data_root();
    with_store_read_at(&root, body)
}

fn with_store_read_at<T>(root: &std::path::Path, body: impl FnOnce(&Store) -> T) -> T {
    if let Ok(guard) = MEMORY.read()
        && let Some(store) = guard.as_ref()
        && store.root == root
    {
        return body(store);
    }
    with_store_mut(|store| body(store))
}

fn with_store_mut<T>(body: impl FnOnce(&mut Store) -> T) -> T {
    let mut guard = MEMORY
        .write()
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
enum CacheWriteCmd {
    Upsert {
        path: PathBuf,
        scope: String,
        pairs: Vec<(String, String)>,
    },
}

#[cfg(not(test))]
fn cache_writer_tx() -> &'static std::sync::mpsc::Sender<CacheWriteCmd> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<CacheWriteCmd>> =
        std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<CacheWriteCmd>();
        if let Err(error) = std::thread::Builder::new()
            .name("ss-translation-cache-writer".to_string())
            .spawn(move || {
                let mut disk_cache: HashMap<PathBuf, HashMap<String, String>> = HashMap::new();
                while let Ok(first) = rx.recv() {
                    let mut dirty = std::collections::HashSet::new();
                    let mut apply = |cmd: CacheWriteCmd| match cmd {
                        CacheWriteCmd::Upsert { path, scope, pairs } => {
                            let map = disk_cache.entry(path.clone()).or_insert_with(|| {
                                std::fs::read_to_string(&path)
                                    .ok()
                                    .and_then(|text| serde_json::from_str::<File>(&text).ok())
                                    .map(|file| file.entries)
                                    .unwrap_or_default()
                            });
                            for (source, translated) in pairs {
                                let mut key =
                                    String::with_capacity(scope.len() + 1 + source.len());
                                key.push_str(&scope);
                                key.push('\u{1e}');
                                key.push_str(&source);
                                map.insert(key, translated);
                            }
                            dirty.insert(path);
                        }
                    };
                    apply(first);
                    while let Ok(next) = rx.try_recv() {
                        apply(next);
                    }
                    for path in dirty {
                        if let Some(entries) = disk_cache.get(&path) {
                            write_cache_file(&path, entries);
                        }
                    }
                }
            }) {
            tracing::warn!("could not start the translation cache writer thread: {error}");
        }
        tx
    })
}

fn write_cache_file(path: &std::path::Path, entries: &HashMap<String, String>) {
    #[derive(Serialize)]
    struct FileRef<'a> {
        entries: &'a HashMap<String, String>,
    }
    let file = FileRef { entries };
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
        let flat = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<File>(&text).ok())
            .map(|file| file.entries)
            .unwrap_or_default();
        let mut by_scope: HashMap<String, HashMap<String, String>> = HashMap::new();
        for (k, v) in flat {
            if let Some((scope, source)) = k.split_once('\u{1e}') {
                by_scope
                    .entry(scope.to_string())
                    .or_default()
                    .insert(source.to_string(), v);
            }
        }
        Self { root, by_scope }
    }

    fn flatten(&self) -> HashMap<String, String> {
        let total: usize = self.by_scope.values().map(HashMap::len).sum();
        let mut out = HashMap::with_capacity(total);
        for (scope, map) in &self.by_scope {
            for (source, translated) in map {
                let mut key = String::with_capacity(scope.len() + 1 + source.len());
                key.push_str(scope);
                key.push('\u{1e}');
                key.push_str(source);
                out.insert(key, translated.clone());
            }
        }
        out
    }

    #[cfg(not(test))]
    fn enqueue_upsert(&self, scope: &str, pairs: Vec<(String, String)>) {
        let path = crate::infra::paths::translation_cache_path();
        if cache_writer_tx()
            .send(CacheWriteCmd::Upsert {
                path: path.clone(),
                scope: scope.to_string(),
                pairs,
            })
            .is_err()
        {
            let entries = self.flatten();
            write_cache_file(&path, &entries);
        }
    }

    #[cfg(test)]
    fn enqueue_upsert(&self, _scope: &str, _pairs: Vec<(String, String)>) {
        let path = crate::infra::paths::translation_cache_path();
        let entries = self.flatten();
        write_cache_file(&path, &entries);
    }
}

/// Pre-load the persistent translation cache into memory (intended for
/// background startup so the first UI lookup never stalls on disk JSON I/O).
pub fn warm_cache() {
    with_store_read(|_| {});
}

pub fn lookup(source: &str, target: &str) -> Option<String> {
    let root = crate::infra::paths::data_root();
    let scope = config::scope_for_active_at(&root, target);
    with_store_read_at(&root, |store| {
        store
            .by_scope
            .get(&scope)
            .and_then(|map| map.get(source))
            .cloned()
    })
}

pub fn remember(source: &str, target: &str, translated: &str) {
    let scope = config::scope_for_active(target);
    let pairs = vec![(source.to_string(), translated.to_string())];
    with_store_mut(|store| {
        store
            .by_scope
            .entry(scope.clone())
            .or_default()
            .insert(source.to_string(), translated.to_string());
        store.enqueue_upsert(&scope, pairs);
    });
}

/// Insert a batch of translated entries under one lock and schedule one
/// coalesced cache write instead of rewriting the full JSON file per entry.
pub fn remember_many<'a>(items: impl IntoIterator<Item = (&'a str, &'a str)>, target: &str) {
    let scope = config::scope_for_active(target);
    let pairs: Vec<(String, String)> = items
        .into_iter()
        .map(|(source, translated)| (source.to_string(), translated.to_string()))
        .collect();
    if pairs.is_empty() {
        return;
    }
    with_store_mut(|store| {
        let bucket = store.by_scope.entry(scope.clone()).or_default();
        for (source, translated) in &pairs {
            bucket.insert(source.clone(), translated.clone());
        }
        store.enqueue_upsert(&scope, pairs);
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
                .write()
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
                .write()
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
