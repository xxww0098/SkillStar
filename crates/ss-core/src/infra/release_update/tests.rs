use super::*;
use std::net::TcpStream;
use std::sync::Arc;
use std::io::{Read, Write};

/// Serializes env mutation and keeps `SKILLSTAR_DATA_DIR` pointed at a temp
/// dir for the test's duration, restoring the previous value after. Nothing
/// here touches the real data directory.
struct Sandbox {
    _temp: tempfile::TempDir,
    _guard: std::sync::MutexGuard<'static, ()>,
    previous: Option<std::ffi::OsString>,
}

impl Sandbox {
    fn new() -> Self {
        let guard = crate::config::test_env_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::TempDir::new().unwrap();
        let previous = std::env::var_os("SKILLSTAR_DATA_DIR");
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
        }
        Self {
            _temp: temp,
            _guard: guard,
            previous,
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        match self.previous.take() {
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            Some(value) => unsafe { std::env::set_var("SKILLSTAR_DATA_DIR", value) },
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            None => unsafe { std::env::remove_var("SKILLSTAR_DATA_DIR") },
        }
    }
}

fn sha256_of(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("sha256:{}", download::hex(&Sha256::digest(bytes)))
}

/// Deterministic, incompressible-enough bytes standing in for an installer.
fn payload(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i.wrapping_mul(31).wrapping_add(i >> 8)) as u8).collect()
}

fn offer_of(server: &Server, body: &[u8]) -> Offer {
    Offer {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: "SkillStar-2.0.0-demo.dmg".into(),
        asset_url: format!("{}/release", server.base),
        asset_size: body.len() as u64,
        asset_sha256: sha256_of(body),
    }
}

fn offer_with(url: String) -> Offer {
    Offer {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: "SkillStar-2.0.0-demo.dmg".into(),
        asset_url: url,
        asset_size: 0,
        asset_sha256: String::new(),
    }
}

/// `fetch_offer` for the running version 1.0.0.
async fn fetch(offer: &Offer, now: u64, force: bool) -> Ensured {
    fetch_offer(offer.clone(), "1.0.0", now, force).await
}

#[tokio::test]
async fn a_fresh_download_follows_the_redirect_and_lands_checked_in_the_cache() {
    let _sandbox = Sandbox::new();
    let body = payload(300_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);

    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);

    let record = read_record().expect("record");
    assert_eq!(record.tag, "v2.0.0");
    assert_eq!(record.status, UpdateStatus::Ready { bytes: body.len() as u64 });
    assert_eq!(record_state("1.0.0"), UpdateState::Ready {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: offer.asset_name.clone(),
    });
    let staged = std::fs::read(record.installer_path()).expect("staged installer");
    assert_eq!(staged, body);
    // Asked again, nothing is downloaded twice.
    assert_eq!(fetch(&offer, 1_100, false).await, Ensured::Ready);
    assert_eq!(server.requests().len(), 2);
    // GitHub's download URL redirects; the redirect is followed, without a range.
    assert_eq!(*server.requests(), vec!["/release range=-", "/file range=-"]);
    // Every request names SkillStar and its running version, as the release check does.
    assert_eq!(server.agents(), vec!["skillstar/1.0.0", "skillstar/1.0.0"]);
    // Nothing is left half-named beside it.
    assert!(!record.installer_path().with_extension("part").exists());
}

#[tokio::test]
async fn an_interrupted_download_resumes_from_what_is_on_disk() {
    let _sandbox = Sandbox::new();
    let body = payload(200_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);
    let record = UpdateRecord::from_offer(&offer);
    let (_, part) = download::installer_paths(&record);
    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    std::fs::write(&part, &body[..90_000]).unwrap();

    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);
    assert_eq!(std::fs::read(record.installer_path()).unwrap(), body);
    assert_eq!(*server.requests(), vec!["/release range=90000", "/file range=90000"]);
    assert!(!part.exists());
}

#[tokio::test]
async fn a_partial_file_that_does_not_check_out_starts_the_download_over() {
    let _sandbox = Sandbox::new();
    let body = payload(200_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);
    let record = UpdateRecord::from_offer(&offer);
    let (_, part) = download::installer_paths(&record);
    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    // A torn file: right length for a resumable prefix, wrong bytes.
    let mut torn = body.clone();
    torn[10] ^= 0xff;
    std::fs::write(&part, &torn[..90_000]).unwrap();

    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);
    assert_eq!(std::fs::read(record.installer_path()).unwrap(), body);
    let requests = server.requests();
    assert_eq!(requests.iter().filter(|r| r.starts_with("/file")).count(), 2);
    assert!(requests.contains(&"/file range=90000".to_string()));
    assert!(requests.contains(&"/file range=-".to_string()));
}

#[tokio::test]
async fn a_server_that_ignores_the_range_restarts_the_download() {
    let _sandbox = Sandbox::new();
    let body = payload(120_000);
    let server = Server::start(body.clone(), true);
    let offer = offer_of(&server, &body);
    let record = UpdateRecord::from_offer(&offer);
    let (_, part) = download::installer_paths(&record);
    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    std::fs::write(&part, payload(40_000)).unwrap();

    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);
    assert_eq!(std::fs::read(record.installer_path()).unwrap(), body);
    assert_eq!(*server.requests(), vec!["/release range=40000", "/file range=40000"]);
}

#[tokio::test]
async fn a_download_that_does_not_match_the_digest_fails_and_leaves_nothing() {
    let _sandbox = Sandbox::new();
    let body = payload(150_000);
    let server = Server::start(body.clone(), false);
    let mut offer = offer_of(&server, &payload(150_000));
    offer.asset_sha256 = sha256_of(b"some other file");
    let record = UpdateRecord::from_offer(&offer);

    let outcome = fetch(&offer, 1_000, false).await;
    let Ensured::Failed(reason) = outcome else {
        panic!("expected a failure, got {outcome:?}");
    };
    assert!(reason.contains("SHA-256"), "{reason}");
    let (_, part) = download::installer_paths(&record);
    assert!(!part.exists());
    assert!(!record.installer_path().exists());
    assert!(matches!(
        read_record().unwrap().status,
        UpdateStatus::Failed { attempts: 1, .. }
    ));
    assert!(matches!(record_state("1.0.0"), UpdateState::Failed { tag, .. } if tag == "v2.0.0"));
}

#[tokio::test]
async fn a_failed_attempt_waits_before_it_is_tried_again_unless_asked() {
    let _sandbox = Sandbox::new();
    // A port nothing listens on: bound, then released.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/release", listener.local_addr().unwrap());
    drop(listener);
    let offer = offer_with(url);

    assert!(matches!(fetch(&offer, 10_000, false).await, Ensured::Failed(_)));
    assert_eq!(
        read_record().unwrap().status,
        UpdateStatus::Failed { reason: refused(), failed_at_unix: 10_000, attempts: 1 }
    );

    // An hour later less a second: still within the delay of one attempt.
    assert_eq!(fetch(&offer, 10_000 + 60 * 60 - 1, false).await, Ensured::Waiting);
    assert_eq!(
        read_record().unwrap().status,
        UpdateStatus::Failed { reason: refused(), failed_at_unix: 10_000, attempts: 1 }
    );
    // The delay over: a second attempt, counted, waiting twice as long.
    assert!(matches!(fetch(&offer, 10_000 + 60 * 60, false).await, Ensured::Failed(_)));
    assert_eq!(
        read_record().unwrap().status,
        UpdateStatus::Failed { reason: refused(), failed_at_unix: 10_000 + 60 * 60, attempts: 2 }
    );
    assert_eq!(fetch(&offer, 10_000 + 2 * 60 * 60 - 1, false).await, Ensured::Waiting);
    // Asking by hand skips the wait.
    assert!(matches!(fetch(&offer, 10_000 + 2 * 60 * 60 - 1, true).await, Ensured::Failed(_)));
    assert!(matches!(read_record().unwrap().status, UpdateStatus::Failed { attempts: 3, .. }));
}

/// The reason of the last failed attempt on record.
fn refused() -> String {
    match &read_record().unwrap().status {
        UpdateStatus::Failed { reason, .. } => reason.clone(),
        other => panic!("expected a failure on record, got {other:?}"),
    }
}

#[test]
fn the_retry_delay_doubles_from_an_hour_up_to_a_day() {
    assert_eq!(retry_delay(1).as_secs(), 60 * 60);
    assert_eq!(retry_delay(2).as_secs(), 2 * 60 * 60);
    assert_eq!(retry_delay(5).as_secs(), 16 * 60 * 60);
    assert_eq!(retry_delay(9).as_secs(), 24 * 60 * 60);
}

#[test]
fn the_record_drives_what_the_about_section_shows() {
    let _sandbox = Sandbox::new();
    assert_eq!(record_state("1.0.0"), UpdateState::Idle);

    let record = UpdateRecord {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: "SkillStar-2.0.0-demo.dmg".into(),
        asset_url: "https://example.test/x".into(),
        asset_size: 10,
        asset_sha256: String::new(),
        status: UpdateStatus::Ready { bytes: 10 },
    };
    // Ready, but the installer is not there any more (the cache was cleared).
    store(&record).unwrap();
    assert_eq!(record_state("1.0.0"), UpdateState::Idle);

    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    std::fs::write(record.installer_path(), b"0123456789").unwrap();
    assert_eq!(record_state("1.0.0"), UpdateState::Ready {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: "SkillStar-2.0.0-demo.dmg".into(),
    });
    // The release it names is not newer than the running version: not an update.
    assert_eq!(record_state("2.0.0"), UpdateState::Idle);
    assert_eq!(record_state("3.0.0"), UpdateState::Idle);

    store(&UpdateRecord {
        status: UpdateStatus::Failed { reason: "boom".into(), failed_at_unix: 5, attempts: 1 },
        ..record.clone()
    })
    .unwrap();
    assert_eq!(record_state("1.0.0"), UpdateState::Failed { tag: "v2.0.0".into(), reason: "boom".into() });
}

#[test]
fn an_offer_needs_a_newer_tag_and_a_download_for_this_machine() {
    use crate::infra::release_check::{ReleaseCheckOutcome, ReleaseCheckRecord};
    let outcome = |tag: &str, url: &str| ReleaseCheckRecord {
        last_checked_unix: 0,
        current_version: "1.0.0".into(),
        outcome: ReleaseCheckOutcome::Available {
            tag: tag.into(),
            url: String::new(),
            name: String::new(),
            notes: String::new(),
            published_at: String::new(),
            asset_name: "SkillStar-2.0.0-demo.dmg".into(),
            asset_url: url.into(),
            asset_size: 42,
            asset_sha256: "sha256:ab".into(),
        },
    };
    let offer = offer_in(&outcome("v2.0.0", "https://example.test/a"), "1.0.0").expect("offer");
    assert_eq!(offer.version, "2.0.0");
    assert_eq!(offer.asset_size, 42);
    assert_eq!(offer.asset_sha256, "sha256:ab");
    assert!(offer_in(&outcome("v2.0.0", ""), "1.0.0").is_none());
    assert!(offer_in(&outcome("v1.0.0", "https://example.test/a"), "1.0.0").is_none());
    let record = ReleaseCheckRecord {
        last_checked_unix: 0,
        current_version: "1.0.0".into(),
        outcome: ReleaseCheckOutcome::UpToDate,
    };
    assert!(offer_in(&record, "1.0.0").is_none());
}

#[tokio::test]
async fn the_installer_is_checked_again_right_before_it_is_run() {
    let _sandbox = Sandbox::new();
    let body = payload(80_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);
    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);
    let record = read_record().unwrap();
    assert!(download::verify_installer(&record).is_ok());

    // Staged, then edited: whatever changed it, it is not run.
    let mut edited = std::fs::read(record.installer_path()).unwrap();
    edited[0] ^= 0xff;
    std::fs::write(record.installer_path(), edited).unwrap();
    assert!(download::verify_installer(&record).is_err());

    std::fs::remove_file(record.installer_path()).unwrap();
    assert!(download::verify_installer(&record).is_err());
}

#[test]
fn nothing_staged_is_a_reason_not_to_restart() {
    let _sandbox = Sandbox::new();
    let reason = prepare_restart("1.0.0").expect_err("nothing is staged").to_string();
    assert!(reason.contains("no update is ready"), "{reason}");
}

/// The swap script leaves its reason; the next start reads it once.
#[test]
fn an_install_failure_left_by_the_swap_script_is_reported_once() {
    let _sandbox = Sandbox::new();
    let run = paths::app_update_runtime_dir().join("4242");
    std::fs::create_dir_all(&run).unwrap();
    assert_eq!(take_install_failure(), None);

    let refused = "mv: rename /Applications/SkillStar.app to x: Operation not permitted";
    std::fs::write(run.join("install-failed"), format!("move-aside-failed\n{refused}\n")).unwrap();
    assert_eq!(take_install_failure(), Some(InstallFailure::Refused { detail: refused.into() }));
    assert!(!run.join("install-failed").exists());
    assert_eq!(take_install_failure(), None);

    // A folder that could not be written is not the protection; neither is an
    // installer that failed.
    std::fs::write(run.join("install-failed"), "move-aside-failed\nmv: rename a to b: Permission denied\n")
        .unwrap();
    assert_eq!(
        take_install_failure(),
        Some(InstallFailure::Failed { detail: "mv: rename a to b: Permission denied".into() })
    );
    std::fs::write(run.join("install-failed"), "installer-failed\nthe installer exited with code 1\n")
        .unwrap();
    assert_eq!(
        take_install_failure(),
        Some(InstallFailure::Failed { detail: "the installer exited with code 1".into() })
    );
    // Nothing after the code: the code is the reason.
    std::fs::write(run.join("install-failed"), "move-in-failed\n").unwrap();
    assert_eq!(take_install_failure(), Some(InstallFailure::Failed { detail: "move-in-failed".into() }));
}

#[tokio::test]
async fn only_the_newest_release_keeps_its_installer() {
    let _sandbox = Sandbox::new();
    let body = payload(50_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);
    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    std::fs::write(paths::app_update_cache_dir().join("SkillStar-1.9.0-demo.dmg"), b"old").unwrap();
    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);
    let cache = paths::app_update_cache_dir();
    std::fs::write(cache.join("other.txt"), b"stray").unwrap();

    // Another release's installer went when the download finished; this one's stays.
    drop_stale(&offer.asset_name);
    let mut left: Vec<String> = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, vec![offer.asset_name.clone()]);
}

/// Nothing to update from drops the record and the installer both.
#[tokio::test]
async fn dropping_the_staged_update_removes_record_and_file() {
    let _sandbox = Sandbox::new();
    let body = payload(30_000);
    let server = Server::start(body.clone(), false);
    let offer = offer_of(&server, &body);
    assert_eq!(fetch(&offer, 1_000, false).await, Ensured::Fetched);

    drop_staged();
    assert!(read_record().is_none());
    assert!(!paths::app_update_cache_dir().exists());
}

// ---- a loopback stand-in for a GitHub release download ----------------------

/// `/release` answers with a redirect the way GitHub's download URL does;
/// `/file` serves `body`, honouring one byte range unless told to ignore it.
struct Server {
    base: String,
    requests: Arc<std::sync::Mutex<Vec<String>>>,
    agents: Arc<std::sync::Mutex<Vec<String>>>,
}

impl Server {
    fn start(body: Vec<u8>, ignore_range: bool) -> Self {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let agents = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = requests.clone();
        let seen_agents = agents.clone();
        let redirect_target = format!("{base}/file");
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let Some((target, range, agent)) = read_request(&mut stream) else { continue };
                seen.lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(format!("{target} range={}", range.map(|start| start.to_string()).unwrap_or_else(|| "-".into())));
                seen_agents
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(agent.unwrap_or_default());
                let (head, payload) = if target == "/release" {
                    (format!("HTTP/1.1 302 Found\r\nLocation: {redirect_target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"), &body[..0])
                } else {
                    match range.filter(|_| !ignore_range).filter(|start| *start < body.len()) {
                        Some(start) => (
                            format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len() - 1,
                                body.len(),
                                body.len() - start
                            ),
                            &body[start..],
                        ),
                        None => (
                            format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            ),
                            &body[..],
                        ),
                    }
                };
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(payload);
                // The reply is complete as far as the client needs it; a peer
                // that hung up first is not this test's concern.
                let _ = stream.flush();
            }
        });
        Self { base, requests, agents }
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    /// The `User-Agent` of every request, in order.
    fn agents(&self) -> Vec<String> {
        self.agents.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
}

/// The request path, the start of its `Range: bytes=<start>`, if any, and its
/// `User-Agent`.
fn read_request(stream: &mut TcpStream) -> Option<(String, Option<usize>, Option<String>)> {
    let mut text = Vec::new();
    let mut byte = [0u8; 1];
    while !text.ends_with(b"\r\n\r\n") && stream.read(&mut byte).ok()? == 1 {
        text.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&text);
    let target = text.split_whitespace().nth(1)?.to_string();
    let header = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim().to_string())
        })
    };
    let range = header("range")
        .and_then(|value| {
            value
                .strip_prefix("bytes=")
                .map(|rest| rest.trim().trim_end_matches('-').to_string())
        })
        .and_then(|value| value.parse().ok());
    Some((target, range, header("user-agent")))
}

// ---- macOS: the real disk image, the real swap ------------------------------

/// The swap end to end, with a stand-in for the app: two tiny app bundles, ad
/// hoc signed the way the release is, one of them in a real disk image. A
/// sleeping process stands in for the running SkillStar; once it exits, the
/// staged bundle must be in its place and must have been opened.
#[cfg(target_os = "macos")]
#[test]
fn a_staged_update_replaces_the_bundle_once_the_process_exits() {
    let _sandbox = Sandbox::new();
    let apps = tempfile::TempDir::new().unwrap();
    let token = bundle_token();
    let marker_dir = tempfile::TempDir::new().unwrap();
    let marker = |which: &str| marker_dir.path().join(which);
    let old = fake_bundle(apps.path(), "SkillStar.app", "1.0.0", &token, marker("old"));
    let source = tempfile::TempDir::new().unwrap();
    fake_bundle(source.path(), "SkillStar.app", "2.0.0", &token, marker("new"));
    let (_image_dir, dmg) = image_of(source.path());
    let record = staged_record(&dmg);

    let runtime_dir = tempfile::TempDir::new().unwrap();

    let mut stand_in = std::process::Command::new("/bin/sleep")
        .arg("60")
        .spawn()
        .unwrap();
    install::prepare_in(&record, runtime_dir.path(), &old, stand_in.id()).unwrap();

    // Staged beside the running copy; the running copy untouched.
    let staging = old.with_file_name(format!(".SkillStar-update-{}", stand_in.id()));
    assert!(staging.join("SkillStar.app/Contents/MacOS/skillstar").is_file());
    assert_eq!(bundle_version(&old), "1.0.0");
    assert!(!marker("new").exists());
    // The image is not left mounted.
    assert!(!runtime_dir.path().join("mount").join("SkillStar.app").exists());

    let stand_in_pid = stand_in.id();
    stand_in.kill().unwrap();
    stand_in.wait().unwrap();
    wait_for(
        || marker("new").exists(),
        || {
            let log = std::fs::read_to_string(runtime_dir.path().join("swap.log")).unwrap_or_default();
            format!("the new version was not opened; swap.log says:\n{log}")
        },
    );

    // The new version is where the old one was; neither the old one nor the
    // staging folder is left beside it.
    assert_eq!(bundle_version(&old), "2.0.0");
    assert!(!marker("old").exists());
    assert!(!old.with_file_name(format!(".SkillStar-previous-{stand_in_pid}")).exists());
    assert!(!staging.exists());
    let log = std::fs::read_to_string(runtime_dir.path().join("swap.log")).unwrap();
    assert!(log.contains("update installed"), "{log}");
    assert!(!runtime_dir.path().join("install-failed").exists());
}

/// A failed swap opens the running copy again and leaves the reason: the user
/// is not left without the app, and the next start can say what happened.
#[cfg(target_os = "macos")]
#[test]
fn a_failed_swap_brings_the_running_version_back_and_says_why() {
    let _sandbox = Sandbox::new();
    let apps = tempfile::TempDir::new().unwrap();
    let token = bundle_token();
    let marker_dir = tempfile::TempDir::new().unwrap();
    let marker = |which: &str| marker_dir.path().join(which);
    let old = fake_bundle(apps.path(), "SkillStar.app", "1.0.0", &token, marker("old"));
    let source = tempfile::TempDir::new().unwrap();
    fake_bundle(source.path(), "SkillStar.app", "2.0.0", &token, marker("new"));
    let (_image_dir, dmg) = image_of(source.path());
    let record = staged_record(&dmg);
    let runtime_dir = tempfile::TempDir::new().unwrap();

    let mut stand_in = std::process::Command::new("/bin/sleep")
        .arg("60")
        .spawn()
        .unwrap();
    install::prepare_in(&record, runtime_dir.path(), &old, stand_in.id()).unwrap();
    // Writable while staging, not any more by the time of the swap.
    std::fs::set_permissions(apps.path(), std::os::unix::fs::PermissionsExt::from_mode(0o555))
        .unwrap();
    let _restored = KeepWritable(apps.path().to_path_buf());
    stand_in.kill().unwrap();
    stand_in.wait().unwrap();
    wait_for(
        || marker("old").exists(),
        || {
            let log = std::fs::read_to_string(runtime_dir.path().join("swap.log")).unwrap_or_default();
            format!("the running version was not opened again; swap.log says:\n{log}")
        },
    );

    // The running version is still the one in place, and it is what got opened.
    assert!(!marker("new").exists());
    assert_eq!(bundle_version(&old), "1.0.0");
    let failure = std::fs::read_to_string(runtime_dir.path().join("install-failed")).unwrap();
    assert!(failure.starts_with("move-aside-failed\n"), "{failure}");
    assert!(failure.contains("Permission denied"), "{failure}");
    let log = std::fs::read_to_string(runtime_dir.path().join("swap.log")).unwrap();
    assert!(log.contains("could not move the running version aside"), "{log}");
}

/// Puts the permissions of a folder back for the temp folder to be removable,
/// whether the test passed or panicked on the way.
#[cfg(target_os = "macos")]
struct KeepWritable(std::path::PathBuf);

#[cfg(target_os = "macos")]
impl Drop for KeepWritable {
    fn drop(&mut self) {
        if let Err(error) =
            std::fs::set_permissions(&self.0, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        {
            eprintln!("{} could not be made writable again: {error}", self.0.display());
        }
    }
}

/// The record of a staged update whose installer is `dmg`, checked and in
/// place in the cache.
#[cfg(target_os = "macos")]
fn staged_record(dmg: &std::path::Path) -> UpdateRecord {
    let record = UpdateRecord {
        tag: "v2.0.0".into(),
        version: "2.0.0".into(),
        asset_name: "SkillStar-2.0.0-macos-arm64.dmg".into(),
        asset_url: "https://example.test/SkillStar-2.0.0-macos-arm64.dmg".into(),
        asset_size: std::fs::metadata(dmg).unwrap().len(),
        asset_sha256: sha256_of(&std::fs::read(dmg).unwrap()),
        status: UpdateStatus::Ready { bytes: 0 },
    };
    std::fs::create_dir_all(paths::app_update_cache_dir()).unwrap();
    std::fs::copy(dmg, record.installer_path()).unwrap();
    assert!(download::verify_installer(&record).is_ok());
    record
}

/// Wait for `condition`, failing the test with `what()` after a while.
#[cfg(target_os = "macos")]
fn wait_for(condition: impl Fn() -> bool, what: impl Fn() -> String) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !condition() {
        if std::time::Instant::now() > deadline {
            panic!("{}", what());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The suffix of a fake app's bundle identifier: unlike any other fake app's,
/// so that two swap tests running side by side are two apps to LaunchServices.
#[cfg(target_os = "macos")]
fn bundle_token() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let taken = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{taken}", std::process::id())
}

/// A smallest app bundle whose only act is to write `marker`, sealed ad hoc
/// like the release.
#[cfg(target_os = "macos")]
fn fake_bundle(
    parent: &std::path::Path,
    name: &str,
    version: &str,
    token: &str,
    marker: std::path::PathBuf,
) -> std::path::PathBuf {
    let app = parent.join(name);
    let macos = app.join("Contents").join("MacOS");
    std::fs::create_dir_all(&macos).unwrap();
    let program = format!(
        "#!/bin/sh\necho started > '{}'\n",
        marker.display().to_string().replace('\'', "'\\''")
    );
    let executable = macos.join("skillstar");
    std::fs::write(&executable, program).unwrap();
    // An app's executable is runnable; the release's is 755.
    std::fs::set_permissions(&executable, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .unwrap();
    std::fs::write(app.join("Contents").join("PkgInfo"), "APPL????").unwrap();
    std::fs::write(
        app.join("Contents").join("Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>skillstar</string>
    <key>CFBundleIdentifier</key>
    <string>dev.skillstar.update-test.{token}</string>
    <key>CFBundleName</key>
    <string>SkillStar</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
</dict>
</plist>
"#
        ),
    )
    .unwrap();
    let output = std::process::Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    app
}

/// A compressed read-only disk image holding what `folder` holds, the way
/// `scripts/release/macos-dmg.sh` makes one. The folder object keeps the
/// image alive: hold it for as long as the image is needed.
#[cfg(target_os = "macos")]
fn image_of(folder: &std::path::Path) -> (tempfile::TempDir, std::path::PathBuf) {
    let out = tempfile::TempDir::new().unwrap();
    let dmg = out.path().join("SkillStar.dmg");
    let output = std::process::Command::new("/usr/bin/hdiutil")
        .args(["create", "-quiet", "-volname", "SkillStar", "-srcfolder"])
        .arg(folder)
        .args(["-ov", "-format", "UDZO", "-fs", "HFS+"])
        .arg(&dmg)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    (out, dmg)
}

#[cfg(target_os = "macos")]
fn bundle_version(app: &std::path::Path) -> String {
    let output = std::process::Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
        .arg(app.join("Contents").join("Info.plist"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}
