//! Process-level startup context and idempotent bootstrap shared between
//! the Cargo desktop host (`ss-gui-nsh`) and standalone `nsh run` hot reload.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use nsh_core::{
    desktop::WindowPosition,
    element::desktop::Window,
    geometry::{Point, Points, point, px},
};

use crate::gui_prefs;

/// Reopen wake-up flag path acquired by the single-instance lock.
static REOPEN_REQUEST: OnceLock<PathBuf> = OnceLock::new();

/// Initial GUI preferences loaded before the first frame.
static START_PREFS: OnceLock<gui_prefs::GuiPrefs> = OnceLock::new();

/// Product version supplied by `ss-bin` (or `Runtime.boot` under `nsh run`).
static PRODUCT_VERSION: OnceLock<String> = OnceLock::new();

/// Dedicated domain Tokio runtime when `nshm` bootstraps itself (under `nsh run`).
static DOMAIN_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// Tracks whether `prepare_process` + background wakes already ran.
static BOOTSTRAPPED: Mutex<bool> = Mutex::new(false);

/// Record startup state initialized by the Cargo host (`ss-gui-nsh::run`).
pub fn init_host_context(
    product_version: &'static str,
    prefs: gui_prefs::GuiPrefs,
    reopen_request: PathBuf,
) {
    let _set = REOPEN_REQUEST.set(reopen_request);
    let _set = PRODUCT_VERSION.set(product_version.to_owned());
    let _set = START_PREFS.set(prefs);
    if let Ok(mut done) = BOOTSTRAPPED.lock() {
        *done = true;
    }
}

/// Idempotently initialize logging, process bootstrap, domain Tokio runtime,
/// and background wakes when running standalone (e.g., `nsh run gui/nsh`).
pub fn ensure_bootstrapped(product_version: &str) -> gui_prefs::GuiPrefs {
    let version = if product_version.is_empty() {
        "0.0.0-dev"
    } else {
        product_version
    };
    let _set = PRODUCT_VERSION.set(version.to_owned());
    let prefs = START_PREFS.get_or_init(gui_prefs::load).clone();
    let should_boot = match BOOTSTRAPPED.lock() {
        Ok(mut done) => {
            if *done {
                false
            } else {
                *done = true;
                true
            }
        }
        Err(_) => false,
    };
    let skip_background = std::env::var_os("SKILLSTAR_GUI_NO_BACKGROUND")
        .is_some_and(|value| value == "1");
    if should_boot && !skip_background {
        ss_core::infra::logging::init();
        ss_app::bootstrap::prepare_process();
        if let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("skillstar-domain-nshm")
            .enable_all()
            .build()
        {
            let handle = runtime.handle().clone();
            let leaked_version: &'static str =
                Box::leak(product_version_owned().into_boxed_str());
            ss_app::bootstrap::spawn_gui_background(&handle, leaked_version);
            let _set = DOMAIN_RUNTIME.set(runtime);
        }
    }
    prefs
}

/// Path to the reopen wake-up flag if a single-instance lock was acquired.
pub fn reopen_request() -> Option<&'static Path> {
    REOPEN_REQUEST.get().map(PathBuf::as_path)
}

/// Startup preferences captured before the first frame (defaults in tests).
pub fn startup_prefs() -> gui_prefs::GuiPrefs {
    START_PREFS.get().cloned().unwrap_or_default()
}

/// Product version string (empty in unit tests that bypass `run`/`boot`).
pub fn product_version() -> &'static str {
    PRODUCT_VERSION.get().map(String::as_str).unwrap_or("")
}

fn product_version_owned() -> String {
    PRODUCT_VERSION.get().cloned().unwrap_or_default()
}

/// Debug-only initial window placement from `SKILLSTAR_GUI_AT=x,y`.
#[cfg(debug_assertions)]
pub fn debug_at() -> Option<Point<Points>> {
    parse_at(&std::env::var("SKILLSTAR_GUI_AT").ok()?)
}

/// Parse `x,y` screen coordinates for debug window placement.
#[cfg(any(test, debug_assertions))]
pub(crate) fn parse_at(text: &str) -> Option<Point<Points>> {
    let (x, y) = text.split_once(',')?;
    Some(point(px(x.trim().parse().ok()?), px(y.trim().parse().ok()?)))
}

/// Apply `SKILLSTAR_GUI_AT` position in debug builds.
pub(crate) fn place_at_debug(window: Window) -> Window {
    #[cfg(debug_assertions)]
    if let Some(at) = debug_at() {
        return window.default_position(WindowPosition::At(at));
    }
    window
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_debug_origin_is_two_numbers() {
        assert_eq!(
            parse_at("-1704,24"),
            Some(point(px(-1704.0), px(24.0)))
        );
        assert_eq!(parse_at(" 12 , 34 "), Some(point(px(12.0), px(34.0))));
        for text in ["", "main", "1,2,3", "a,b", "1"] {
            assert_eq!(parse_at(text), None, "{text:?}");
        }
    }

    #[test]
    fn no_wake_up_flag_is_watched_before_run() {
        assert!(reopen_request().is_none());
    }
}
