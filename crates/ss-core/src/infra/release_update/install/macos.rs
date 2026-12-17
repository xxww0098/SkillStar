//! The self-update on macOS: the disk image holds `SkillStar.app`. The new
//! bundle is copied into a hidden folder beside the running one and checked
//! against the record; after this process exits a script swaps the two and
//! opens the app. When the swap fails the script opens the running copy again
//! and leaves the reason for the next start to report ([`super::take_install_failure`]).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::script::{dir, run, spawn_detached};
use crate::infra::release_update::UpdateRecord;

const BUNDLE: &str = "SkillStar.app";
const SCRIPT_NAME: &str = "swap.sh";
const LOG_NAME: &str = "swap.log";
const MOUNT_NAME: &str = "mount";

const NOT_FROM_APP: &str =
    "SkillStar is not running from an app bundle, or is running from a temporary copy: drag it into Applications and open it from there";

pub(super) fn supported() -> bool {
    running_bundle().is_some()
}

pub(super) fn prepare(record: &UpdateRecord, runtime_dir: &Path) -> Result<()> {
    let target = running_bundle().context(NOT_FROM_APP)?;
    prepare_in(record, runtime_dir, &target, std::process::id())
}

/// [`prepare`] with the bundle to replace and the process to wait for given:
/// tests stand in for both.
pub(super) fn prepare_in(
    record: &UpdateRecord,
    runtime_dir: &Path,
    target: &Path,
    pid: u32,
) -> Result<()> {
    let parent = target.parent().context("the app bundle has no folder")?.to_path_buf();
    let stem = target
        .file_stem()
        .and_then(|stem| stem.to_str())
        .context("the app bundle has no name")?
        .to_string();
    let staging = parent.join(format!(".{stem}-update-{pid}"));
    let previous = parent.join(format!(".{stem}-previous-{pid}"));
    // Creating the folder is the permission probe: the swap has to write here.
    std::fs::create_dir(&staging).with_context(|| {
        format!(
            "{} is not writable: move SkillStar into a folder you can write to, or install from the release page",
            parent.display()
        )
    })?;
    let mount = runtime_dir.join(MOUNT_NAME);
    dir(&mount)?;
    let staged = staging.join(BUNDLE);
    let outcome = stage(record, &mount, &staged);
    // The image is not needed any more, whichever way staging went.
    unmount(&mount);
    outcome?;

    let script = runtime_dir.join(SCRIPT_NAME);
    std::fs::write(&script, SCRIPT)
        .with_context(|| format!("the update script could not be written: {}", script.display()))?;
    let mut command = Command::new("/bin/sh");
    command
        .arg(&script)
        .arg(pid.to_string())
        .arg(target)
        .arg(&staged)
        .arg(&previous)
        .arg(runtime_dir.join(super::FAILED_NAME));
    spawn_detached(command, &runtime_dir.join(LOG_NAME)).map(|_| ())
}

/// Mount the image, check that it holds the release the record names with its
/// seal intact, and copy the app out of it.
fn stage(record: &UpdateRecord, mount: &Path, staged: &Path) -> Result<()> {
    let image = record.installer_path();
    run(
        Command::new("/usr/bin/hdiutil")
            .args(["attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"])
            .arg(mount)
            .arg(&image),
        "the disk image could not be mounted",
    )?;
    let app = mount.join(BUNDLE);
    if !app.join("Contents").join("MacOS").is_dir() {
        bail!("the disk image does not hold SkillStar.app");
    }
    let plist = app.join("Contents").join("Info.plist");
    let version = String::from_utf8_lossy(&run(
        Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
            .arg(&plist),
        "the version in the disk image could not be read",
    )?)
    .trim()
    .to_string();
    if version != record.version {
        bail!("the disk image holds version {version}, not {}", record.version);
    }
    run(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "--deep"])
            .arg(&app),
        "the app in the disk image failed its signature check",
    )?;
    run(
        Command::new("/usr/bin/ditto").arg(&app).arg(staged),
        "the new version could not be staged",
    )
    .map(|_| ())
}

fn unmount(mount: &Path) {
    let mut command = Command::new("/usr/bin/hdiutil");
    command.args(["detach", "-quiet"]).arg(mount);
    // A busy image is forced out: nothing but this process used the mount.
    if run(&mut command, "detach").is_err() {
        let mut forced = Command::new("/usr/bin/hdiutil");
        forced.args(["detach", "-quiet", "-force"]).arg(mount);
        if let Err(error) = run(&mut forced, "detach") {
            // The image stays mounted and in the way of nothing: the next update clears the folder.
            tracing::debug!(target: "release_update", mount = %mount.display(), "the update image was not ejected: {error}");
        }
    }
}

/// The `.app` bundle this process runs from. `None` for a bare executable
/// (`cargo run`, `./dev.sh`) and for Gatekeeper's translocated copy of an app
/// opened straight from a disk image or from Downloads: that one runs from a
/// random read-only folder, so there is nothing here to replace.
fn running_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    if exe.components().any(|part| part.as_os_str() == "AppTranslocation") {
        return None;
    }
    let bundle = exe
        .ancestors()
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))?;
    bundle
        .join("Contents")
        .join("MacOS")
        .is_dir()
        .then(|| bundle.to_path_buf())
}

/// Put the staged SkillStar where the running copy was, once that copy has
/// exited, and open it. SkillStar has quit by then, so whatever happens it
/// opens a SkillStar: the new one, or the running one back with the reason
/// left in the failure file for the next start to report.
///
/// Usage: `swap.sh <pid> <target .app> <staged .app> <previous path> <failure file>`
const SCRIPT: &str = r#"#!/bin/sh
set -u
pid="$1"
target="$2"
staged="$3"
previous="$4"
failure="$5"
staging="$(dirname "$staged")"

# 120 s at most: SkillStar quits as soon as it starts this script, so a longer
# wait means something held it back, and the update is abandoned.
waited=0
while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt 240 ]; do
  sleep 0.5
  waited=$((waited + 1))
done
if kill -0 "$pid" 2>/dev/null; then
  echo "SkillStar (pid $pid) did not exit in 120 s; update abandoned"
  rm -rf "$staging"
  exit 1
fi

if ! error=$(mv "$target" "$previous" 2>&1); then
  echo "could not move the running version aside: $error"
  rm -rf "$staging"
  printf 'move-aside-failed\n%s\n' "$error" >"$failure"
  open "$target"
  exit 2
fi
if ! error=$(mv "$staged" "$target" 2>&1); then
  echo "could not move the new version in; the running version is left in place: $error"
  printf 'move-in-failed\n%s\n' "$error" >"$failure"
  if mv "$previous" "$target"; then
    rm -rf "$staging"
    open "$target"
  else
    echo "the running version could not be put back; it is left in $previous"
    open "$previous"
  fi
  exit 3
fi
rm -rf "$previous"
rmdir "$staging" 2>/dev/null
echo "update installed: $target"
open "$target"
"#;
