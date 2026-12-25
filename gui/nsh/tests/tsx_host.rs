//! Headless integration test running the compiled TSX bundle (`gen/bundle.js`)
//! with `nsh_base` and `skillstar_native` registered on the real NSH engine.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::Registry;
use nsh_engine::{Bundle, EngineConfig};
use nsh_testing::Headless;

const BUNDLE_JS: &str = include_str!("../gen/bundle.js");

fn ui_sets() -> Vec<Registry> {
    vec![nsh_base::registry(), skillstar_native::registry()]
}

struct TempSandbox(PathBuf);

impl TempSandbox {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "skillstar-tsx-host-{label}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(dir.join("data"));
        let _ = fs::create_dir_all(dir.join("hub"));
        let _ = fs::create_dir_all(dir.join("home"));
        // SAFETY: isolated integration test process configures sandbox env before starting the engine.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", dir.join("data"));
            std::env::set_var("SKILLSTAR_HUB_DIR", dir.join("hub"));
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", dir.join("home"));
            std::env::set_var("SKILLSTAR_GUI_NO_BACKGROUND", "1");
        }
        Self(dir)
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn tsx_bundle_mounts_and_switches_pages_and_settings() -> Result<(), String> {
    let _sandbox = TempSandbox::new("smoke");
    if BUNDLE_JS.trim().is_empty() {
        return Err("gui/nsh/gen/bundle.js is empty; run `nsh build -o gui/nsh/gen gui/nsh`".into());
    }
    let bundle = Bundle::source(BUNDLE_JS.to_owned()).with_app_id(Some("dev.skillstar.gui"));
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = ui_sets();
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.wait_for("SkillStar")?;
    assert!(app.screen().shows("SkillStar"));

    app.press("id:nav-projects")?;
    app.press("id:mode-accounts")?;
    app.press("id:mode-skills")?;
    app.press("id:sidebar-settings")?;
    app.press("id:settings-close")?;
    Ok(())
}
