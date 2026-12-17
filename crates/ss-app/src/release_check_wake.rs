//! Daily SkillStar release check wake for the GUI process, and the silent
//! download that follows it (D-138).
//!
//! Policy stays in `ss-core::infra::release_check` and `release_update`. Like
//! `channel_wake`, this task only keeps a clock alive while the desktop shell
//! is running: it re-checks at most once every 24 h (and never while the
//! shared GitHub API cooldown is active), then fetches — or goes on fetching —
//! the installer of whatever release the check found for this machine. It
//! traces the outcome and emits no UI events itself: the About section follows
//! the updater's state.

use std::time::Duration;

use ss_core::infra::{github_api_cooldown, release_check, release_update};
use tracing::{debug, info};

/// Startup delay so the first check never competes with boot I/O.
const STARTUP_DELAY: Duration = Duration::from_secs(30);
/// How often the wake re-evaluates; the 24 h gate lives in `release_check`.
const WAKE: Duration = Duration::from_secs(60 * 60);

pub fn spawn(handle: &tokio::runtime::Handle, product_version: &'static str) {
    handle.spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        let mut interval = tokio::time::interval(WAKE);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            run_once(product_version).await;
        }
    });
}

async fn run_once(product_version: &str) {
    let now = github_api_cooldown::now_unix();
    if release_check::should_auto_check(now, product_version) && !github_api_cooldown::active(now) {
        match release_check::run_check(product_version).await {
            release_check::ReleaseCheckOutcome::Available { tag, .. } => {
                info!(target: "release_check", tag = %tag, "a newer SkillStar release is published");
            }
            release_check::ReleaseCheckOutcome::Failed { reason } => {
                debug!(target: "release_check", "release check failed: {reason}");
            }
            _ => {}
        }
    }
    // The download needs no API quota, so a cooldown holds the check only.
    match release_update::ensure_downloaded(product_version, now).await {
        release_update::Ensured::Fetched => {
            info!(target: "release_update", "a newer SkillStar release is downloaded and ready to install");
        }
        release_update::Ensured::Failed(reason) => {
            debug!(target: "release_update", "the installer was not fetched: {reason}");
        }
        _ => {}
    }
}
