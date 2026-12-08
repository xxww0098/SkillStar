//! The real client process backend on macOS: who is running comes from the
//! process table (`ps`), quitting and the last-resort open go through
//! `osascript`, a plain open through `open`.
//!
//! The restart script lives here as text and is handed to `osascript` line by
//! line, so there is no script file to keep in sync or to go looking for.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use std::os::unix::process::CommandExt;

use super::{ClientProcess, Look, Restarting, RunningClient, ScriptEnd};
use crate::agents::DesktopClient;
use crate::error::{AccountError, AccountResult};

/// How long the script waits for the client's answer to the quit request.
pub(crate) const QUIT_REPLY: Duration = Duration::from_secs(15);
/// How long the script waits for the go-ahead once the client is down before it
/// opens the client anyway.
pub(crate) const RELEASE_GRACE: Duration = Duration::from_secs(20);
/// The fallback never comes before this many seconds after the script started:
/// this side gives up on a quit `QUIT_WAIT + SLACK` in, and reports, so the
/// client is not opened under a check that is still waiting for it to go out.
pub(crate) const RELEASE_FLOOR: Duration = Duration::from_secs(
    super::QUIT_WAIT.as_secs() + super::SLACK.as_secs() + 2,
);

/// Where the script's own words end up, next to the marker.
const SCRIPT_LOG: &str = "script.log";

/// Sees the system's processes and steers a client the way the user would.
pub(crate) struct MacosClients;

impl ClientProcess for MacosClients {
    fn look(&self, client: &DesktopClient) -> AccountResult<Look> {
        let output = Command::new("/bin/ps").args(["-axo", "pid=,comm="]).output()?;
        if !output.status.success() {
            return Err(AccountError::Domain(format!(
                "the process table could not be read: ps exited with {}",
                output.status
            )));
        }
        Ok(look_in_table(&String::from_utf8_lossy(&output.stdout), client))
    }

    fn begin(
        &self,
        running: &RunningClient,
        marker: &Path,
    ) -> AccountResult<Box<dyn Restarting>> {
        let log = marker.with_file_name(SCRIPT_LOG);
        let out = std::fs::File::create(&log)?;
        let err = out.try_clone()?;
        let mut command = Command::new("/usr/bin/osascript");
        for line in restart_script().lines().filter(|line| !line.trim().is_empty()) {
            command.arg("-e").arg(line);
        }
        // Its own process group: a terminal closing on SkillStar must not take
        // the script with it before the client is back.
        command
            .arg("--")
            .arg(&running.bundle)
            .arg(marker)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .process_group(0);
        let child = command.spawn()?;
        Ok(Box::new(Script {
            child: Mutex::new(child),
            log,
        }))
    }

    fn open(&self, bundle: &Path, last_resort: bool) -> AccountResult<()> {
        if !last_resort {
            let status = Command::new("/usr/bin/open").arg(bundle).status()?;
            return if status.success() {
                Ok(())
            } else {
                Err(AccountError::Domain(format!(
                    "open did not start {} ({status})",
                    bundle.display()
                )))
            };
        }
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", FINDER_OPEN, "--"])
            .arg(bundle)
            .output()?;
        if output.status.success() {
            return Ok(());
        }
        Err(AccountError::Domain(format!(
            "Finder could not open {}: {}",
            bundle.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

/// The restart script once started.
struct Script {
    child: Mutex<Child>,
    log: PathBuf,
}

impl Restarting for Script {
    fn ended(&self) -> Option<ScriptEnd> {
        // The script writes its last word before it exits, so by the time the
        // exit is seen the log holds it.
        let status = self.child.lock().ok()?.try_wait().ok()??;
        let mut text = String::new();
        // A log that cannot be read counts as empty: the end then rests on the exit status alone.
        std::fs::File::open(&self.log)
            .and_then(|mut file| file.read_to_string(&mut text))
            .ok();
        Some(script_end(&text, status.success()))
    }
}

/// The whole restart as one script, with the waits this module's caller also
/// keeps. Arguments after `--` are the client's bundle and the marker path.
///
/// It never forces the client out, and it opens the client even when nobody
/// gives the go-ahead in time: the one outcome worth avoiding is a client left
/// closed. That fallback waits until SkillStar has given up on the quit too,
/// because the script goes by the window alone and SkillStar by every process
/// of the bundle.
pub(crate) fn restart_script() -> String {
    format!(
        r#"-- SkillStar restarts one desktop client as one unit (D-131): it is asked to quit, never thrown out.
on run argv
	set bundlePath to item 1 of argv
	set markerPath to item 2 of argv
	set startedAt to current date
	try
		with timeout of {quit_reply} seconds
			tell application bundlePath to quit
		end timeout
	on error messageText number errNum
		-- A reply that did not come is not a refusal: the client may still be quitting.
		if errNum is not -1712 then return "quit-refused: " & messageText
	end try
	set quitBy to startedAt + {quit_wait}
	repeat while (current date) < quitBy
		if not (application bundlePath is running) then exit repeat
		delay 0.25
	end repeat
	if application bundlePath is running then return "still-running"
	-- SkillStar checks the credential while nothing of this client is running, then leaves the marker.
	set releaseBy to (current date) + {release_grace}
	if releaseBy < (startedAt + {release_floor}) then set releaseBy to startedAt + {release_floor}
	repeat until (markerExists(markerPath)) or ((current date) > releaseBy)
		delay 0.2
	end repeat
	do shell script "/usr/bin/open " & quoted form of bundlePath
	if markerExists(markerPath) then return "restarted"
	return "restarted-without-release"
end run

on markerExists(markerPath)
	try
		POSIX file markerPath as alias
		return true
	on error
		return false
	end try
end markerExists"#,
        quit_reply = QUIT_REPLY.as_secs(),
        quit_wait = super::QUIT_WAIT.as_secs(),
        release_grace = RELEASE_GRACE.as_secs(),
        release_floor = RELEASE_FLOOR.as_secs(),
    )
}

/// The last resort D-120 found for a host that takes a quiet `open` and does
/// nothing with it: Finder still opens the bundle.
const FINDER_OPEN: &str = "on run argv\n\ttell application \"Finder\" to open POSIX file (item 1 of argv)\nend run";

/// Read one client out of `ps -axo pid=,comm=` output: its main process (the
/// lowest pid when several run) and how many other processes come from the
/// same bundle. `comm` is the executable's full path there, so the bundle the
/// running client was started from is known, not guessed.
pub(crate) fn look_in_table(table: &str, client: &DesktopClient) -> Look {
    // `/Antigravity.app/Contents/`: anything started from inside the bundle.
    let inside_bundle = format!("/{}/Contents/", client.macos_bundle);
    // `/Antigravity.app/Contents/MacOS/Antigravity`: the main executable.
    let main_executable = format!("{}MacOS/{}", inside_bundle, client.macos_executable);
    let mut main: Option<RunningClient> = None;
    let mut helpers = 0usize;
    for line in table.lines() {
        let Some((pid, comm)) = line.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let comm = comm.trim_end();
        if let Some(parent) = comm.strip_suffix(&main_executable) {
            if main.as_ref().is_none_or(|running| pid < running.pid) {
                main = Some(RunningClient {
                    pid,
                    // `/Users/dev/Applications` + `/` + `Antigravity.app`.
                    bundle: PathBuf::from(format!("{parent}/{}", client.macos_bundle)),
                });
            }
        } else if comm.contains(&inside_bundle) {
            helpers += 1;
        }
    }
    Look { main, helpers }
}

/// What the script said, from its first line of output.
pub(crate) fn script_end(output: &str, succeeded: bool) -> ScriptEnd {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line == "restarted" {
        ScriptEnd::Restarted
    } else if line == "restarted-without-release" {
        ScriptEnd::ReleasedByTime
    } else if line == "still-running" {
        ScriptEnd::StillRunning
    } else if let Some(reason) = line.strip_prefix("quit-refused:") {
        ScriptEnd::Refused(reason.trim().to_owned())
    } else if output.trim().is_empty() {
        ScriptEnd::Failed(format!("it exited with {succeeded} and said nothing"))
    } else {
        ScriptEnd::Failed(output.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const CLIENT: DesktopClient = DesktopClient {
        display_name: "Antigravity",
        macos_bundle: "Antigravity.app",
        macos_executable: "Antigravity",
    };

    /// `ps -axo pid=,comm=` as this Mac prints it: the executable's full path,
    /// left-aligned pid, one process per line.
    const TABLE: &str = "  47396 /Applications/ChatGPT.app/Contents/MacOS/ChatGPT
  47428 /Applications/ChatGPT.app/Contents/Frameworks/Codex
   1201 /Applications/Antigravity.app/Contents/MacOS/Antigravity
   1202 /Applications/Antigravity.app/Contents/Frameworks/Antigravity Helper (Renderer).app/Contents/MacOS/Antigravity Helper (Renderer)
   1299 /Applications/Antigravity.app/Contents/Resources/app/extensions/antigravity/bin/language_server
  6190 /Applications/CuaDriver.app/Contents/MacOS/cua-driver
   900 /Users/dev/Applications/Antigravity.app/Contents/MacOS/Antigravity
";

    #[test]
    fn the_table_names_the_running_client_and_its_bundle() {
        let look = look_in_table(TABLE, &CLIENT);
        assert_eq!(
            look.main,
            Some(RunningClient {
                pid: 900,
                bundle: PathBuf::from("/Users/dev/Applications/Antigravity.app"),
            }),
            "the lowest pid is the client"
        );
        assert_eq!(look.helpers, 2, "the renderer helper and the sidecar");
        assert!(!look.empty());
    }

    #[test]
    fn nothing_of_the_client_running_is_an_empty_look() {
        let look = look_in_table("  47396 /Applications/ChatGPT.app/Contents/MacOS/ChatGPT\n", &CLIENT);
        assert_eq!(look, Look::default());
        assert!(look.empty());

        // Only the sidecar is left: the main process is gone, but something can
        // still write back.
        let sidecar = "  1299 /Applications/Antigravity.app/Contents/Resources/app/extensions/antigravity/bin/language_server\n";
        let look = look_in_table(sidecar, &CLIENT);
        assert!(look.main.is_none());
        assert_eq!(look.helpers, 1);
        assert!(!look.empty());
    }

    #[test]
    fn another_bundle_with_the_same_executable_is_not_the_client() {
        let look = look_in_table(
            "   500 /Applications/NotAntigravity.app/Contents/MacOS/Antigravity\n  501 /Applications/Antigravity Helper.app/Contents/MacOS/Antigravity\n",
            &CLIENT,
        );
        assert_eq!(look, Look::default());
    }

    #[test]
    fn anything_else_started_from_the_client_s_bundle_still_counts_as_running() {
        // Not the main executable and not a known helper either: it is still
        // something of this client's that may write back, so the restart waits.
        let look = look_in_table(
            "  1298 /opt/X/Antigravity.app/Contents/MacOS/Antigravity-old\n",
            &CLIENT,
        );
        assert_eq!(look, Look { main: None, helpers: 1 });
    }

    #[test]
    fn a_line_that_is_not_a_process_is_skipped() {
        let look = look_in_table("garbage\n\t-1 /Applications/Antigravity.app/Contents/MacOS/Antigravity\n", &CLIENT);
        assert_eq!(look, Look::default());
    }

    #[test]
    fn the_script_quits_waits_for_the_go_ahead_and_opens() {
        let script = restart_script();
        assert!(script.contains("tell application bundlePath to quit"));
        assert!(script.contains("with timeout of 15 seconds"));
        assert!(script.contains("set quitBy to startedAt + 30"), "the quit wait matches QUIT_WAIT");
        assert!(script.contains("set releaseBy to (current date) + 20"), "the grace matches RELEASE_GRACE");
        assert!(
            script.contains("if releaseBy < (startedAt + 37) then set releaseBy to startedAt + 37"),
            "the fallback never comes before SkillStar has given up on the quit"
        );
        assert!(script.contains("if application bundlePath is running then return \"still-running\""));
        assert!(script.contains("repeat until (markerExists(markerPath))"));
        assert!(script.contains("do shell script \"/usr/bin/open \" & quoted form of bundlePath"));
        assert!(script.contains("return \"restarted-without-release\""));
        // Never a force: in what the script says (not its comments) the client
        // is asked to quit once, and that is the only way out it knows.
        let said: String = script
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .map(|line| line.to_lowercase())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!said.contains("kill"), "{said}");
        assert!(!said.contains("force"), "{said}");
        assert_eq!(said.matches("to quit").count(), 1, "{said}");
        // `osascript -e` takes it line by line: no line may be blank-prefixed in a
        // way that would join with the next.
        for line in script.lines() {
            assert!(!line.contains('\r'), "{line:?}");
        }
    }

    #[test]
    fn the_scripts_last_word_is_read_back() {
        assert_eq!(script_end("restarted\n", true), ScriptEnd::Restarted);
        assert_eq!(
            script_end("restarted-without-release\n", true),
            ScriptEnd::ReleasedByTime
        );
        assert_eq!(script_end("still-running\n", true), ScriptEnd::StillRunning);
        assert_eq!(
            script_end("quit-refused: Not authorized to send Apple events to Antigravity. (-1743)\n", true),
            ScriptEnd::Refused("Not authorized to send Apple events to Antigravity. (-1743)".to_owned())
        );
        assert_eq!(
            script_end("script error: 预期是表达式，却找到参数名称。 (-2741)\n", false),
            ScriptEnd::Failed("script error: 预期是表达式，却找到参数名称。 (-2741)".to_owned())
        );
        assert_eq!(
            script_end("", false),
            ScriptEnd::Failed("it exited with false and said nothing".to_owned())
        );
    }
}
