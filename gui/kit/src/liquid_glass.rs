//! Liquid glass 的表面/悬停 token 映射。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassVariant {
    Workspace,
    Card,
    CardSelected,
    Elevated,
    Pill,
    Capsule,
    ActivePill,
    Well,
    Control,
    Primary,
    Toolbar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassHoverVariant {
    Card,
    CardSelected,
    Well,
    Ghost,
    Pill,
    Control,
    Primary,
}

pub const GLASS_PRESS_DEFAULT_SCALE: f32 = 1.03;

/// 表面背景的调色板 token；toolbar 是透明特例。
pub fn glass_surface_token(variant: GlassVariant) -> Option<&'static str> {
    Some(match variant {
        GlassVariant::Workspace => "panel",
        GlassVariant::Card => "card",
        GlassVariant::CardSelected => "card_active",
        GlassVariant::Elevated => "card",
        GlassVariant::Pill => "well",
        GlassVariant::Capsule => "segment_selected",
        GlassVariant::ActivePill => "panel_active",
        GlassVariant::Well => "well",
        GlassVariant::Control => "input",
        GlassVariant::Primary => "accent",
        GlassVariant::Toolbar => return None,
    })
}

pub fn glass_border_token(variant: GlassVariant) -> Option<&'static str> {
    Some(match variant {
        GlassVariant::Workspace => "border_soft",
        GlassVariant::ActivePill => "sidebar_border",
        GlassVariant::Primary => "accent",
        GlassVariant::Toolbar => return None,
        _ => "border",
    })
}

pub fn glass_hover_token(variant: GlassHoverVariant) -> &'static str {
    match variant {
        GlassHoverVariant::Card => "card_hover",
        GlassHoverVariant::CardSelected => "card_active_hover",
        GlassHoverVariant::Well => "panel_active",
        GlassHoverVariant::Ghost => "panel_hover",
        GlassHoverVariant::Pill => "panel_active",
        GlassHoverVariant::Control => "card_hover",
        GlassHoverVariant::Primary => "accent_hover",
    }
}

/// Reduce Motion 下不缩放（glassPressStyle 返回空）。
pub fn glass_press_scale(motion_enabled: bool, scale: f32) -> Option<f32> {
    motion_enabled.then_some(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_surface_and_border_tokens_match_liquid_glass() {
        assert_eq!(glass_surface_token(GlassVariant::Workspace), Some("panel"));
        assert_eq!(glass_surface_token(GlassVariant::ActivePill), Some("panel_active"));
        assert_eq!(glass_surface_token(GlassVariant::Toolbar), None);
        assert_eq!(glass_border_token(GlassVariant::Workspace), Some("border_soft"));
        assert_eq!(glass_border_token(GlassVariant::Card), Some("border"));
        assert_eq!(glass_border_token(GlassVariant::Toolbar), None);
    }

    #[test]
    fn glass_hover_and_press_scale() {
        assert_eq!(glass_hover_token(GlassHoverVariant::Card), "card_hover");
        assert_eq!(glass_hover_token(GlassHoverVariant::Ghost), "panel_hover");
        assert_eq!(glass_press_scale(true, GLASS_PRESS_DEFAULT_SCALE), Some(1.03));
        assert_eq!(glass_press_scale(false, 1.03), None);
    }
}
