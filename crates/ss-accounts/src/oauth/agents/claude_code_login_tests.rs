//! Claude Code's login around a stand-in CLI: what is taken from the CLI, what
//! is handed to it, and that nothing of it is left behind.

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use std::ffi::OsString;

use super::super::claude_code_cli::{WIRED_ENV, find_on_path, login_env};
use super::*;
use crate::oauth::session::Registry;
use crate::switch::antigravity_credential::SystemRunner;

/// A stand-in for `claude auth login --claudeai` with the manners of 2.1.337:
/// the banner, a link for signing in by hand on stdout, the link that comes
/// back to its own listener through `$BROWSER`, one line of stdin for a code,
/// then the sign-in written where it was told to keep it.
const STAND_IN: &str = r#"#!/bin/sh
mode="$FAKE_CLAUDE_MODE"
home="$FAKE_CLAUDE_HOME"
state="state-fake"
manual="https://claude.ai/oauth/authorize?code=true&client_id=cid&redirect_uri=https%3A%2F%2Fplatform.claude.com%2Foauth%2Fcode%2Fcallback&state=$state"
loop="https://claude.com/cai/oauth/authorize?code=true&client_id=cid&redirect_uri=http%3A%2F%2Flocalhost%3A${FAKE_CLAUDE_PORT}%2Fcallback&state=$state"

case "$1 $2" in
"auth status")
	printf '{"loggedIn":true,"email":"dev@example.com","subscriptionType":"max"}\n'
	exit 0
	;;
esac
case "$mode" in
tooold) echo "error: unknown option '--claudeai'" >&2; exit 1 ;;
silent) exec sleep 60 ;;
esac
echo "Opening browser to sign in..."
echo "If the browser didn't open, visit:"
echo "$manual"
printf 'Paste code here if prompted > '
case "$mode" in
handoff | refuse | replay) "$BROWSER" "$loop" ;;
esac
case "$mode" in
replay)
	n=0
	until [ -f "$home/callback-received" ]; do
		n=$((n + 1))
		[ "$n" -gt 600 ] && exit 1
		sleep 0.05
	done
	;;
refuse)
	IFS= read -r code
	echo "Couldn't log in: That code wasn't accepted. Try again." >&2
	exit 1
	;;
*)
	IFS= read -r code || exit 1
	[ "$code" = "auth-code-1#$state" ] || { echo "Couldn't log in: bad code" >&2; exit 1; }
	;;
esac
printf '{"claudeAiOauth":{"accessToken":"at-%s","refreshToken":"rt-%s","expiresAt":1800000000000,"subscriptionType":"pro"}}\n' "$mode" "$mode" >"$CLAUDE_CONFIG_DIR/.credentials.json"
case "$mode" in
status) ;;
*) printf '{"oauthAccount":{"accountUuid":"acct-1","emailAddress":"dev@example.com"}}\n' >"$CLAUDE_CONFIG_DIR/.claude.json" ;;
esac
echo
echo "Login successful."
exit 0
"#;

const LOOPBACK_LINK: &str = "https://claude.com/cai/oauth/authorize?code=true&client_id=cid&redirect_uri=http%3A%2F%2Flocalhost%3A60999%2Fcallback&state=state-fake";
const NOT_A_CODE: &str = "请粘贴授权页最后显示的那串代码";
const NOT_THIS_LOGIN: &str = "不是本次登录";

/// The stand-in CLI on disk and a launch that runs it, with short waits.
struct StandIn {
    launch: Launch,
    /// Where the stand-in leaves its markers.
    home: PathBuf,
    _work: tempfile::TempDir,
}

impl StandIn {
    /// A stand-in playing `mode`; `port` is the port its link comes back to.
    fn new(mode: &str, port: Option<u16>) -> Self {
        let work = tempfile::tempdir().expect("work dir");
        let scratch_root = work.path().join("scratch");
        let home = work.path().join("home");
        std::fs::create_dir_all(&scratch_root).expect("scratch root");
        std::fs::create_dir_all(&home).expect("home");
        let program = work.path().join("claude");
        std::fs::write(&program, STAND_IN).expect("stand-in CLI");
        make_runnable(&program);
        let pair = |key: &str, value: String| (OsString::from(key), OsString::from(value));
        let extra_env = vec![
            pair("FAKE_CLAUDE_MODE", mode.to_string()),
            (
                OsString::from("FAKE_CLAUDE_HOME"),
                home.clone().into_os_string(),
            ),
            pair("FAKE_CLAUDE_PORT", port.unwrap_or(45678).to_string()),
        ];
        let launch = Launch {
            program,
            scratch_root,
            path: std::env::var_os("PATH").unwrap_or_default(),
            runner: Arc::new(SystemRunner),
            accounts: Vec::new(),
            link_wait: Duration::from_secs(10),
            handoff_grace: Duration::from_secs(1),
            login_timeout: Duration::from_secs(20),
            extra_env,
        };
        Self {
            launch,
            home,
            _work: work,
        }
    }

    /// A launch that runs this stand-in.
    fn with_runner(
        &self,
        runner: Arc<dyn CommandRunner + Send + Sync>,
        accounts: Vec<String>,
    ) -> Launch {
        let mut launch = self.launch.clone();
        launch.runner = runner;
        launch.accounts = accounts;
        launch
    }

    /// Wait until the login's directory is gone: a login always takes it back.
    fn assert_taken_back(&self) {
        poll(
            || entries(&self.launch.scratch_root).is_empty(),
            Duration::from_secs(8),
            "the login directory was not taken back",
        );
    }
}

fn make_runnable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).expect("mode");
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|read| {
            read.filter_map(std::result::Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    // `read_dir` order is not the same on Linux and macOS.
    names.sort();
    names
}

/// Wait for `condition`, failing the test with `what` if it never holds.
fn poll(mut condition: impl FnMut() -> bool, limit: Duration, what: &str) {
    let give_up = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < give_up, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The answer to one login, once the stand-in has had time to give it.
fn wait_for_outcome(
    receiver: &mpsc::Receiver<OAuthResult<LoginOutcome>>,
    what: &str,
) -> OAuthResult<LoginOutcome> {
    receiver.recv_timeout(Duration::from_secs(15)).expect(what)
}

/// A started login registered on its own, so pastes go in the way the public
/// door sends them.
fn pending(
    launch: &Launch,
    login_id: &str,
) -> (
    Registry,
    mpsc::Receiver<OAuthResult<LoginOutcome>>,
    LoginStart,
) {
    let started = start_with(login_id, launch).expect("start");
    let registry = Registry::new();
    registry.insert(started.start.clone(), started.pending);
    let receiver = registry.take_receiver(login_id).expect("receiver");
    (registry, receiver, started.start)
}

/// A start that refused, as its error.
fn refusal(result: OAuthResult<Started>, what: &str) -> OAuthError {
    result.err().expect(what)
}

/// Type the code the sign-in page shows into the login.
fn paste_code(registry: &Registry, login_id: &str, text: &str) {
    registry
        .check_text(login_id, text)
        .expect("the paste is taken");
    registry
        .deliver_text(login_id, text.to_string())
        .expect("deliver");
}

// ---------------------------------------------------------------------------
// Read off the CLI: what a link and a paste are.
// ---------------------------------------------------------------------------

#[test]
fn a_link_knows_where_its_browser_comes_back_to() {
    let back = link_of(LOOPBACK_LINK).expect("a link");
    assert_eq!(back.port, Some(60999), "the CLI's own listener");
    assert_eq!(back.state, "state-fake");
    assert_eq!(back.url, LOOPBACK_LINK);

    // The link for signing in by hand sends the browser to a page, not here.
    let by_hand = link_of(
        "  \"https://claude.ai/oauth/authorize?code=true&redirect_uri=https%3A%2F%2Fplatform.claude.com%2Foauth%2Fcode%2Fcallback&state=s1\"\n",
    )
    .expect("a link");
    assert_eq!(by_hand.port, None);
    assert_eq!(by_hand.state, "s1");
    assert_eq!(
        by_hand.url,
        "https://claude.ai/oauth/authorize?code=true&redirect_uri=https%3A%2F%2Fplatform.claude.com%2Foauth%2Fcode%2Fcallback&state=s1"
    );
    // A loopback redirect that is not plain HTTP is not a listener here.
    assert_eq!(
        link_of("https://x.invalid/a?redirect_uri=https%3A%2F%2Flocalhost%3A80%2Fcb")
            .expect("a link")
            .port,
        None
    );
    assert!(link_of("Opening browser to sign in...").is_err());
}

#[test]
fn a_paste_is_this_login_s_callback_address_or_its_code() {
    let link = link_of(LOOPBACK_LINK).expect("a link");
    let code = |text: &str| Paste::Code(text.to_string());
    let callback = |target: &str| Paste::Callback {
        port: 60999,
        target: target.to_string(),
    };

    // The code as the page shows it, however an editor wraps it.
    assert_eq!(
        parse_paste(" `auth-code-1#state-fake` \n", &link).expect("code"),
        code("auth-code-1#state-fake")
    );
    // The CLI splits on the first `#` only, so the state is all that follows:
    // one with something after it is not this login's.
    // The address the browser ended on, for any name of this machine.
    assert_eq!(
        parse_paste(
            "http://127.0.0.1:60999/callback?code=auth-code-2&state=state-fake",
            &link
        )
        .expect("callback"),
        callback("/callback?code=auth-code-2&state=state-fake")
    );
    // A sign-in the person denied is the CLI's to report.
    assert_eq!(
        parse_paste(
            "http://localhost:60999/callback?error=access_denied&state=state-fake",
            &link
        )
        .expect("callback"),
        callback("/callback?error=access_denied&state=state-fake")
    );
    // A web address that carries the code after its `#`, or in its query.
    assert_eq!(
        parse_paste(
            "https://platform.claude.com/oauth/code/callback#auth-code-3#state-fake",
            &link
        )
        .expect("code"),
        code("auth-code-3#state-fake")
    );
    assert_eq!(
        parse_paste(
            "https://platform.claude.com/oauth/code/callback?code=auth-code-4&state=state-fake",
            &link
        )
        .expect("code"),
        code("auth-code-4#state-fake")
    );

    for (text, why) in [
        ("", "为空"),
        ("auth-code-1", NOT_A_CODE),
        ("#state-fake", NOT_A_CODE),
        // The CLI takes a bare verification code for a different sign-in.
        ("12345678", NOT_A_CODE),
        ("https://evil.example/nothing-here", NOT_A_CODE),
        ("auth-code-1#another-login", NOT_THIS_LOGIN),
        ("auth-code-1#state-fake#more", NOT_THIS_LOGIN),
        (
            "http://localhost:60998/callback?code=x&state=state-fake",
            NOT_THIS_LOGIN,
        ),
        (
            "http://localhost:60999/callback?code=x&state=another-login",
            NOT_THIS_LOGIN,
        ),
        (
            "http://localhost:60999/callback?state=state-fake",
            "没有授权码",
        ),
        ("https://[::1", "回调链接无效"),
    ] {
        let error = parse_paste(text, &link).expect_err(text);
        assert!(
            matches!(error, OAuthError::Rejected(_)),
            "{text:?}: {error:?}"
        );
        assert!(error.to_string().contains(why), "{text:?}: {error}");
    }

    // A login whose link comes back to a page has no listener to send to.
    let by_hand = link_of("https://claude.ai/oauth/authorize?state=state-fake").expect("a link");
    assert_eq!(
        parse_paste("auth-code-1#state-fake", &by_hand).expect("code"),
        code("auth-code-1#state-fake")
    );
    let error = parse_paste(
        "http://localhost:60999/callback?code=x&state=state-fake",
        &by_hand,
    )
    .expect_err("no listener");
    assert!(error.to_string().contains("没有本机回调监听"), "{error}");
}

#[test]
fn the_environment_carries_nothing_that_points_the_login_elsewhere() {
    let inherited: Vec<(OsString, OsString)> = WIRED_ENV
        .iter()
        .map(|name| ((*name).into(), "set by the user".into()))
        .chain([
            ("PATH".into(), "/usr/bin".into()),
            ("DISABLE_AUTOUPDATER".into(), "0".into()),
            ("USER".into(), "dev".into()),
            ("HOME".into(), "/Users/dev".into()),
            ("LANG".into(), "en_US.UTF-8".into()),
        ])
        .collect();
    let env = login_env(
        inherited,
        OsStr::new("/tmp/skillstar-claude-login-1"),
        Some(OsStr::new("/tmp/skillstar-claude-login-1/browser")),
        OsStr::new("/opt/homebrew/bin:/usr/bin"),
        Some(OsStr::new("dev")),
        &[],
    );
    let value = |name: &str| value_of(&env, name);
    for wired in WIRED_ENV
        .iter()
        .filter(|wired| !matches!(**wired, "CLAUDE_CONFIG_DIR" | "BROWSER"))
    {
        assert!(value(wired).is_none(), "{wired} reached the CLI");
    }
    // HOME stays: the Keychain is the user's own, and nothing else is read there.
    assert_eq!(value("HOME").as_deref(), Some("/Users/dev"));
    assert_eq!(value("LANG").as_deref(), Some("en_US.UTF-8"));
    assert_eq!(
        value("CLAUDE_CONFIG_DIR").as_deref(),
        Some("/tmp/skillstar-claude-login-1")
    );
    assert_eq!(
        value("BROWSER").as_deref(),
        Some("/tmp/skillstar-claude-login-1/browser")
    );
    assert_eq!(value("PATH").as_deref(), Some("/opt/homebrew/bin:/usr/bin"));
    assert_eq!(value("DISABLE_AUTOUPDATER").as_deref(), Some("1"));
    assert_eq!(value("USER").as_deref(), Some("dev"));

    // The CLI is told which name to keep its item under; that name is the
    // first one it will be looked for under.
    let accounts = claude_code_store::keychain_accounts(Some("dev"));
    let env = login_env(
        [("USER".into(), "dev".into())],
        OsStr::new("/tmp/x"),
        None,
        OsStr::new("/usr/bin"),
        accounts.first().map(OsStr::new),
        &[("FAKE".into(), "1".into())],
    );
    assert_eq!(value_of(&env, "USER").as_deref(), Some("dev"));
    assert_eq!(value_of(&env, "FAKE").as_deref(), Some("1"));
    assert!(value_of(&env, "BROWSER").is_none());

    // Without a Keychain the login does not speak of a name at all.
    let env = login_env(
        [("USER".into(), "someone".into())],
        OsStr::new("/tmp/x"),
        None,
        OsStr::new("/usr/bin"),
        None,
        &[],
    );
    assert_eq!(value_of(&env, "USER").as_deref(), Some("someone"));
    assert_eq!(
        env.len(),
        4,
        "USER, PATH, DISABLE_AUTOUPDATER, CLAUDE_CONFIG_DIR"
    );
}

fn value_of(env: &[(OsString, OsString)], name: &str) -> Option<String> {
    env.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.to_string_lossy().into_owned())
}

#[test]
fn the_cli_is_the_first_runnable_name_in_path_order() {
    let work = tempfile::tempdir().expect("dir");
    let (empty, later) = (work.path().join("empty"), work.path().join("later"));
    std::fs::create_dir_all(&empty).expect("dir");
    std::fs::create_dir_all(&later).expect("dir");
    std::fs::write(later.join("claude"), "#!/bin/sh\n").expect("file");
    let separator = if cfg!(windows) { ';' } else { ':' };
    let path = format!("{}{separator}{}", empty.display(), later.display());

    // A file that cannot run is not a CLI.
    #[cfg(unix)]
    assert!(find_on_path(&path, &["claude"]).is_none());
    make_runnable(&later.join("claude"));
    assert_eq!(find_on_path(&path, &["claude"]), Some(later.join("claude")));
    assert!(find_on_path("", &["claude"]).is_none());
    assert!(find_on_path(&path, &["other"]).is_none());
}

#[test]
fn terminal_colour_is_stripped_from_what_the_cli_prints() {
    assert_eq!(
        strip_ansi("\u{1b}[32mOpening browser\u{1b}[0m to sign in"),
        "Opening browser to sign in"
    );
    assert_eq!(
        strip_ansi("\u{1b}]8;;https://x.invalid\u{7}link\u{1b}]8;;\u{7} end"),
        "link end"
    );
    assert_eq!(
        strip_ansi("https://claude.ai/x?a=1&b=2"),
        "https://claude.ai/x?a=1&b=2"
    );
    assert_eq!(strip_ansi("\u{1b}"), "");
}

#[cfg(unix)]
#[test]
fn the_browser_stand_in_only_writes_the_link_down() {
    let dir = tempfile::tempdir().expect("dir");
    let browser = write_browser(dir.path()).expect("written");
    // A link is data to it, whatever shell metacharacters it holds.
    let link = "https://x.invalid/?q=$(touch pwned);rm -rf ~&next='quoted'";
    let output = Command::new(&browser)
        .arg(link)
        .output()
        .expect("the stand-in runs");
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".opened-url")).expect("link"),
        link
    );
    assert_eq!(entries(dir.path()), [".opened-url", "browser"]);
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        std::fs::metadata(&browser)
            .expect("stat")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}

// ---------------------------------------------------------------------------
// Around the real thing: a login in flight.
// ---------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_login_takes_the_cli_s_link_and_finishes_with_a_pasted_code() {
    let stand_in = StandIn::new("handoff", None);
    let (registry, receiver, start) = pending(&stand_in.launch, "login-1");

    // The link is the one the CLI gives its browser: the one that comes back
    // to its own listener.
    assert_eq!(start.flow, LoginFlow::LocalCallback);
    assert_eq!(start.login_id, "login-1");
    assert!(start.expires_at.is_some());
    let link = link_of(&start.auth_url).expect("a link");
    assert_eq!(link.port, Some(45678));
    assert_eq!(link.state, "state-fake");
    assert!(
        start
            .auth_url
            .starts_with("https://claude.com/cai/oauth/authorize?")
    );

    // Another login's code is refused where the user can see it; the login
    // stays there to be finished.
    let refused = registry
        .check_text("login-1", "auth-code-1#someone-elses-state")
        .expect_err("not this login's");
    assert!(refused.to_string().contains(NOT_THIS_LOGIN), "{refused}");
    registry.get("login-1").expect("still pending");

    paste_code(&registry, "login-1", " \"auth-code-1#state-fake\"\n");

    let outcome = wait_for_outcome(&receiver, "the login finishes").expect("logged in");
    assert_eq!(outcome.agent, "claude-code");
    assert_eq!(outcome.tokens.access_token, "at-handoff");
    assert_eq!(outcome.tokens.refresh_token.as_deref(), Some("rt-handoff"));
    assert_eq!(outcome.tokens.expires_at, Some(1_800_000_000));
    assert_eq!(outcome.identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(outcome.identity.plan.as_deref(), Some("pro"));
    assert_eq!(
        outcome.provider_state,
        Some(serde_json::json!({ "plan": "pro" }))
    );
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_printed_link_is_taken_when_the_cli_asked_no_browser() {
    let stand_in = StandIn::new("manual", None);
    let (registry, _receiver, start) = pending(&stand_in.launch, "login-2");

    // What is left is the link for signing in by hand: no listener to come
    // back to, so only a code can finish the login.
    assert!(
        start
            .auth_url
            .starts_with("https://claude.ai/oauth/authorize?")
    );
    assert_eq!(link_of(&start.auth_url).expect("a link").port, None);
    assert!(registry.cancel("login-2"));
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_loopback_address_is_sent_to_the_cli_s_listener() {
    // This test stands in for the browser: it takes the request the CLI's
    // listener would have taken.
    let a_listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = a_listener.local_addr().expect("address").port();
    let stand_in = StandIn::new("replay", Some(port));
    let (registry, receiver, start) = pending(&stand_in.launch, "login-3");
    assert_eq!(link_of(&start.auth_url).expect("a link").port, Some(port));

    let seen = Arc::new(Mutex::new(None));
    let home = stand_in.home.clone();
    let seen_by_the_listener = Arc::clone(&seen);
    std::thread::spawn(move || {
        let (mut stream, _) = a_listener.accept().expect("the replayed callback");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut request_line = String::new();
        reader.read_line(&mut request_line).expect("request line");
        let mut header = String::new();
        while reader.read_line(&mut header).expect("header") > 0 {
            if header == "\r\n" {
                break;
            }
            header.clear();
        }
        *seen_by_the_listener.lock().expect("seen") = Some(request_line.trim().to_string());
        stream
            .write_all(
                b"HTTP/1.1 302 Found\r\nLocation: https://platform.claude.com/oauth/code/success\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .expect("answer");
        std::fs::write(home.join("callback-received"), "1").expect("sentinel");
    });

    // The address the browser ended on is checked, then sent on for it.
    let pasted = format!("http://localhost:{port}/callback?code=auth-code-9&state=state-fake");
    assert_eq!(
        parse_paste(&pasted, &link_of(&start.auth_url).expect("a link")).expect("callback"),
        Paste::Callback {
            port,
            target: "/callback?code=auth-code-9&state=state-fake".to_string()
        }
    );
    registry.check_text("login-3", &pasted).expect("taken");
    registry.deliver_text("login-3", pasted).expect("deliver");

    let outcome = wait_for_outcome(&receiver, "the login finishes").expect("logged in");
    assert_eq!(outcome.tokens.access_token, "at-replay");
    assert_eq!(
        seen.lock().expect("seen").as_deref(),
        Some("GET /callback?code=auth-code-9&state=state-fake HTTP/1.1")
    );
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_refused_code_is_reported_in_the_cli_s_own_words() {
    let stand_in = StandIn::new("refuse", None);
    let (registry, receiver, _start) = pending(&stand_in.launch, "login-4");
    paste_code(&registry, "login-4", "auth-code-1#state-fake");

    let error = wait_for_outcome(&receiver, "the CLI gives up").expect_err("refused");
    assert!(matches!(error, OAuthError::Rejected(_)), "{error:?}");
    assert!(
        error.to_string().contains("That code wasn't accepted"),
        "{error}"
    );
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_cli_too_old_for_the_flag_is_told_apart() {
    let stand_in = StandIn::new("tooold", None);
    let error = refusal(start_with("login-5", &stand_in.launch), "too old");
    let message = error.to_string();
    assert!(message.contains("unknown option"), "{message}");
    assert!(message.contains("太旧"), "{message}");
    assert!(message.contains("本地导入"), "{message}");
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_cli_that_never_gives_a_link_is_stopped() {
    let mut stand_in = StandIn::new("silent", None);
    stand_in.launch.link_wait = Duration::from_millis(400);
    let started_at = Instant::now();
    let error = refusal(start_with("login-6", &stand_in.launch), "no link");
    assert!(error.to_string().contains("没有在"), "{error}");
    assert!(
        started_at.elapsed() < Duration::from_secs(5),
        "the wait ends with the link wait"
    );
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn cancel_stops_the_cli_and_takes_everything_back() {
    let stand_in = StandIn::new("handoff", None);
    let (registry, receiver, _start) = pending(&stand_in.launch, "login-7");
    assert!(registry.cancel("login-7"));

    let error = wait_for_outcome(&receiver, "cancelled").expect_err("no tokens");
    assert!(error.to_string().contains("登录已取消"), "{error}");
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn a_login_nobody_finishes_times_out_and_leaves_nothing() {
    let mut stand_in = StandIn::new("handoff", None);
    stand_in.launch.login_timeout = Duration::from_millis(600);
    let (_registry, receiver, start) = pending(&stand_in.launch, "login-8");
    assert!(start.expires_at.is_some());

    let error = wait_for_outcome(&receiver, "times out").expect_err("no tokens");
    assert!(error.to_string().contains("超时"), "{error}");
    stand_in.assert_taken_back();
}

#[cfg(unix)]
#[test]
fn the_keychain_item_is_read_before_the_file_and_taken_back_afterwards() {
    let stand_in = StandIn::new("handoff", None);
    // The stand-in wrote the file too; the item is what the login is read from.
    let keychain = Arc::new(ItemKeychain {
        item: sealed(
            r#"{"claudeAiOauth":{"accessToken":"at-item","refreshToken":"rt-item","expiresAt":1800000000000,"subscriptionType":"max"}}"#,
        ),
        calls: Mutex::new(Vec::new()),
    });
    let launch = stand_in.with_runner(
        keychain.clone(),
        claude_code_store::keychain_accounts(Some("dev")),
    );
    let (registry, receiver, _start) = pending(&launch, "login-9");
    paste_code(&registry, "login-9", "auth-code-1#state-fake");

    let outcome = wait_for_outcome(&receiver, "the login finishes").expect("logged in");
    assert_eq!(outcome.tokens.access_token, "at-item");
    assert_eq!(outcome.identity.plan.as_deref(), Some("max"));
    stand_in.assert_taken_back();

    let calls = keychain.calls.lock().expect("calls").clone();
    let finds = calls
        .iter()
        .filter(|call| call.starts_with("find-generic-password"))
        .count();
    let deletes = calls
        .iter()
        .filter(|call| call.starts_with("delete-generic-password"))
        .count();
    assert_eq!(finds, 1, "found under the first account asked: {calls:?}");
    assert_eq!(deletes, 6, "three items, two accounts: {calls:?}");
    assert!(
        calls[0].contains("-a dev -s Claude Code-credentials-"),
        "{}",
        calls[0]
    );
}

#[cfg(unix)]
#[test]
fn a_login_that_kept_no_profile_is_asked_who_it_signed_in_as() {
    let stand_in = StandIn::new("status", None);
    let (registry, receiver, _start) = pending(&stand_in.launch, "login-10");
    paste_code(&registry, "login-10", "auth-code-1#state-fake");

    let outcome = wait_for_outcome(&receiver, "the login finishes").expect("logged in");
    // The plan is the credential's own; the name came from `auth status`.
    assert_eq!(outcome.identity.email.as_deref(), Some("dev@example.com"));
    assert_eq!(outcome.identity.plan.as_deref(), Some("pro"));
    stand_in.assert_taken_back();
}

/// A Keychain holding one item, the same under every service: the login's
/// item is found under whichever name its directory spells.
struct ItemKeychain {
    item: String,
    calls: Mutex<Vec<String>>,
}

impl CommandRunner for ItemKeychain {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output> {
        assert_eq!(program, "/usr/bin/security", "only security answers");
        self.calls.lock().expect("calls").push(args.join(" "));
        let found = args[0] == "find-generic-password";
        Ok(process(
            if found { 0 } else { 44 },
            if found { &self.item } else { "" },
        ))
    }
}

/// The sign-in as the CLI writes its item: one line of JSON, as hex.
fn sealed(sign_in: &str) -> String {
    sign_in
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The process `security` came back as, with a portable exit code.
fn process(code: i32, stdout: &str) -> Output {
    #[cfg(unix)]
    let status = {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(code << 8)
    };
    #[cfg(windows)]
    let status = {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code as u32)
    };
    Output {
        status,
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

/// The real CLI, on a machine that has it: its link is taken, its listener is
/// up, and cancelling takes everything back. Nobody signs in, so nothing is
/// ever written anywhere.
#[test]
#[ignore = "starts the real claude CLI: run it by hand"]
fn the_real_cli_gives_its_link_and_is_taken_back_on_cancel() {
    let launch = Launch::discover().expect("the CLI");
    let started = start_with("real", &launch).expect("start");
    let link = link_of(&started.start.auth_url).expect("a link");
    assert_eq!(started.start.flow, LoginFlow::LocalCallback);
    let port = link
        .port
        .expect("the link comes back to the CLI's listener");

    // The listener is there: it answers, and a request with no code is refused.
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the CLI listens");
    stream
        .write_all(b"GET /callback HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .expect("request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("answer");
    let first = answer.lines().next().unwrap_or("").to_string();
    assert!(first.starts_with("HTTP/1.1"), "{first}");

    let registry = Registry::new();
    registry.insert(started.start, started.pending);
    let receiver = registry.take_receiver("real").expect("receiver");
    assert!(registry.cancel("real"));
    assert!(
        receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("cancelled")
            .is_err()
    );
    poll(
        || {
            !entries(&launch.scratch_root)
                .iter()
                .any(|name| name.starts_with("skillstar-claude-login-"))
        },
        Duration::from_secs(10),
        "the real CLI's directory was left behind",
    );
}
