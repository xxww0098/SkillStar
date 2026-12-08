//! Optimistic reads and ordered persistence shared by the settings facades.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::SystemTime;

type FileStamp = Option<(u64, Option<SystemTime>)>;
type Write<T, P> = (P, Arc<T>);

struct Cache<T> {
    disk: Option<(PathBuf, FileStamp, T)>,
    pending: BTreeMap<PathBuf, Arc<T>>,
}

impl<T: Clone> Cache<T> {
    fn read(&mut self, path: &Path, load: fn(&Path) -> T) -> T {
        if let Some(value) = self.pending.get(path) {
            return (**value).clone();
        }
        let stamp = std::fs::metadata(path)
            .ok()
            .map(|m| (m.len(), m.modified().ok()));
        if let Some((cached_path, cached_stamp, value)) = &self.disk
            && cached_path == path
            && *cached_stamp == stamp
        {
            return value.clone();
        }
        let value = load(path);
        self.disk = Some((path.to_owned(), stamp, value.clone()));
        value
    }

    fn finish(&mut self, path: &Path, value: &Arc<T>) {
        if self
            .pending
            .get(path)
            .is_some_and(|latest| Arc::ptr_eq(latest, value))
        {
            self.pending.remove(path);
            // Reload the actual file after normalization, an external edit, or a failed write.
            self.disk = None;
        }
    }
}

pub(super) struct SettingsFile<T, P = PathBuf> {
    thread: &'static str,
    load: fn(&Path) -> T,
    persist: fn(&P, &T) -> Result<(), String>,
    cache: Mutex<Cache<T>>,
    writer: OnceLock<mpsc::Sender<Write<T, P>>>,
}

impl<T: Clone + Send + Sync + 'static, P: AsRef<Path> + Clone + Send + Sync + 'static>
    SettingsFile<T, P>
{
    pub(super) const fn new(
        thread: &'static str,
        load: fn(&Path) -> T,
        persist: fn(&P, &T) -> Result<(), String>,
    ) -> Self {
        Self {
            thread,
            load,
            persist,
            cache: Mutex::new(Cache {
                disk: None,
                pending: BTreeMap::new(),
            }),
            writer: OnceLock::new(),
        }
    }

    /// Take the cache lock. Poisoning is fatal: a thread that panicked
    /// mid-edit may have left `pending` and `disk` out of step.
    #[expect(clippy::expect_used, reason = "a poisoned cache lock means a thread panicked mid-edit; serving settings from a half-applied cache is worse than failing")]
    fn lock(&self) -> std::sync::MutexGuard<'_, Cache<T>> {
        self.cache.lock().expect("settings cache poisoned")
    }

    pub(super) fn read(&self, path: &Path) -> T {
        self.lock().read(path, self.load)
    }

    pub(super) fn replace(&'static self, path: P, value: T) -> Result<(), String> {
        let mut cache = self.lock();
        self.submit(&mut cache, path, value, !cfg!(test))
    }

    #[cfg(test)]
    pub(super) fn enqueue(&'static self, path: P, value: T) -> Result<(), String> {
        let mut cache = self.lock();
        self.submit(&mut cache, path, value, true)
    }

    pub(super) fn edit(&'static self, path: P, edit: impl FnOnce(&mut T)) -> Result<(), String> {
        let mut cache = self.lock();
        let mut value = cache.read(path.as_ref(), self.load);
        edit(&mut value);
        self.submit(&mut cache, path, value, !cfg!(test))
    }

    fn submit(
        &'static self,
        cache: &mut Cache<T>,
        path: P,
        value: T,
        background: bool,
    ) -> Result<(), String> {
        let value = Arc::new(value);
        cache
            .pending
            .insert(path.as_ref().to_owned(), value.clone());
        if background {
            let sender = self.writer.get_or_init(|| {
                let (sender, receiver) = mpsc::channel();
                if let Err(error) = std::thread::Builder::new()
                    .name(self.thread.into())
                    .spawn(move || {
                        drain(receiver, |(path, value)| {
                            if let Err(error) = (self.persist)(&path, &value) {
                                eprintln!(
                                    "{}: failed to persist {}: {error}",
                                    self.thread,
                                    path.as_ref().display()
                                );
                            }
                            self.lock().finish(path.as_ref(), &value);
                        });
                    })
                {
                    // Every save then takes the synchronous path below.
                    eprintln!("{}: could not start its writer thread; saves run inline: {error}", self.thread);
                }
                sender
            });
            // Enqueue under the mutation lock so concurrent callers reach disk in edit order.
            if sender.send((path.clone(), value.clone())).is_ok() {
                return Ok(());
            }
        }
        // A disconnected writer and deterministic native unit tests use the same persistence path.
        let result = (self.persist)(&path, &value);
        cache.finish(path.as_ref(), &value);
        result
    }
}

fn drain<T, P: AsRef<Path>>(
    receiver: mpsc::Receiver<Write<T, P>>,
    mut persist: impl FnMut(Write<T, P>),
) {
    while let Ok(mut current) = receiver.recv() {
        for next in receiver.try_iter() {
            if current.0.as_ref() != next.0.as_ref() {
                persist(current);
            }
            current = next;
        }
        persist(current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn burst_writes_coalesce_only_consecutive_edits_to_the_same_path() {
        let (tx, rx) = mpsc::channel::<Write<i32, PathBuf>>();
        for (path, value) in [("a", 1), ("a", 2), ("b", 3), ("a", 4)] {
            tx.send((path.into(), Arc::new(value))).unwrap();
        }
        drop(tx);
        let mut writes = Vec::new();
        drain(rx, |(path, value)| writes.push((path, *value)));
        assert_eq!(
            writes,
            [(PathBuf::from("a"), 2), ("b".into(), 3), ("a".into(), 4)]
        );
    }

    #[test]
    fn worker_persists_to_the_captured_path_and_recovers_after_an_io_failure() {
        static DONE: OnceLock<mpsc::Sender<()>> = OnceLock::new();
        static FILE: SettingsFile<String> = SettingsFile::new(
            "settings-test-writer",
            |path| std::fs::read_to_string(path).unwrap_or_default(),
            |path, value| {
                std::fs::write(path, value).map_err(|e| e.to_string())?;
                if path.ends_with("barrier") {
                    DONE.get().unwrap().send(()).unwrap();
                }
                Ok(())
            },
        );
        let (done, finished) = mpsc::channel();
        DONE.set(done).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        let blocked = dir.path().join("missing/child");
        let enqueue = |path: &Path, value: &str| {
            FILE.enqueue(path.to_owned(), value.to_owned()).unwrap();
        };
        enqueue(&a, "old");
        enqueue(&b, "other root");
        enqueue(&a, "latest");
        enqueue(&blocked, "unwritten");
        enqueue(&dir.path().join("barrier"), "done");
        finished
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "latest");
        assert_eq!(FILE.read(&b), "other root");
        assert_eq!(FILE.read(&blocked), "");
    }

    #[test]
    fn finishing_an_older_write_keeps_newer_pending_edits_across_root_switches() {
        let mut cache = Cache {
            disk: None,
            pending: BTreeMap::new(),
        };
        let a = Path::new("a");
        let b = Path::new("b");
        let first = Arc::new(1);
        let latest = Arc::new(3);
        cache.pending.insert(a.into(), first.clone());
        cache.pending.insert(b.into(), Arc::new(2));
        cache.pending.insert(a.into(), latest.clone());
        cache.finish(a, &first);
        assert_eq!(cache.read(a, |_| 0), 3);
        assert_eq!(cache.read(b, |_| 0), 2);
        cache.finish(a, &latest);
        assert_eq!(cache.read(a, |_| 0), 0);
    }
}
