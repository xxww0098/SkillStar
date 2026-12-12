//! 锁与落盘约定的测试。都在临时目录里；接管那一支要一个确实退出过的进程，只在 Unix 上跑
//! （别的系统不接管残留的锁）。

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;

const TOKEN_FILE: &str = ".dsh/.credentials.yaml";

fn sandbox() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().expect("temp dir");
    let file = temp.path().join(TOKEN_FILE);
    ensure_private_dir(&file).expect("the directory");
    (temp, file)
}

fn busy(error: AccountError) -> String {
    match error {
        AccountError::Client(message) if message.contains("正被别的程序改着") => message,
        other => panic!("not the busy error: {other:?}"),
    }
}

fn entries(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .expect("the directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect()
}

/// 一个确实退出过的进程的 pid。
#[cfg(unix)]
fn exited_pid() -> u32 {
    let mut child = std::process::Command::new("sleep")
        .arg("0")
        .spawn()
        .expect("spawn");
    let pid = child.id();
    child.wait().expect("the child exits");
    let deadline = Instant::now() + Duration::from_secs(10);
    while process_exists(pid) {
        assert!(Instant::now() < deadline, "pid {pid} is still listed");
        std::thread::sleep(Duration::from_millis(20));
    }
    pid
}

#[test]
fn only_a_complete_record_names_a_holder() {
    assert_eq!(holder_pid(b"123\n"), Some(123));
    assert_eq!(holder_pid(b"0123\n"), Some(123), "leading zeros are a number");
    assert_eq!(holder_pid(b"2147483647\n"), Some(i32::MAX as u32));
    // 0、int 放不下的数、自己、残缺的记录：都不认。
    for nobody in [
        &b"0\n"[..],
        b"2147483648\n",
        b"99999999999\n",
        b"",
        b"123",
        b"123\n\n",
        b"\n",
        b"1e3\n",
        b"-1\n",
        b"+1\n",
        b" 1\n",
        b"1 \n",
        b"abc\n",
        b"\xff\xfe\n",
    ] {
        assert_eq!(holder_pid(nobody), None, "{nobody:?}");
    }
    let mine = format!("{}\n", std::process::id());
    assert_eq!(holder_pid(mine.as_bytes()), None, "our own lock is never stale");
}

#[test]
fn a_lock_is_exclusive_and_released_when_dropped() {
    let (_temp, file) = sandbox();
    let lock = FileLock::acquire(&file, Duration::ZERO).expect("acquired");
    let mine = format!("{}\n", std::process::id());
    assert_eq!(
        fs::read_to_string(lock_path(&file)).expect("the lock record"),
        mine,
        "the lock names its holder the way the official client reads it"
    );

    busy(FileLock::acquire(&file, Duration::ZERO).expect_err("held"));
    assert_eq!(
        fs::read_to_string(lock_path(&file)).expect("the lock record"),
        mine,
        "a lock that is held is left alone"
    );

    drop(lock);
    assert!(
        !lock_path(&file).exists(),
        "dropping the lock releases it: {:?}",
        entries(file.parent().expect("dir"))
    );
    let again = FileLock::acquire(&file, Duration::ZERO).expect("free again");
    drop(again);
    assert!(entries(file.parent().expect("dir")).is_empty());
}

#[test]
fn a_record_that_names_no_holder_is_waited_for_not_taken_over() {
    let (_temp, file) = sandbox();
    for nobody in [
        "",
        "garbage",
        "12",
        "0\n",
        "99999999999\n",
        " 12\n",
        "12 \n",
        "-1\n",
        "1\n2\n",
        "\n",
    ] {
        fs::write(lock_path(&file), nobody).expect("an odd lock");
        busy(FileLock::acquire(&file, Duration::ZERO).expect_err("waited for"));
        assert_eq!(
            fs::read_to_string(lock_path(&file)).expect("the lock record"),
            nobody,
            "{nobody:?}: a lock that names no holder is left for its owner"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_lock_whose_holder_exited_is_taken_over() {
    let (_temp, file) = sandbox();
    let exited = exited_pid();
    fs::write(lock_path(&file), format!("{exited}\n")).expect("a stale lock");

    let lock = FileLock::acquire(&file, Duration::ZERO).expect("took the stale lock over");
    assert_eq!(
        fs::read_to_string(lock_path(&file)).expect("the lock record"),
        format!("{}\n", std::process::id()),
        "the lock now names us"
    );
    assert_eq!(
        entries(file.parent().expect("dir")),
        [".credentials.yaml.lock"],
        "the takeover claim went with the takeover"
    );
    drop(lock);
    assert!(entries(file.parent().expect("dir")).is_empty());
}

#[cfg(unix)]
#[test]
fn a_takeover_someone_else_already_claimed_waits_for_that_one() {
    let (_temp, file) = sandbox();
    let exited = exited_pid();
    let stale = format!("{exited}\n");
    fs::write(lock_path(&file), &stale).expect("a stale lock");
    let claim = claim_path(&lock_path(&file), stale.as_bytes());
    fs::write(&claim, format!("{}\n", std::process::id())).expect("someone else's claim");

    busy(FileLock::acquire(&file, Duration::ZERO).expect_err("waited for"));
    assert!(
        lock_path(&file).exists(),
        "the stale lock is not removed from under the other contender"
    );
    assert!(claim.exists(), "the other contender's claim is theirs");
}

#[cfg(unix)]
#[test]
fn a_held_lock_is_waited_for_and_taken_over_only_once_its_holder_exits() {
    let (_temp, file) = sandbox();
    let mut holder = std::process::Command::new("sleep")
        .arg("20")
        .spawn()
        .expect("spawn");
    let record = format!("{}\n", holder.id());
    fs::write(lock_path(&file), &record).expect("a held lock");

    // 持有者还活着：等满调用方给的时间就报「正被改着」，等多久是调用方说的。
    let started = Instant::now();
    let message =
        busy(FileLock::acquire(&file, Duration::from_millis(80)).expect_err("held"));
    assert!(message.contains(&file.display().to_string()), "{message}");
    assert!(
        started.elapsed() >= Duration::from_millis(80),
        "the wait is the caller's: {:?}",
        started.elapsed()
    );
    assert_eq!(
        fs::read_to_string(lock_path(&file)).expect("the lock record"),
        record,
        "a live holder's lock is never taken over"
    );

    // 持有者带着锁退出（没放开）：下一个写的人接管。
    holder.kill().expect("kill");
    holder.wait().expect("reaped");
    let lock = FileLock::acquire(&file, Duration::from_secs(10)).expect("took over in the end");
    assert_eq!(
        fs::read_to_string(lock_path(&file)).expect("the lock record"),
        format!("{}\n", std::process::id())
    );
    drop(lock);
    assert!(entries(file.parent().expect("dir")).is_empty());
}

#[cfg(unix)]
#[test]
fn a_process_that_exists_is_told_apart_from_one_that_exited() {
    assert!(process_exists(std::process::id()));
    assert!(!process_exists(exited_pid()));
}

#[test]
fn a_private_write_lands_atomically_at_0600_and_takes_its_temp_file_with_it() {
    let (temp, file) = sandbox();
    write_private(&file, b"first").expect("write");
    assert_eq!(fs::read(&file).expect("the file"), b"first");
    write_private(&file, b"second").expect("replace");
    assert_eq!(fs::read(&file).expect("the file"), b"second");
    let dir = file.parent().expect("dir");
    assert_eq!(entries(dir), [".credentials.yaml"], "no temp file stays behind");
    assert_eq!(entries(temp.path()), [".dsh"], "nothing lands next to the directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file).expect("the file").permissions().mode() & 0o777,
            0o600,
            "the official client refuses a file others can read"
        );
        assert_eq!(
            fs::metadata(dir).expect("the dir").permissions().mode() & 0o777,
            0o700
        );
    }
}

#[test]
fn an_existing_directory_keeps_its_permissions() {
    let temp = tempfile::tempdir().expect("temp dir");
    let file = temp.path().join(TOKEN_FILE);
    ensure_private_dir(&file).expect("the directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = file.parent().expect("dir").to_path_buf();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("widened");
        ensure_private_dir(&file).expect("the directory again");
        assert_eq!(
            fs::metadata(&dir).expect("the dir").permissions().mode() & 0o777,
            0o755,
            "a directory the user already had is not narrowed behind their back"
        );
    }
}

#[test]
fn an_exclusive_create_never_writes_into_something_that_is_already_there() {
    let temp = tempfile::tempdir().expect("temp dir");
    let target = temp.path().join("target");
    fs::write(&target, "keep me").expect("the file");
    let error = create_new(&target, b"new").expect_err("it exists");
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&target).expect("the file"), "keep me");

    #[cfg(unix)]
    {
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("a symlink");
        let error = create_new(&link, b"through").expect_err("a symlink is something");
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(
            fs::read_to_string(&target).expect("the file"),
            "keep me",
            "nothing is written through a planted symlink"
        );
    }
}

#[test]
fn a_lock_whose_directory_is_missing_is_an_error_not_a_lock_somewhere_else() {
    let temp = tempfile::tempdir().expect("temp dir");
    let file = temp.path().join("nowhere/.credentials.yaml");
    assert!(
        FileLock::acquire(&file, Duration::ZERO).is_err(),
        "the official client's lock needs its directory to exist first"
    );
    assert_eq!(entries(temp.path()), Vec::<String>::new());
}
