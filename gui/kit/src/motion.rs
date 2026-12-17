//! 侧栏与页面共用的动画曲线、时长和过渡参数。

use gpui_kit::{
    Animation, AnimationExt, AnyElement, Div, IntoElement, Stateful, TestSupportExt as _,
    ease_in_out,
};
use std::{cell::Cell, rc::Rc};
/// 快速连续切换时从屏幕上的位置继续，避免跳回前一个目的地。
#[derive(Default)]
pub(crate) struct Glide {
    current: Rc<Cell<Option<f32>>>,
    target: f32,
    start: f32,
}

impl Glide {
    pub(crate) fn position(
        &mut self,
        marker: Stateful<Div>,
        id: &'static str,
        slot: usize,
        reduce: bool,
        place: impl Fn(Stateful<Div>, f32) -> Stateful<Div> + 'static,
    ) -> AnyElement {
        let target = slot as f32;
        let current = self.current.get().unwrap_or(target);
        if reduce || current == target {
            self.current.set(Some(target));
            self.start = target;
            self.target = target;
            return place(marker, target).test_support().into_any_element();
        }
        if self.target != target {
            self.start = current;
            self.target = target;
        }
        let start = self.start;
        let position = self.current.clone();
        marker
            .with_animation(
                (id, slot),
                Animation::new(std::time::Duration::from_millis(
                    crate::motion::DURATION_SM.into(),
                ))
                .with_easing(ease_in_out),
                move |marker, fraction| {
                    let slot = start + (target - start) * fraction;
                    position.set(Some(slot));
                    place(marker, slot)
                },
            )
            .into_any_element()
    }
}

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

/// 静态样式的默认值，渲染选中框时按当前应用的 reduce_motion 决定是否播放。
pub fn motion_enabled() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionPhase {
    Enter,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionScale {
    Sm,
    Md,
    Lg,
}

/// transition 描述（对齐 ViewStyle 的 property/duration/timing 三字段）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionStyle {
    pub transition_property: &'static str,
    pub transition_duration: u32,
    pub transition_timing_function: &'static str,
}

fn duration_of(phase: MotionPhase, scale: MotionScale) -> u32 {
    match (phase, scale) {
        (MotionPhase::Exit, MotionScale::Sm) => DURATION_SM_OUT,
        (MotionPhase::Exit, MotionScale::Md) => DURATION_SM,
        (MotionPhase::Exit, MotionScale::Lg) => DURATION_MD,
        (MotionPhase::Enter, MotionScale::Sm) => DURATION_SM,
        (MotionPhase::Enter, MotionScale::Md) => DURATION_MD,
        (MotionPhase::Enter, MotionScale::Lg) => DURATION_LG,
    }
}

fn reduced_fade() -> TransitionStyle {
    TransitionStyle {
        transition_property: "opacity",
        transition_duration: DURATION_REDUCED,
        transition_timing_function: EASE_OUT,
    }
}

/// `phaseTransition(phase, scale, move)`。
pub fn phase_transition(phase: MotionPhase, scale: MotionScale, movement: bool) -> TransitionStyle {
    if !motion_enabled() {
        return reduced_fade();
    }
    TransitionStyle {
        transition_property: if movement {
            "opacity, transform"
        } else {
            "opacity"
        },
        transition_duration: duration_of(phase, scale),
        transition_timing_function: if phase == MotionPhase::Exit {
            EASE_IN
        } else {
            EASE_OUT
        },
    }
}

/// `fadeTransition(move)`。
pub fn fade_transition(movement: bool) -> TransitionStyle {
    phase_transition(MotionPhase::Enter, MotionScale::Md, movement)
}

/// `motionTransition()`：on-screen move。
pub fn motion_transition() -> TransitionStyle {
    TransitionStyle {
        transition_property: "transform",
        transition_duration: DURATION_SM,
        transition_timing_function: EASE_IN_OUT,
    }
}

/// `stretchTransition()`：segmented capsule stretch。
pub fn stretch_transition() -> TransitionStyle {
    TransitionStyle {
        transition_property: "transform",
        transition_duration: DURATION_STRETCH,
        transition_timing_function: EASE_IN_OUT,
    }
}

/// `crossfadeTransition()`：keep-alive layer crossfade（sidebar mode rails 等）。
pub fn crossfade_transition() -> TransitionStyle {
    TransitionStyle {
        transition_property: "opacity",
        transition_duration: if motion_enabled() {
            DURATION_SM_OUT
        } else {
            DURATION_REDUCED
        },
        transition_timing_function: EASE_OUT,
    }
}

/// `navBoxTransition()`：gliding navigation indicator。
pub fn nav_box_transition() -> TransitionStyle {
    if !motion_enabled() {
        return reduced_fade();
    }
    TransitionStyle {
        transition_property: "transform, opacity",
        transition_duration: DURATION_SM,
        transition_timing_function: EASE_IN_OUT,
    }
}

/// `progressBarTransition()`。
pub fn progress_bar_transition() -> TransitionStyle {
    TransitionStyle {
        transition_property: "transform",
        transition_duration: DURATION_SM,
        transition_timing_function: EASE_OUT,
    }
}

/// `pressTransition()`：hover/press 颜色过渡。
pub fn press_transition() -> TransitionStyle {
    TransitionStyle {
        transition_property: "background-color, border-color",
        transition_duration: DURATION_PRESS,
        transition_timing_function: EASE_OUT,
    }
}

/// Sidebar 的 skills / accounts 两层 rail。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarRailLayer {
    pub opacity: f32,
    pub pointer_events: bool,
    pub transition: TransitionStyle,
}

/// `railMode === ... ? 1 : 0` 的层状态 + `crossfadeTransition()`。
pub fn sidebar_rail_layer(active: bool) -> SidebarRailLayer {
    SidebarRailLayer {
        opacity: if active { 1.0 } else { 0.0 },
        pointer_events: active,
        transition: crossfade_transition(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_tokens_match_motion_ts() {
        assert_eq!(DURATION_SM, 200);
        assert_eq!(DURATION_MD, 300);
        assert_eq!(DURATION_LG, 400);
        assert_eq!(DURATION_SM_OUT, 160);
        assert_eq!(DURATION_SETTLE, 300);
        assert_eq!(DURATION_STRETCH, 250);
        assert_eq!(EASE_SPRING, "spring(1480, 46)");
        assert_eq!(BEZIER_IN_OUT, [0.42, 0.0, 0.58, 1.0]);
    }

    #[test]
    fn sidebar_crossfade_and_nav_box_match_motion_ts() {
        let cross = crossfade_transition();
        assert_eq!(cross.transition_property, "opacity");
        assert_eq!(cross.transition_duration, DURATION_SM_OUT);
        assert_eq!(cross.transition_timing_function, EASE_OUT);
        let nav = nav_box_transition();
        assert_eq!(nav.transition_property, "transform, opacity");
        assert_eq!(nav.transition_duration, DURATION_SM);
        assert_eq!(nav.transition_timing_function, EASE_IN_OUT);
        assert_eq!(
            phase_transition(MotionPhase::Exit, MotionScale::Sm, false).transition_duration,
            DURATION_SM_OUT
        );
    }
    #[test]
    fn sidebar_rail_layer_is_a_opacity_plus_crossfade() {
        let on = sidebar_rail_layer(true);
        assert_eq!(on.opacity, 1.0);
        assert!(on.pointer_events);
        assert_eq!(on.transition.transition_duration, DURATION_SM_OUT);
        let off = sidebar_rail_layer(false);
        assert_eq!(off.opacity, 0.0);
        assert!(!off.pointer_events);
    }
}
