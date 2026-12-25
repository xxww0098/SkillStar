//! macOS 上的后台常驻：关主窗藏起应用，Dock 图标跟着主窗走（Kit `background.rs`）。
//!
//! 后台运行关主窗用的是应用级隐藏（`NSApp.hide`）：系统把焦点还给上一个应用，⌘Tab 不列。
//! 隐藏本身不动 Dock 图标（macOS 27 上连变暗都没有），所以藏起应用之后另切到 `Accessory`
//! （[`Dock::stow`]）；「Dock 图标」开关关着时从头就是 `Accessory`（[`crate::platform`] 按启动
//! 偏好定），没有图标可摘。把主窗带回屏上的动作都先放回图标（[`Dock::unstow`]）。
//! 用 ⌘H 手动隐藏不算收起：图标留着，用户点它就能取消隐藏。
//!
//! 状态是纯逻辑（[`Dock`]，无头测试钉得住）；动 AppKit 的只有 [`apply`]、[`hide_app`] 和
//! [`activate`]，都只能在主线程上跑，而 nsh 的监听器（关窗、设置里的开关）跑在引擎线程上——
//! 三个都经 [`on_main_thread`] 上主线程。别的系统没有 Dock：[`apply`] 什么都不做，关主窗
//! 只是最小化。

/// Dock 图标此刻的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Dock {
    /// 「Dock 图标」开关（`gui_prefs.json` 的 `dock_icon`）。
    enabled: bool,
    /// 主窗收在后台期间图标被摘掉了。
    stowed: bool,
}

/// 激活策略要不要动、动成哪种。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Policy {
    /// 该用的那种没变，不动。
    Keep,
    /// `Regular`：进 Dock 与 ⌘Tab。
    Regular,
    /// `Accessory`：不进 Dock 与 ⌘Tab，只留菜单栏图标。
    Accessory,
}

impl Dock {
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            stowed: false,
        }
    }

    /// 「Dock 图标」开关换了：开回来时主窗在屏上才真有图标（收起期间摘掉的等主窗回来）。
    pub(crate) fn set_enabled(&mut self, enabled: bool) -> Policy {
        let before = self.policy();
        self.enabled = enabled;
        after(before, self.policy())
    }

    /// 主窗收起之后：开关开着才摘图标（关着时本来就是 `Accessory`，放回时会放错）。
    pub(crate) fn stow(&mut self) -> Policy {
        let before = self.policy();
        self.stowed = self.enabled;
        after(before, self.policy())
    }

    /// 主窗要被带回屏上：收起期间摘掉的图标放回去。
    pub(crate) fn unstow(&mut self) -> Policy {
        let before = self.policy();
        self.stowed = false;
        after(before, self.policy())
    }

    /// 此刻 Dock 里有没有图标：开关开着，且主窗不是收在后台。
    pub(crate) fn shown(&self) -> bool {
        self.enabled && !self.stowed
    }

    fn policy(&self) -> Policy {
        if self.shown() {
            Policy::Regular
        } else {
            Policy::Accessory
        }
    }
}

fn after(before: Policy, now: Policy) -> Policy {
    if before == now {
        Policy::Keep
    } else {
        now
    }
}

/// 把激活策略切过去（只在 macOS 上有意义）；切回 `Regular` 时再设一次应用图标。
pub(crate) fn apply(policy: Policy) {
    #[cfg(target_os = "macos")]
    swap(policy);
    #[cfg(not(target_os = "macos"))]
    let (Policy::Keep | Policy::Regular | Policy::Accessory) = policy;
}

/// 藏起整个应用。后台运行下关主窗用这一下（焦点还给上一个应用）。
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "藏起应用是 macOS 上「后台运行」关主窗的做法；别的系统关窗就是关窗，不调它")
)]
pub(crate) fn hide_app() {
    #[cfg(target_os = "macos")]
    hide();
    #[cfg(not(target_os = "macos"))]
    {}
}

/// 把应用激活（「Dock 图标」开关开回来之后：菜单栏要等应用下次被激活才回来）。
pub(crate) fn activate() {
    #[cfg(target_os = "macos")]
    wake();
    #[cfg(not(target_os = "macos"))]
    {}
}

/// 把一段动 AppKit 的代码放到主线程上跑。AppKit 只认主线程，而 nsh 的监听器（关窗、设置里的
/// 开关）跑在引擎线程上，托盘菜单、Dock 点击这类平台回调才在主线程：已经在主线程的当场做；
/// 在引擎线程的交给平台的主线程，这一轮提交之后跑
/// （[`nsh_core::prelude::run_on_main_thread`]，结果不等）。
/// 两个都不在的（纯逻辑单测）没有 AppKit 可动，什么都不做。
///
/// 2026-12-22 真机上：直接在引擎线程上调，`NSApp.hide` 和切激活策略都被主线程检查挡掉
/// （日志 `Dock icon: the app can only hide on the main thread`），开了后台运行关窗没反应。
#[cfg(target_os = "macos")]
fn on_main_thread(f: impl FnOnce(objc2::MainThreadMarker) + Send + 'static) {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        f(mtm);
        return;
    }
    // 不在引擎里（纯逻辑单测）读不到全局信号；硬派给平台会撞上「没有执行器」。
    #[derive(Default)]
    struct Engine;
    if nsh_core::prelude::try_global::<Engine>().is_none() {
        return;
    }
    // 结果句柄丢掉也不耽误它跑。
    nsh_core::prelude::run_on_main_thread(move || {
        let Some(mtm) = objc2::MainThreadMarker::new() else {
            eprintln!("Dock icon: the platform did not run it on the main thread");
            return;
        };
        f(mtm);
    });
}

#[cfg(target_os = "macos")]
fn swap(policy: Policy) {
    if policy == Policy::Keep {
        return;
    }
    on_main_thread(move |mtm| set_policy(policy, mtm));
}

#[cfg(target_os = "macos")]
fn set_policy(policy: Policy, mtm: objc2::MainThreadMarker) {
    use objc2_app_kit::NSApplicationActivationPolicy as Kind;

    let regular = match policy {
        Policy::Keep => return,
        Policy::Regular => true,
        Policy::Accessory => false,
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let kind = if regular {
        Kind::Regular
    } else {
        Kind::Accessory
    };
    if !app.setActivationPolicy(kind) {
        eprintln!("Dock icon: the system did not accept the activation policy {kind:?}");
        return;
    }
    // Dock 到这时才新建图标格；裸可执行文件的图标格不认启动时设的应用图标，再设一次。
    if regular {
        crate::app_icon::install();
    }
}

#[cfg(target_os = "macos")]
fn hide() {
    on_main_thread(|mtm| objc2_app_kit::NSApplication::sharedApplication(mtm).hide(None));
}

#[cfg(target_os = "macos")]
fn wake() {
    on_main_thread(|mtm| objc2_app_kit::NSApplication::sharedApplication(mtm).activate());
}

#[cfg(test)]
mod tests {
    use super::{Dock, Policy};

    /// 开关开着：收起摘掉图标，带回主窗放回去；连着收两次只动一次策略。
    #[test]
    fn stowing_takes_the_icon_away_and_revealing_puts_it_back() {
        let mut dock = Dock::new(true);
        assert!(dock.shown());
        assert_eq!(dock.stow(), Policy::Accessory);
        assert!(!dock.shown());
        assert_eq!(dock.stow(), Policy::Keep);
        assert_eq!(dock.unstow(), Policy::Regular);
        assert_eq!(dock.unstow(), Policy::Keep);
        assert!(dock.shown());
    }

    /// 开关关着：从头就是 `Accessory`，收起、带回都不动策略（放回去会把图标放错）。
    #[test]
    fn a_disabled_dock_icon_never_comes_back_on_its_own() {
        let mut dock = Dock::new(false);
        assert!(!dock.shown());
        assert_eq!(dock.stow(), Policy::Keep);
        assert_eq!(dock.unstow(), Policy::Keep);
        assert!(!dock.shown());
    }

    /// 开关换了：开回来立刻有图标，关掉立刻摘掉；收起期间摘掉过的图标，怎么拨开关都等主窗回来。
    #[test]
    fn flipping_the_switch_follows_the_stowed_state() {
        let mut dock = Dock::new(false);
        assert_eq!(dock.set_enabled(true), Policy::Regular);
        assert_eq!(dock.set_enabled(true), Policy::Keep);
        assert_eq!(dock.set_enabled(false), Policy::Accessory);
        // 开关关着时收起主窗不摘图标（本来就没有）：之后开关说了算。
        assert_eq!(dock.stow(), Policy::Keep);
        assert_eq!(dock.set_enabled(true), Policy::Regular);
        assert_eq!(dock.unstow(), Policy::Keep);
        // 开关开着时收起主窗摘了图标：收起期间怎么拨开关都等主窗回来。
        assert_eq!(dock.stow(), Policy::Accessory);
        assert_eq!(dock.set_enabled(false), Policy::Keep);
        assert_eq!(dock.set_enabled(true), Policy::Keep);
        assert!(!dock.shown());
        assert_eq!(dock.unstow(), Policy::Regular);
    }
}
