//! 账号额度卡使用的品牌点阵背景。

use gpui_kit::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The brand images are always dark, even on the paper workspace.
pub(super) const CARD_MODE: crate::theme::ThemeMode = crate::theme::ThemeMode::Current;

/// 将受管 agent id / 历史别名归一化到品牌背景资源键。
pub fn brand_mark_key(agent_id: &str) -> &'static str {
    match agent_id.trim().to_lowercase().as_str() {
        "codex" | "chatgpt" => "codex",
        "claude-code" | "claude" | "claude-desktop" => "claude-code",
        "cursor" | "grok-build-desktop" => "cursor",
        "antigravity" | "agy" => "antigravity",
        "grok" | "grok-app" | "grok-build-tui" => "grok",
        "kiro" | "kiro-cli" => "kiro",
        "zcode" => "zcode",
        "devin-desktop" | "devin" | "windsurf" => "devin-desktop",
        "workbuddy" | "workbuddy-ai" => "workbuddy",
        "qoder-cn" | "qoder" => "qoder-cn",
        "opencode" => "opencode",
        "deepseek" | "deepseek-harness" | "dsh" => "deepseek",
        _ => "fallback",
    }
}

fn backdrop_bytes(key: &str) -> &'static [u8] {
    match key {
        "codex" => include_bytes!("../../../assets/usage_backdrops/codex.jpg"),
        "claude-code" => include_bytes!("../../../assets/usage_backdrops/claude-code.jpg"),
        "antigravity" => include_bytes!("../../../assets/usage_backdrops/antigravity.jpg"),
        "cursor" => include_bytes!("../../../assets/usage_backdrops/cursor.jpg"),
        "grok" => include_bytes!("../../../assets/usage_backdrops/grok.jpg"),
        "kiro" => include_bytes!("../../../assets/usage_backdrops/kiro.jpg"),
        "zcode" => include_bytes!("../../../assets/usage_backdrops/zcode.jpg"),
        "devin-desktop" => include_bytes!("../../../assets/usage_backdrops/devin-desktop.jpg"),
        "workbuddy" => include_bytes!("../../../assets/usage_backdrops/workbuddy.jpg"),
        "qoder-cn" => include_bytes!("../../../assets/usage_backdrops/qoder-cn.jpg"),
        "opencode" => include_bytes!("../../../assets/usage_backdrops/opencode.jpg"),
        "deepseek" => include_bytes!("../../../assets/usage_backdrops/deepseek.jpg"),
        _ => include_bytes!("../../../assets/usage_backdrops/fallback.jpg"),
    }
}

static BACKDROP_IMAGES: OnceLock<Mutex<HashMap<&'static str, Arc<gpui_kit::RenderImage>>>> =
    OnceLock::new();

/// 返回 agent 的品牌点阵背景（JPEG，720×360）—— 已做 GPUI RenderImage 的 R/B 通道交换。
pub fn usage_backdrop_image(agent_id: &str) -> Option<Arc<gpui_kit::RenderImage>> {
    let key = brand_mark_key(agent_id);
    let cache = BACKDROP_IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(key)
    {
        return Some(hit.clone());
    }
    let mut rgba = image::load_from_memory(backdrop_bytes(key))
        .ok()?
        .to_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let render = Arc::new(gpui_kit::RenderImage::new(vec![image::Frame::new(rgba)]));
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, render.clone());
    }
    Some(render)
}

// RGB card surface, followed by RGBA borders for idle, hover and serving.
fn palette(agent_id: &str) -> (u32, u32, u32, u32) {
    match brand_mark_key(agent_id) {
        "codex" => (0x15161d, 0xcbd5e129, 0xe2e8f04c, 0x94a3b870),
        "claude-code" => (0x2b1711, 0xf29d7c38, 0xf8b49861, 0xe8845e85),
        "antigravity" => (0x121a2e, 0x93c5fd33, 0xbfdbfe57, 0x60a5fa7a),
        "cursor" => (0x17191f, 0xe2e8f029, 0xf1f5f947, 0x94a3b870),
        "grok" => (0x181524, 0xc7d2fe2e, 0xe0e7ff52, 0xa5b4fc75),
        "kiro" => (0x201230, 0xd8b4fe38, 0xe9d5ff5c, 0xc084fc80),
        "zcode" => (0x0e2029, 0x67e8f933, 0xa5f3fc57, 0x22d3ee7a),
        "devin-desktop" => (0x0f212e, 0x7dd3fc33, 0xbae6fd57, 0x38bdf87a),
        "workbuddy" => (0x0e241d, 0x6ee7b733, 0xa7f3d057, 0x34d3997a),
        "qoder-cn" => (0x112518, 0x86efac33, 0xbbf7d057, 0x4ade807a),
        "opencode" => (0x141110, 0xecdcd029, 0xf5e8de47, 0xcf9c8075),
        "deepseek" => (0x0c1229, 0xa5b8ff2e, 0xcdd8ff52, 0x6384ff75),
        _ => (0x161621, 0xc7d2fe29, 0xe0e7ff47, 0x818cf870),
    }
}

pub fn brand_card_bg(agent_id: &str) -> u32 {
    palette(agent_id).0
}

pub(super) fn borders(agent_id: &str, selected: bool, serving: bool) -> (Hsla, Hsla) {
    let (_, idle, hover, current) = palette(agent_id);
    let accent = crate::theme::Token::Accent.color(CARD_MODE);
    if selected {
        (accent, accent)
    } else if serving {
        (rgba(current).into(), accent)
    } else {
        (rgba(idle).into(), rgba(hover).into())
    }
}

static FROSTED_IMAGES: OnceLock<Mutex<HashMap<&'static str, Arc<gpui_kit::RenderImage>>>> =
    OnceLock::new();

/// 额度卡毛玻璃背景使用的高斯模糊版本（blurRadius 15，对应 720×360 源图约 30px）。
fn frosted_image(agent_id: &str) -> Option<Arc<gpui_kit::RenderImage>> {
    let key = brand_mark_key(agent_id);
    let cache = FROSTED_IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(key)
    {
        return Some(hit.clone());
    }
    let rgba = image::load_from_memory(backdrop_bytes(key))
        .ok()?
        .to_rgba8();
    // The image is used only behind a 15 pt blur. Downsample before filtering.
    let reduced = image::imageops::resize(&rgba, 120, 60, image::imageops::FilterType::Nearest);
    let mut swapped = image::imageops::fast_blur(&reduced, 5.0);
    for pixel in swapped.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let render = Arc::new(gpui_kit::RenderImage::new(vec![image::Frame::new(swapped)]));
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, render.clone());
    }
    Some(render)
}

/// GPUI clips overflow to a rectangle. Draw the bitmap with the card's actual
/// corner radii and keep its 2:1 source anchored to the top right.
fn artwork(
    image: Arc<RenderImage>,
    base: Hsla,
    width: f32,
    offset_top: f32,
    inset_right: f32,
    frosted: bool,
) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>| {
        Bounds::new(
            point(
                bounds.right() + px(inset_right - width),
                bounds.top() - px(offset_top),
            ),
            size(px(width), px(width / 2.)),
        )
    };
    let radius = if frosted { px(9.) } else { px(11.) };
    // 位图可能在卡片底边上方几像素结束，渐变与位图必须在同一位置收圆。
    let bottom_radius = move |bounds: Bounds<Pixels>, area: Bounds<Pixels>| {
        (radius - (bounds.bottom() - area.bottom())).max(px(0.))
    };
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .inset_0()
                .opacity(if frosted { 0.92 } else { 0.68 })
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let image_bounds = paint(bounds);
                            let r = bottom_radius(bounds, bounds.intersect(&image_bounds));
                            let corners = Corners {
                                top_left: radius,
                                top_right: radius,
                                bottom_left: r,
                                bottom_right: r,
                            };
                            if let Err(error) = window.paint_image(
                                bounds,
                                image_bounds,
                                corners,
                                image.clone(),
                                0,
                                false,
                            ) {
                                eprintln!("Failed to draw quota artwork: {error}");
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                ),
        )
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let image_bounds = paint(bounds);
                    let area = bounds.intersect(&image_bounds);
                    if area.is_empty() {
                        return;
                    }
                    // Reproject the source edge fades onto the visible part of the bitmap.
                    let height = area.size.height;
                    let left = area.left() - image_bounds.left();
                    let bottom = image_bounds.bottom() - area.bottom();
                    let edge = |distance: Pixels, span: f32| {
                        (1. - f32::from(distance) / span).clamp(0., 1.)
                    };
                    if !frosted {
                        let mut band = area;
                        band.size.height = height.min(px(30.));
                        window.paint_quad(
                            fill(
                                band,
                                linear_gradient(
                                    180.,
                                    linear_color_stop(base.opacity(0.36), 0.),
                                    linear_color_stop(base.opacity(0.), 1.),
                                ),
                            )
                            .corner_radii(Corners {
                                top_left: radius,
                                top_right: radius,
                                ..Default::default()
                            }),
                        );
                    }
                    let side = if frosted { 36. } else { 34. };
                    let foot = if frosted { 44. } else { 42. };
                    if left < px(side) {
                        let mut band = area;
                        band.size.width = area.size.width.min(px(side) - left);
                        window.paint_quad(
                            fill(
                                band,
                                linear_gradient(
                                    90.,
                                    linear_color_stop(base.opacity(edge(left, side)), 0.),
                                    linear_color_stop(base.opacity(0.), 1.),
                                ),
                            )
                            .corner_radii(Corners {
                                top_left: radius,
                                bottom_left: bottom_radius(bounds, area),
                                ..Default::default()
                            }),
                        );
                    }
                    if bottom < px(foot) {
                        let mut band = area;
                        band.size.height = height.min(px(foot) - bottom);
                        band.origin.y = area.bottom() - band.size.height;
                        let r = bottom_radius(bounds, area);
                        window.paint_quad(
                            fill(
                                band,
                                linear_gradient(
                                    180.,
                                    linear_color_stop(base.opacity(0.), 0.),
                                    linear_color_stop(base.opacity(edge(bottom, foot)), 1.),
                                ),
                            )
                            .corner_radii(Corners {
                                bottom_left: r,
                                bottom_right: r,
                                ..Default::default()
                            }),
                        );
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

pub(super) fn brand_artwork(agent_id: &str, width: f32) -> Option<impl IntoElement + use<>> {
    let base = rgb(brand_card_bg(agent_id)).into();
    usage_backdrop_image(agent_id).map(|image| artwork(image, base, width, 0., 0., false))
}

pub fn quota_frosted_backdrop(
    agent_id: &str,
    offset_top: f32,
    inset_right: f32,
) -> impl IntoElement {
    frosted_layer(agent_id, offset_top, inset_right, 336.)
}

pub(super) fn frosted_layer(
    agent_id: &str,
    offset_top: f32,
    inset_right: f32,
    width: f32,
) -> impl IntoElement {
    let base: Hsla = rgb(brand_card_bg(agent_id)).into();
    let layer = || div().absolute().inset_0().rounded(px(9.));
    layer()
        .bg(base)
        .children(
            frosted_image(agent_id)
                .map(|image| artwork(image, base, width, offset_top, inset_right, true)),
        )
        .child(layer().bg(rgba(0x05070E6B)))
        .child(layer().bg(linear_gradient(
            135.,
            linear_color_stop(rgba(0xffffff0f), 0.),
            linear_color_stop(rgba(0xffffff03), 0.52),
        )))
        .child(layer().bg(linear_gradient(
            135.,
            linear_color_stop(rgba(0x00000000), 0.52),
            linear_color_stop(rgba(0x00000033), 1.),
        )))
}

#[cfg(test)]
mod tests {
    use super::{brand_mark_key, usage_backdrop_image};
    #[test]
    fn every_managed_account_has_a_branded_card() {
        for agent in ss_accounts::Agent::supported() {
            let id = agent.id();
            assert_ne!(brand_mark_key(id), "fallback", "missing backdrop for {id}");
            assert!(usage_backdrop_image(id).is_some(), "{id}");
        }
    }
}
