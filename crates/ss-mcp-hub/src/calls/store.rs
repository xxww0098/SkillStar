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
use std::io::Write;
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

/// Serialises writes and rollovers inside this process.
static LOG_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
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
    let Ok(line) = serde_json::to_string(record) else {
        return;
    };
    let Some(dir) = current.parent() else {
        return;
    };
    let _guard = lock();
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    if let Err(error) = rotate_if_full(current, previous, max_bytes) {
        tracing::debug!(target: "mcp_calls", error = %error, "the call log could not be rolled over");
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(current) else {
        return;
    };
    // One failure for the record and its newline: neither is retried (see `append`).
    if let Err(error) = file.write_all(line.as_bytes()).and_then(|()| file.write_all(b"\n")) {
        tracing::debug!(target: "mcp_calls", error = %error, "a call-log line was not written");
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

/// Every parseable record of both generations, newest generation first.
pub(crate) fn read_all(current: &Path, previous: &Path) -> Vec<McpCallRecord> {
    let mut records = Vec::new();
    for path in [current, previous] {
        read_generation(path, &mut records);
    }
    records
}

fn read_generation(path: &Path, out: &mut Vec<McpCallRecord>) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    // Lossy on purpose: one half-written or foreign line must not hide the
    // rest of the log.
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(record) = serde_json::from_str::<McpCallRecord>(line) {
            out.push(record);
        }
    }
}

/// Remove both generations; a missing log is not an error.
pub(crate) fn clear(current: &Path, previous: &Path) -> McpHubResult<()> {
    let _guard = lock();
    for path in [current, previous] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}
