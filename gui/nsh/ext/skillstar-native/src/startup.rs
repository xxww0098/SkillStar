//! Compatibility re-exports of [`crate::runtime_boot`] inside `skillstar-native`.
//! The executable host entry `run` lives in `ss-gui-nsh` (`gui/nsh/host/startup.rs`).

pub use crate::runtime_boot::{product_version, reopen_request, startup_prefs};
pub(crate) use crate::runtime_boot::place_at_debug;
