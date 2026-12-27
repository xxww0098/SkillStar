//! SkillStar's Native Shell (nsh) desktop extension module (`skillstar-native`).
//!
//! Exports runtime lifecycle helpers, platform adapters, brand assets, heavy
//! geometry/rendering primitives, and domain bridges to the TSX UI shell in
//! `gui/nsh/`. The thin desktop executable host (`ss-gui-nsh`) loads the TSX
//! bundle with this module registered.

use nsh_core::prelude::*;

#[cfg(target_os = "macos")]
pub mod app_icon;
mod chrome;
/// Debug-only control gallery (`SKILLSTAR_GUI_GALLERY=1`).
#[cfg(debug_assertions)]
mod gallery;
/// Brand icons for managed agents; shared by mcp, settings agents, and accounts.
pub mod agent_icons;
pub mod caption;
pub mod card_shell;
pub mod chrome_tokens;
pub mod delayed_flag;
pub mod desktop_shell;
pub mod dialog;
pub mod domain_task;
pub mod drag_order;
mod embedded_image;
pub mod events;
pub mod gui_prefs;
pub mod icons;
pub mod i18n;
mod i18n_data;
pub mod layout;
pub mod material;
pub mod motion;
pub mod nav;
pub mod notice_band;
mod notice_band_view;
pub mod notice_board;
pub mod notifications;
pub mod nshm_api;
pub mod page;
pub mod page_signals;
mod pages;
#[cfg(test)]
mod test_support;
pub mod quota_long_shot;
pub mod repo_avatar;
pub mod runtime_boot;
pub mod scroll_top;
pub mod save_status;
pub mod segmented;
pub mod shell;
pub mod startup;
pub mod single_instance;
pub mod slide_switch;
pub mod theme;
mod theme_data;
pub mod toolbar;
pub mod tooltip;
pub mod tray_popover_state;
pub mod tray_quota_prefs;

/// Make the embedded brand icon the Dock icon when running outside a `.app` bundle.
///
/// Queued, not applied on the spot: it lands once nsh's `run_app` has set the
/// activation policy and its event loop has turned. Callable from any thread.
pub fn install_app_icon() {
    #[cfg(target_os = "macos")]
    app_icon::install_when_launched();
}

/// Real-bridge integration test hooks for `tests/*.rs`.
#[doc(hidden)]
pub mod testing {
    pub use crate::pages::accounts::prefs::save_auto_refresh_ms as accounts_save_auto_refresh;
    pub use crate::pages::projects::{
        model::{CopyStateTag, DeployMode},
        real_bridge::real_bridge as projects_real_bridge,
    };

    /// My Skills real-bridge hooks (`tests/my_skills_real_bridge.rs`).
    pub mod my_skills {
        pub use crate::pages::my_skills::{
            actions::{MySkillsActions, RecoveryAction, real_actions},
            import_job::ImportJob,
            import_modal_state::{installable_picked, preset_selection},
            residual_actions::{MySkillsResidualActions, real_residual_actions},
        };
    }

    /// Skill Cards real-bridge hooks (`tests/my_skills_real_bridge.rs`).
    pub mod skill_cards {
        pub use crate::pages::skill_cards::{
            bridge::{DeckImportBridge, DeckShareBridge},
            real_bridge::{RealDeckImportBridge, RealDeckShareBridge},
            share_sheet_state::ShareDeck,
        };
    }
}

/// Native module entry exported to TSX as `"skillstar-native"`.
#[native_module("skillstar-native")]
fn native(registry: &mut Registry) {
    nshm_api::register(registry);
}
