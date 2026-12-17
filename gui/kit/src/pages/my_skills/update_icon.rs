//! SkillUpdateIcon 的忙碌态三连点。

/// 三颗点的动画延迟（毫秒）。
pub const UPDATE_DOT_DELAYS: [u16; 3] = [0, 160, 320];
pub const UPDATE_DOT_SIZE: f32 = 3.0;
pub const UPDATE_DOT_RADIUS: f32 = 2.0;
pub const UPDATE_ANIMATION_MS: u32 = 960;
pub const UPDATE_ANIMATION_FRAME_RATE: u32 = 20;

/// `SkillUpdateIcon`：busy 时是 `skill-update-dots` 三点，否则 chevronsUp。
pub fn update_icon_shows_dots(busy: bool) -> bool {
    busy
}

pub fn update_dot_delays() -> [u16; 3] {
    UPDATE_DOT_DELAYS
}

use gpui_kit::{TestSupportExt as _, *};
use std::time::Duration;

pub(crate) use crate::icons::spin;

pub(crate) fn face(id: &'static str, busy: bool, color: Hsla, cx: &App) -> AnyElement {
    if !busy {
        return crate::icons::icon("chevronsUp", 14., color);
    }
    let mut dots = div()
        .id(format!("skill-update-dots-{id}"))
        .flex()
        .flex_shrink_0()
        .size(px(14.))
        .items_center()
        .justify_between();
    for (index, delay) in UPDATE_DOT_DELAYS.into_iter().enumerate() {
        let dot = div()
            .id(format!("skill-update-dot-{id}-{index}"))
            .size(px(UPDATE_DOT_SIZE))
            .rounded(px(UPDATE_DOT_RADIUS))
            .bg(color)
            .test_support();
        dots = if cx.reduce_motion() {
            dots.child(dot)
        } else {
            dots.child(
                dot.with_animation(
                    SharedString::from(format!("skill-pulse-{id}-{index}")),
                    Animation::new(Duration::from_millis(UPDATE_ANIMATION_MS.into()))
                        .repeat()
                        .with_max_fps(UPDATE_ANIMATION_FRAME_RATE as f32),
                    move |dot, phase| {
                        let wave = (phase - delay as f32 / UPDATE_ANIMATION_MS as f32)
                            * std::f32::consts::TAU;
                        dot.opacity(0.65 + 0.35 * wave.cos())
                    },
                ),
            )
        }
    }
    dots.test_support().into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{
        UPDATE_ANIMATION_FRAME_RATE, UPDATE_ANIMATION_MS, UPDATE_DOT_RADIUS, UPDATE_DOT_SIZE,
        update_dot_delays, update_icon_shows_dots,
    };

    #[test]
    fn dots_are_for_busy_only_with_three_staggered_delays() {
        assert!(update_icon_shows_dots(true));
        assert!(!update_icon_shows_dots(false));
        assert_eq!(update_dot_delays(), [0, 160, 320]);
        assert_eq!(UPDATE_ANIMATION_MS, 960);
        assert_eq!(UPDATE_ANIMATION_FRAME_RATE, 20);
        assert_eq!(UPDATE_DOT_SIZE * 3.0, 9.0);
        assert_eq!(UPDATE_DOT_RADIUS, 2.0);
    }
}
