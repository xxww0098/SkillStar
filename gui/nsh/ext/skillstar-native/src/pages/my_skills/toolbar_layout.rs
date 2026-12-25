//! 工具栏尺寸与范围筛选项的位置。

use crate::pages::my_skills::filters::{MySkillsScope, SortOption};
use crate::toolbar::{
    BAR_RADIUS, BAR_SLOT_GAP, BAR_SLOT_H, BAR_SLOT_PAD, BAR_SLOT_RADIUS, BAR_SLOT_W,
};

pub const AGENT_FILTER_SLOT_W: f32 = BAR_SLOT_W;
pub const AGENT_FILTER_GAP: f32 = BAR_SLOT_GAP;
pub const AGENT_FILTER_MAX_VISIBLE: usize = 6;
pub const AGENT_FILTER_LANE_W: f32 =
    AGENT_FILTER_MAX_VISIBLE as f32 * AGENT_FILTER_SLOT_W
        + (AGENT_FILTER_MAX_VISIBLE - 1) as f32 * AGENT_FILTER_GAP;

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct ScopeGeometry {
    pub slot_w: f32,
    pub slot_h: f32,
    pub pad: f32,
    pub icon_size: f32,
    pub slot_radius: f32,
    pub track_radius: f32,
}

/// `SCOPE_GEO`。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const SCOPE_GEO: ScopeGeometry = ScopeGeometry {
    slot_w: 74.0,
    slot_h: BAR_SLOT_H,
    pad: BAR_SLOT_PAD,
    icon_size: crate::toolbar::BAR_ICON,
    slot_radius: BAR_SLOT_RADIUS,
    track_radius: BAR_RADIUS,
};

/// `scopeIndex`：channels → 1，其余 → 0。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn scope_index(scope: MySkillsScope) -> usize {
    if scope == MySkillsScope::Channels { 1 } else { 0 }
}

/// `scopeFromIndex`：1 → channels，其余 → local。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn scope_from_index(ix: usize) -> MySkillsScope {
    if ix == 1 { MySkillsScope::Channels } else { MySkillsScope::Local }
}

/// `sortLabel` 的 i18n key。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn sort_label_key(option: SortOption) -> &'static str {
    match option {
        SortOption::Smart => "toolbar.sortSmart",
        SortOption::Updated => "toolbar.updated",
        SortOption::Name => "toolbar.sortName",
    }
}

/// `agent_filter_lane_w`：6 槽 + 5 gap（178）。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/toolbar_layout.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const AGENT_FILTER_LANE_W_ID: f32 = AGENT_FILTER_LANE_W;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_filter_lane_geometry_matches_the_ts_constants() {
        assert_eq!(AGENT_FILTER_SLOT_W, BAR_SLOT_W);
        assert_eq!(AGENT_FILTER_MAX_VISIBLE, 6);
        assert_eq!(AGENT_FILTER_LANE_W, 178.0);
    }

    #[test]
    fn scope_geometry_and_index_round_trip() {
        assert_eq!(SCOPE_GEO.slot_w, 74.0);
        assert_eq!(SCOPE_GEO.slot_h, BAR_SLOT_H);
        assert_eq!(SCOPE_GEO.pad, BAR_SLOT_PAD);
        assert_eq!(SCOPE_GEO.track_radius, BAR_RADIUS);
        assert_eq!(scope_index(MySkillsScope::Local), 0);
        assert_eq!(scope_index(MySkillsScope::Channels), 1);
        assert_eq!(scope_from_index(0), MySkillsScope::Local);
        assert_eq!(scope_from_index(1), MySkillsScope::Channels);
        assert_eq!(sort_label_key(SortOption::Smart), "toolbar.sortSmart");
    }
}
