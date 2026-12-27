//! Headless integration test running the compiled TSX bundle (`gen/bundle.js`)
//! with `nsh_base` and `skillstar_native` registered on the real NSH engine.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nsh_core::geometry::px;
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::Registry;
use nsh_core::{ApproxTextEngine, Cursor, MountBatch, MountItem, NodeId, Size};
use nsh_engine::{Bundle, Engine, EngineConfig, Environment, MountSink};
use nsh_testing::Headless;

const BUNDLE_JS: &str = include_str!("../gen/bundle.js");
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn ui_sets() -> Vec<Registry> {
    vec![nsh_base::registry(), skillstar_native::registry()]
}

struct TempSandbox {
    dir: PathBuf,
    _env_guard: MutexGuard<'static, ()>,
}

impl TempSandbox {
    fn new(label: &str) -> Self {
        let env_guard = ENV_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "skillstar-tsx-host-{label}-{}-{nanos}",
            std::process::id()
        ));
        // Best-effort cleanup of a stale sandbox directory with the same name.
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(dir.join("data")).ok();
        fs::create_dir_all(dir.join("hub")).ok();
        fs::create_dir_all(dir.join("home")).ok();
        // SAFETY: serialized by ENV_LOCK before starting the isolated test engine.
        unsafe {
            std::env::set_var("SKILLSTAR_DATA_DIR", dir.join("data"));
            std::env::set_var("SKILLSTAR_HUB_DIR", dir.join("hub"));
            std::env::set_var("SKILLSTAR_TOOL_SYNC_HOME", dir.join("home"));
            std::env::set_var("SKILLSTAR_GUI_NO_BACKGROUND", "1");
        }
        Self {
            dir,
            _env_guard: env_guard,
        }
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        // Best-effort removal of the temporary sandbox directory after the test finishes.
        fs::remove_dir_all(&self.dir).ok();
    }
}

struct ChannelSink(mpsc::Sender<MountBatch>);

impl MountSink for ChannelSink {
    fn submit(&self, batch: MountBatch) {
        // Receiver may have exited once assertions complete or time out.
        self.0.send(batch).ok();
    }
}

#[test]
fn tsx_sidebar_controls_use_pointer_cursor() -> Result<(), String> {
    let _sandbox = TempSandbox::new("cursor");
    if BUNDLE_JS.trim().is_empty() {
        return Err("gui/nsh/gen/bundle.js is empty; run `nsh build -o gui/nsh/gen gui/nsh`".into());
    }
    let bundle = Bundle::source(BUNDLE_JS.to_owned()).with_app_id(Some("dev.skillstar.gui"));
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = ui_sets();
    config.viewport = Size::new(px(1286.0), px(800.0));
    config.environment = Environment {
        os: Os::MacOs,
        idiom: Idiom::Desktop,
        ..Environment::default()
    };
    let (tx, rx) = mpsc::channel();
    let _engine = Engine::start(config, || ApproxTextEngine, ChannelSink(tx))
        .map_err(|err| format!("failed to start nsh engine for cursor test: {err}"))?;

    let expected = [
        "sidebar-brand-mark",
        "mode-skills",
        "mode-accounts",
        "nav-skills",
        "nav-market",
        "nav-decks",
        "nav-projects",
        "nav-mcp",
        "sidebar-collapse",
        "sidebar-theme",
        "sidebar-settings",
        "settings-close",
    ];
    let mut test_ids: HashMap<String, NodeId> = HashMap::new();
    let mut cursors: HashMap<NodeId, Cursor> = HashMap::new();
    let deadline = Instant::now() + Duration::from_secs(5);

    while Instant::now() < deadline {
        let all_ready = expected
            .iter()
            .all(|id| test_ids.get(*id).is_some_and(|node| cursors.contains_key(node)));
        if all_ready {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let batch = match rx.recv_timeout(remaining) {
            Ok(batch) => batch,
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        for item in batch.items {
            match item {
                MountItem::ViewProps { id, props } => {
                    if let Some(test_id) = props.test_id {
                        test_ids.insert(test_id.to_string(), id);
                    }
                }
                MountItem::ViewStyle { id, style } => {
                    cursors.insert(id, style.cursor);
                }
                _ => {}
            }
        }
    }

    for test_id in expected {
        let node = test_ids
            .get(test_id)
            .ok_or_else(|| format!("missing ViewProps for test_id `{test_id}`"))?;
        let cursor = cursors
            .get(node)
            .ok_or_else(|| format!("missing ViewStyle for test_id `{test_id}`"))?;
        assert_eq!(
            *cursor,
            Cursor::Pointer,
            "`{test_id}` should use Cursor::Pointer, got {cursor:?}"
        );
    }
    Ok(())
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
