//! SkillUpdateIcon 的忙碌态三连点。
use nsh_core::prelude::*;


/// 三颗点的动画延迟（毫秒）。
pub const UPDATE_DOT_DELAYS: [u16; 3] = [0, 160, 320];
pub const UPDATE_DOT_SIZE: f32 = 3.0;
pub const UPDATE_DOT_RADIUS: f32 = 2.0;
pub const UPDATE_ANIMATION_MS: u32 = 960;
pub const UPDATE_ANIMATION_FRAME_RATE: u32 = 20;

/// `SkillUpdateIcon`：busy 时是 `skill-update-dots` 三点，否则 chevronsUp。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn update_icon_shows_dots(busy: bool) -> bool {
    busy
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn update_dot_delays() -> [u16; 3] {
    UPDATE_DOT_DELAYS
}

/// busy 态的三颗点：nsh 的原生 `Pulse` 关键帧（暗到半透明再回来），每颗按
/// Kit 的延迟错开；系统开了「减少动态效果」就静止（Kit 同款）。
pub(crate) fn face(id: &'static str, busy: bool, color: Hsla) -> AnyElement {
    if !busy {
        return crate::icons::icon("chevronsUp", 14., color);
    }
    let mut dots = view()
        .test_id(&format!("skill-update-dots-{id}"))
        .flex()
        .flex_shrink_0()
        .size(px(14.))
        .items_center()
        .justify_between();
    let animated = crate::motion::motion_enabled();
    for (index, delay) in UPDATE_DOT_DELAYS.into_iter().enumerate() {
        let dot = view()
            .test_id(&format!("skill-update-dot-{id}-{index}"))
            .size(px(UPDATE_DOT_SIZE))
            .rounded(px(UPDATE_DOT_RADIUS))
            .bg(color);
        dots = dots.child(if animated {
            dot.animation(
                KeyframeAnimation::new(Keyframes::Pulse)
                    .duration(UPDATE_ANIMATION_MS as f32)
                    .delay(delay as f32)
                    .frame_rate(UPDATE_ANIMATION_FRAME_RATE as f32),
            )
        } else {
            dot
        });
    }
    dots.into_element()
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
