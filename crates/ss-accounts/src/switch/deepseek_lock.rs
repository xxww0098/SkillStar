//! 官方客户端写文件那一套约定的 Rust 版（`@deepseek-ai/dsh-atomic-write`，读自 0.2.2-rc.5）。
//!
//! DeepSeek Harness 的凭据文件由它和 SkillStar 两个程序写，所以两边走同一套约定，才不会
//! 一个的读-改-写把另一个刚写完的状态盖回去：
//!
//! - **写锁**是 `<文件>.lock`，独占创建，内容是持有者的 pid。拿不到就按 20 ms 起步、翻倍到
//!   200 ms 的节奏退避，等到头报错。锁里记的进程已经不在了就接管：先占一个按那份记录命名
//!   的「接管声明」，声明在手时再读一遍锁，记录没变、持有者还是不在了才删掉它。两个竞争者
//!   经由声明文件排成一队，谁也不会删掉对方刚拿到的锁；记录不完整、或持有者还在（哪怕换个
//!   用户、哪怕 pid 被别的进程复用）都只等不抢。
//! - **落盘**是同目录下一个独占创建的临时文件，改名顶上。临时文件一创建就是 0600，不存在
//!   「先写进去、再收权限」的那一拍：官方客户端在非 Windows 上拒绝读同组或其他用户可读的
//!   这份文件。
//!
//! 读的一方不拿锁（改名是原子的），所以这里只管写的人。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{AccountError, AccountResult};

/// 官方客户端等这把锁的上限（它的 `DOCUMENT_LOCK_WAIT_MS`，按一次平台请求要多久定的）。
pub(crate) const LOCK_WAIT: Duration = Duration::from_secs(30);
const RETRY_INITIAL: Duration = Duration::from_millis(20);
const RETRY_MAX: Duration = Duration::from_millis(200);
/// 建临时文件时名字撞上了，最多换这么几个名字。
const NAME_ATTEMPTS: usize = 3;
/// 官方客户端给它的目录与文件的权限位。
const PRIVATE_MODE: u32 = 0o600;
const PRIVATE_DIR_MODE: u32 = 0o700;

/// 持有期间别人写不了这份文件。离开作用域就放开。
#[derive(Debug)]
pub(crate) struct FileLock {
    path: PathBuf,
}

impl FileLock {
    /// 拿官方客户端写 `file` 时用的那把锁，最多等 `wait` 这么久。
    pub(crate) fn acquire(file: &Path, wait: Duration) -> AccountResult<Self> {
        let path = lock_path(file);
        let record = format!("{}\n", std::process::id());
        let deadline = Instant::now() + wait;
        let mut delay = RETRY_INITIAL;
        loop {
            match create_new(&path, record.as_bytes()) {
                Ok(()) => return Ok(Self { path }),
                // 锁在别人手里：往下看持有者还在不在。
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(AccountError::Io(error)),
            }
            if take_over_exited_lock(&path, record.as_bytes())? {
                continue;
            }
            if Instant::now() >= deadline {
                return Err(AccountError::Client(format!(
                    "{} 正被别的程序改着（{} 迟迟没放开），这一次没有动它，稍后再试",
                    file.display(),
                    path.display()
                )));
            }
            std::thread::sleep(delay);
            delay = (delay * 2).min(RETRY_MAX);
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != ErrorKind::NotFound
        {
            // 放不开只会在别的进程同时接管时发生；锁里记着本进程，下一个写的人等本进程
            // 退出就会接管它。
            tracing::debug!(
                target: "accounts",
                error = %error,
                "a DeepSeek Harness credential lock could not be released"
            );
        }
    }
}

fn lock_path(file: &Path) -> PathBuf {
    sibling(file, "lock")
}

fn claim_path(lock: &Path, record: &[u8]) -> PathBuf {
    use sha2::{Digest, Sha256};
    let tag: String = Sha256::digest(record)
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    lock.with_file_name(format!(
        "{}.takeover-{tag}",
        name_of(lock, "lock")
    ))
}

/// `<文件>.<后缀>`：和目标文件同目录，改名才落在同一个文件系统上。
fn sibling(file: &Path, suffix: &str) -> PathBuf {
    file.with_file_name(format!("{}.{suffix}", name_of(file, "file")))
}

fn name_of(path: &Path, fallback: &str) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// 锁里记的持有者进程已经不在了：按官方客户端的做法接管。
fn take_over_exited_lock(lock: &Path, record: &[u8]) -> AccountResult<bool> {
    let Some(holder) = read_record(lock) else {
        return Ok(false);
    };
    if !holder_exited(&holder) {
        return Ok(false);
    }
    let claim = claim_path(lock, &holder);
    match create_new(&claim, record) {
        Ok(()) => {}
        // 已经有人在接管同一把锁：让它先来。
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(AccountError::Io(error)),
    }
    let taken = match read_record(lock) {
        Some(again) if again == holder && holder_exited(&again) => release(lock),
        _ => false,
    };
    if let Err(error) = std::fs::remove_file(&claim) {
        tracing::debug!(
            target: "accounts",
            error = %error,
            "a lock takeover claim could not be removed"
        );
    }
    Ok(taken)
}

/// 删掉那把没人要的锁。已经被人拿走也算接上了手：下一轮独占创建就成。
fn release(lock: &Path) -> bool {
    match std::fs::remove_file(lock) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => true,
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "a lock left by an exited DeepSeek Harness could not be removed"
            );
            false
        }
    }
}

/// 锁文件里的那份记录。读不出来（包括权限不够）就是没有：读不出的锁只等不抢。
fn read_record(lock: &Path) -> Option<Vec<u8>> {
    match std::fs::read(lock) {
        Ok(record) => Some(record),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            tracing::debug!(
                target: "accounts",
                error = %error,
                "a DeepSeek Harness credential lock could not be read"
            );
            None
        }
    }
}

fn holder_exited(record: &[u8]) -> bool {
    holder_pid(record).is_some_and(|pid| !process_exists(pid))
}

/// 锁里记的持有者 pid：一份完整的 `<pid>\n` 记录，不是 0、不是 int 放不下的数、也不是
/// 自己（自己的锁要么还没放开，要么记录是别人伪造的）。别的形状一律不认。
fn holder_pid(record: &[u8]) -> Option<u32> {
    let digits = record.strip_suffix(b"\n")?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let pid = std::str::from_utf8(digits).ok()?.parse::<u32>().ok()?;
    (pid != 0 && pid <= i32::MAX as u32 && pid != std::process::id()).then_some(pid)
}

/// 这个 pid 上还有没有进程。证明不了「已经不在」的一律当作还在：锁只接管确定没人要的
/// 那一把。
fn process_exists(pid: u32) -> bool {
    listed_in_process_table(pid).unwrap_or(true)
}

/// macOS：系统自带的 `ps` 报得出任何用户的进程，退出码 0 就是有。
#[cfg(target_os = "macos")]
fn listed_in_process_table(pid: u32) -> Option<bool> {
    let status = std::process::Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .status()
        .ok()?;
    Some(status.success())
}

/// Linux：`/proc/<pid>` 在就是有。没挂 procfs 就不猜。
#[cfg(target_os = "linux")]
fn listed_in_process_table(pid: u32) -> Option<bool> {
    std::fs::metadata("/proc/self").ok()?;
    Some(std::fs::metadata(format!("/proc/{pid}")).is_ok())
}

/// 别的系统没有不经系统调用就查得出的办法：不接管残留的锁，等官方客户端自己来清。
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn listed_in_process_table(_pid: u32) -> Option<bool> {
    None
}

/// 建出 `file` 的目录。新建的目录是 0700（官方客户端的 `dirMode`），已有的不动。
pub(crate) fn ensure_private_dir(file: &Path) -> AccountResult<()> {
    let Some(parent) = file.parent().filter(|parent| !parent.as_os_str().is_empty()) else {
        return Ok(());
    };
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(PRIVATE_DIR_MODE);
    }
    builder.create(parent).map_err(AccountError::Io)
}

/// 照官方客户端的写法落盘：同目录下一个独占创建的临时文件（`<文件>.<12 位十六进制>.tmp`，
/// 一创建就是 0600），写完改名顶上。没改成就把临时文件带走，目标文件原样。
pub(crate) fn write_private(file: &Path, body: &[u8]) -> AccountResult<()> {
    for _ in 0..NAME_ATTEMPTS {
        let temp = sibling(file, &format!("{:012x}", rand::random::<u64>() & 0xffff_ffff_ffff));
        match create_new(&temp, body) {
            Ok(()) => {
                if let Err(error) = std::fs::rename(&temp, file) {
                    if let Err(cleanup) = std::fs::remove_file(&temp) {
                        tracing::debug!(
                            target: "accounts",
                            error = %cleanup,
                            "a failed write left its temp file behind"
                        );
                    }
                    return Err(AccountError::Io(error));
                }
                return Ok(());
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(AccountError::Io(error)),
        }
    }
    Err(AccountError::Client(format!(
        "{} 旁边的临时文件名都被占着，这一次没有写成",
        file.display()
    )))
}

/// 独占创建一个 0600 的文件并写满。路径上已经有东西——别人刚建的同名文件，或一个软链——
/// 就回 `AlreadyExists`，不会顺着写进去。
fn create_new(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(PRIVATE_MODE);
    }
    let mut file = options.open(path)?;
    if let Err(error) = file.write_all(body).and_then(|()| file.sync_all()) {
        drop(file);
        // 没写完的那半个文件不留：一把空锁会挡住下一个写的人。
        if let Err(cleanup) = std::fs::remove_file(path) {
            tracing::debug!(
                target: "accounts",
                error = %cleanup,
                "a half-written file could not be removed"
            );
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
#[path = "deepseek_lock_tests.rs"]
mod deepseek_lock_tests;
