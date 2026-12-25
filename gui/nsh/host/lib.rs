//! Thin desktop executable host for SkillStar's NSH TSX + `nshm` interface.
//!
//! Launches `gen/bundle.js` (compiled from `gui/nsh/App.tsx`) inside the
//! platform `AppSource::Bundle` runner with `nsh_base` and `skillstar_native`
//! registered. Product entry `src/main.rs` calls [`run`].

pub use startup::run;

mod platform;
mod startup;

/// Real-bridge integration test hooks re-exported from `skillstar_native`.
#[doc(hidden)]
pub mod testing {
    pub use skillstar_native::testing::*;
}
