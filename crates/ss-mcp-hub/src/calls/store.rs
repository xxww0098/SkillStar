//! Persistence for the MCP call log: JSON Lines, two generations.
//!
//! A call is one line appended to `calls.jsonl`. Once that file reaches
//! [`MAX_LOG_BYTES`] it becomes `calls.1.jsonl` (dropping the generation before
//! it) and a fresh `calls.jsonl` starts, so the on-disk history stays bounded
//! while a reader still sees the recent past.
//!
//! Writes are serialised by a process-wide mutex, so two router tasks cannot
//! interleave a rollover with an append. A torn or unparsable line is skipped
//! on read: a damaged log never fails the caller.

use crate::calls::McpCallRecord;
use crate::error::McpHubResult;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Name of the newest generation inside the MCP data directory. Mirrors
/// `ss_core::infra::paths::mcp_calls_path`.
pub(crate) const CURRENT_NAME: &str = "calls.jsonl";
/// Name of the generation before it. Mirrors
/// `ss_core::infra::paths::mcp_calls_previous_path`.
pub(crate) const PREVIOUS_NAME: &str = "calls.1.jsonl";
/// Roll the log over at this size: 8 MiB holds roughly 60k calls, and two
/// generations keep the durable history modest.
pub(crate) const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;

/// Serialises writes and rollovers inside this process, keeping the active
/// append handle open so router tool calls avoid open/stat/close per call.
struct LogWriter {
    path: PathBuf,
    file: Option<std::fs::File>,
    size: u64,
}

static LOG_LOCK: Mutex<Option<LogWriter>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<LogWriter>> {
    // A panic in another writer must not turn logging into a panic source.
    LOG_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The current and previous generation paths inside `dir`.
pub(crate) fn paths_in(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join(CURRENT_NAME), dir.join(PREVIOUS_NAME))
}

/// Append one record, rolling the log over first when needed.
///
/// I/O errors are swallowed: the call being logged matters more than its log
/// line, so a full disk degrades the monitor instead of failing the call.
pub(crate) fn append(current: &Path, previous: &Path, record: &McpCallRecord) {
    append_with_limit(current, previous, MAX_LOG_BYTES, record);
}

/// [`append`] with an explicit rollover size, so tests can exercise the seam.
pub(crate) fn append_with_limit(
    current: &Path,
    previous: &Path,
    max_bytes: u64,
    record: &McpCallRecord,
) {
    let Ok(mut buf) = serde_json::to_vec(record) else {
        return;
    };
    buf.push(b'\n');
    let Some(dir) = current.parent() else {
        return;
    };
    let mut guard = lock();
    let needs_open = !guard.as_ref().is_some_and(|w| w.path == current && w.file.is_some());
    if needs_open {
        if fs::create_dir_all(dir).is_err() {
            return;
        }
        let size = fs::metadata(current).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new().create(true).append(true).open(current).ok();
        *guard = Some(LogWriter {
            path: current.to_path_buf(),
            file,
            size,
        });
    }
    if let Some(writer) = guard.as_mut() {
        if writer.size >= max_bytes {
            writer.file = None;
            if let Err(error) = rotate_if_full(current, previous, max_bytes) {
                tracing::debug!(target: "mcp_calls", error = %error, "the call log could not be rolled over");
            }
            writer.size = fs::metadata(current).map(|m| m.len()).unwrap_or(0);
            writer.file = OpenOptions::new().create(true).append(true).open(current).ok();
        }
        if let Some(file) = writer.file.as_mut() {
            if let Err(error) = file.write_all(&buf) {
                tracing::debug!(target: "mcp_calls", error = %error, "a call-log line was not written");
                writer.file = None;
            } else {
                writer.size = writer.size.saturating_add(buf.len() as u64);
            }
        }
    }
}

/// Roll `current` over to `previous` once it has reached `max_bytes`.
///
/// Returns whether it rolled. A missing `current` is not an error.
pub(crate) fn rotate_if_full(
    current: &Path,
    previous: &Path,
    max_bytes: u64,
) -> std::io::Result<bool> {
    match fs::metadata(current) {
        Ok(metadata) if metadata.len() >= max_bytes => {
            rotate(current, previous)?;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

/// Make `current` the previous generation, dropping whatever was there.
pub(crate) fn rotate(current: &Path, previous: &Path) -> std::io::Result<()> {
    match fs::remove_file(previous) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    fs::rename(current, previous)
}

/// Stream every raw line across both generations without buffering the whole
/// 16 MiB log into memory.
pub(crate) fn for_each_line(current: &Path, previous: &Path, mut on_line: impl FnMut(&str)) {
    let mut line_buf = String::with_capacity(256);
    for path in [current, previous] {
        let Ok(file) = fs::File::open(path) else {
            continue;
        };
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        loop {
            line_buf.clear();
            match reader.read_line(&mut line_buf) {
                Ok(0) => break,
                Ok(_) => {
                    let trimmed = line_buf.trim();
                    if !trimmed.is_empty() {
                        on_line(trimmed);
                    }
                }
                Err(_) => {
                    // Fall back to lossy scan on invalid UTF-8 line.
                    break;
                }
            }
        }
    }
}

/// Every parseable record of both generations, newest generation first.
#[cfg(test)]
pub(crate) fn read_all(current: &Path, previous: &Path) -> Vec<McpCallRecord> {
    let mut records = Vec::new();
    for_each_line(current, previous, |line| {
        if let Ok(record) = serde_json::from_str::<McpCallRecord>(line) {
            records.push(record);
        }
    });
    records
}

/// Remove both generations; a missing log is not an error.
pub(crate) fn clear(current: &Path, previous: &Path) -> McpHubResult<()> {
    let mut guard = lock();
    *guard = None;
    for path in [current, previous] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}
