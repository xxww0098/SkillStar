//! 滑动开关的几何与色调纯函数，和那块轨道的样子（[`track`]）。
//!
//! Kit 的 `track` 给回一个带 `id` 的 `Div`，调用方自己接 `on_click`；这里给回 nsh 的视图，
//! 调用方接 `on_press`。Thumb 的位置在构建时定：开关所在的页面整页重画，checked 变了
//! 轨道跟着重搭（页面模型，`page.rs`）。

use nsh_core::prelude::*;

use crate::theme::Token;

pub const TRACK_W: f32 = 38.0;
pub const TRACK_H: f32 = 22.0;
pub const THUMB: f32 = 16.0;
pub const INSET: f32 = 3.0;
pub const TRAVEL: f32 = TRACK_W - THUMB - INSET * 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideSwitchTone {
    Ok,
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideSwitchTrack {
    Warn,
    On(SlideSwitchTone),
    Off,
}

/// partial（mixed）停在中点；否则按 checked 取 0 / TRAVEL。
pub fn slide_travel(checked: bool, mixed: bool) -> f32 {
    if mixed {
        TRAVEL / 2.0
    } else if checked {
        TRAVEL
    } else {
        0.0
    }
}

pub fn slide_track(checked: bool, mixed: bool, tone: SlideSwitchTone) -> SlideSwitchTrack {
    if mixed {
        SlideSwitchTrack::Warn
    } else if checked {
        SlideSwitchTrack::On(tone)
    } else {
        SlideSwitchTrack::Off
    }
}

/// disabled 时整块 0.45 透明度，不可点。
pub fn slide_opacity(disabled: bool) -> f32 {
    if disabled { 0.45 } else { 1.0 }
}

/// 开关的轨道：调用方接 `on_press`。
pub(crate) fn track(id: &str, checked: bool, mixed: bool, mode: crate::theme::ThemeMode) -> View {
    let color = match slide_track(checked, mixed, SlideSwitchTone::Ok) {
        SlideSwitchTrack::Warn => Token::Warn,
        SlideSwitchTrack::On(_) => Token::Ok,
        SlideSwitchTrack::Off => Token::Edge,
    };
    view()
        .test_id(id)
        .w(px(TRACK_W))
        .h(px(TRACK_H))
        .flex_shrink_0()
        .cursor_pointer()
        .rounded_full()
        .bg(color.color(mode))
        .child(
            view()
                .absolute()
                .top(px(INSET))
                .left(px(INSET + slide_travel(checked, mixed)))
                .size(px(THUMB))
                .rounded_full()
                .bg(rgb(0xffffff)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_switch_geometry_travels_between_ends_and_midpoint() {
        assert_eq!(TRACK_W, 38.0);
        assert_eq!(TRAVEL, 16.0);
        assert_eq!(slide_travel(false, false), 0.0);
        assert_eq!(slide_travel(true, false), TRAVEL);
        assert_eq!(slide_travel(true, true), TRAVEL / 2.0);
        assert_eq!(slide_opacity(true), 0.45);
    }

    #[test]
    fn slide_switch_track_orders_warn_on_off() {
        assert_eq!(
            slide_track(false, true, SlideSwitchTone::Ok),
            SlideSwitchTrack::Warn
        );
        assert_eq!(
            slide_track(true, false, SlideSwitchTone::Accent),
            SlideSwitchTrack::On(SlideSwitchTone::Accent)
        );
        assert_eq!(
            slide_track(false, false, SlideSwitchTone::Ok),
            SlideSwitchTrack::Off
        );
    }
}
