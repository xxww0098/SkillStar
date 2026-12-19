//! SkillStar release check wake for the GUI process, and the silent download
//! that follows it (D-138).
//!
//! Policy stays in `ss-core::infra::release_check` and `release_update`. Like
//! `channel_wake`, this task only keeps a clock alive while the desktop shell
//! is running. It checks a few seconds after every launch, then every few
//! minutes asks whether another check is due (once an hour after an answer,
//! minutes after a failure, and once the shared GitHub budget that turned a
//! check away has come back), never asks while that budget is spent, then
//! fetches — or goes on fetching — the installer of whatever release the
//! check found for this machine. It traces the outcome and emits no UI events
//! itself: the About section follows the updater's state.

use std::time::Duration;

use ss_core::infra::release_check::Occasion;
use ss_core::infra::{github_api_cooldown, release_check, release_update};
use tracing::{debug, info};

/// Startup delay: long enough that the window is up and the runtime has
/// settled, short enough that the check reads as part of launching.
const STARTUP_DELAY: Duration = Duration::from_secs(5);
/// How often the wake re-evaluates: short enough that a failed check and a
/// spent GitHub budget are retried as soon as `release_check` says due. The
/// gates live there; a tick that is not due reads two small files.
const WAKE: Duration = Duration::from_secs(5 * 60);

pub fn spawn(handle: &tokio::runtime::Handle, product_version: &'static str) {
    handle.spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        let mut interval = tokio::time::interval(WAKE);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // The first evaluation is the launch; every later one is a periodic tick.
        let mut occasion = Occasion::Launch;
        loop {
            interval.tick().await;
            run_once(product_version, occasion).await;
            occasion = Occasion::Periodic;
        }
    });
}

async fn run_once(product_version: &str, occasion: Occasion) {
    let now = github_api_cooldown::now_unix();
    if release_check::should_auto_check(now, product_version, occasion)
        && !github_api_cooldown::active(now)
    {
        match release_check::run_check(product_version).await {
            release_check::ReleaseCheckOutcome::Available { tag, .. } => {
                info!(target: "release_check", tag = %tag, "a newer SkillStar release is published");
            }
            release_check::ReleaseCheckOutcome::Failed { reason } => {
                debug!(target: "release_check", "release check failed: {reason}");
            }
            release_check::ReleaseCheckOutcome::RateLimited { resets_at_unix } => {
                debug!(target: "release_check", resets_at_unix, "the GitHub budget is spent; the release check waits for it to come back");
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
