//! Sliding-capsule segmented 的几何纯函数。

pub const GAP: f32 = 2.0;
pub const STRETCH: f32 = 0.12;
const TRACK_EXTRA: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderGeometry {
    pub slot_w: f32,
    pub slot_h: f32,
    pub pad: f32,
    pub icon_size: f32,
    pub slot_radius: Option<f32>,
    pub track_radius: Option<f32>,
}

/// settings 密度文字槽（segmented.rs TEXT_SLOT）。
pub const TEXT_SLOT: SliderGeometry = SliderGeometry {
    slot_w: 72.0,
    slot_h: 32.0,
    pad: 2.0,
    icon_size: 14.0,
    slot_radius: None,
    track_radius: None,
};

pub fn stride(geo: &SliderGeometry, vertical: bool) -> f32 {
    (if vertical { geo.slot_h } else { geo.slot_w }) + GAP
}

pub fn track_w(geo: &SliderGeometry, count: usize, vertical: bool) -> f32 {
    if vertical {
        geo.slot_w + geo.pad * 2.0 + TRACK_EXTRA
    } else {
        count as f32 * geo.slot_w + count.saturating_sub(1) as f32 * GAP + geo.pad * 2.0 + TRACK_EXTRA
    }
}

pub fn track_h(geo: &SliderGeometry, count: usize, vertical: bool) -> f32 {
    if vertical {
        count as f32 * geo.slot_h + count.saturating_sub(1) as f32 * GAP + geo.pad * 2.0 + TRACK_EXTRA
    } else {
        geo.slot_h + geo.pad * 2.0 + TRACK_EXTRA
    }
}

pub fn capsule_radius(geo: &SliderGeometry) -> f32 {
    geo.slot_radius.unwrap_or((geo.slot_h / 2.0).round())
}

pub fn track_radius(geo: &SliderGeometry, count: usize, vertical: bool) -> f32 {
    geo.track_radius.unwrap_or((track_h(geo, count, vertical) / 2.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_slot_track_and_stride_follow_segmented_geometry() {
        assert_eq!(stride(&TEXT_SLOT, false), 74.0);
        assert_eq!(track_w(&TEXT_SLOT, 4, false), 300.0);
        assert_eq!(track_h(&TEXT_SLOT, 4, false), 38.0);
        assert_eq!(track_w(&TEXT_SLOT, 4, true), 78.0);
        assert_eq!(track_h(&TEXT_SLOT, 4, true), 140.0);
        assert_eq!(capsule_radius(&TEXT_SLOT), 16.0);
        assert_eq!(track_radius(&TEXT_SLOT, 4, false), 19.0);
    }

    #[test]
    fn pinned_radii_override_the_half_round_default() {
        let geo = SliderGeometry { slot_radius: Some(7.0), track_radius: Some(10.0), ..TEXT_SLOT };
        assert_eq!(capsule_radius(&geo), 7.0);
        assert_eq!(track_radius(&geo, 2, false), 10.0);
        assert_eq!(STRETCH, 0.12);
    }
}
