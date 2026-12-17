//! Running the tools that stage the update, and starting the swap script.
//! Only the platforms that have a swap script compile this: elsewhere none of
//! it would be called. The tools are the macOS one's alone; Windows hands its
//! installer to Inno Setup.

use std::path::Path;
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result};

/// A folder of the runtime dir, made.
#[cfg(target_os = "macos")]
pub(super) fn dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).with_context(|| format!("{} is not writable", path.display()))
}

/// Run `command` to completion; `Err` carries its last words when it fails.
#[cfg(target_os = "macos")]
pub(super) fn run(command: &mut Command, what: &str) -> Result<Vec<u8>> {
    let output = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("{what}: the command could not be run"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let message = if stderr.is_empty() {
            format!("{what} (exit {})", output.status)
        } else {
            format!("{what}: {stderr}")
        };
        return Err(anyhow::Error::msg(message));
    }
    Ok(output.stdout)
}

/// Start `command` detached from this process, its output going to `log`.
pub(super) fn spawn_detached(mut command: Command, log: &Path) -> Result<Child> {
    let out = std::fs::File::create(log).with_context(|| format!("{} is not writable", log.display()))?;
    let err = out
        .try_clone()
        .with_context(|| format!("{} is not writable", log.display()))?;
    command.stdin(Stdio::null()).stdout(out).stderr(err);
    detach(&mut command);
    command
        .spawn()
        .context("the update script could not be started")
}

#[cfg(target_os = "macos")]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // Its own process group: what happens to SkillStar's group on exit
    // does not reach the script that is waiting for it.
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: the script is not a console app the user should see.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}
