//! 侧栏与页面共用的动画曲线与时长（与 Kit 壳同一组数值，见 docs/features/frontend），
//! 以及两样挂在页面状态上的动效句柄：入场的 [`Entrance`]（淡入 + 升起）。

use nsh_core::{
    animation::{Easing, Keyframe, KeyframeTiming},
    element::{AnimatedValue, animated_value},
};

/// `--ease-out`：entrances。
pub const EASE_OUT: &str = "cubic-bezier(0, 0, .58, 1)";
/// `--ease-out-strong`。
pub const EASE_OUT_STRONG: &str = "cubic-bezier(.22, 1, .36, 1)";
/// `--ease-in`：exits only。
pub const EASE_IN: &str = "cubic-bezier(.42, 0, 1, 1)";
/// `--ease-in-out`：on-screen moves。
pub const EASE_IN_OUT: &str = "cubic-bezier(.42, 0, .58, 1)";
/// `--ease-overshoot`。
pub const EASE_OVERSHOOT: &str = "cubic-bezier(.34, 1.56, .64, 1)";
/// 原生 UI 线程动画的 cubic-bezier 元组。
pub const BEZIER_OUT: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
pub const BEZIER_OUT_STRONG: [f32; 4] = [0.22, 1.0, 0.36, 1.0];
pub const BEZIER_IN: [f32; 4] = [0.42, 0.0, 1.0, 1.0];
pub const BEZIER_IN_OUT: [f32; 4] = [0.42, 0.0, 0.58, 1.0];
/// `--ease-spring`：native physical spring。
pub const EASE_SPRING: &str = "spring(1480, 46)";

pub const DURATION_SM: u32 = 200;
pub const DURATION_MD: u32 = 300;
pub const DURATION_LG: u32 = 400;
pub const DURATION_SM_OUT: u32 = 160;
pub const DURATION_PRESS: u32 = 120;
pub const DURATION_REDUCED: u32 = 150;
/// 1.5× `DURATION_SM`。
pub const DURATION_SETTLE: u32 = 300;
/// `DURATION_SM + 50`。
pub const DURATION_STRETCH: u32 = 250;
pub const MOTION_MS: u32 = DURATION_SM;

thread_local! {
    /// 系统要不要「减少动态效果」：每一轮同步开头由壳抄进来（[`refresh`]）。
    static REDUCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 把系统的「减少动态效果」（macOS 辅助功能里的那一个开关，nsh 的平台层读进环境）抄进
/// [`motion_enabled`] 读的那一位。壳每轮同步开头调一次（[`crate::shell::Shell::sync`]）：
/// 读环境的那一步要求正跑在引擎的组件里，别处调会 panic，所以不在 [`motion_enabled`] 里直接读。
/// 没经过壳的（纯逻辑单测、没挂壳的页面夹具）一直是默认的「不减少」。
pub(crate) fn refresh() {
    REDUCED.with(|reduced| reduced.set(nsh_core::element::reduce_motion()));
}

/// 动效开不开：系统没开「减少动态效果」才开。渲染、监听器和引擎线程上的任务里读。
pub fn motion_enabled() -> bool {
    !REDUCED.with(std::cell::Cell::get)
}

/// 入场的那一下（[`Entrance`]）：从下方 `drop` pt 升到位（`ms`，曲线 `ease`），同时线性淡入
/// （`fade_ms` 到全不透明）。
#[derive(Clone, Copy)]
pub(crate) struct Rise {
    pub drop: f32,
    pub ms: f32,
    pub fade_ms: f32,
    pub ease: Easing,
}

/// 「挂载那一次播」的入场动画（淡入 + 从下方升起）。Kit 把 `with_animation` 挂在元素上、挂载时播
/// 一次；nsh 的动效句柄归不了渲染那一轮，所以放进页面状态（页面在组件体里建，同
/// `scroll_top::BoardScroll`）。元素该不该在屏上，每一轮渲染都告诉它一次（[`Self::shown`]）：
/// 从「不在」到「在」的那一轮从头播，之后重画接着走、不重起。渲染时把两个值绑到元素上
/// （`.bind_opacity(&entrance.alpha).bind_translate_y(&entrance.drop)`）。
#[derive(Clone)]
pub(crate) struct Entrance {
    pub alpha: AnimatedValue,
    pub drop: AnimatedValue,
    was_shown: std::cell::Cell<bool>,
}

impl Default for Entrance {
    fn default() -> Self {
        Self {
            alpha: animated_value(1.0),
            drop: animated_value(0.0),
            was_shown: std::cell::Cell::new(false),
        }
    }
}

impl Entrance {
    /// 元素这一轮在不在屏上；挂上的那一轮按 `rise` 播。系统开了「减少动态效果」就直接到位。
    pub fn shown(&self, shown: bool, rise: Rise) {
        let was = self.was_shown.replace(shown);
        if !shown || was {
            return;
        }
        if !motion_enabled() {
            self.alpha.set(1.0);
            self.drop.set(0.0);
            return;
        }
        self.alpha.keyframes(
            [
                Keyframe::new(0.0),
                Keyframe::at(rise.fade_ms / rise.ms, 1.0),
                Keyframe::new(1.0),
            ],
            KeyframeTiming::new(rise.ms).easing(Easing::Linear),
        );
        self.drop.keyframes(
            [Keyframe::new(rise.drop), Keyframe::new(0.0)],
            KeyframeTiming::new(rise.ms).easing(rise.ease),
        );
    }
}

/// 骨架屏那种「明暗脉动」：不透明度 1 → 0.5 → 1，`ms` 一轮、每秒 20 帧，挂在元素上
/// （`.animation(..)`）。Kit 写的是 `0.75 + 0.25·cos`：引擎的 `Pulse` 预设是两段线性，配上
/// easeInOutSine 就和那条余弦逐点相同。系统开了「减少动态效果」时引擎自己不起它，调用处照
/// [`motion_enabled`] 分支只是为了少挂一个动画。
pub(crate) fn pulse(ms: f32) -> nsh_core::KeyframeAnimation {
    nsh_core::KeyframeAnimation::new(nsh_core::Keyframes::Pulse)
        .duration(ms)
        .easing([0.37, 0.0, 0.63, 1.0])
        .frame_rate(20.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Post, WINDOW};
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Environment, Root};

    static PLAIN_READING: Post<bool> = Post::new();
    static REDUCED_READING: Post<bool> = Post::new();
    static FIXTURE_READING: Post<bool> = Post::new();

    /// 夹具根：每次渲染先抄一次系统的开关（和壳的同步开头做的一样），再把读数送出去。
    macro_rules! probe {
        ($post:ident, $component:ident) => {
            #[component]
            fn $component() -> impl IntoElement {
                refresh();
                $post.send(motion_enabled());
                crate::test_support::window(|| {
                    nsh_core::element::view().child("probe").into_element()
                })
            }
        };
    }
    probe!(PLAIN_READING, PlainProbe);
    probe!(REDUCED_READING, ReducedProbe);
    probe!(FIXTURE_READING, FixtureProbe);

    static TASK_READING: Post<bool> = Post::new();

    /// 夹具根：开关抄过之后，在壳的任务里（星空走帧的那一种）再读一次。
    #[derive(Default)]
    struct Late;

    #[component]
    fn TaskProbe() -> impl IntoElement {
        refresh();
        let page = crate::page::Cx::live(Late);
        page.spawn_with(|_cx| async move {
            timer(std::time::Duration::from_millis(30)).await;
            TASK_READING.send(motion_enabled());
        });
        crate::test_support::window(|| {
            nsh_core::element::view().child("probe").into_element()
        })
    }

    fn reading(
        receiver: &std::sync::mpsc::Receiver<bool>,
        root: Root,
        reduce_motion: bool,
    ) -> Result<bool, String> {
        let mut app = nsh_testing::Headless::start(EngineConfig {
            viewport: WINDOW,
            environment: Environment {
                os: nsh_core::platform::Os::MacOs,
                idiom: nsh_core::platform::Idiom::Desktop,
                reduce_motion,
                ..Environment::default()
            },
            ..EngineConfig::new(root)
        })
        .map_err(|error| error.to_string())?;
        app.wait(std::time::Duration::from_millis(80))?;
        Ok(Post::next(receiver, "the probe's reading"))
    }

    #[test]
    fn durations_match_the_frontend_contract() {
        assert_eq!(MOTION_MS, 200);
        assert_eq!(DURATION_SETTLE, DURATION_SM * 3 / 2);
        assert_eq!(DURATION_STRETCH, DURATION_SM + 50);
    }

    /// 系统没开「减少动态效果」：动效照常。
    #[test]
    fn motion_is_enabled_unless_the_system_asks_to_reduce_it() -> Result<(), String> {
        let receiver = PLAIN_READING.open();
        let seen = reading(&receiver, Root::of::<PlainProbe>(), false)?;
        assert!(seen, "default: motion on");
        Ok(())
    }

    /// 系统开了「减少动态效果」（引擎环境里的那一位，macOS 的平台层从辅助功能读进来）：壳抄过
    /// 一次之后动效关上，壳的任务里（星空走帧的那一种）读到的也是关。每个用例各用自己的通道，
    /// 并行跑时不互相换发送端。
    #[test]
    fn the_system_setting_reaches_the_flag_once_the_shell_copies_it() -> Result<(), String> {
        let receiver = REDUCED_READING.open();
        let seen = reading(&receiver, Root::of::<ReducedProbe>(), true)?;
        assert!(!seen, "reduced: motion off");
        let receiver = TASK_READING.open();
        let seen = reading(&receiver, Root::of::<TaskProbe>(), true)?;
        assert!(!seen, "reduced, read inside a task: motion off");
        Ok(())
    }

    /// 夹具也把开关送到页面：`SS_NSH_TEST_REDUCE_MOTION` 开着时，经夹具根（`test_support::window`）
    /// 渲染出来的读数是「关」——带 reduced 分支的代码靠这个开关下的全量扫描才走得到。
    #[test]
    fn the_fixtures_carry_the_switch() -> Result<(), String> {
        let receiver = FIXTURE_READING.open();
        let mut app = crate::test_support::desktop(Root::of::<FixtureProbe>());
        app.wait(std::time::Duration::from_millis(80))?;
        let reading = Post::next(&receiver, "the probe's reading");
        assert_eq!(
            reading,
            !crate::test_support::reduce_motion(),
            "the fixture's flag follows SS_NSH_TEST_REDUCE_MOTION"
        );
        Ok(())
    }
}
