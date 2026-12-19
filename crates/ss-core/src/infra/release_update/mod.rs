//! Bringing a newer SkillStar release onto this machine, and into place (D-138).
//!
//! `release_check` says which release is newer and names the installer for this
//! machine; this module fetches that installer quietly in the background,
//! checks it against the size and SHA-256 digest GitHub lists for it, and
//! keeps it in `cache/app-updates/` until the user restarts into it. Nothing is
//! installed unasked: the install is a small detached script, started by the
//! "install and restart" action, that waits for this process to exit, puts the
//! staged files where the old ones were, and starts the new version.
//!
//! The record of what is staged is `state/app/release_update.json`
//! ([`UpdateRecord`]); progress of a transfer in flight lives in a process-wide
//! watch channel the About section follows ([`subscribe`]). A swap that failed
//! after the app had quit leaves its reason for the next start
//! ([`take_install_failure`]).

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, watch};

use crate::infra::{
    fs_ops, github_api_cooldown, paths,
    release_check::{self, ReleaseCheckOutcome, is_newer_version},
};

mod download;
mod install;
#[cfg(test)]
mod tests;

pub use install::{InstallFailure, in_app_update_supported, take_install_failure};

/// The installer of a newer release as the updater keeps it between runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRecord {
    pub tag: String,
    /// `tag` without its `v`.
    pub version: String,
    pub asset_name: String,
    pub asset_url: String,
    /// GitHub `size` of the asset in bytes; `0` when GitHub listed none.
    pub asset_size: u64,
    /// GitHub `digest` of the asset, `sha256:<hex>`; empty when GitHub listed none.
    pub asset_sha256: String,
    pub status: UpdateStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateStatus {
    /// The installer is in the cache and checked against `asset_size` and
    /// `asset_sha256`.
    Ready { bytes: u64 },
    Failed {
        reason: String,
        failed_at_unix: u64,
        /// Failed attempts in a row; the retry delay grows with it.
        attempts: u32,
    },
}

impl UpdateRecord {
    fn from_offer(offer: &Offer) -> Self {
        Self {
            tag: offer.tag.clone(),
            version: offer.version.clone(),
            asset_name: offer.asset_name.clone(),
            asset_url: offer.asset_url.clone(),
            asset_size: offer.asset_size,
            asset_sha256: offer.asset_sha256.clone(),
            status: UpdateStatus::Ready { bytes: 0 },
        }
    }

    pub fn installer_path(&self) -> PathBuf {
        paths::app_update_cache_dir().join(&self.asset_name)
    }

    /// Whether this record is about the same release asset as `offer`.
    fn matches(&self, offer: &Offer) -> bool {
        self.tag == offer.tag && self.asset_name == offer.asset_name && self.asset_sha256 == offer.asset_sha256
    }

    /// Whether it speaks for an upgrade of `current`.
    fn relevant_to(&self, current: &str) -> bool {
        is_newer_version(current, &self.tag)
    }

    /// Whether the installer the record names is really in the cache. A record
    /// without its file is a leftover: the cache was cleared by hand.
    fn is_intact(&self) -> bool {
        std::fs::metadata(self.installer_path()).is_ok_and(|meta| meta.is_file())
    }

    fn state(&self) -> UpdateState {
        match &self.status {
            UpdateStatus::Ready { .. } if self.is_intact() => UpdateState::Ready {
                tag: self.tag.clone(),
                version: self.version.clone(),
                asset_name: self.asset_name.clone(),
            },
            UpdateStatus::Failed { reason, .. } => UpdateState::Failed {
                tag: self.tag.clone(),
                reason: reason.clone(),
            },
            UpdateStatus::Ready { .. } => UpdateState::Idle,
        }
    }
}

/// What the About section shows about the update for the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    /// Nothing is staged: no newer release, no installer for this machine, or
    /// this copy of SkillStar cannot replace itself.
    Idle,
    /// An installer is being fetched: `received` of `total` bytes, when the
    /// size is known.
    Downloading {
        tag: String,
        received: u64,
        total: Option<u64>,
    },
    /// A checked installer of `tag` is in the cache, waiting to be installed.
    Ready {
        tag: String,
        version: String,
        asset_name: String,
    },
    /// The last attempt failed; retried later, or at once by hand.
    Failed { tag: String, reason: String },
}

/// What [`ensure_downloaded`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ensured {
    /// Nothing to fetch for the running version.
    NotNeeded,
    /// The installer was in the cache already.
    Ready,
    /// The installer was fetched now, and is in the cache.
    Fetched,
    /// A failed attempt is still waiting out its retry delay.
    Waiting,
    /// The transfer failed; it will be tried again after the delay.
    Failed(String),
}

/// The installer `release_check` named for this machine, in a release newer
/// than the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offer {
    tag: String,
    version: String,
    asset_name: String,
    asset_url: String,
    asset_size: u64,
    asset_sha256: String,
}

/// What the last release check says there is to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Offer(Offer),
    /// A newer release, but nothing this machine can install: no matching
    /// installer, or this copy cannot replace itself.
    Nothing,
    /// The check has not answered for the running version, or failed: what is
    /// staged is left alone until it does.
    Unknown,
}

fn verdict(current: &str) -> Verdict {
    if !in_app_update_supported() {
        return Verdict::Nothing;
    }
    let Some(record) = release_check::last_record_for(current) else {
        return Verdict::Unknown;
    };
    match offer_in(&record, current) {
        Some(offer) => Verdict::Offer(offer),
        // A check that could not answer says nothing about the offer it
        // made before: the staged installer is left alone until one does.
        None if matches!(
            record.outcome,
            ReleaseCheckOutcome::Failed { .. } | ReleaseCheckOutcome::RateLimited { .. }
        ) =>
        {
            Verdict::Unknown
        }
        None => Verdict::Nothing,
    }
}

/// The installer the check found, when it is for a release newer than
/// `current` and this machine.
fn offer_in(record: &release_check::ReleaseCheckRecord, current: &str) -> Option<Offer> {
    let ReleaseCheckOutcome::Available {
        tag,
        asset_name,
        asset_url,
        asset_size,
        asset_sha256,
        ..
    } = &record.outcome
    else {
        return None;
    };
    if asset_url.is_empty() || !is_newer_version(current, tag) {
        return None;
    }
    Some(Offer {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        tag: tag.clone(),
        asset_name: asset_name.clone(),
        asset_url: asset_url.clone(),
        asset_size: *asset_size,
        asset_sha256: asset_sha256.clone(),
    })
}

// ---- live state -----------------------------------------------------------

static LIVE: LazyLock<watch::Sender<UpdateState>> =
    LazyLock::new(|| watch::channel(UpdateState::Idle).0);

/// One transfer at a time: the wake and a manual check can both ask.
static SERIAL: Mutex<()> = Mutex::const_new(());

/// Follow the updater: the latest state now, and every change after it.
pub fn subscribe() -> watch::Receiver<UpdateState> {
    LIVE.subscribe()
}

fn publish(state: UpdateState) {
    LIVE.send_if_modified(|slot| {
        if *slot == state {
            false
        } else {
            *slot = state;
            true
        }
    });
}

/// The update as it stands for the running version. A transfer in flight
/// reports its progress; otherwise this is what the persisted record says,
/// checked against the cache.
pub fn state(current: &str) -> UpdateState {
    let live = LIVE.borrow().clone();
    if matches!(live, UpdateState::Downloading { .. }) {
        return live;
    }
    if !in_app_update_supported() {
        return UpdateState::Idle;
    }
    read_record()
        .filter(|record| record.relevant_to(current))
        .map(|record| record.state())
        .unwrap_or(UpdateState::Idle)
}

/// Puts `publish` back on the record if a transfer is abandoned midway (the
/// task panicked or was cancelled), so the About section never waits forever.
struct InFlight<'a> {
    current: &'a str,
}

impl InFlight<'_> {
    fn release(&self) {
        publish(record_state(self.current));
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.release();
    }
}

fn record_state(current: &str) -> UpdateState {
    read_record()
        .filter(|record| record.relevant_to(current))
        .map(|record| record.state())
        .unwrap_or(UpdateState::Idle)
}

// ---- the record -------------------------------------------------------------

fn read_record() -> Option<UpdateRecord> {
    let content = std::fs::read_to_string(paths::app_release_update_state_path()).ok()?;
    match serde_json::from_str(&content) {
        Ok(record) => Some(record),
        Err(error) => {
            tracing::debug!(target: "release_update", "the update record is unreadable: {error}");
            None
        }
    }
}

/// Persist the record; `Err` says why. Without its record an installer in the
/// cache cannot be told from a stale one, so callers drop the file too.
fn store(record: &UpdateRecord) -> anyhow::Result<()> {
    let content = serde_json::to_string(record).context("the update record could not be encoded")?;
    let path = paths::app_release_update_state_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("{} is not writable", parent.display()))?;
    }
    fs_ops::atomic_write(&path, content.as_bytes())
        .with_context(|| format!("{} is not writable", path.display()))
}

fn retry_delay(attempts: u32) -> Duration {
    const HOUR: u64 = 60 * 60;
    const DAY: u64 = 24 * HOUR;
    // 1 h, 2 h, 4 h … up to a day.
    Duration::from_secs(HOUR.saturating_mul(1u64 << attempts.saturating_sub(1).min(6)).min(DAY))
}

// ---- fetching ----------------------------------------------------------------

/// Bring the installer of the newest release the last check found for this
/// machine into the cache: start the transfer, resume what an earlier attempt
/// left, or leave it alone. A failed attempt waits out a growing delay before
/// it is tried again, so a release that cannot be fetched is not refetched on
/// every wake. Run on the wake and after a manual check.
pub async fn ensure_downloaded(current: &str, now: u64) -> Ensured {
    ensure(current, now, false).await
}

/// [`ensure_downloaded`] without waiting out the retry delay: the user asked.
pub async fn download_now(current: &str, now: u64) -> Ensured {
    ensure(current, now, true).await
}

/// Start [`ensure_downloaded`] on the ambient tokio runtime, for callers that
/// must not wait on the transfer. Without a runtime there is nothing to run
/// it on; the wake picks the release up within minutes.
pub fn spawn_ensure(current: &str) {
    spawn(current, false);
}

/// [`download_now`] on the ambient tokio runtime, as [`spawn_ensure`] does it.
pub fn spawn_download_now(current: &str) {
    spawn(current, true);
}

fn spawn(current: &str, force: bool) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        tracing::debug!(target: "release_update", "no tokio runtime: the installer is left to the wake");
        return;
    };
    let current = current.to_string();
    handle.spawn(async move {
        ensure(&current, github_api_cooldown::now_unix(), force).await;
    });
}

async fn ensure(current: &str, now: u64, force: bool) -> Ensured {
    match verdict(current) {
        Verdict::Offer(offer) => fetch_offer(offer, current, now, force).await,
        Verdict::Nothing => {
            drop_staged();
            publish(UpdateState::Idle);
            Ensured::NotNeeded
        }
        Verdict::Unknown => Ensured::NotNeeded,
    }
}

/// Fetch `offer`'s installer unless it is already staged, or its last attempt
/// failed recently (unless `force`).
async fn fetch_offer(offer: Offer, current: &str, now: u64, force: bool) -> Ensured {
    let _serial = SERIAL.lock().await;
    // Whoever held the lock may have finished the same transfer.
    let staged = read_record().filter(|record| record.matches(&offer));
    if let Some(record) = &staged
        && let UpdateStatus::Ready { .. } = record.status
        && record.is_intact()
    {
        publish(record.state());
        return Ensured::Ready;
    }
    if let Some(UpdateRecord {
        status: UpdateStatus::Failed { failed_at_unix, attempts, .. },
        ..
    }) = &staged
        && !force
        && now.saturating_sub(*failed_at_unix) < retry_delay(*attempts).as_secs()
    {
        publish(record_state(current));
        return Ensured::Waiting;
    }

    let attempts = match &staged {
        Some(UpdateRecord {
            status: UpdateStatus::Failed { attempts, .. },
            ..
        }) => attempts.saturating_add(1),
        _ => 1,
    };
    let mut record = staged.unwrap_or_else(|| UpdateRecord::from_offer(&offer));
    let _in_flight = InFlight { current };
    publish(UpdateState::Downloading {
        tag: record.tag.clone(),
        received: 0,
        total: (record.asset_size > 0).then_some(record.asset_size),
    });
    let tag = record.tag.clone();
    let fetched = download::fetch(&record, current, |received, total| {
        publish(UpdateState::Downloading { tag: tag.clone(), received, total });
    })
    .await;

    let failed = match fetched {
        Ok(bytes) => match store(&UpdateRecord {
            status: UpdateStatus::Ready { bytes },
            ..record.clone()
        }) {
            // Without its record an installer in the cache cannot be told from
            // a stale one later: it goes, and the attempt counts as failed.
            Err(error) => {
                download::discard_partial(&record);
                std::fs::remove_file(record.installer_path()).ok();
                Some(format!("the update record could not be written: {error:#}"))
            }
            Ok(()) => None,
        },
        // The whole chain: the step, then what the system said.
        Err(error) => Some(format!("{error:#}")),
    };
    if let Some(reason) = &failed {
        record.status = UpdateStatus::Failed {
            reason: reason.clone(),
            failed_at_unix: now,
            attempts,
        };
        // Kept even if the record cannot be written: the reason still reaches
        // the caller, and the next start simply tries again.
        store(&record).ok();
    }
    drop_stale(&record.asset_name);
    drop(_in_flight);
    let state = record.state();
    publish(state.clone());
    match (&failed, state) {
        (Some(reason), _) => Ensured::Failed(reason.clone()),
        (None, UpdateState::Failed { reason, .. }) => Ensured::Failed(reason),
        (None, _) => Ensured::Fetched,
    }
}

/// Installers of releases other than `keep`'s have nothing left to do here.
fn drop_stale(keep: &str) {
    let part = format!("{keep}.part");
    let Ok(entries) = std::fs::read_dir(paths::app_update_cache_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let kept = path
            .file_name()
            .is_some_and(|name| name == keep || name == part.as_str());
        if kept {
            continue;
        }
        if let Err(error) = discard(&path) {
            tracing::debug!(target: "release_update", path = %path.display(), "a stale installer was not removed: {error}");
        }
    }
}

/// A file or a folder, gone.
fn discard(path: &std::path::Path) -> std::io::Result<()> {
    if path.is_dir() {
        fs_ops::remove_dir_all_retry(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Nothing to update from: the record and every staged installer go, so a
/// cache does not keep the last release's installer for good.
fn drop_staged() {
    let cache = paths::app_update_cache_dir();
    if cache.exists()
        && let Err(error) = discard(&cache)
    {
        tracing::debug!(target: "release_update", path = %cache.display(), "staged installers were not removed: {error}");
    }
    std::fs::remove_file(paths::app_release_update_state_path()).ok();
}

// ---- installing ----------------------------------------------------------------

/// Start installing the staged update of the release newer than `current`:
/// check the installer once more, stage what the swap needs, and start the
/// detached script. The script waits for this process to exit, so the caller
/// quits as soon as this returns `Ok`. `Err` is the reason, for the user;
/// format it with `{:#}` to get the whole chain.
pub fn prepare_restart(current: &str) -> anyhow::Result<()> {
    let record = read_record()
        .filter(|record| record.relevant_to(current))
        .context("no update is ready to install")?;
    if !record.is_intact() {
        anyhow::bail!("the downloaded installer is no longer in the cache");
    }
    if let UpdateStatus::Failed { reason, .. } = &record.status {
        anyhow::bail!("{reason}");
    }
    download::verify_installer(&record)?;
    install::prepare(&record)
}
