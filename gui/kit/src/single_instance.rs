//! 按数据目录限制桌面实例。文件句柄由主事件循环持有，进程退出时系统自动释放锁。
use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
};

pub(crate) struct Instance {
    _guard: File,
    request: PathBuf,
}

impl gpui_kit::Global for Instance {}

impl Instance {
    pub(crate) fn acquire() -> io::Result<Option<Self>> {
        Self::acquire_in(&ss_core::infra::paths::runtime_locks_dir().join("gui"))
    }

    fn acquire_in(dir: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(dir)?;
        let request = dir.join("reopen");
        let guard = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("instance.lock"))?;
        match guard.try_lock() {
            Ok(()) => Ok(Some(Self {
                _guard: guard,
                request,
            })),
            Err(TryLockError::WouldBlock) => {
                // Only a wake-up flag crosses processes. Repeated launches coalesce.
                match File::create_new(request) {
                    Ok(_) => Ok(None),
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(None),
                    Err(err) => Err(err),
                }
            }
            Err(TryLockError::Error(err)) => Err(err),
        }
    }

    pub(crate) fn listen(&self, cx: &mut gpui_kit::App) {
        let request = self.request.clone();
        let (mut send, mut receive) = futures::channel::mpsc::channel(1);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                match fs::remove_file(&request) {
                    Ok(()) => {
                        if let Err(err) = send.try_send(())
                            && err.is_disconnected()
                        {
                            break;
                        }
                    }
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                    Err(err) => {
                        eprintln!("GUI reopen: {err}");
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |cx| {
            use futures::StreamExt;
            while receive.next().await.is_some() {
                cx.update(focus_main);
            }
        })
        .detach();
    }
}

pub(crate) struct MainWindow(pub(crate) gpui_kit::AnyWindowHandle);
impl gpui_kit::Global for MainWindow {}

pub(crate) fn focus_main(cx: &mut gpui_kit::App) {
    // 主窗若是收在后台，Dock 图标已摘掉：先放回去再激活，免得主窗在屏上却没有图标。
    #[cfg(target_os = "macos")]
    crate::background::reveal_stowed_main(cx);
    cx.activate(true);
    if let Some(handle) = cx.try_global::<MainWindow>().map(|main| main.0) {
        // A reopen may arrive while the main window is being released.
        handle
            .update(cx, |_, window, _| window.activate_window())
            .ok();
    }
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
}
