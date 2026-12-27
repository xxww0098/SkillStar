//! 各 agent 的品牌图标（`assets/agents/`，多色 SVG）。
//!
//! Kit 时代用 resvg 把 SVG 栅格化成 `RenderImage`；nsh 的 [`svg`] 直接吃 SVG 的
//! `data:` URI，引擎自己解析和缓存，这里只负责三件事：
//!
//! - [`normalize_agent_icon_id`]：别名和旧 id 归一到资产文件名；
//! - [`agent_icon_svg`] / [`agent_icon_svg_for`]：内嵌的字节，浅色主题把暗色墨水
//!   换成纸色墨水（[`DARK_MONO_INK`] / [`PAPER_MONO_INK`]）；
//! - [`agent_icon_image`]：编好的 URI 交给 [`svg`]，按（图标，浅色）缓存。
//!
//! 引擎的 SVG 渲染器不画滤镜和遮罩（真机日志 `svg: a filter is not drawn`、
//! `a mask is not drawn`）。带这两样的图标走栅格图（[`agent_icon_png`]）：Kit 本来就把
//! 每张图标用 resvg 栅格化后画，PNG 也用 resvg（版本钉在根 `Cargo.toml`）从同一份 SVG
//! 出——正方形、按长边缩放、直通 alpha，画出来和 Kit 一样。重出、或新增这样一张：
//! `cargo test -p ss-gui-nsh --lib bless_rasterized_agent_icons -- --ignored`；平时盯着
//! 「资产里用了滤镜 / 遮罩的 SVG 都有 PNG 这条路」的是
//! `svgs_with_filters_or_masks_are_served_as_rasterized_pngs`。

use std::{cell::RefCell, collections::HashMap};

use nsh_core::prelude::*;

use crate::embedded_image::{raster_uri, svg_uri};

/// 暗色主题里的单色墨水：浅色主题要换成 [`PAPER_MONO_INK`] 才看得见。
const DARK_MONO_INK: &[u8] = b"#e8eef8";
/// 浅色主题里的单色墨水。
const PAPER_MONO_INK: &[u8] = b"#18181b";

/// 别名和旧 id 归一到资产文件名。
pub fn normalize_agent_icon_id(agent_id: &str) -> &str {
    let trimmed = agent_id.trim();
    let compat = ss_skills::agents::compatible_profile_id(trimmed);
    match compat {
        "agy" | "antigravity" => "antigravity",
        "claude-desktop" => "claude",
        "commandcode" => "command-code",
        "copilot" => "github-copilot",
        "dsh" => "deepseek",
        "gemini" => "gemini-cli",
        // Grok Build 是原 Cursor 的桌面应用：和账号侧栏同一个图标。终端版是 Grok CLI。
        "grok-app" | "grok-build-tui" => "grok",
        "grok-build-desktop" => "cursor",
        "kimi" => "kimi-code-cli",
        "kiro-cli" => "kiro",
        "oh-my-pi" => "omp",
        "roo-code" => "roo",
        "workbuddy-ai" => "workbuddy",
        canonical => canonical,
    }
}

/// 规范（或别名）id 对应的内嵌 SVG 字节。不认识的 id 退到 `_fallback.svg`。
pub fn agent_icon_svg(agent_id: &str) -> &'static [u8] {
    match normalize_agent_icon_id(agent_id) {
        "adal" => include_bytes!("../../../assets/agents/adal.svg"),
        "aider-desk" => include_bytes!("../../../assets/agents/aider-desk.svg"),
        "alma" => include_bytes!("../../../assets/agents/alma.svg"),
        "amp" => include_bytes!("../../../assets/agents/amp.svg"),
        "antigravity" => include_bytes!("../../../assets/agents/antigravity.svg"),
        "astrbot" => include_bytes!("../../../assets/agents/astrbot.svg"),
        "atomcode" => include_bytes!("../../../assets/agents/atomcode.svg"),
        "augment" => include_bytes!("../../../assets/agents/augment.svg"),
        "autohand-code" => include_bytes!("../../../assets/agents/autohand-code.svg"),
        "bob" => include_bytes!("../../../assets/agents/bob.svg"),
        "chatgpt" => include_bytes!("../../../assets/agents/chatgpt.svg"),
        "claude" => include_bytes!("../../../assets/agents/claude.svg"),
        "cline" => include_bytes!("../../../assets/agents/cline.svg"),
        "codearts-agent" => include_bytes!("../../../assets/agents/codearts-agent.svg"),
        "codebuddy" => include_bytes!("../../../assets/agents/codebuddy.svg"),
        "codemaker" => include_bytes!("../../../assets/agents/codemaker.svg"),
        "codestudio" => include_bytes!("../../../assets/agents/codestudio.svg"),
        "codex" => include_bytes!("../../../assets/agents/codex.svg"),
        "command-code" => include_bytes!("../../../assets/agents/command-code.svg"),
        "continue" => include_bytes!("../../../assets/agents/continue.svg"),
        "cortex" => include_bytes!("../../../assets/agents/cortex.svg"),
        "crush" => include_bytes!("../../../assets/agents/crush.svg"),
        "cursor" => include_bytes!("../../../assets/agents/cursor.svg"),
        "deepagents" => include_bytes!("../../../assets/agents/deepagents.svg"),
        "deepseek" => include_bytes!("../../../assets/agents/deepseek.svg"),
        "deveco" => include_bytes!("../../../assets/agents/deveco.svg"),
        "devin" => include_bytes!("../../../assets/agents/devin.svg"),
        "devin-desktop" => include_bytes!("../../../assets/agents/devin-desktop.svg"),
        "dexto" => include_bytes!("../../../assets/agents/dexto.svg"),
        "droid" => include_bytes!("../../../assets/agents/droid.svg"),
        "eve" => include_bytes!("../../../assets/agents/eve.svg"),
        "firebender" => include_bytes!("../../../assets/agents/firebender.svg"),
        "forgecode" => include_bytes!("../../../assets/agents/forgecode.svg"),
        "fx" => include_bytes!("../../../assets/agents/fx.svg"),
        "gemini-cli" => include_bytes!("../../../assets/agents/gemini-cli.svg"),
        // Google Gemini icon: https://commons.wikimedia.org/wiki/File:Google_Gemini_icon_2025.svg
        "github-copilot" => include_bytes!("../../../assets/agents/github-copilot.svg"),
        "goose" => include_bytes!("../../../assets/agents/goose.svg"),
        "grok" => include_bytes!("../../../assets/agents/grok.svg"),
        "hermes" => include_bytes!("../../../assets/agents/hermes.svg"),
        "iflow-cli" => include_bytes!("../../../assets/agents/iflow-cli.svg"),
        "inference-sh" => include_bytes!("../../../assets/agents/inference-sh.svg"),
        "jazz" => include_bytes!("../../../assets/agents/jazz.svg"),
        "junie" => include_bytes!("../../../assets/agents/junie.svg"),
        "kilo" => include_bytes!("../../../assets/agents/kilo.svg"),
        "kimchi" => include_bytes!("../../../assets/agents/kimchi.svg"),
        "kimi-code-cli" => include_bytes!("../../../assets/agents/kimi-code-cli.svg"),
        "kiro" => include_bytes!("../../../assets/agents/kiro.svg"),
        "kode" => include_bytes!("../../../assets/agents/kode.svg"),
        "lingma" => include_bytes!("../../../assets/agents/lingma.svg"),
        "liveagent" => include_bytes!("../../../assets/agents/liveagent.svg"),
        "loaf" => include_bytes!("../../../assets/agents/loaf.svg"),
        "mcpjam" => include_bytes!("../../../assets/agents/mcpjam.svg"),
        "mimocode" => include_bytes!("../../../assets/agents/mimocode.svg"),
        "minimax-code" => include_bytes!("../../../assets/agents/minimax-code.svg"),
        "mistral-vibe" => include_bytes!("../../../assets/agents/mistral-vibe.svg"),
        "moxby" => include_bytes!("../../../assets/agents/moxby.svg"),
        "mu" => include_bytes!("../../../assets/agents/mu.svg"),
        "mux" => include_bytes!("../../../assets/agents/mux.svg"),
        "neovate" => include_bytes!("../../../assets/agents/neovate.svg"),
        "omo" => include_bytes!("../../../assets/agents/omo.svg"),
        "muse-code" => include_bytes!("../../../assets/agents/muse-code.svg"),
        "omp" => include_bytes!("../../../assets/agents/omp.svg"),
        "ona" => include_bytes!("../../../assets/agents/ona.svg"),
        "openclaw" => include_bytes!("../../../assets/agents/openclaw.svg"),
        "opencode" => include_bytes!("../../../assets/agents/opencode.svg"),
        "openhands" => include_bytes!("../../../assets/agents/openhands.svg"),
        "pi" => include_bytes!("../../../assets/agents/pi.svg"),
        "pochi" => include_bytes!("../../../assets/agents/pochi.svg"),
        "posit-assistant" => include_bytes!("../../../assets/agents/posit-assistant.svg"),
        "promptscript" => include_bytes!("../../../assets/agents/promptscript.svg"),
        "qoder" => include_bytes!("../../../assets/agents/qoder.svg"),
        "qoder-cn" => include_bytes!("../../../assets/agents/qoder-cn.svg"),
        "qwen-code" => include_bytes!("../../../assets/agents/qwen-code.svg"),
        "reasonix" => include_bytes!("../../../assets/agents/reasonix.svg"),
        "replit" => include_bytes!("../../../assets/agents/replit.svg"),
        "roo" => include_bytes!("../../../assets/agents/roo.svg"),
        "rovodev" => include_bytes!("../../../assets/agents/rovodev.svg"),
        "sarvam-code" => include_bytes!("../../../assets/agents/sarvam-code.svg"),
        "tabnine-cli" => include_bytes!("../../../assets/agents/tabnine-cli.svg"),
        "terramind" => include_bytes!("../../../assets/agents/terramind.svg"),
        "tinycloud" => include_bytes!("../../../assets/agents/tinycloud.svg"),
        "trae" => include_bytes!("../../../assets/agents/trae.svg"),
        "trae-cn" => include_bytes!("../../../assets/agents/trae-cn.svg"),
        "universal" => include_bytes!("../../../assets/agents/universal.svg"),
        "warp" => include_bytes!("../../../assets/agents/warp.svg"),
        "workbuddy" => include_bytes!("../../../assets/agents/workbuddy.svg"),
        "zcode" => include_bytes!("../../../assets/agents/zcode.svg"),
        "zed" => include_bytes!("../../../assets/agents/zed.svg"),
        "zencoder" => include_bytes!("../../../assets/agents/zencoder.svg"),
        "zenflow" => include_bytes!("../../../assets/agents/zenflow.svg"),
        _ => include_bytes!("../../../assets/agents/_fallback.svg"),
    }
}

/// 把 [`DARK_MONO_INK`] 逐处换成 [`PAPER_MONO_INK`]（字节等长，原地覆盖）。
fn recolor_paper_ink(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut i = 0;
    while i + DARK_MONO_INK.len() <= out.len() {
        if &out[i..i + DARK_MONO_INK.len()] == DARK_MONO_INK {
            out[i..i + PAPER_MONO_INK.len()].copy_from_slice(PAPER_MONO_INK);
            i += DARK_MONO_INK.len();
        } else {
            i += 1;
        }
    }
    out
}

/// 当前主题亮度下的 SVG 字节。
pub fn agent_icon_svg_for(agent_id: &str, light: bool) -> Vec<u8> {
    let raw = agent_icon_svg(agent_id);
    if light && raw.windows(DARK_MONO_INK.len()).any(|w| w == DARK_MONO_INK) {
        recolor_paper_ink(raw)
    } else {
        raw.to_vec()
    }
}

/// 引擎的 SVG 渲染器不画滤镜和遮罩，带这两样的图标交一张栅格化的 PNG
/// （`assets/agents/<图标>.png`，从同一份 SVG 用 resvg 出、128 px 见方——图标最大画到
/// 24 pt 左右，够用到 3 倍屏；重出的办法见模块说明）。其余图标回 `None`：它们没有
/// 这两样，引擎自己画矢量。
pub fn agent_icon_png(agent_id: &str) -> Option<&'static [u8]> {
    match normalize_agent_icon_id(agent_id) {
        "antigravity" => Some(include_bytes!("../../../assets/agents/antigravity.png")),
        _ => None,
    }
}

/// 编好的图标源：矢量的 `data:` URI（交给 [`svg`]）或栅格图的（交给 [`image`]）。
#[derive(Clone)]
enum Painted {
    Svg(SharedString),
    Raster(SharedString),
}

thread_local! {
    /// 编好的图标源。键是（图标的规范名，浅色）。
    static ENCODED: RefCell<HashMap<(String, bool), Painted>> = RefCell::new(HashMap::new());
}

/// 图标按主题亮度编好的 `data:` URI 字符串（复用缓存，供 `BrandAssets` 调用）。
pub(crate) fn painted_uri(agent_id: &str, light: bool) -> SharedString {
    match painted(agent_id, light) {
        Painted::Svg(uri) | Painted::Raster(uri) => uri,
    }
}

/// 图标按主题亮度编好的源（缓存的）。先查缓存：命中就免掉一遍换墨扫描。
fn painted(agent_id: &str, light: bool) -> Painted {
    let key = (normalize_agent_icon_id(agent_id).to_owned(), light);
    ENCODED.with(|cache| {
        if let Some(hit) = cache.borrow().get(&key) {
            return hit.clone();
        }
        let source = match agent_icon_png(agent_id) {
            // 编进来的 PNG 认不出类型，只会在资产被换坏时发生；用例钉着它是方方正正的 PNG。
            Some(png) => Painted::Raster(raster_uri(png).unwrap_or_default()),
            None => {
                let bytes = agent_icon_svg_for(agent_id, light);
                Painted::Svg(svg_uri(&bytes))
            }
        };
        cache
            .borrow_mut()
            .entry(key)
            .or_insert(source)
            .clone()
    })
}

/// 元素级的帮助函数：给定逻辑尺寸的品牌图标。`grayscale` 把未接线的图标压灰。
pub fn agent_icon_image(agent_id: &str, light: bool, logical_size: f32, grayscale: bool) -> AnyElement {
    agent_icon_with_opacity(agent_id, light, logical_size, grayscale, 1.0)
}

/// 将弱化透明度放在图标本身，避免为整个按钮合成离屏图层。
pub(crate) fn agent_icon_with_opacity(
    agent_id: &str,
    light: bool,
    logical_size: f32,
    grayscale: bool,
    opacity: f32,
) -> AnyElement {
    match painted(agent_id, light) {
        Painted::Svg(uri) => sized(svg(uri).opacity(opacity), logical_size, grayscale),
        Painted::Raster(uri) => sized(image(uri).opacity(opacity), logical_size, grayscale),
    }
}

/// 排好尺寸的图标：不跟着兄弟收缩，`grayscale` 时整张压灰。
fn sized<S: Styled + IntoElement>(icon: S, logical_size: f32, grayscale: bool) -> AnyElement {
    let mut icon = icon
        .size(px(logical_size))
        .flex_shrink_0();
    if grayscale {
        icon = icon.grayscale(1.0);
    }
    icon.into_element()
}

/// 画廊演示件：一排常用 agent 的图标（一个压灰的、一个别名的、一个走栅格图的、一个
/// 不认识的 id 落到 fallback），无状态，调用方直接 `.child(agent_icons::gallery_demo(mode))`。
pub(crate) fn gallery_demo(mode: crate::theme::ThemeMode) -> AnyElement {
    let ids = ["claude", "codex", "gemini-cli", "grok", "copilot", "antigravity", "not-an-agent"];
    let light = mode.is_light();
    view()
        .test_id("gallery-agent-icons")
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .children(ids.into_iter().enumerate().map(|(at, id)| {
            agent_icon_image(id, light, 24.0, at % 3 == 1)
        }))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, desktop};

    /// 一份 SVG 画不画得出墨（栅格化一遍，看有没有不透明的像素）。
    fn inked(bytes: &[u8]) -> bool {
        let tree = resvg::usvg::Tree::from_data(bytes, &Default::default())
            .expect("the SVG parses");
        let mut image = resvg::tiny_skia::Pixmap::new(48, 48).expect("a 48×48 pixmap");
        let side = tree.size().width().max(tree.size().height()).max(1.0);
        let scale = 48.0 / side;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut image.as_mut());
        image.pixels().iter().any(|p| p.alpha() > 0)
    }

    /// 资产目录里的每一份 SVG 两种主题都画得出来；带暗墨的浅色版换了墨水，
    /// 其余的原样。
    #[test]
    fn every_agent_svg_draws_in_both_themes() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/agents");
        for file in std::fs::read_dir(folder).expect("agent assets") {
            let path = file.expect("asset").path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let id = path.file_stem().expect("agent id").to_string_lossy().to_string();
            let dark = agent_icon_svg_for(&id, false);
            let light = agent_icon_svg_for(&id, true);
            assert!(inked(&dark), "{id}");
            let has_dark_ink = dark.windows(DARK_MONO_INK.len()).any(|w| w == DARK_MONO_INK);
            if has_dark_ink {
                assert_ne!(dark, light, "{id}");
            } else {
                assert_eq!(dark, light, "{id}");
            }
        }
    }

    /// 别名归一：旧 id 和别名都落到同一名下。
    #[test]
    fn aliases_normalize_to_asset_names() {
        assert_eq!(normalize_agent_icon_id(" copilot "), "github-copilot");
        assert_eq!(normalize_agent_icon_id("agy"), "antigravity");
        assert_eq!(normalize_agent_icon_id("grok-build-desktop"), "cursor");
        assert_eq!(normalize_agent_icon_id("claude"), "claude");
    }

    /// 账号支持的各家和 MCP 内置目标都有专属图标，不落到 fallback。
    #[test]
    fn account_and_mcp_targets_have_dedicated_icons() {
        let fallback = agent_icon_svg("_fallback");
        let check = |id: &str| assert!(agent_icon_svg(id) != fallback, "missing icon for {id}");
        for agent in ss_accounts::Agent::supported() {
            check(agent.id());
        }
        let roots = ss_mcp_hub::McpPathRoots::from_sandbox(
            std::env::temp_dir().join("skillstar-nsh-icon-test"),
        );
        for target in ss_mcp_hub::builtin_targets(&roots) {
            check(&target.id);
        }
    }

    /// 编好的 URI 是 `data:` 源；同一图标同一主题只编一次，带暗墨的图标在浅色
    /// 主题下重新编码。
    #[test]
    fn painting_encodes_the_svg_as_a_data_uri() {
        let dark = painted("cursor", false).uri();
        let dark_again = painted("cursor", false).uri();
        assert_eq!(dark, dark_again);
        assert!(dark.starts_with("data:image/svg+xml,"));
        let light = painted("cursor", true).uri();
        assert_ne!(dark, light, "the light variant re-encodes the recolored ink");
    }

    /// 栅格图的边长（像素）。图标最大画到 24 pt 左右（侧栏折叠时 18 pt，2 倍屏 36 px），
    /// 128 px 够用到 3 倍屏。
    const RASTER_SIDE: u32 = 128;

    /// 编好的 `data:` URI。
    impl Painted {
        fn uri(&self) -> SharedString {
            match self {
                Self::Svg(uri) | Self::Raster(uri) => uri.clone(),
            }
        }
    }

    /// 一份 SVG 是不是用了引擎不画的东西（滤镜、遮罩）。按开标签的字节找，不解析。
    fn needs_raster(svg: &[u8]) -> bool {
        [&b"<fe"[..], &b"<mask"[..]]
            .iter()
            .any(|tag| svg.windows(tag.len()).any(|window| window == *tag))
    }

    /// PNG 的 IHDR 里长宽各四个字节（大端），排在签名和块头之后。认不出给 `None`。
    fn png_size(png: &[u8]) -> Option<(u32, u32)> {
        if !matches!(png, [0x89, b'P', b'N', b'G', ..]) {
            return None;
        }
        let bytes = png.get(16..24)?;
        let side = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        Some((side(0), side(4)))
    }

    /// 资产里凡是用了滤镜或遮罩的 SVG（引擎的 SVG 渲染器不画这两样）都有一张栅格化的
    /// PNG 顶着，是 [`RASTER_SIDE`] 见方的 PNG，别名走同一条路；没用这两样的不白带一张。
    #[test]
    fn svgs_with_filters_or_masks_are_served_as_rasterized_pngs() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/agents");
        let mut rasterized = 0;
        for file in std::fs::read_dir(&folder).expect("agent assets") {
            let path = file.expect("asset").path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let id = path.file_stem().expect("agent id").to_string_lossy();
            let png = agent_icon_png(&id);
            if !needs_raster(agent_icon_svg(&id)) {
                assert!(png.is_none(), "{id} draws as an SVG; drop its PNG");
                continue;
            }
            rasterized += 1;
            let png = png.unwrap_or_else(|| panic!("{id} uses filters or masks; bless its PNG"));
            let size = png_size(png).unwrap_or_else(|| panic!("{id}: not a readable PNG"));
            assert_eq!(size, (RASTER_SIDE, RASTER_SIDE), "{id}");
            for light in [false, true] {
                let source = painted(&id, light).uri();
                assert!(source.starts_with("data:image/png;base64,"), "{id}: {source}");
            }
        }
        assert!(rasterized > 0, "no agent SVG needs a raster; the PNG routes are stale");
        for alias in ["agy", "antigravity"] {
            assert!(agent_icon_png(alias).is_some(), "{alias}");
        }
        assert!(agent_icon_png("claude").is_none());
        assert_eq!(png_size(b"not a png"), None);
    }

    /// 照 Kit 的办法栅格化：正方形、按长边缩放。pixmap 里是预乘的像素，
    /// `encode_png` 存出去的是直通 alpha 的 PNG。
    fn rasterize(svg: &[u8], side: u32) -> Vec<u8> {
        let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())
            .expect("the SVG parses");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(side, side).expect("a square pixmap");
        let longest = tree.size().width().max(tree.size().height()).max(1.0);
        let scale = side as f32 / longest;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        pixmap.encode_png().expect("a PNG")
    }

    /// 重出、新增栅格化的图标（平时不跑）：给每一份用了滤镜或遮罩的 SVG 写出
    /// `assets/agents/<图标>.png`。改了这类 SVG、或 resvg 升级之后跑一遍：
    /// `cargo test -p ss-gui-nsh --lib bless_rasterized_agent_icons -- --ignored`。
    #[test]
    #[ignore = "writes assets/agents/*.png; run it on purpose"]
    fn bless_rasterized_agent_icons() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/agents");
        let mut written = Vec::new();
        for file in std::fs::read_dir(&folder).expect("agent assets") {
            let path = file.expect("asset").path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let svg = std::fs::read(&path).expect("the SVG");
            if !needs_raster(&svg) {
                continue;
            }
            let target = path.with_extension("png");
            std::fs::write(&target, rasterize(&svg, RASTER_SIDE)).expect("write the PNG");
            written.push(target.file_name().expect("a file name").to_string_lossy().into_owned());
        }
        assert!(!written.is_empty(), "no agent SVG needs a raster");
        eprintln!("wrote {}", written.join(", "));
    }

    /// 图标画上屏，按给定的逻辑尺寸排布（别名 id 照常出图）。
    #[test]
    fn an_agent_icon_lays_out_at_its_size() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        view()
                            .test_id("slot")
                            .child(agent_icon_image("claude", false, 24., false)),
                    )
                    .child(
                        view()
                            .test_id("dimmed")
                            .child(agent_icon_image("copilot", false, 16., true)),
                    )
                    .child(
                        // 走栅格图的那一张（别名 id）排得和矢量的一样。
                        view()
                            .test_id("raster")
                            .child(agent_icon_image("agy", false, 18., true)),
                    )
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:slot")?;
        let slot = app
            .screen()
            .layout("id:slot")?
            .expect("the icon is on screen");
        assert_eq!(slot.bounds.size.width.0, 24.0);
        let dimmed = app
            .screen()
            .layout("id:dimmed")?
            .expect("the dimmed icon is on screen");
        assert_eq!(dimmed.bounds.size.width.0, 16.0);
        let raster = app
            .screen()
            .layout("id:raster")?
            .expect("the rasterized icon is on screen");
        assert_eq!(raster.bounds.size.width.0, 18.0);
        Ok(())
    }

    /// 演示件：七个 24pt 的图标排成一行（别名 id、走栅格图的与未知 id 都照常出图）。
    #[test]
    fn the_gallery_demo_lays_out_a_row_of_icons() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            use crate::theme::ThemeMode;
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(gallery_demo(ThemeMode::Current))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-agent-icons")?;
        let row = app
            .screen()
            .layout("id:gallery-agent-icons")
            .map_err(|error| error.to_string())?
            .expect("the icon row is on screen");
        // 7 × 24 + 6 × 8 的内容宽。
        assert_eq!(row.bounds.size.width.0, 7.0 * 24.0 + 6.0 * 8.0);
        Ok(())
    }
}
