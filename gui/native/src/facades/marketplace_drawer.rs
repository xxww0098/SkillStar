//! Market detail-drawer facade — the `marketplace/detail_drawer/` slice
//! (`mod.rs` + `column.rs` + `translate.rs`) owns this file. Pre-registered
//! by the market base wave so the slice never touches a shared registry;
//! the one core read ships here so the slice starts from a live seam.
//!
//! The slice's remaining domain seams, all already covered elsewhere:
//! - `sync_marketplace_scope("skill_detail:<key>")` — the base's
//!   `Marketplace.sync_scope` (parse_scope understands the prefix);
//! - install/uninstall rides `Marketplace.install_skill` /
//!   `uninstall_skill` (the column's button reuses the page's set-installed
//!   path — `note_installed` on the GPUI controller);
//! - the translate button's stored choice and the surface switch read
//!   through `MarketplaceTranslation` (translation.rs); writing the choice
//!   (`set_description_choice`) and the live `fill` engine call belong to
//!   this slice's translate.rs.
//!
//! Contract for late responses (detail_drawer/mod.rs:5-7): a read that
//! answers after the open skill changed is dropped — keep an epoch per
//! open, the same pattern the base page's read side uses.

use nsh_core::JsonValue;
use nsh_core::prelude::*;
use ss_marketplace::MarketplaceSkillDetails;
use ss_marketplace::snapshot::{LocalFirstResult, get_skill_detail_local};

/// The market detail-drawer seam (`MarketplaceDrawer` in TSX).
#[module]
pub struct MarketplaceDrawer;

fn details_result(result: LocalFirstResult<MarketplaceSkillDetails>) -> JsonValue {
    let detail = result.data;
    serde_json::json!({
        "data": {
            "summary": detail.summary,
            "readme": detail.readme,
            "weeklyInstalls": detail.weekly_installs,
            "githubStars": detail.github_stars,
            "firstSeen": detail.first_seen,
            "securityAudits": detail.security_audits,
        },
        "snapshotStatus": result.snapshot_status,
        "snapshotUpdatedAt": result.snapshot_updated_at,
        "error": result.error,
    })
}

#[module]
impl MarketplaceDrawer {
    /// The open column's opening read — the local skill detail for one
    /// source + name (`get_skill_detail_local`, detail_drawer/mod.rs
    /// `MarketDetailController`). Read-only local-first. Resolves
    /// `{data: {summary, readme, weeklyInstalls, githubStars, firstSeen,
    /// securityAudits: [{name, result}]}, snapshotStatus,
    /// snapshotUpdatedAt, error}`; drop the answer when the
    /// open skill changed while it was in flight.
    pub async fn skill_detail(source: String, name: String) -> Result<JsonValue, String> {
        get_skill_detail_local(&source, &name)
            .await
            .map(details_result)
            .map_err(|err| format!("{err:#}"))
    }
}
