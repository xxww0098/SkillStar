//! Minute-level automatic check-in wake for the GUI process.
//!
//! The switch is per account and the work is in ss-accounts
//! (`run_due_check_ins`): only the accounts that are on and whose last answer
//! has run out are asked. This task only keeps a clock alive while the desktop
//! shell is running, and emits no UI events: the outcome is the check-in row on
//! the account card, and a trace line here (D-129).

use std::time::Duration;

use tracing::{debug, warn};

/// How often the wake asks whether an account is due. Short enough that a
/// check-in is claimed within a minute of opening, and within a minute of the
/// computer waking from sleep.
const WAKE: Duration = Duration::from_secs(60);

pub fn spawn(handle: &tokio::runtime::Handle) {
    // The task needs its own handle to hand the blocking work to the pool.
    let runtime = handle.clone();
    handle.spawn(async move {
        let mut interval = tokio::time::interval(WAKE);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            run_once(&runtime).await;
        }
    });
}

async fn run_once(handle: &tokio::runtime::Handle) {
    // The account store and the provider are blocking, and the request runtime
    // cannot start on an async thread: the work goes to the blocking pool.
    match handle.spawn_blocking(ss_accounts::run_due_check_ins).await {
        // Nothing due is the ordinary minute: it stays silent, the way the
        // other wakes do when there is nothing to do.
        Ok(Ok(0)) => {}
        Ok(Ok(asked)) => debug!(target: "account_checkin", asked, "automatic check-in ran"),
        Ok(Err(error)) => {
            warn!(target: "account_checkin", "automatic check-in failed: {error}");
        }
        Err(error) => {
            warn!(
                target: "account_checkin",
                "automatic check-in task did not finish: {error}"
            );
        }
    }
}
