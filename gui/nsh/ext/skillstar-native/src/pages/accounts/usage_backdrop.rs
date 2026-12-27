//! 账号额度卡使用的品牌点阵背景。
//!
//! 图交给引擎自己解码（[`crate::embedded_image`] 的教训：`asset!` 在产品里加载不了，
//! 编进二进制的走 `data:` URI）。和 Kit 的两处差别：
//!
//! - Kit 用 GPUI 的 `paint_image` 按卡片实际的圆角逐角画；nsh 把位图放进裁剪容器
//!   （`overflow_hidden` + 圆角）里，位图 2:1 的源锚在右上，底部圆角由裁剪容器收。
//! - 毛玻璃不再预模糊（Kit 用 `image` crate 缩小 + `fast_blur` 再编回 PNG）：
//!   nsh 的 [`image`] 元素自带 `blur_radius`，同一份 JPEG 直接交给引擎模糊，少一份
//!   解码缓存的内存，也不用为账号页加 `image` 依赖。

use std::collections::HashMap;

use nsh_core::prelude::*;

use crate::{
    embedded_image::raster_uri,
    theme::{ThemeMode, Token},
};

/// The brand images are always dark, even on the paper workspace.
pub(super) const CARD_MODE: ThemeMode = ThemeMode::Current;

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
        "codex" => include_bytes!("../../../../../assets/usage_backdrops/codex.jpg"),
        "claude-code" => include_bytes!("../../../../../assets/usage_backdrops/claude-code.jpg"),
        "antigravity" => include_bytes!("../../../../../assets/usage_backdrops/antigravity.jpg"),
        "cursor" => include_bytes!("../../../../../assets/usage_backdrops/cursor.jpg"),
        "grok" => include_bytes!("../../../../../assets/usage_backdrops/grok.jpg"),
        "kiro" => include_bytes!("../../../../../assets/usage_backdrops/kiro.jpg"),
        "zcode" => include_bytes!("../../../../../assets/usage_backdrops/zcode.jpg"),
        "devin-desktop" => include_bytes!("../../../../../assets/usage_backdrops/devin-desktop.jpg"),
        "workbuddy" => include_bytes!("../../../../../assets/usage_backdrops/workbuddy.jpg"),
        "qoder-cn" => include_bytes!("../../../../../assets/usage_backdrops/qoder-cn.jpg"),
        "opencode" => include_bytes!("../../../../../assets/usage_backdrops/opencode.jpg"),
        "deepseek" => include_bytes!("../../../../../assets/usage_backdrops/deepseek.jpg"),
        _ => include_bytes!("../../../../../assets/usage_backdrops/fallback.jpg"),
    }
}

thread_local! {
    /// 编好的 `data:` URI，按 agent 键缓存：别在每回重画时编一遍 base64。
    static URIS: std::cell::RefCell<HashMap<&'static str, SharedString>> =
        std::cell::RefCell::new(HashMap::new());
}

/// agent 的品牌点阵背景的 `data:` URI（JPEG 原样交给引擎；解码与缓存归引擎）。
/// 编不出来时按「没有这张图」处理。
pub(super) fn backdrop_uri(agent_id: &str) -> Option<SharedString> {
    let key = brand_mark_key(agent_id);
    URIS.with(|uris| {
        let mut uris = uris.borrow_mut();
        if let Some(hit) = uris.get(key) {
            return Some(hit.clone());
        }
        let uri = raster_uri(backdrop_bytes(key))?;
        uris.insert(key, uri.clone());
        Some(uri)
    })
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
    let accent = Token::Accent.color(CARD_MODE);
    if selected {
        (accent, accent)
    } else if serving {
        (rgba(current).to_hsla(), accent)
    } else {
        (rgba(idle).to_hsla(), rgba(hover).to_hsla())
    }
}

/// 位图一层：裁剪容器里的绝对定位 `image`，2:1 的源锚在右上、上探 `offset_top`、
/// 右伸 `inset_right`，伸出去的由裁剪容器收掉。两个偏移是毛玻璃层在卡里的缩进
/// （卡片内边距、卡头那一截）：图照这个量伸出容器，模糊的那份才和卡片背后的点阵对得上位
/// （Kit 的 `bounds.right() + (inset_right - width)`）。nsh 的 `right()` 是把右缘往左挪，
/// 写成 `.right(inset_right)` 图就缩进井里，井右侧空出的那一条只剩底色加压暗层，是一条黑边。
/// `blur` 是毛玻璃版本的模糊半径（`None` = 原图）；`id` 给这张图，无头用例量它盖没盖满。
fn artwork_layer(
    uri: SharedString,
    width: f32,
    offset_top: f32,
    inset_right: f32,
    blur: Option<f32>,
    opacity: f32,
    id: Option<&str>,
) -> AnyElement {
    let image = image(uri)
        .absolute()
        .top(px(-offset_top))
        .right(px(-inset_right))
        .w(px(width))
        .h(px(width / 2.0));
    let image = match id {
        Some(id) => image.test_id(id),
        None => image,
    };
    let image = match blur {
        Some(radius) => image.blur_radius(px(radius)),
        None => image,
    };
    view()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .rounded(px(9.0))
        .map(|el| if opacity < 1.0 { el.opacity(opacity) } else { el })
        .child(image)
        .into_element()
}

/// 额度卡右上的品牌点阵（不模糊、0.68 透明）：给卡片当背景。
pub(super) fn brand_artwork(agent_id: &str, width: f32) -> Option<AnyElement> {
    let uri = backdrop_uri(agent_id)?;
    Some(artwork_layer(uri, width, 0.0, 0.0, None, 0.68, None))
}

/// 账号卡额度区的毛玻璃层（blurRadius 15）。`id` 是账号 id：模糊图挂
/// `acct-usage-frost-{id}`，无头用例照它量这一层盖没盖满额度区。
pub fn quota_frosted_backdrop(
    agent_id: &str,
    id: &str,
    offset_top: f32,
    inset_right: f32,
) -> AnyElement {
    frosted_layer(
        agent_id,
        &format!("acct-usage-frost-{id}"),
        offset_top,
        inset_right,
        336.0,
    )
}

/// 额度井的毛玻璃层：底色 + 模糊位图 + 压暗 + 两层斜向光。`id` 是模糊图的 test id。
pub(super) fn frosted_layer(
    agent_id: &str,
    id: &str,
    offset_top: f32,
    inset_right: f32,
    width: f32,
) -> AnyElement {
    let base = rgb(brand_card_bg(agent_id));
    let uri = backdrop_uri(agent_id);
    let layer = || view().absolute().inset_0().rounded(px(9.0));
    let mut stack = layer().bg(base);
    if let Some(uri) = uri {
        stack = stack.child(artwork_layer(
            uri,
            width,
            offset_top,
            inset_right,
            Some(15.0),
            0.92,
            Some(id),
        ));
    }
    stack
        .child(layer().bg(rgba(0x05070E6B).to_hsla()))
        .child(
            layer()
                .bg_linear(deg(135.0))
                .gradient_from(rgba(0xffffff0f))
                .gradient_to(rgba(0xffffff03))
                .gradient_to_position(Percentage(0.52)),
        )
        .child(
            layer()
                .bg_linear(deg(135.0))
                .gradient_from(rgba(0x00000000))
                .gradient_from_position(Percentage(0.52))
                .gradient_to(rgba(0x00000033)),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::{backdrop_bytes, backdrop_uri, brand_card_bg, brand_mark_key};

    #[test]
    fn every_managed_account_has_a_branded_card() {
        for agent in ss_accounts::Agent::supported() {
            let id = agent.id();
            assert_ne!(brand_mark_key(id), "fallback", "missing backdrop for {id}");
            assert!(backdrop_uri(id).is_some(), "{id}");
            assert!(!backdrop_bytes(brand_mark_key(id)).is_empty(), "{id}");
            let _ = brand_card_bg(id);
        }
    }

    /// 别名归到同一个键，未知 id 退 fallback 且真有图。
    #[test]
    fn aliases_normalize_and_unknown_ids_fall_back() {
        assert_eq!(brand_mark_key("ChatGPT"), "codex");
        assert_eq!(brand_mark_key("claude"), "claude-code");
        assert_eq!(brand_mark_key("mystery-agent"), "fallback");
        assert!(backdrop_uri("mystery-agent").is_some());
    }
}
