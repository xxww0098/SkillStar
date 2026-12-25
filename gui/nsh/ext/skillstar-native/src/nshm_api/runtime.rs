//! Runtime, platform, embedded asset, and drag-order geometry modules for TSX.

use nsh_core::prelude::*;
use serde_json::json;

use crate::{
    agent_icons, drag_order, embedded_image, gui_prefs, icons, motion, runtime_boot,
    shell::background,
    theme::{self, ThemeMode},
};

/// Register `Runtime`, `Platform`, `BrandAssets`, and `DragOrder`.
pub fn register(registry: &mut Registry) {
    registry
        .module::<Runtime>()
        .module::<Platform>()
        .module::<BrandAssets>()
        .module::<DragOrder>();
}

/// Process runtime, preferences, theme mode, and reopen coordination.
#[module]
pub struct Runtime;

#[module]
impl Runtime {
    /// Idempotently bootstrap logging, domain runtime, and background wakes;
    /// returns a JSON snapshot with startup preferences and debug flags.
    pub fn boot(product_version: String) -> String {
        let prefs = runtime_boot::ensure_bootstrapped(&product_version);
        let debug_page = if cfg!(debug_assertions) {
            std::env::var("SKILLSTAR_UI_PAGE").ok()
        } else {
            None
        };
        let debug_gallery = cfg!(debug_assertions)
            && std::env::var_os("SKILLSTAR_GUI_GALLERY").is_some_and(|v| v == "1");
        #[cfg(debug_assertions)]
        let debug_at = runtime_boot::debug_at().map(|p| json!({ "x": p.x.0, "y": p.y.0 }));
        #[cfg(not(debug_assertions))]
        let debug_at: Option<serde_json::Value> = None;

        let payload = json!({
            "version": runtime_boot::product_version(),
            "os": std::env::consts::OS,
            "prefs": {
                "language": prefs.language,
                "backgroundStyle": prefs.background_style,
                "backgroundRun": prefs.background_run,
                "trayQuotaEnabled": prefs.tray_quota_enabled,
                "dockIcon": prefs.dock_icon,
            },
            "debugPage": debug_page,
            "debugGallery": debug_gallery,
            "debugAt": debug_at,
            "noBackground": std::env::var_os("SKILLSTAR_GUI_NO_BACKGROUND").is_some_and(|v| v == "1"),
            "motionEnabled": motion::motion_enabled(),
        });
        payload.to_string()
    }

    /// Persist GUI preferences to `gui_prefs.json`.
    pub fn save_prefs(prefs_json: String) -> Result<bool, String> {
        let parsed = parse_prefs_json(&prefs_json)?;
        gui_prefs::save(&parsed)?;
        Ok(true)
    }

    /// Synchronize the Rust theme signal and native platform appearance.
    pub fn set_theme_mode(mode: String, _cx: &mut ModuleCx) {
        let next = if mode == "paper" || mode == "light" {
            ThemeMode::Paper
        } else {
            ThemeMode::Current
        };
        if nsh_core::prelude::try_global::<ThemeMode>().is_some() {
            theme::set_mode(next);
        }
    }

    /// Refresh and return whether animations are enabled by the OS.
    pub fn motion_enabled() -> bool {
        if nsh_core::prelude::try_global::<ThemeMode>().is_some() {
            motion::refresh();
            motion::motion_enabled()
        } else {
            true
        }
    }

    /// Return whether a single-instance reopen wake-up flag is active.
    pub fn has_reopen_watcher() -> bool {
        runtime_boot::reopen_request().is_some()
    }

    /// Consume the reopen wake-up flag file if another instance requested focus.
    pub async fn consume_reopen_request() -> bool {
        let Some(request) = runtime_boot::reopen_request() else {
            return false;
        };
        let path = request.to_path_buf();
        matches!(
            nsh_core::prelude::blocking(move || std::fs::remove_file(&path)).await,
            Ok(Ok(()))
        )
    }
}

/// Native platform hooks for Dock activation policy, hiding, and app icon.
#[module]
pub struct Platform;

#[module]
impl Platform {
    /// Apply the Dock activation policy for the given toggle and stow state;
    /// returns whether the Dock icon is currently visible.
    pub fn apply_dock_policy(enabled: bool, stowed: bool) -> bool {
        // The caller supplies the target state. A fresh Dock has no previous
        // state to compare against and would report Keep on every unstow.
        let shown = enabled && !stowed;
        background::apply(if shown {
            background::Policy::Regular
        } else {
            background::Policy::Accessory
        });
        shown
    }

    /// Hide the application window (macOS `NSApp.hide`, no-op elsewhere).
    pub fn hide_app() {
        background::hide_app();
    }

    /// Activate the application (macOS `NSApp.activate`, no-op elsewhere).
    pub fn activate_app() {
        background::activate();
    }

    /// Install the embedded brand icon on the Dock when running outside `.app`.
    pub fn install_app_icon() {
        crate::install_app_icon();
    }
}

/// Embedded brand, tray, UI glyph, and agent icons encoded as `data:` URIs.
#[module]
pub struct BrandAssets;

#[module]
impl BrandAssets {
    /// Return the embedded SkillStar logo PNG as a `data:image/png;base64,...` URI.
    pub fn brand_logo_uri() -> String {
        thread_local! {
            static LOGO: String = embedded_image::raster_uri(include_bytes!(
                "../../../../assets/brand/skillstar.png"
            ))
            .map(|s| s.to_string())
            .unwrap_or_default();
        }
        LOGO.with(Clone::clone)
    }

    /// Return the monochrome tray template SVG markup.
    pub fn tray_icon_svg() -> String {
        include_str!("../../../../assets/brand/tray-icon.svg").to_owned()
    }

    /// Return a colored UI glyph SVG as a `data:image/svg+xml,...` URI.
    pub fn ui_icon_uri(name: String, color_hex: String) -> String {
        let Some(svg) = icons::svg_markup(&name) else {
            return String::new();
        };
        let recolored = svg.replace("currentColor", &color_hex);
        embedded_image::svg_uri(recolored.as_bytes()).to_string()
    }

    /// Return a managed agent's icon as a `data:` URI (PNG when filtered, else SVG).
    pub fn agent_icon_uri(agent_id: String, light: bool) -> String {
        if let Some(png) = agent_icons::agent_icon_png(&agent_id) {
            return embedded_image::raster_uri(png)
                .map(|s| s.to_string())
                .unwrap_or_default();
        }
        let bytes = agent_icons::agent_icon_svg_for(&agent_id, light);
        embedded_image::svg_uri(&bytes).to_string()
    }
}

/// Pure drag-to-reorder geometry calculations shared with TSX lists and grids.
#[module]
pub struct DragOrder;

#[module]
impl DragOrder {
    /// Compute the target drop index for a vertical list drag gesture.
    pub fn list_drop_index(
        drag_index: u32,
        count: u32,
        pointer_y: f64,
        row_tops_json: String,
        row_heights_json: String,
    ) -> u32 {
        let tops: Vec<f32> = serde_json::from_str(&row_tops_json).unwrap_or_default();
        let heights: Vec<f32> = serde_json::from_str(&row_heights_json).unwrap_or_default();
        let len = (count as usize).min(tops.len()).min(heights.len());
        if len <= 1 {
            return 0;
        }
        let slots: Vec<drag_order::DragSlot> = (0..len)
            .map(|i| drag_order::DragSlot {
                top: tops[i],
                height: heights[i],
            })
            .collect();
        let from = (drag_index as usize).min(len - 1) as i32;
        let origin_center = slots[from as usize].top + slots[from as usize].height / 2.0;
        let dy = pointer_y as f32 - origin_center;
        drag_order::target_index_by_centers(&slots, from, dy).max(0) as u32
    }

    /// Compute the target drop index for a multi-column grid drag gesture.
    pub fn grid_drop_index(
        drag_index: u32,
        count: u32,
        pointer_x: f64,
        pointer_y: f64,
        rects_json: String,
    ) -> u32 {
        let rects: Vec<serde_json::Value> = serde_json::from_str(&rects_json).unwrap_or_default();
        let len = (count as usize).min(rects.len());
        if len <= 1 {
            return 0;
        }
        let from = (drag_index as usize).min(len - 1);
        let (px, py) = (pointer_x as f32, pointer_y as f32);
        let mut best = from;
        let mut best_dist = f32::MAX;
        for (i, r) in rects.iter().take(len).enumerate() {
            let x = r.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = r.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let w = r.get("w").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let h = r.get("h").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let dist = (px - cx) * (px - cx) + (py - cy) * (py - cy);
            if dist < best_dist {
                best_dist = dist;
                best = i;
            }
        }
        best as u32
    }
}

/// Parse a camelCase or snake_case `GuiPrefs` JSON string from TSX.
pub(crate) fn parse_prefs_json(raw: &str) -> Result<gui_prefs::GuiPrefs, String> {
    let val: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut prefs = gui_prefs::GuiPrefs::default();
    if let Some(s) = val.get("language").and_then(|v| v.as_str()) {
        prefs.language = s.to_owned();
    }
    if let Some(s) = val
        .get("backgroundStyle")
        .or_else(|| val.get("background_style"))
        .and_then(|v| v.as_str())
    {
        prefs.background_style = s.to_owned();
    }
    if let Some(b) = val
        .get("backgroundRun")
        .or_else(|| val.get("background_run"))
        .and_then(|v| v.as_bool())
    {
        prefs.background_run = b;
    }
    if let Some(b) = val
        .get("trayQuotaEnabled")
        .or_else(|| val.get("tray_quota_enabled"))
        .and_then(|v| v.as_bool())
    {
        prefs.tray_quota_enabled = b;
    }
    if let Some(b) = val
        .get("dockIcon")
        .or_else(|| val.get("dock_icon"))
        .and_then(|v| v.as_bool())
    {
        prefs.dock_icon = b;
    }
    Ok(prefs)
}
