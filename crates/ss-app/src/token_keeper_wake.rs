//! OAuth token keepalive wake for the GUI process (D-129: timers in ss-app).
//!
//! The work is in ss-accounts (`run_due_token_refreshes`): it only looks at
//! accounts inside the 15-minute lead window, never reads quota, and never
//! notifies. This task keeps an adaptive clock alive while the desktop shell
//! is running: one minute after a tick that attempted any account (a failed
//! attempt counts), ten minutes when nothing was due (the lead leaves five
//! minutes of slack at worst).

use std::time::Duration;

use tracing::{debug, warn};

/// Just after a tick that attempted any account (a failed attempt counts), or a
/// task-level error: look again soon.
const ACTIVE_WAKE: Duration = Duration::from_secs(60);
/// Nothing was due: an account that enters the 15-minute window right after
/// this tick is still found with five minutes to spare.
const IDLE_WAKE: Duration = Duration::from_secs(10 * 60);

pub fn spawn(handle: &tokio::runtime::Handle) {
    let runtime = handle.clone();
    handle.spawn(async move {
        let mut interval = tokio::time::interval(ACTIVE_WAKE);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let active = run_once(&runtime).await;
            interval.reset_after(if active { ACTIVE_WAKE } else { IDLE_WAKE });
        }
    });
}

/// Whether this tick touched any account: a failed attempt still needs the
/// one-minute cadence so the 15-minute per-account backoff is not rounded up to
/// a 20-minute retry when the 10-minute idle tick skips the still-backed-off row.
fn should_wake_soon(outcome: &ss_accounts::TokenKeeperOutcome) -> bool {
    outcome.attempted > 0 || outcome.refreshed > 0
}

/// Returns whether this tick found something worth waking soon for.
async fn run_once(handle: &tokio::runtime::Handle) -> bool {
    match handle
        .spawn_blocking(ss_accounts::run_due_token_refreshes)
        .await
    {
        Ok(Ok(outcome)) if !should_wake_soon(&outcome) => false,
        Ok(Ok(outcome)) => {
            debug!(
                target: "account_token_keeper",
                refreshed = outcome.refreshed,
                attempted = outcome.attempted,
                "automatic token refresh ran"
            );
            true
        }
        Ok(Err(error)) => {
            warn!(target: "account_token_keeper", "automatic token refresh failed: {error}");
            true
        }
        Err(error) => {
            warn!(target: "account_token_keeper", "automatic token refresh task did not finish: {error}");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ACTIVE_WAKE, IDLE_WAKE, should_wake_soon};

    #[test]
    fn an_idle_tick_waits_ten_minutes_and_a_working_one_comes_back_in_a_minute() {
        assert_eq!(ACTIVE_WAKE.as_secs(), 60);
        assert_eq!(IDLE_WAKE.as_secs(), 600);
        assert!(IDLE_WAKE.as_secs() < 15 * 60);
    }

    #[test]
    fn a_failed_attempt_still_comes_back_in_a_minute() {
        let failed = ss_accounts::TokenKeeperOutcome {
            refreshed: 0,
            attempted: 1,
        };
        assert!(should_wake_soon(&failed));
        assert!(!should_wake_soon(
            &ss_accounts::TokenKeeperOutcome::default()
        ));
    }
}
