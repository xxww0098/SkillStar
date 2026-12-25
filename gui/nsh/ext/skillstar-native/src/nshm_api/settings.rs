//! Settings runtime summary module exposed to the TSX shell and Settings modal.

use nsh_core::prelude::*;
use serde_json::json;

use crate::runtime_boot;

/// Register `SettingsDomain` in `"skillstar-native"`.
pub fn register(registry: &mut Registry) {
    registry.module::<SettingsDomain>();
}

/// Settings and runtime metadata exported to TSX.
#[module]
pub struct SettingsDomain;

#[module]
impl SettingsDomain {
    /// Return a JSON summary of the active TSX + `nshm` runtime environment.
    pub fn runtime_summary() -> String {
        let data_dir = ss_core::infra::paths::data_dir();
        let version = runtime_boot::product_version();
        let update_state = ss_core::infra::release_update::state(version);
        let update_status = match update_state {
            ss_core::infra::release_update::UpdateState::Idle => "idle",
            ss_core::infra::release_update::UpdateState::Downloading { .. } => "downloading",
            ss_core::infra::release_update::UpdateState::Ready { .. } => "ready",
            ss_core::infra::release_update::UpdateState::Failed { .. } => "failed",
        };
        json!({
            "version": version,
            "mode": "tsx+nshm",
            "nshVersion": "0.11.0",
            "os": std::env::consts::OS,
            "dataDir": data_dir.to_string_lossy(),
            "updateStatus": update_status,
        })
        .to_string()
    }
}
