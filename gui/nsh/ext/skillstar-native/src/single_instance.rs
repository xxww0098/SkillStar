//! 按数据目录限制桌面实例。文件句柄由进程持有（[`acquire`] 之后一直攥在静态里），
//! 进程退出时系统自动释放锁。
//!
//! 与 Kit 壳同一把锁、同一个唤醒标记（`runtime/locks/gui/`）：迁移期间两套界面
//! 不会同时起两个实例。
use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use nsh_core::prelude::{Spawned, blocking, spawn, timer};

/// 第一个实例攥着的锁句柄，进程活多久攥多久。
static GUARD: Mutex<Option<File>> = Mutex::new(None);

/// 唤醒标记轮询间隔（与 Kit 壳一致）。
const POLL: Duration = Duration::from_millis(400);

/// 抢实例锁。是第一个实例时返回唤醒标记的路径（之后交给 [`listen`]）并攥住锁；
/// 已有实例在跑时给它留一个唤醒标记，返回 `None`。
pub fn acquire() -> io::Result<Option<PathBuf>> {
    acquire_in(&ss_core::infra::paths::runtime_locks_dir().join("gui"))
}

fn acquire_in(dir: &Path) -> io::Result<Option<PathBuf>> {
    fs::create_dir_all(dir)?;
    let request = dir.join("reopen");
    let guard = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("instance.lock"))?;
    match guard.try_lock() {
        Ok(()) => {
            hold(guard);
            Ok(Some(request))
        }
        // Only a wake-up flag crosses processes. Repeated launches coalesce.
        Err(TryLockError::WouldBlock) => match File::create_new(&request) {
            Ok(file) => {
                // 标记文件只看存在与否；句柄立刻关掉，内容无关。
                drop(file);
                Ok(None)
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(err) => Err(err),
        },
        Err(TryLockError::Error(err)) => Err(err),
    }
}

fn hold(guard: File) {
    // 锁只会被抢到一次；`PoisonError` 里也拿得到互斥量，照样把句柄存进去。
    if let Ok(mut slot) = GUARD.lock() && slot.is_none() {
        *slot = Some(guard);
    }
}

/// 盯着唤醒标记：它被删掉就是另一个进程请我们亮出主窗，调一次 `on_wake`；
/// 删不掉又不是「本来就不在」就停下并记日志。
pub async fn watch(request: PathBuf, on_wake: impl Fn()) {
    loop {
        timer(POLL).await;
        let probe = blocking({
            let request = request.clone();
            move || fs::remove_file(&request)
        })
        .await;
        match probe {
            Ok(Ok(())) => on_wake(),
            Ok(Err(err)) if err.kind() == io::ErrorKind::NotFound => {}
            Ok(Err(err)) => {
                eprintln!("GUI reopen: {err}");
                break;
            }
            Err(err) => {
                eprintln!("GUI reopen: {err}");
                break;
            }
        }
    }
}

/// 在界面线程上盯唤醒标记（根组件里调），任务随根组件活着。
pub fn listen(request: PathBuf) -> Spawned<()> {
    spawn(watch(request, focus_main))
}

/// 把主窗带回屏上并激活（再次启动、Dock 点击共用的落点）。主窗还没建出来、
/// 或已经收掉时什么都不做。
pub fn focus_main() {
    crate::shell::show_main();
}

/// 单实例锁与桌面集成共用的应用标识。
pub const APP_ID: &str = "dev.skillstar.gui";
/// 只允许启动一个应用实例。
pub const SINGLE_INSTANCE: bool = true;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchAction {
    /// 第一个实例：创建主窗。
    CreateMainWindow,
    /// 第二个实例：交给已在运行的实例（`singleInstance`）。
    ForwardToExisting,
    /// Dock 点击 / 后来的单实例启动：聚焦已存在主窗（隐藏也带回）。
    FocusExisting,
}

/// `singleInstance` → 第二次启动交给已运行实例；`reopen` → 聚焦主窗。
pub fn launch_action(
    already_running: bool,
    is_reopen: bool,
    single_instance: bool,
) -> LaunchAction {
    if is_reopen {
        return LaunchAction::FocusExisting;
    }
    if already_running && single_instance {
        return LaunchAction::ForwardToExisting;
    }
    LaunchAction::CreateMainWindow
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SingleInstanceState {
    pub running: bool,
    pub focused: bool,
}

impl SingleInstanceState {
    /// 收到 reopen / 后续启动：已在运行则聚焦。返回是否处理了这次事件。
    pub fn reopen(&mut self) -> bool {
        if !self.running {
            return false;
        }
        self.focused = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_launch_actions_match_host_semantics() {
        assert_eq!(APP_ID, "dev.skillstar.gui");
        assert_eq!(
            launch_action(false, false, true),
            LaunchAction::CreateMainWindow
        );
        assert_eq!(
            launch_action(true, false, true),
            LaunchAction::ForwardToExisting
        );
        assert_eq!(
            launch_action(true, false, false),
            LaunchAction::CreateMainWindow
        );
        assert_eq!(launch_action(true, true, true), LaunchAction::FocusExisting);
        let mut state = SingleInstanceState::default();
        assert!(!state.reopen());
        state.running = true;
        assert!(state.reopen());
        assert!(state.focused);
    }

    /// 第一个实例拿到唤醒标记的路径；第二个实例只留标记、拿不到锁；标记还在时
    /// 再启动也只算一次唤醒。
    #[test]
    fn the_second_instance_leaves_one_wake_up_flag() {
        let dir = std::env::temp_dir().join(format!(
            "skillstar-nsh-instance-{}-{}",
            std::process::id(),
            line!()
        ));
        let _unused = fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("a scratch directory");

        let first = acquire_in(&dir).expect("the lock directory works");
        assert_eq!(first, Some(dir.join("reopen")));

        let second = acquire_in(&dir).expect("the lock directory works");
        assert_eq!(second, None);
        assert!(dir.join("reopen").is_file());
        let third = acquire_in(&dir).expect("the lock directory works");
        assert_eq!(third, None);
        assert!(dir.join("reopen").is_file());

        let _unused = fs::remove_dir_all(&dir).ok();
    }
}
