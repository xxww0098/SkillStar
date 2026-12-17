//! SlideSwitch 的几何与色调纯函数。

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

pub(crate) fn track(
    id: gpui_kit::SharedString,
    checked: bool,
    mixed: bool,
    mode: crate::theme::ThemeMode,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use crate::theme::Token;
    use gpui_kit::*;
    let color = match slide_track(checked, mixed, SlideSwitchTone::Ok) {
        SlideSwitchTrack::Warn => Token::Warn,
        SlideSwitchTrack::On(_) => Token::Ok,
        SlideSwitchTrack::Off => Token::Edge,
    };
    div()
        .id(id)
        .w(px(TRACK_W))
        .h(px(TRACK_H))
        .flex_shrink_0()
        .cursor_pointer()
        .rounded_full()
        .bg(color.color(mode))
        .child(
            div()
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
