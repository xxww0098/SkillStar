//! Agent brand SVG glyphs for the settings agent list.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const DARK_MONO_INK: &[u8] = b"#e8eef8";
const PAPER_MONO_INK: &[u8] = b"#18181b";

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
        // Grok Build is the desktop app formerly named Cursor: same icon as the
        // accounts sidebar. The terminal edition is the Grok CLI.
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

/// Raw embedded SVG bytes for a canonical (or aliased) agent id.
/// Unknown ids fall back to `_fallback.svg`.
pub fn agent_icon_svg(agent_id: &str) -> &'static [u8] {
    match normalize_agent_icon_id(agent_id) {
        "adal" => include_bytes!("../assets/agents/adal.svg"),
        "aider-desk" => include_bytes!("../assets/agents/aider-desk.svg"),
        "alma" => include_bytes!("../assets/agents/alma.svg"),
        "amp" => include_bytes!("../assets/agents/amp.svg"),
        "antigravity" => include_bytes!("../assets/agents/antigravity.svg"),
        "astrbot" => include_bytes!("../assets/agents/astrbot.svg"),
        "atomcode" => include_bytes!("../assets/agents/atomcode.svg"),
        "augment" => include_bytes!("../assets/agents/augment.svg"),
        "autohand-code" => include_bytes!("../assets/agents/autohand-code.svg"),
        "bob" => include_bytes!("../assets/agents/bob.svg"),
        "chatgpt" => include_bytes!("../assets/agents/chatgpt.svg"),
        "claude" => include_bytes!("../assets/agents/claude.svg"),
        "cline" => include_bytes!("../assets/agents/cline.svg"),
        "codearts-agent" => include_bytes!("../assets/agents/codearts-agent.svg"),
        "codebuddy" => include_bytes!("../assets/agents/codebuddy.svg"),
        "codemaker" => include_bytes!("../assets/agents/codemaker.svg"),
        "codestudio" => include_bytes!("../assets/agents/codestudio.svg"),
        "codex" => include_bytes!("../assets/agents/codex.svg"),
        "command-code" => include_bytes!("../assets/agents/command-code.svg"),
        "continue" => include_bytes!("../assets/agents/continue.svg"),
        "cortex" => include_bytes!("../assets/agents/cortex.svg"),
        "crush" => include_bytes!("../assets/agents/crush.svg"),
        "cursor" => include_bytes!("../assets/agents/cursor.svg"),
        "deepagents" => include_bytes!("../assets/agents/deepagents.svg"),
        "deepseek" => include_bytes!("../assets/agents/deepseek.svg"),
        "deveco" => include_bytes!("../assets/agents/deveco.svg"),
        "devin" => include_bytes!("../assets/agents/devin.svg"),
        "devin-desktop" => include_bytes!("../assets/agents/devin-desktop.svg"),
        "dexto" => include_bytes!("../assets/agents/dexto.svg"),
        "droid" => include_bytes!("../assets/agents/droid.svg"),
        "eve" => include_bytes!("../assets/agents/eve.svg"),
        "firebender" => include_bytes!("../assets/agents/firebender.svg"),
        "forgecode" => include_bytes!("../assets/agents/forgecode.svg"),
        "fx" => include_bytes!("../assets/agents/fx.svg"),
        "gemini-cli" => include_bytes!("../assets/agents/gemini-cli.svg"),
        // Google Gemini icon: https://commons.wikimedia.org/wiki/File:Google_Gemini_icon_2025.svg
        "github-copilot" => include_bytes!("../assets/agents/github-copilot.svg"),
        "goose" => include_bytes!("../assets/agents/goose.svg"),
        "grok" => include_bytes!("../assets/agents/grok.svg"),
        "hermes" => include_bytes!("../assets/agents/hermes.svg"),
        "iflow-cli" => include_bytes!("../assets/agents/iflow-cli.svg"),
        "inference-sh" => include_bytes!("../assets/agents/inference-sh.svg"),
        "jazz" => include_bytes!("../assets/agents/jazz.svg"),
        "junie" => include_bytes!("../assets/agents/junie.svg"),
        "kilo" => include_bytes!("../assets/agents/kilo.svg"),
        "kimchi" => include_bytes!("../assets/agents/kimchi.svg"),
        "kimi-code-cli" => include_bytes!("../assets/agents/kimi-code-cli.svg"),
        "kiro" => include_bytes!("../assets/agents/kiro.svg"),
        "kode" => include_bytes!("../assets/agents/kode.svg"),
        "lingma" => include_bytes!("../assets/agents/lingma.svg"),
        "liveagent" => include_bytes!("../assets/agents/liveagent.svg"),
        "loaf" => include_bytes!("../assets/agents/loaf.svg"),
        "mcpjam" => include_bytes!("../assets/agents/mcpjam.svg"),
        "mimocode" => include_bytes!("../assets/agents/mimocode.svg"),
        "minimax-code" => include_bytes!("../assets/agents/minimax-code.svg"),
        "mistral-vibe" => include_bytes!("../assets/agents/mistral-vibe.svg"),
        "moxby" => include_bytes!("../assets/agents/moxby.svg"),
        "mu" => include_bytes!("../assets/agents/mu.svg"),
        "mux" => include_bytes!("../assets/agents/mux.svg"),
        "neovate" => include_bytes!("../assets/agents/neovate.svg"),
        "omo" => include_bytes!("../assets/agents/omo.svg"),
        "muse-code" => include_bytes!("../assets/agents/muse-code.svg"),
        "omp" => include_bytes!("../assets/agents/omp.svg"),
        "ona" => include_bytes!("../assets/agents/ona.svg"),
        "openclaw" => include_bytes!("../assets/agents/openclaw.svg"),
        "opencode" => include_bytes!("../assets/agents/opencode.svg"),
        "openhands" => include_bytes!("../assets/agents/openhands.svg"),
        "pi" => include_bytes!("../assets/agents/pi.svg"),
        "pochi" => include_bytes!("../assets/agents/pochi.svg"),
        "posit-assistant" => include_bytes!("../assets/agents/posit-assistant.svg"),
        "promptscript" => include_bytes!("../assets/agents/promptscript.svg"),
        "qoder" => include_bytes!("../assets/agents/qoder.svg"),
        "qoder-cn" => include_bytes!("../assets/agents/qoder-cn.svg"),
        "qwen-code" => include_bytes!("../assets/agents/qwen-code.svg"),
        "reasonix" => include_bytes!("../assets/agents/reasonix.svg"),
        "replit" => include_bytes!("../assets/agents/replit.svg"),
        "roo" => include_bytes!("../assets/agents/roo.svg"),
        "rovodev" => include_bytes!("../assets/agents/rovodev.svg"),
        "sarvam-code" => include_bytes!("../assets/agents/sarvam-code.svg"),
        "tabnine-cli" => include_bytes!("../assets/agents/tabnine-cli.svg"),
        "terramind" => include_bytes!("../assets/agents/terramind.svg"),
        "tinycloud" => include_bytes!("../assets/agents/tinycloud.svg"),
        "trae" => include_bytes!("../assets/agents/trae.svg"),
        "trae-cn" => include_bytes!("../assets/agents/trae-cn.svg"),
        "universal" => include_bytes!("../assets/agents/universal.svg"),
        "warp" => include_bytes!("../assets/agents/warp.svg"),
        "workbuddy" => include_bytes!("../assets/agents/workbuddy.svg"),
        "zcode" => include_bytes!("../assets/agents/zcode.svg"),
        "zed" => include_bytes!("../assets/agents/zed.svg"),
        "zencoder" => include_bytes!("../assets/agents/zencoder.svg"),
        "zenflow" => include_bytes!("../assets/agents/zenflow.svg"),
        _ => include_bytes!("../assets/agents/_fallback.svg"),
    }
}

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

/// Render-ready SVG bytes for the current theme brightness.
pub fn agent_icon_svg_for(agent_id: &str, light: bool) -> Vec<u8> {
    let raw = agent_icon_svg(agent_id);
    if light && raw.windows(DARK_MONO_INK.len()).any(|w| w == DARK_MONO_INK) {
        recolor_paper_ink(raw)
    } else {
        raw.to_vec()
    }
}

type AgentImageCache = Mutex<HashMap<(String, bool, u32), Arc<gpui_kit::RenderImage>>>;
static AGENT_IMAGE_CACHE: OnceLock<AgentImageCache> = OnceLock::new();

/// Rasterized colored agent glyph as a GPUI RenderImage (36x36 physical px).
pub fn agent_icon_render_image(
    agent_id: &str,
    light: bool,
    side: u32,
) -> Option<Arc<gpui_kit::RenderImage>> {
    let cache = AGENT_IMAGE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (agent_id.to_string(), light, side);
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&key)
    {
        return Some(hit.clone());
    }
    let svg = agent_icon_svg_for(agent_id, light);
    let tree = resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(side, side)?;
    let size = tree.size();
    let scale = side as f32 / size.width().max(size.height()).max(1.0);
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut pixels = pixmap.data().to_vec();
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(side, side, pixels)?;
    let frame = image::Frame::new(img);
    let render = Arc::new(gpui_kit::RenderImage::new(vec![frame]));
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, render.clone());
    }
    Some(render)
}

/// Element-level helper: colored SVG image at the given logical size.
pub fn agent_icon_image(
    agent_id: &str,
    light: bool,
    logical_size: f32,
    grayscale: bool,
) -> Option<gpui_kit::AnyElement> {
    use gpui_kit::*;
    let image = agent_icon_render_image(agent_id, light, (logical_size * 2.0) as u32)?;
    let mut img = gpui_kit::img(move |_: &mut Window, _: &mut App| Some(Ok(image.clone())))
        .w(px(logical_size))
        .h(px(logical_size));
    if grayscale {
        img = img.grayscale(true);
    }
    Some(img.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_agent_icons_render_in_both_themes() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/agents");
        for file in std::fs::read_dir(folder).expect("agent assets") {
            let path = file.expect("asset").path();
            if path.extension().is_none_or(|ext| ext != "svg") {
                continue;
            }
            let id = path.file_stem().expect("agent id").to_string_lossy();
            for light in [false, true] {
                assert!(
                    agent_icon_render_image(&id, light, 36).is_some(),
                    "{id} light={light}"
                );
            }
        }
    }

    #[test]
    fn account_and_mcp_targets_have_dedicated_icons() {
        let fallback = agent_icon_svg("_fallback");
        let check = |id: &str| assert!(agent_icon_svg(id) != fallback, "missing icon for {id}");
        for agent in ss_accounts::Agent::supported() {
            check(agent.id());
        }
        let roots = ss_mcp_hub::McpPathRoots::from_sandbox(
            std::env::temp_dir().join("skillstar-icon-test"),
        );
        for target in ss_mcp_hub::builtin_targets(&roots) {
            check(&target.id);
        }
    }
}
