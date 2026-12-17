//! Fetching the installer of a release: resumable, and checked against the
//! size and SHA-256 digest GitHub lists for the asset.
//!
//! The transfer goes straight to GitHub through the user's proxy settings and
//! never through an accelerator (D-138): the digest it is checked against
//! comes from the same GitHub API, so a mirror in between would vouch for
//! itself.

use std::io::Read;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::infra::http_client::probe_http_client_streaming;

use super::UpdateRecord;

/// Progress reaches the caller at most this often while a transfer runs; the
/// transfer itself is not throttled, and the final byte is always reported.
const REPORT_EVERY: std::time::Duration = std::time::Duration::from_millis(250);
const READ_BUFFER: usize = 256 * 1024;
const MISMATCH: &str = "the installer does not match the SHA-256 digest GitHub lists";

/// Why a transfer stopped. A resumed transfer that does not check out is
/// retried once from the beginning: the bytes already on disk may be what is
/// wrong.
pub(super) enum Failure {
    CorruptResume,
    Other(anyhow::Error),
}

/// A failed step of the transfer as a [`Failure::Other`].
fn failed<T>(result: Result<T>) -> Result<T, Failure> {
    result.map_err(Failure::Other)
}

/// The installer file once it is complete, and the file it grows in meanwhile.
pub(super) fn installer_paths(record: &UpdateRecord) -> (PathBuf, PathBuf) {
    let installer = record.installer_path();
    let mut part = installer.clone().into_os_string();
    part.push(".part");
    (installer, PathBuf::from(part))
}

/// Bring the installer of `record` to the cache: resume what a previous
/// attempt left, or start over. Returns its size in bytes. `current` is the
/// running version, named in the user agent as the release check names it.
pub(super) async fn fetch(
    record: &UpdateRecord,
    current: &str,
    mut report: impl FnMut(u64, Option<u64>),
) -> Result<u64> {
    let outcome = match fetch_once(record, current, false, &mut report).await {
        Err(Failure::CorruptResume) => {
            tracing::debug!(target: "release_update", "a resumed download did not check out; starting over");
            fetch_once(record, current, true, &mut report).await
        }
        other => other,
    };
    outcome.map_err(|failure| match failure {
        Failure::Other(error) => error,
        // A transfer that started from nothing cannot be a corrupt resume;
        // the digest is what failed, and that is the reason to give.
        Failure::CorruptResume => anyhow!(MISMATCH),
    })
}

async fn fetch_once(
    record: &UpdateRecord,
    current: &str,
    restart: bool,
    report: &mut impl FnMut(u64, Option<u64>),
) -> Result<u64, Failure> {
    let (installer, part) = installer_paths(record);
    if let Some(parent) = installer.parent() {
        failed(std::fs::create_dir_all(parent).context("the update cache is not writable"))?;
    }

    let mut resume_from = 0;
    if !restart {
        match std::fs::metadata(&part) {
            // A partial file counts only while it is shorter than what is expected.
            Ok(meta) if meta.is_file() && meta.len() > 0 && incomplete(record, meta.len()) => {
                resume_from = meta.len();
            }
            _ => {}
        }
    }
    if resume_from == 0 {
        std::fs::remove_file(&part).ok();
    }

    let client = failed(probe_http_client_streaming(&record.asset_url).context("the HTTP client for the installer could not be built"))?;
    let mut request = client
        .get(&record.asset_url)
        .header(reqwest::header::USER_AGENT, format!("skillstar/{current}"));
    if resume_from > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={resume_from}-"));
    }
    let mut response = failed(
        request
            .send()
            .await
            .with_context(|| format!("the installer could not be fetched from {}", record.asset_url)),
    )?;
    let append = if response.status() == StatusCode::PARTIAL_CONTENT && resume_from > 0 {
        true
    } else if response.status() == StatusCode::OK {
        // A server that ignores the range sends the whole body: start over.
        false
    } else {
        return Err(Failure::Other(anyhow!(
            "the installer could not be fetched: {} returned HTTP {}",
            record.asset_url,
            response.status().as_u16()
        )));
    };

    let mut file = failed(
        tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&part)
            .await
            .context("the download file is not writable"),
    )?;

    // The digest covers the whole file, so a resumed transfer starts from the
    // digest of what is already there.
    let mut hasher = Sha256::new();
    if append {
        let mut buffer = Vec::new();
        failed(
            async {
                let existing = tokio::fs::File::open(&part).await?;
                tokio::io::BufReader::new(existing).read_to_end(&mut buffer).await
            }
            .await
            .context("the partial download could not be read"),
        )?;
        hasher.update(&buffer);
    }

    let total = if append {
        response
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(content_range_total)
            .or_else(|| response.content_length().map(|len| resume_from.saturating_add(len)))
    } else {
        response.content_length()
    }
    .or((record.asset_size > 0).then_some(record.asset_size));

    // A transfer that starts over counts from nothing, whatever was on disk.
    let mut received = if append { resume_from } else { 0 };
    let mut last_report = Instant::now();
    report(received, total);
    while let Some(chunk) = response.chunk().await.map_err(transfer_error)? {
        failed(file.write_all(&chunk).await.context("the download could not be written"))?;
        hasher.update(&chunk);
        received = received.saturating_add(chunk.len() as u64);
        if last_report.elapsed() >= REPORT_EVERY {
            report(received, total);
            last_report = Instant::now();
        }
    }
    failed(file.flush().await.context("the download could not be written"))?;
    file.sync_all().await.ok(); // Durability is a nicety: the digest check catches a torn file.
    report(received, total);

    let digest: [u8; 32] = hasher.finalize().into();
    if let Err(error) = check(record, received, &digest) {
        // A bad file must not be resumed from.
        std::fs::remove_file(&part).ok();
        return Err(if append { Failure::CorruptResume } else { Failure::Other(error) });
    }

    // Windows does not replace an existing file on rename.
    std::fs::remove_file(&installer).ok();
    failed(std::fs::rename(&part, &installer).context("the download could not be completed"))?;
    Ok(received)
}

fn incomplete(record: &UpdateRecord, len: u64) -> bool {
    record.asset_size == 0 || len < record.asset_size
}

fn transfer_error(error: reqwest::Error) -> Failure {
    Failure::Other(anyhow::Error::new(error).context("the download stopped"))
}

/// The total after the slash of `bytes <first>-<last>/<total>`; `*` is unknown.
fn content_range_total(value: &str) -> Option<u64> {
    let after_slash = value.rsplit_once('/')?.1;
    if after_slash == "*" {
        return None;
    }
    after_slash.trim().parse().ok()
}

/// `len` and `digest` against what GitHub lists. A size is always checked; a
/// digest only when GitHub published one.
fn check(record: &UpdateRecord, len: u64, digest: &[u8; 32]) -> Result<()> {
    if record.asset_size != 0 && len != record.asset_size {
        anyhow::bail!("the installer is {len} bytes; GitHub lists {}", record.asset_size);
    }
    if !record.asset_sha256.is_empty() && format!("sha256:{}", hex(digest)) != record.asset_sha256 {
        anyhow::bail!(MISMATCH);
    }
    Ok(())
}

/// Lower-case hex, two digits a byte: the form GitHub writes digests in.
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Read a staged installer back and check it again, right before it is run:
/// what sits in the cache must be the file that was verified, not a later edit.
pub(super) fn verify_installer(record: &UpdateRecord) -> Result<()> {
    let path = record.installer_path();
    let file = std::fs::File::open(&path)
        .with_context(|| format!("{} is no longer in the cache", path.display()))?;
    let mut reader = std::io::BufReader::with_capacity(READ_BUFFER, file);
    let mut hasher = Sha256::new();
    let mut len = 0u64;
    let mut buffer = vec![0u8; READ_BUFFER];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        len = len.saturating_add(read as u64);
    }
    let digest: [u8; 32] = hasher.finalize().into();
    check(record, len, &digest)
}

/// Remove whatever a failed or abandoned attempt left behind.
pub(super) fn discard_partial(record: &UpdateRecord) {
    let (_, part) = installer_paths(record);
    std::fs::remove_file(&part).ok();
}
