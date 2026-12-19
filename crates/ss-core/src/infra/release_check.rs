//! SkillStar release detection against GitHub Releases (D-103).
//!
//! This module answers whether a published release is newer than `current`,
//! and when it is, keeps the title, a short notes excerpt, and the installer
//! of the Windows, macOS, or Linux build that matches this machine (D-133):
//! its download URL, size, and the SHA-256 digest GitHub lists for it. The
//! check itself downloads nothing; fetching and installing that installer is
//! [`super::release_update`] (D-138). The request goes through the anonymous
//! GitHub chain (accelerators first, direct fallback) so the check still works
//! where github.com is slow. Results persist to `state/app/release_check.json`;
//! the About section shows the last record and can run a manual check, and a
//! background wake checks shortly after every launch and then once an hour
//! while the app stays open (D-140, [`should_auto_check`]).
//!
//! The check shares GitHub's anonymous budget with the skill update check
//! ([`super::github_api_cooldown`]). When that budget is spent the outcome is
//! [`ReleaseCheckOutcome::RateLimited`] with the moment it comes back: nothing
//! is learned about releases, so the previous record stays as it was — it may
//! still be offering a download — and the wake checks again once the budget
//! is back. A failed check is likewise retried within minutes.

use std::sync::LazyLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::infra::fs_ops::atomic_write;
use crate::infra::github_api_cooldown;
use crate::infra::github_http::{self, AnonymousError};
use crate::infra::paths;

/// Bumped each time a check is written down. The About section follows it
/// ([`subscribe`]) so that a check the background wake ran reaches a page that
/// is already open.
static WRITTEN: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0_u64).0);

pub const RELEASES_LATEST_API_URL: &str =
    "https://api.github.com/repos/xxww0098/SkillStar/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/xxww0098/SkillStar/releases/latest";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// How often the running app checks while it stays open.
const PERIODIC_CHECK_INTERVAL_SECS: u64 = 60 * 60;
/// A launch this close to the last answer learns nothing new: an updater
/// relaunches right after installing, and so does a crash loop.
const LAUNCH_MIN_GAP_SECS: u64 = 60;
/// How soon the wake tries again after a failed check. A network blip or a
/// refusal must not silence the check for an hour.
const FAILED_RETRY_SECS: u64 = 10 * 60;
const NOTES_MAX_CHARS: usize = 280;
const NOTES_MAX_LINES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReleaseCheckOutcome {
    /// `current` is at least the latest published tag.
    UpToDate,
    /// `/releases/latest` 404s until a release is published manually.
    /// A draft or prerelease payload is the same answer: it is not a
    /// stable upgrade.
    NoPublishedRelease,
    Available {
        tag: String,
        url: String,
        /// Release title. Empty when GitHub omitted `name`.
        #[serde(default)]
        name: String,
        /// Plain excerpt of the release body. Empty when there are no notes.
        #[serde(default)]
        notes: String,
        /// GitHub `published_at`, copied as returned. Empty when absent.
        #[serde(default)]
        published_at: String,
        /// Installer file name for this OS, or empty when this machine has no
        /// Windows / macOS / Linux installer in the release.
        #[serde(default)]
        asset_name: String,
        /// `browser_download_url` for `asset_name`. Empty when there is no match.
        #[serde(default)]
        asset_url: String,
        /// GitHub `size` of the asset in bytes. `0` when there is no match or
        /// GitHub listed none.
        #[serde(default)]
        asset_size: u64,
        /// GitHub `digest` of the asset, `sha256:<hex>`. Empty when there is
        /// no match or GitHub listed no SHA-256 digest.
        #[serde(default)]
        asset_sha256: String,
    },
    /// GitHub's anonymous budget for this machine is spent and comes back at
    /// `resets_at_unix` (Unix seconds). Nothing was learned about releases:
    /// this is never persisted over the previous record.
    RateLimited {
        resets_at_unix: u64,
    },
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseCheckRecord {
    pub last_checked_unix: u64,
    pub current_version: String,
    pub outcome: ReleaseCheckOutcome,
}

/// Strict `MAJOR.MINOR.PATCH` compare after stripping one `v`/`V` prefix.
/// Anything non-numeric (prerelease tags, malformed tags) counts as not
/// newer: a bad upstream tag must never produce a false upgrade nudge.
pub fn is_newer_version(current: &str, latest_tag: &str) -> bool {
    match (parse_triple(current), parse_triple(latest_tag)) {
        (Some(current), Some(latest)) => latest > current,
        _ => false,
    }
}

fn parse_triple(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Every installer a release carries: the system and CPU it is for, and its
/// file name with `{version}` standing for the product version
/// (`MAJOR.MINOR.PATCH`, the tag without its `v`).
///
/// `scripts/release/` writes these names for `.github/workflows/release.yml`
/// — a disk image per Mac processor, the Debian and the RPM package, the
/// Inno Setup installer — and `asset_templates_match_the_packaging_scripts`
/// fails when a script and this table drift apart.
const RELEASE_ASSETS: [(&str, &str, &str); 5] = [
    ("macos", "aarch64", "SkillStar-{version}-macos-arm64.dmg"),
    ("macos", "x86_64", "SkillStar-{version}-macos-x86_64.dmg"),
    ("linux", "x86_64", "skillstar_{version}_amd64.deb"),
    ("linux", "x86_64", "skillstar-{version}-1.x86_64.rpm"),
    ("windows", "x86_64", "SkillStar-{version}-windows-x64-setup.exe"),
];

/// File name of the installer a release of `version` offers for this machine:
/// the first one [`RELEASE_ASSETS`] lists for the system and CPU. Linux gets
/// the Debian package (the RPM sits beside it on the release page).
///
/// Any other OS or CPU gets no download link and the About card opens the
/// release page instead.
pub fn release_asset_name(os: &str, arch: &str, version: &str) -> Option<String> {
    RELEASE_ASSETS
        .iter()
        .find(|(asset_os, asset_arch, _)| *asset_os == os && *asset_arch == arch)
        .map(|(_, _, template)| template.replace("{version}", version))
}

/// Compare `current` against a `/releases/latest` payload for `os`/`arch`.
fn evaluate_body(current: &str, body: &str, os: &str, arch: &str) -> ReleaseCheckOutcome {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return failed("release payload was not valid JSON");
    };
    if value.get("draft").and_then(|flag| flag.as_bool()) == Some(true)
        || value.get("prerelease").and_then(|flag| flag.as_bool()) == Some(true)
    {
        return ReleaseCheckOutcome::NoPublishedRelease;
    }
    let Some(tag) = value.get("tag_name").and_then(|tag| tag.as_str()) else {
        return failed("release payload had no tag_name");
    };
    if !is_newer_version(current, tag) {
        return ReleaseCheckOutcome::UpToDate;
    }
    let url = value
        .get("html_url")
        .and_then(|url| url.as_str())
        .filter(|url| !url.is_empty())
        .unwrap_or(RELEASES_PAGE_URL);
    let asset = match_asset(
        value.get("assets"),
        os,
        arch,
        tag.trim_start_matches(['v', 'V']),
    );
    ReleaseCheckOutcome::Available {
        tag: tag.to_string(),
        url: url.to_string(),
        name: value
            .get("name")
            .and_then(|name| name.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        notes: notes_excerpt(value.get("body").and_then(|body| body.as_str()).unwrap_or("")),
        published_at: value
            .get("published_at")
            .and_then(|stamp| stamp.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        asset_name: asset.name,
        asset_url: asset.url,
        asset_size: asset.size,
        asset_sha256: asset.sha256,
    }
}

/// The installer of a release as GitHub lists it.
#[derive(Debug, Default, PartialEq, Eq)]
struct MatchedAsset {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

impl MatchedAsset {
    fn none() -> Self {
        Self::default()
    }
}

/// The installer named for this machine among a release's `assets`, by the
/// version its tag carries. All fields are empty when there is no match.
fn match_asset(
    assets: Option<&serde_json::Value>,
    os: &str,
    arch: &str,
    version: &str,
) -> MatchedAsset {
    let Some(want) = release_asset_name(os, arch, version) else {
        return MatchedAsset::none();
    };
    let Some(list) = assets.and_then(|assets| assets.as_array()) else {
        return MatchedAsset::none();
    };
    for asset in list {
        let name = asset.get("name").and_then(|name| name.as_str()).unwrap_or("");
        if name != want {
            continue;
        }
        let url = asset
            .get("browser_download_url")
            .and_then(|url| url.as_str())
            .unwrap_or("");
        if url.is_empty() {
            return MatchedAsset::none();
        }
        return MatchedAsset {
            name: name.to_string(),
            url: url.to_string(),
            size: asset
                .get("size")
                .and_then(|size| size.as_u64())
                .unwrap_or(0),
            sha256: asset_sha256_digest(asset.get("digest")),
        };
    }
    MatchedAsset::none()
}

/// GitHub writes an asset digest as `sha256:<64 hex digits>`. Anything else
/// (another algorithm, a malformed value) is kept out: a digest the updater
/// cannot check must not look like one it can.
fn asset_sha256_digest(digest: Option<&serde_json::Value>) -> String {
    let Some(digest) = digest.and_then(|digest| digest.as_str()) else {
        return String::new();
    };
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return String::new();
    };
    let well_formed = hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    if well_formed {
        digest.to_ascii_lowercase()
    } else {
        String::new()
    }
}

/// First four lines, capped at [`NOTES_MAX_CHARS`]. A cut body ends with an
/// ellipsis so the About card does not look like the notes stopped cleanly.
fn notes_excerpt(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut lines = Vec::new();
    for line in trimmed.lines() {
        if lines.len() == NOTES_MAX_LINES {
            break;
        }
        lines.push(line.trim_end());
    }
    let mut text = lines.join("\n");
    let mut truncated = trimmed.lines().nth(NOTES_MAX_LINES).is_some();
    if text.chars().count() > NOTES_MAX_CHARS {
        text = text.chars().take(NOTES_MAX_CHARS).collect();
        truncated = true;
    }
    if truncated {
        text.push('…');
    }
    text
}

fn failed(reason: &str) -> ReleaseCheckOutcome {
    ReleaseCheckOutcome::Failed {
        reason: reason.to_string(),
    }
}

/// Query GitHub Releases once. Never downloads anything. The result is
/// persisted as the last record unless the shared anonymous budget blocked it:
/// a rate-limited check says nothing about releases and keeps the previous
/// record intact.
pub async fn run_check(current: &str) -> ReleaseCheckOutcome {
    let now = github_api_cooldown::now_unix();
    if let Some(resets_at_unix) = github_api_cooldown::resets_at(now) {
        return ReleaseCheckOutcome::RateLimited { resets_at_unix };
    }
    let user_agent = format!("skillstar/{current}");
    let outcome = match github_http::get_anonymous_with_headers(
        RELEASES_LATEST_API_URL,
        REQUEST_TIMEOUT,
        &[
            ("User-Agent", user_agent.as_str()),
            ("Accept", "application/vnd.github+json"),
        ],
    )
    .await
    {
        Ok(response) => match response.text().await {
            Ok(body) => evaluate_body(
                current,
                &body,
                std::env::consts::OS,
                std::env::consts::ARCH,
            ),
            Err(error) => failed(&format!("release payload could not be read: {error}")),
        },
        Err(error) => match error.downcast_ref::<AnonymousError>() {
            Some(rejection) => classify_rejection(rejection),
            None => failed(&format!("{error:#}")),
        },
    };
    if matches!(outcome, ReleaseCheckOutcome::RateLimited { .. }) {
        return outcome;
    }
    // Sync helpers stay on the caller thread; this async path must not.
    let version = current.to_string();
    let stored = outcome.clone();
    if let Err(error) = tokio::task::spawn_blocking(move || persist_record(&version, stored)).await
    {
        tracing::warn!(
            target: "release_check",
            "unable to persist the release check result: {error}"
        );
    }
    outcome
}

/// What a failed request means for the check. Only the chain's typed error
/// carries the status; anything else (the client could not be built, no
/// candidate was left) is a failure with its message.
fn classify_rejection(rejection: &AnonymousError) -> ReleaseCheckOutcome {
    if rejection.status == Some(404) {
        return ReleaseCheckOutcome::NoPublishedRelease;
    }
    if let Some(resets_at_unix) = rejection.rate_limited_until {
        return ReleaseCheckOutcome::RateLimited { resets_at_unix };
    }
    let reason = match (&rejection.detail, rejection.status) {
        (Some(detail), Some(status)) => format!("GitHub answered HTTP {status}: {detail}"),
        _ => rejection.to_string(),
    };
    failed(&reason)
}

/// The last persisted check result, whichever version wrote it.
pub fn last_record() -> Option<ReleaseCheckRecord> {
    std::fs::read_to_string(paths::app_release_check_state_path())
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
}

/// The last persisted check result when it speaks for `current`: a record
/// written by another version describes an upgrade that version saw, not one
/// this one does (right after an upgrade it would still name the release that
/// was just installed).
pub fn last_record_for(current: &str) -> Option<ReleaseCheckRecord> {
    last_record().filter(|record| record.current_version == current)
}

/// Why the background wake is asking [`should_auto_check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    /// The first evaluation after launch. Every launch checks: someone who
    /// restarts the app to pick up a new version should not wait for it.
    Launch,
    /// A later evaluation while the app stays open.
    Periodic,
}

/// Whether the background wake should check now. With no record yet, or one
/// written by another version, it always should. Otherwise a launch checks
/// unless the last one answered less than [`LAUNCH_MIN_GAP_SECS`] ago, and
/// while the app stays open it checks every [`PERIODIC_CHECK_INTERVAL_SECS`],
/// sooner when the last check failed more than [`FAILED_RETRY_SECS`] ago, and
/// once the anonymous budget was spent to the end of a window that has closed
/// since the last check (it may have been turned away then). Manual checks
/// ignore this.
pub fn should_auto_check(now: u64, current: &str, occasion: Occasion) -> bool {
    let Some(record) = last_record() else {
        return true;
    };
    if record.current_version != current {
        return true;
    }
    let since = now.saturating_sub(record.last_checked_unix);
    match occasion {
        Occasion::Launch => since >= LAUNCH_MIN_GAP_SECS,
        Occasion::Periodic => {
            let wait = match record.outcome {
                ReleaseCheckOutcome::Failed { .. } => FAILED_RETRY_SECS,
                _ => PERIODIC_CHECK_INTERVAL_SECS,
            };
            since >= wait
                || github_api_cooldown::spent_window_ended_since(record.last_checked_unix, now)
        }
    }
}

fn persist_record(current: &str, outcome: ReleaseCheckOutcome) {
    let record = ReleaseCheckRecord {
        last_checked_unix: github_api_cooldown::now_unix(),
        current_version: current.to_string(),
        outcome,
    };
    let path = paths::app_release_check_state_path();
    let Ok(content) = serde_json::to_string(&record) else {
        return;
    };
    if let Err(error) = atomic_write(&path, content.as_bytes()) {
        tracing::warn!(target: "release_check", path = %path.display(), "unable to persist the release check result: {error}");
        return;
    }
    // Tell an open About section to read the new record.
    WRITTEN.send_modify(|written| *written += 1);
}

/// Resolves once for each check written down from now on.
pub fn subscribe() -> watch::Receiver<u64> {
    WRITTEN.subscribe()
}

#[cfg(test)]
#[path = "release_check_tests.rs"]
mod tests;
