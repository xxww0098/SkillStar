//! The self-update on Windows: the installer is Inno Setup's and installs
//! for the current user without elevation. After this process exits a
//! PowerShell script runs it silently and starts SkillStar again, whatever the
//! installer did: a failed upgrade must not leave the user without the app.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use super::script::spawn_detached;
use crate::infra::release_update::UpdateRecord;

const SCRIPT_NAME: &str = "swap.ps1";
const LOG_NAME: &str = "swap.log";
/// Inno Setup writes its own log here: it tells a failed install from an
/// abandoned one.
const SETUP_LOG_NAME: &str = "setup.log";

pub(super) fn supported() -> bool {
    true
}

pub(super) fn prepare(record: &UpdateRecord, runtime_dir: &Path) -> Result<()> {
    let exe = std::env::current_exe().context("SkillStar's own executable could not be located")?;
    prepare_in(record, runtime_dir, &exe, std::process::id())
}

/// [`prepare`] with the executable to start again and the process to wait for
/// given.
pub(super) fn prepare_in(
    record: &UpdateRecord,
    runtime_dir: &Path,
    exe: &Path,
    pid: u32,
) -> Result<()> {
    let script = runtime_dir.join(SCRIPT_NAME);
    std::fs::write(&script, SCRIPT)
        .with_context(|| format!("the update script could not be written: {}", script.display()))?;
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script)
        .arg("-AppPid")
        .arg(pid.to_string())
        .arg("-Installer")
        .arg(record.installer_path())
        .arg("-Exe")
        .arg(exe)
        .arg("-SetupLog")
        .arg(runtime_dir.join(SETUP_LOG_NAME))
        .arg("-Failure")
        .arg(runtime_dir.join(super::FAILED_NAME));
    spawn_detached(command, &runtime_dir.join(LOG_NAME)).map(|_| ())
}

/// Run the staged installer once the running copy has exited, and start
/// SkillStar again. A failed install leaves its reason in the failure file for
/// the next start to report. ASCII only: Windows PowerShell reads a file
/// without a BOM as the system's ANSI code page. SkillStar starts this
/// detached and quits right after.
const SCRIPT: &str = r#"# Put the staged SkillStar where the running copy was, once that copy has
# exited, and open it.
param(
  [int]$AppPid,
  [string]$Installer,
  [string]$Exe,
  [string]$SetupLog,
  [string]$Failure
)
$ErrorActionPreference = 'Continue'
try { Wait-Process -Id $AppPid -Timeout 120 -ErrorAction SilentlyContinue } catch { }
if (Get-Process -Id $AppPid -ErrorAction SilentlyContinue) {
  "SkillStar (pid $AppPid) did not exit in 120 s; update abandoned"
  exit 1
}
$code = 1
$why = $null
try {
  $setup = Start-Process -FilePath $Installer -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$SetupLog`"" -Wait -PassThru
  $code = $setup.ExitCode
  if ($null -eq $code) {
    $code = 1
    $why = 'the installer exit code could not be read'
  } elseif ($code -ne 0) {
    $why = "the installer exited with code $code"
  }
} catch {
  "the installer could not be started: $_"
  $why = "the installer could not be started: $_"
}
# Back up either way: a failed upgrade must not leave the user without the app.
if ($why) { Set-Content -Path $Failure -Value 'installer-failed', $why }
Start-Process -FilePath $Exe
exit $code
"#;
