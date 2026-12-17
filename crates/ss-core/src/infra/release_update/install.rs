//! Installing a staged update: a detached script does the swap.
//!
//! The swap happens after this process has exited, never under it: macOS
//! kills a running app whose signed files change underneath it, and Windows
//! does not replace a running executable. So `prepare` only checks and stages
//! — it writes nothing into the running copy — and then starts a script that
//! waits for this process to go away, moves the staged files into place, and
//! starts the new version. The script runs in its own process group, so the
//! exit it waits for does not take it along.
//!
//! The script, its log and the mount point live in `runtime/app-update/<pid>/`
//! for as long as the update takes; when it fails after SkillStar has quit, it
//! leaves the reason there for the next start to pick up.

use std::path::Path;

use anyhow::{Context, Result};

use crate::infra::{fs_ops, paths, release_update::UpdateRecord};

/// Where the swap script writes why it failed, once SkillStar had already
/// quit: the first line is a code, the rest is what the system said.
const FAILED_NAME: &str = "install-failed";

/// Why "install and restart" did not take after SkillStar had already quit.
/// The next start reports it: the user saw the app close and come back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallFailure {
    /// The system would not let the running bundle be moved aside: macOS's
    /// app management protection, as a rule. `detail` is what it said.
    Refused { detail: String },
    /// Anything else: the installer failed or did not start, the new version
    /// could not be moved in.
    Failed { detail: String },
}

/// Take the failure the last install attempt left behind, if it left one.
/// Reading removes it, so it is reported once.
pub fn take_install_failure() -> Option<InstallFailure> {
    let mut newest: Option<(std::time::SystemTime, InstallFailure)> = None;
    for entry in std::fs::read_dir(paths::app_update_runtime_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let marker = entry.path().join(FAILED_NAME);
        let Ok(text) = std::fs::read_to_string(&marker) else {
            continue;
        };
        let written = std::fs::metadata(&marker)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        // The marker only reports: one that stays is reported again, which is
        // the safer way to be wrong.
        if let Err(error) = std::fs::remove_file(&marker) {
            tracing::debug!(target: "release_update", path = %marker.display(), "the install failure marker was not removed: {error}");
        }
        let failure = parse_failure(&text);
        if newest.as_ref().is_none_or(|(time, _)| written >= *time) {
            newest = Some((written, failure));
        }
    }
    newest.map(|(_, failure)| failure)
}

fn parse_failure(marker: &str) -> InstallFailure {
    let mut lines = marker.lines();
    let code = lines.next().unwrap_or_default().trim();
    let detail = lines.collect::<Vec<_>>().join("\n").trim().to_string();
    // "Operation not permitted" is the protection; a folder SkillStar cannot
    // write to says "Permission denied".
    let refused = code == "move-aside-failed" && detail.contains("not permitted");
    // A marker with nothing after its code still says which step failed.
    let detail = if detail.is_empty() { code.to_string() } else { detail };
    if refused {
        InstallFailure::Refused { detail }
    } else {
        InstallFailure::Failed { detail }
    }
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;

/// The tools that stage the update, and starting the swap script. Only the
/// platforms that have a swap script compile it.
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod script;

/// Linux ships the command line only, in packages the package manager owns.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    pub(super) fn supported() -> bool {
        false
    }

    pub(super) fn prepare(
        _record: &super::UpdateRecord,
        _runtime_dir: &std::path::Path,
    ) -> anyhow::Result<()> {
        anyhow::bail!("this copy of SkillStar does not update itself; use the package manager")
    }
}

/// Whether this copy of SkillStar can replace itself with a staged update.
pub fn in_app_update_supported() -> bool {
    platform::supported()
}

/// Stage the update of `record` and start the script that swaps it in after
/// this process exits. `runtime_dir` is created here, clean.
pub(super) fn prepare(record: &UpdateRecord) -> Result<()> {
    let root = paths::app_update_runtime_dir();
    clear_runs(&root);
    let runtime_dir = root.join(std::process::id().to_string());
    std::fs::create_dir_all(&runtime_dir)
        .with_context(|| format!("{} is not writable", runtime_dir.display()))?;
    platform::prepare(record, &runtime_dir)
}

/// [`prepare`] with the bundle to replace and the process to wait for given:
/// tests stand in for both.
#[cfg(all(test, target_os = "macos"))]
pub(super) fn prepare_in(
    record: &UpdateRecord,
    runtime_dir: &Path,
    target: &Path,
    pid: u32,
) -> Result<()> {
    macos::prepare_in(record, runtime_dir, target, pid)
}

/// Folders under `root` belong to updates that did not run to the end
/// (SkillStar exited mid-update, or was killed): a new one starts from none.
fn clear_runs(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Err(error) = fs_ops::remove_dir_all_retry(&path) {
            tracing::debug!(target: "release_update", path = %path.display(), "an unfinished update's folder was not removed: {error}");
        }
    }
}

