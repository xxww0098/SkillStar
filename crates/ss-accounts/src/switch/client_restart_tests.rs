//! The restart as a scripted client goes through it, and the credential check
//! against a real writer inside the sandbox. Nothing here looks at or touches a
//! process: the two `#[ignore]` probes at the bottom do, with the system's own
//! Calculator standing in for a client, and are run by hand.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use super::*;
use crate::error::AccountError;
use crate::oauth::{Identity, TokenSet};
use crate::record::Account;
use crate::test_support::Sandbox;

/// A stand-in client with a space in its bundle name, the way real ones have.
const STAND_IN: DesktopClient = DesktopClient {
    display_name: "Stand-in",
    macos_bundle: "Stand In.app",
    macos_executable: "stand-in",
};
const BUNDLE: &str = "/Applications/Stand In.app";
const OLD_PID: u32 = 10;
const NEW_PID: u32 = 11;

// ---------------------------------------------------------------------------
// A client that behaves according to a script
// ---------------------------------------------------------------------------

/// How the stand-in behaves once the restart has begun.
#[derive(Default)]
struct Timeline {
    /// It is not running when the restart begins.
    absent_at_start: bool,
    /// It never quits.
    never_quits: bool,
    /// Polls before its main process is gone.
    out_after: usize,
    /// Polls its helpers outlast its main process.
    helpers_linger: usize,
    /// It comes back once the marker exists.
    back_on_release: bool,
    /// It comes back once anything opened it (a client that was not running).
    back_on_open: bool,
    /// It comes back only after the last-resort open.
    back_on_last_resort: bool,
    /// Polls after it came back before it goes away again.
    dies_after: Option<usize>,
    /// It comes back on its own this many polls after it went out, with nobody
    /// releasing or opening it (the script's fallback, or the user).
    back_on_its_own: Option<usize>,
}

/// What the restart did, in order: `begin`, `ensure@<poll>[+marker]`,
/// `released`, `open:<last resort>`.
struct FakeProcess {
    timeline: Timeline,
    marker: PathBuf,
    looks: Cell<usize>,
    /// Looks since the script started.
    polls: Cell<usize>,
    /// Polls since the client first went out.
    out_for: Cell<usize>,
    back_since: Cell<usize>,
    opened: Cell<bool>,
    last_resort_tried: Cell<bool>,
    released_seen: Cell<bool>,
    events: RefCell<Vec<String>>,
    /// What the script answers each time it is asked, one entry per ask.
    script_ends: RefCell<VecDeque<Option<ScriptEnd>>>,
}

impl FakeProcess {
    fn new(timeline: Timeline, root: &Path) -> Rc<Self> {
        Rc::new(Self {
            timeline,
            marker: root.join(MARKER),
            looks: Cell::new(0),
            polls: Cell::new(0),
            out_for: Cell::new(0),
            back_since: Cell::new(0),
            opened: Cell::new(false),
            last_resort_tried: Cell::new(false),
            released_seen: Cell::new(false),
            events: RefCell::new(Vec::new()),
            script_ends: RefCell::new(VecDeque::new()),
        })
    }

    fn events(&self) -> Vec<String> {
        self.events.borrow().clone()
    }
}

fn running(pid: u32) -> RunningClient {
    RunningClient {
        pid,
        bundle: PathBuf::from(BUNDLE),
    }
}

fn up(pid: u32) -> Look {
    Look {
        main: Some(running(pid)),
        helpers: 1,
    }
}

impl ClientProcess for FakeProcess {
    fn look(&self, _client: &DesktopClient) -> AccountResult<Look> {
        self.looks.set(self.looks.get() + 1);
        // The first look is the one that decides whether there is anything to quit.
        if self.looks.get() == 1 {
            return Ok(if self.timeline.absent_at_start {
                Look::default()
            } else {
                up(OLD_PID)
            });
        }
        let poll = self.polls.get() + 1;
        self.polls.set(poll);
        let timeline = &self.timeline;
        if timeline.never_quits || poll <= timeline.out_after {
            return Ok(up(OLD_PID));
        }
        if poll <= timeline.out_after + timeline.helpers_linger {
            return Ok(Look {
                helpers: 1,
                ..Look::default()
            });
        }
        // Out. Whether it comes back is the script's and the open's doing.
        let out_for = self.out_for.get();
        self.out_for.set(out_for + 1);
        let marker = self.marker.exists();
        if marker && !self.released_seen.get() {
            self.released_seen.set(true);
            self.events.borrow_mut().push("released".to_owned());
        }
        if self.back_since.get() == 0 {
            let back = (timeline.back_on_release && marker)
                || (timeline.back_on_last_resort && self.last_resort_tried.get())
                || (timeline.back_on_open && self.opened.get())
                || timeline.back_on_its_own.is_some_and(|polls| out_for >= polls);
            if !back {
                return Ok(Look::default());
            }
        }
        let since = self.back_since.get();
        self.back_since.set(since + 1);
        if timeline.dies_after.is_some_and(|polls| since >= polls) {
            return Ok(Look::default());
        }
        Ok(Look {
            main: Some(running(NEW_PID)),
            ..Look::default()
        })
    }

    fn begin(
        &self,
        _running: &RunningClient,
        _marker: &Path,
    ) -> AccountResult<Box<dyn Restarting>> {
        self.events.borrow_mut().push("begin".to_owned());
        Ok(Box::new(FakeScript {
            answers: RefCell::new(self.script_ends.borrow().clone()),
        }))
    }

    fn open(&self, bundle: &Path, last_resort: bool) -> AccountResult<()> {
        self.events
            .borrow_mut()
            .push(format!("open:{}:{}", last_resort, bundle.display()));
        self.opened.set(true);
        self.last_resort_tried.set(last_resort);
        Ok(())
    }
}

struct FakeScript {
    answers: RefCell<VecDeque<Option<ScriptEnd>>>,
}

impl Restarting for FakeScript {
    fn ended(&self) -> Option<ScriptEnd> {
        let mut answers = self.answers.borrow_mut();
        if answers.len() > 1 {
            answers.pop_front().flatten()
        } else {
            answers.front().cloned().flatten()
        }
    }
}

/// Time that only moves when the restart waits.
#[derive(Default)]
struct FakeWait {
    clock: Cell<Duration>,
    pauses: Cell<usize>,
}

impl Wait for FakeWait {
    fn elapsed(&self) -> Duration {
        self.clock.get()
    }

    fn pause(&self) {
        self.clock.set(self.clock.get() + POLL);
        self.pauses.set(self.pauses.get() + 1);
        assert!(
            self.pauses.get() < 1_000,
            "the restart never stopped waiting"
        );
    }
}

/// Run the restart against a scripted client inside a sandbox: the refresh turn
/// it waits for is a lock file, which must not land in a developer's
/// `~/.skillstar`. The credential check only records when it ran, and says
/// nothing was written again.
fn run(timeline: Timeline) -> (Result<RestartOutcome, AccountError>, Rc<FakeProcess>, FakeWait) {
    run_with(timeline, |_| Ok(false))
}

fn run_with(
    timeline: Timeline,
    ensure: impl Fn(&Rc<FakeProcess>) -> AccountResult<bool> + 'static,
) -> (Result<RestartOutcome, AccountError>, Rc<FakeProcess>, FakeWait) {
    let _sandbox = Sandbox::new();
    let temp = tempfile::tempdir().expect("temp");
    let fake = FakeProcess::new(timeline, &temp.path().join("run"));
    let wait = FakeWait::default();
    let recorder = Rc::clone(&fake);
    let outcome = restart_with(
        STAND_IN,
        "stand-in",
        fake.as_ref(),
        &wait,
        &temp.path().join("run"),
        &|| {
            recorder.events.borrow_mut().push(format!(
                "ensure@{}{}",
                recorder.polls.get(),
                if recorder.marker.exists() {
                    "+marker"
                } else {
                    ""
                }
            ));
            ensure(&recorder)
        },
    );
    assert!(
        !temp.path().join("run").exists(),
        "the restart's directory goes with it, however it ended"
    );
    (outcome, fake, wait)
}

const CLEAN: RestartOutcome = RestartOutcome {
    restarted: true,
    reapplied: false,
    warning: None,
};

fn quits_at_once() -> Timeline {
    Timeline {
        out_after: 1,
        back_on_release: true,
        ..Timeline::default()
    }
}

// ---------------------------------------------------------------------------
// Offering
// ---------------------------------------------------------------------------

#[test]
fn the_offer_is_made_while_the_client_runs() {
    let temp = tempfile::tempdir().expect("temp");
    let running = FakeProcess::new(Timeline::default(), temp.path());
    assert_eq!(
        offer_with("antigravity", running.as_ref()).expect("the table was read"),
        Some(RestartOffer {
            agent: "antigravity".to_owned(),
            client: "Antigravity".to_owned(),
        })
    );

    let absent = FakeProcess::new(
        Timeline {
            absent_at_start: true,
            ..Timeline::default()
        },
        temp.path(),
    );
    assert_eq!(
        offer_with("antigravity", absent.as_ref()).expect("the table was read"),
        None
    );
}

#[test]
fn an_agent_without_a_desktop_client_offers_nothing() {
    let temp = tempfile::tempdir().expect("temp");
    let running = FakeProcess::new(Timeline::default(), temp.path());
    let error = offer_with("codex", running.as_ref()).expect_err("codex has no desktop client");
    assert!(error.to_string().contains("no desktop client"), "{error}");
    assert!(offer_with("no-such-agent", running.as_ref()).is_err());
}

#[test]
fn a_sandbox_never_looks_at_a_desktop_process() {
    // The same rule as the Claude CLI: with SKILLSTAR_TOOL_SYNC_HOME set, nothing
    // asks the process table, so a test can never quit a developer's client.
    let _sandbox = Sandbox::new();
    assert_eq!(offer("antigravity"), None);

    let stored = store_account(
        "antigravity",
        codex_identity("acc-sandbox"),
        token_set("at-sandbox", Some("rt-sandbox")),
    );
    let error = restart(&stored.id).expect_err("a sandbox does not restart clients");
    assert!(error.to_string().contains("cannot be restarted from a sandbox"), "{error}");
}

#[test]
fn an_agent_without_a_desktop_client_is_refused_before_anything_is_looked_at() {
    let _sandbox = Sandbox::new();
    let stored = store_account(
        "codex",
        codex_identity("acc-plain"),
        token_set("at-plain", Some("rt-plain")),
    );
    let error = restart(&stored.id).expect_err("codex needs no restart");
    assert!(error.to_string().contains("codex has no desktop client"), "{error}");
}

// ---------------------------------------------------------------------------
// The restart
// ---------------------------------------------------------------------------

#[test]
fn a_restart_quits_first_checks_in_the_quiet_window_and_only_then_brings_it_back() {
    let (outcome, fake, _wait) = run(quits_at_once());
    assert_eq!(outcome.expect("the restart ends cleanly"), CLEAN);
    assert_eq!(
        fake.events(),
        ["begin", "ensure@3", "released"],
        "nothing is checked before the client is out, and nothing comes back before the go-ahead"
    );
}

#[test]
fn the_credential_check_runs_only_once_nothing_of_the_client_is_left() {
    // The sidecar is the piece that writes the old session back: it has to be
    // gone too, not just the window.
    let (outcome, fake, _wait) = run(Timeline {
        out_after: 2,
        helpers_linger: 5,
        back_on_release: true,
        ..Timeline::default()
    });
    assert_eq!(outcome.expect("the restart ends cleanly"), CLEAN);
    let events = fake.events();
    assert_eq!(events[1], "ensure@9", "{events:?}");
}

#[test]
fn a_client_that_went_back_to_the_old_session_is_written_again_before_it_comes_back() {
    let (outcome, _, _) = run_with(quits_at_once(), |_| Ok(true));
    assert_eq!(
        outcome.expect("written again, then back up"),
        RestartOutcome {
            reapplied: true,
            ..CLEAN
        }
    );
}

#[test]
fn a_check_that_fails_still_brings_the_client_back_and_says_what_went_wrong() {
    let (outcome, fake, _wait) = run_with(quits_at_once(), |_| {
        Err(AccountError::Client("the client refused the write".to_owned()))
    });
    let outcome = outcome.expect("the client is not left closed over a failed check");
    assert!(outcome.restarted);
    assert!(!outcome.reapplied);
    assert_eq!(
        outcome.warning.as_deref(),
        Some(
            "Stand-in is back up, but it no longer serves this account and writing it again failed: client credential unavailable: the client refused the write"
        )
    );
    assert_eq!(fake.events(), ["begin", "ensure@3", "released"]);
}

#[test]
fn a_client_that_will_not_quit_is_left_alone_and_the_credential_is_not_touched() {
    let (outcome, fake, wait) = run(Timeline {
        never_quits: true,
        ..Timeline::default()
    });
    let error = outcome.expect_err("it did not quit");
    assert_eq!(
        error.to_string(),
        "Stand-in did not quit within 30 seconds (a confirmation may be open in it); the account is switched, so restart it yourself when you are ready"
    );
    assert_eq!(fake.events(), ["begin"], "nothing was checked, opened or released");
    assert_eq!(wait.pauses.get(), 140, "it waits the script's 30 seconds, plus slack");
}

#[test]
fn a_window_that_closed_over_a_process_that_stays_is_reported_and_nothing_is_checked() {
    // The script goes by the window alone; the sidecar is what writes the old
    // session back. While something of the client is still there, the account
    // is not looked at.
    let (outcome, fake, wait) = run(Timeline {
        out_after: 1,
        helpers_linger: 1_000,
        ..Timeline::default()
    });
    let error = outcome.expect_err("something of the client is still running");
    assert_eq!(
        error.to_string(),
        "Stand-in closed, but some of its processes are still running after 30 seconds, so the account was not checked; the client is opened again without that check — if it does not come back, or shows the old account, restart it yourself"
    );
    assert_eq!(fake.events(), ["begin"], "nothing was checked, released or opened here");
    assert_eq!(wait.pauses.get(), 140, "it waits the script's 30 seconds, plus slack");
}

#[test]
fn a_client_that_comes_back_before_the_go_ahead_is_not_checked_under() {
    // Up again under a new process before the go-ahead: the script's fallback
    // or the user got there first. Nothing is written under a running client;
    // the user is told the account was not checked.
    let (outcome, fake, _) = run(Timeline {
        out_after: 1,
        back_on_its_own: Some(0),
        ..Timeline::default()
    });
    let outcome = outcome.expect("a report");
    assert!(outcome.restarted);
    assert!(!outcome.reapplied);
    assert_eq!(
        outcome.warning.as_deref(),
        Some("Stand-in is back up, but it was opened again before its account could be checked; if it still shows the old account, restart it yourself")
    );
    assert_eq!(fake.events(), ["begin", "released"], "nothing was checked");
}

#[test]
fn a_client_that_comes_back_while_the_check_waits_its_turn_is_not_checked_either() {
    // Down when the wait for it ended, up again by the time the refresh turn
    // was got: the same rule, looked at again right before the credential.
    let (outcome, fake, _) = run(Timeline {
        out_after: 1,
        back_on_its_own: Some(1),
        ..Timeline::default()
    });
    let outcome = outcome.expect("a report");
    assert!(outcome.restarted);
    assert_eq!(
        outcome.warning.as_deref(),
        Some("Stand-in is back up, but it was opened again before its account could be checked; if it still shows the old account, restart it yourself")
    );
    assert_eq!(fake.events(), ["begin", "released"], "nothing was checked");
}

/// [`run`] with what the script answers scripted in, and a credential check
/// that must never be reached: these are all ways the client did not go out.
fn run_without_a_quiet_window(
    timeline: Timeline,
    answers: Vec<Option<ScriptEnd>>,
) -> (Result<RestartOutcome, AccountError>, Rc<FakeProcess>, FakeWait) {
    let temp = tempfile::tempdir().expect("temp");
    let fake = FakeProcess::new(timeline, &temp.path().join("run"));
    *fake.script_ends.borrow_mut() = VecDeque::from(answers);
    let wait = FakeWait::default();
    // The refresh lock this takes lands in the sandbox, not in ~/.skillstar.
    let _sandbox = Sandbox::new();
    let outcome = restart_with(
        STAND_IN,
        "stand-in",
        fake.as_ref(),
        &wait,
        &temp.path().join("run"),
        &|| panic!("the credential is not touched while the client did not go out"),
    );
    (outcome, fake, wait)
}

#[test]
fn a_refused_quit_is_reported_at_once_with_the_system_s_reason() {
    let (outcome, fake, wait) = run_without_a_quiet_window(
        Timeline {
            never_quits: true,
            ..Timeline::default()
        },
        vec![Some(ScriptEnd::Refused(
            "Not authorized to send Apple events to Stand-in. (-1743)".to_owned(),
        ))],
    );
    let error = outcome.expect_err("refused");
    assert_eq!(
        error.to_string(),
        "Stand-in refused to quit: Not authorized to send Apple events to Stand-in. (-1743); allow SkillStar to control it under System Settings > Privacy & Security > Automation"
    );
    assert_eq!(wait.pauses.get(), 0, "no waiting once the system said no");
    assert_eq!(fake.events(), ["begin"]);
}

#[test]
fn a_refusal_without_the_automation_code_gets_no_hint() {
    let error = refused_to_quit(
        &STAND_IN,
        "User canceled. (-128)",
    );
    assert_eq!(
        error.to_string(),
        "Stand-in refused to quit: User canceled. (-128)"
    );
}

#[test]
fn a_script_that_dies_while_the_client_is_still_up_is_reported() {
    let (outcome, _, _) = run_without_a_quiet_window(
        Timeline {
            never_quits: true,
            ..Timeline::default()
        },
        vec![Some(ScriptEnd::Failed("script error: boom".to_owned()))],
    );
    let error = outcome.expect_err("the script stopped");
    assert!(
        error
            .to_string()
            .contains("restart script stopped before Stand-in quit: script error: boom"),
        "{error}"
    );
}

#[test]
fn a_script_that_says_it_opened_the_client_changes_nothing_until_the_table_agrees() {
    // The table decides: the old process is still there, so the wait goes on
    // and ends as a client that did not quit.
    let (outcome, fake, wait) = run_without_a_quiet_window(
        Timeline {
            never_quits: true,
            ..Timeline::default()
        },
        vec![Some(ScriptEnd::ReleasedByTime)],
    );
    let error = outcome.expect_err("the old process never went away");
    assert!(
        error
            .to_string()
            .starts_with("Stand-in did not quit within 30 seconds"),
        "{error}"
    );
    assert_eq!(wait.pauses.get(), 140);
    assert_eq!(fake.events(), ["begin"]);
}

#[test]
fn a_client_that_does_not_come_back_is_opened_one_last_way_and_then_reported() {
    let (outcome, fake, wait) = run(Timeline {
        out_after: 1,
        ..Timeline::default()
    });
    let outcome = outcome.expect("it is a report, not a failure of the call");
    assert!(!outcome.restarted);
    assert_eq!(
        outcome.warning.as_deref(),
        Some("Stand-in it quit but did not come back; open it yourself")
    );
    assert_eq!(
        fake.events(),
        [
            "begin",
            "ensure@3",
            "released",
            "open:true:/Applications/Stand In.app"
        ],
        "it was released for the script to open; only when nothing came of that is the last resort tried"
    );
    assert_eq!(
        wait.pauses.get(),
        81,
        "one look to see it out, then ten seconds for each of the two ways of opening it"
    );
}

#[test]
fn the_last_resort_can_still_bring_the_client_back() {
    // The same flow when the script cannot act on the go-ahead (it died after
    // the client quit, say): the table decided the client was out, the go-ahead
    // is left for nobody, and after the usual wait the client is opened here.
    let (outcome, fake, _) = run(Timeline {
        out_after: 1,
        back_on_last_resort: true,
        ..Timeline::default()
    });
    assert_eq!(outcome.expect("brought back at the last resort"), CLEAN);
    assert_eq!(
        fake.events(),
        [
            "begin",
            "ensure@3",
            "released",
            "open:true:/Applications/Stand In.app"
        ]
    );
}

#[test]
fn a_client_that_comes_back_and_goes_away_again_does_not_count() {
    let (outcome, fake, _) = run(Timeline {
        out_after: 1,
        back_on_release: true,
        dies_after: Some(2),
        ..Timeline::default()
    });
    let outcome = outcome.expect("a report");
    assert!(!outcome.restarted);
    assert_eq!(
        outcome.warning.as_deref(),
        Some("Stand-in it came back up but did not stay up; open it yourself")
    );
    assert!(!fake.events().iter().any(|event| event.starts_with("open:")));
}

#[test]
fn a_client_that_was_already_closed_is_opened_from_where_it_is_installed() {
    let (outcome, fake, _) = run(Timeline {
        absent_at_start: true,
        back_on_open: true,
        ..Timeline::default()
    });
    assert_eq!(outcome.expect("the restart ends cleanly"), CLEAN);
    assert_eq!(
        fake.events(),
        ["ensure@1", "open:false:/Applications/Stand In.app"],
        "nothing to quit: the credential is checked, then it is opened; no script"
    );
}

#[test]
fn a_client_that_cannot_be_opened_at_all_is_reported() {
    let (outcome, fake, _) = run(Timeline {
        absent_at_start: true,
        ..Timeline::default()
    });
    let outcome = outcome.expect("a report");
    assert!(!outcome.restarted);
    assert_eq!(
        outcome.warning.as_deref(),
        Some("Stand-in it quit but did not come back; open it yourself")
    );
    assert_eq!(
        fake.events(),
        [
            "ensure@1",
            "open:false:/Applications/Stand In.app",
            "open:true:/Applications/Stand In.app",
        ]
    );
}

// ---------------------------------------------------------------------------
// The credential check, against a real writer in the sandbox
// ---------------------------------------------------------------------------

fn token_set(access: &str, refresh: Option<&str>) -> TokenSet {
    TokenSet {
        access_token: access.to_owned(),
        refresh_token: refresh.map(str::to_owned),
        id_token: None,
        expires_at: None,
        token_type: "Bearer".to_owned(),
    }
}

fn codex_identity(account_id: &str) -> Identity {
    Identity {
        email: None,
        display_name: None,
        plan: None,
        account_id: Some(account_id.to_owned()),
    }
}

fn store_account(agent: &str, identity: Identity, tokens: TokenSet) -> Account {
    let account = Account::from_login(agent, &identity, &tokens, None, 1_000).expect("record");
    store::upsert(&account).expect("store");
    account
}

fn write(account: &Account) -> AccountResult<()> {
    switch::write(&SwitchRequest {
        credential_kind: crate::CredentialKind::OAuth,
        agent: &account.agent,
        tokens: &account.tokens().expect("tokens"),
        provider_state: None,
        display_name: &account.display_name,
        account_id: account.account_id.as_deref(),
        email: account.email.as_deref(),
    })
    .map(|_| ())
}

fn auth_file(sandbox: &Sandbox) -> serde_json::Value {
    serde_json::from_slice(
        &std::fs::read(sandbox.tool_path(&[".codex", "auth.json"])).expect("auth.json"),
    )
    .expect("json")
}

#[test]
fn the_quiet_window_writes_the_account_again_when_the_client_went_back_to_the_old_one() {
    let sandbox = Sandbox::new();
    let old = store_account(
        "codex",
        codex_identity("acc-old"),
        token_set("at-old", Some("rt-old")),
    );
    let switched = store_account(
        "codex",
        codex_identity("acc-switched"),
        token_set("at-switched", Some("rt-switched")),
    );
    write(&switched).expect("the switch");
    assert!(!ensure_serving(&switched.id).expect("serving"), "nothing to do");

    // The client put the session it was running with back on its way out.
    write(&old).expect("the client's write-back");
    assert_eq!(auth_file(&sandbox)["tokens"]["access_token"], "at-old");

    assert!(ensure_serving(&switched.id).expect("written again"));
    assert_eq!(auth_file(&sandbox)["tokens"]["access_token"], "at-switched");
    assert_eq!(auth_file(&sandbox)["tokens"]["account_id"], "acc-switched");
    assert!(!ensure_serving(&switched.id).expect("serving again"));
}

#[cfg(unix)]
#[test]
fn a_write_again_that_is_refused_puts_back_what_the_client_held_and_says_both() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let old = store_account(
        "codex",
        codex_identity("acc-old"),
        token_set("at-old", Some("rt-old")),
    );
    let switched = store_account(
        "codex",
        codex_identity("acc-switched"),
        token_set("at-switched", Some("rt-switched")),
    );
    write(&switched).expect("the switch");
    write(&old).expect("the client's write-back");

    // The client's store becomes read-only: the write cannot take, and neither
    // can putting the old session back.
    let codex = sandbox.tool_path(&[".codex"]);
    std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o555))
        .expect("read-only");
    let error = ensure_serving(&switched.id).expect_err("nothing can be written");
    let text = error.to_string();
    let _ = std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755));

    assert!(
        text.contains("could not be restored either"),
        "the user is told both: {text}"
    );
    assert_eq!(auth_file(&sandbox)["tokens"]["access_token"], "at-old");
}

#[test]
fn an_account_whose_row_cannot_be_read_is_an_error_not_a_write() {
    let _sandbox = Sandbox::new();
    let error = ensure_serving("no-such-row").expect_err("no row");
    assert!(matches!(error, AccountError::NotFound(_)), "{error}");
}

// ---------------------------------------------------------------------------
// The real script, on a real app, by hand
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod real {
    use super::*;
    use crate::switch::client_restart::macos::MacosClients;
    use std::time::Instant;

    /// The system's own Calculator stands in for a client: it has no state to
    /// lose and quits when asked.
    const CALCULATOR: DesktopClient = DesktopClient {
        display_name: "Calculator",
        macos_bundle: "Calculator.app",
        macos_executable: "Calculator",
    };
    const CALCULATOR_BUNDLE: &str = "/System/Applications/Calculator.app";

    fn look() -> Look {
        MacosClients.look(&CALCULATOR).expect("the process table")
    }

    /// Opens Calculator, or returns false without touching it when it is
    /// already open: then it is the user's.
    fn open_calculator() -> bool {
        if look().main.is_some() {
            eprintln!("Calculator is already open; leaving it alone");
            return false;
        }
        MacosClients
            .open(Path::new(CALCULATOR_BUNDLE), false)
            .expect("open");
        let deadline = Instant::now() + Duration::from_secs(10);
        while look().main.is_none() {
            assert!(Instant::now() < deadline, "Calculator never came up");
            std::thread::sleep(POLL);
        }
        true
    }

    fn close_calculator() {
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", "tell application \"Calculator\" to quit"])
            .status();
    }

    #[test]
    #[ignore = "opens and closes the system Calculator on this Mac; run it by hand"]
    fn the_real_script_restarts_a_client_once_released() {
        // The refresh lock this takes lands in the sandbox, not in ~/.skillstar.
        let _sandbox = Sandbox::new();
        if !open_calculator() {
            return;
        }
        let temp = tempfile::tempdir().expect("temp");
        let started = Instant::now();
        let outcome = restart_with(
            CALCULATOR,
            "calculator-probe",
            &MacosClients,
            &RealWait::start(),
            &temp.path().join("run"),
            &|| Ok(false),
        );
        close_calculator();
        eprintln!("restart took {:?}: {outcome:?}", started.elapsed());
        assert_eq!(outcome.expect("the restart ends cleanly"), CLEAN);
    }

    #[test]
    #[ignore = "opens and closes the system Calculator on this Mac and waits out the grace; run it by hand"]
    fn the_real_script_brings_the_client_back_even_when_nobody_releases_it() {
        let _sandbox = Sandbox::new();
        if !open_calculator() {
            return;
        }
        let temp = tempfile::tempdir().expect("temp");
        let marker = temp.path().join(MARKER);
        let first = look().main.expect("running");
        let script_started = Instant::now();
        let script = MacosClients
            .begin(&first, &marker)
            .expect("the script starts");

        let deadline = Instant::now() + QUIT_WAIT + SLACK;
        while !look().empty() {
            assert!(Instant::now() < deadline, "Calculator did not quit");
            std::thread::sleep(POLL);
        }
        assert!(script.ended().is_none(), "it waits for the go-ahead");

        // Nobody gives it. Past the plain grace it is still waiting: the
        // fallback never comes before SkillStar's own deadline for the quit.
        let past_the_grace = script_started + macos::RELEASE_GRACE + Duration::from_secs(2);
        while Instant::now() < past_the_grace {
            std::thread::sleep(POLL);
        }
        assert!(
            script.ended().is_none() && look().empty(),
            "the fallback opened the client before SkillStar could have given up on the quit: {:?}",
            script.ended()
        );

        // Then the grace runs out and the script opens the client anyway.
        let deadline = script_started + macos::RELEASE_FLOOR + SLACK;
        loop {
            if let Some(end) = script.ended() {
                assert_eq!(end, ScriptEnd::ReleasedByTime, "{end:?}");
                break;
            }
            assert!(Instant::now() < deadline, "the script never gave up waiting");
            std::thread::sleep(POLL);
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while look().main.is_none() {
            assert!(Instant::now() < deadline, "the script did not bring it back");
            std::thread::sleep(POLL);
        }
        assert!(
            look().main.is_some_and(|running| running.pid != first.pid),
            "it is a new process"
        );
        close_calculator();
    }
}
