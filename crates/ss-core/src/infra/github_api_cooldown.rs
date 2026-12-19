//! Shared GitHub REST budget for the anonymous chain.
//!
//! `api.github.com` allows 60 unauthenticated requests per hour per IP and
//! every consumer on this machine shares that budget. GitHub counts a request
//! even when the answer is `304 Not Modified`: an ETag cache saves bandwidth,
//! not quota. Every answer from the API says how many requests are left in
//! the current window (`x-ratelimit-remaining`, `x-ratelimit-reset`), and
//! `github_http` copies what the direct answer said into
//! `state/skills/github_api_cooldown.json`.
//!
//! Until that window ends, the reading tells the two consumers of the budget
//! what to do:
//!
//! - **Nothing left** (the cooldown): every consumer skips the API. The skill
//!   update check goes straight to its git fallback; the release check
//!   answers `RateLimited`.
//! - **A few left** ([`YIELD_BELOW`] or fewer): the skill update check stops
//!   using the API and leaves them to the release check, which needs one
//!   request a day at most and must not be starved by a check that spends
//!   twenty times as many every half hour ([D-139]).
//!
//! A rate-limit answer that carries no numbers (a 403 without headers) records
//! a conservative one-hour window instead.

use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};

use crate::infra::fs_ops::atomic_write;
use crate::infra::paths::github_api_cooldown_path;

/// Requests the skill update check leaves alone at the end of a window: the
/// release check gets them.
pub const YIELD_BELOW: u64 = 10;

/// What the window is taken to be when GitHub sends no reset with an answer
/// that says the budget is spent: one hour is the upper bound of a reset.
pub const UNSAID_WINDOW_SECS: u64 = 60 * 60;

/// What the latest direct `api.github.com` answer said about this machine's
/// anonymous budget. `remaining` is absent from files written before it was
/// recorded: such a file only says the budget was spent until `reset_unix`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Budget {
    reset_unix: u64,
    #[serde(default)]
    remaining: Option<u64>,
}

impl Budget {
    fn spent(&self) -> bool {
        self.remaining.unwrap_or(0) == 0
    }
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

fn read() -> Option<Budget> {
    let content = std::fs::read_to_string(github_api_cooldown_path()).ok()?;
    serde_json::from_str(&content).ok()
}

fn store(budget: Budget) {
    if read() == Some(budget) {
        return;
    }
    let path = github_api_cooldown_path();
    let Ok(content) = serde_json::to_string(&budget) else {
        return;
    };
    if let Err(error) = atomic_write(&path, content.as_bytes()) {
        tracing::warn!(target: "github_api_cooldown", path = %path.display(), "unable to record the GitHub API budget: {error}");
    }
}

/// The budget is spent until `reset_unix`: what a rate-limit answer means
/// when it carries no numbers.
pub fn record(reset_unix: u64) {
    store(Budget {
        reset_unix,
        remaining: Some(0),
    });
}

pub fn active(now: u64) -> bool {
    resets_at(now).is_some()
}

/// When the spent budget comes back, while it is spent.
pub fn resets_at(now: u64) -> Option<u64> {
    read()
        .filter(|budget| budget.spent() && budget.reset_unix > now)
        .map(|budget| budget.reset_unix)
}

/// Requests left in the window the latest reading describes, while that
/// window is still open.
pub fn spare(now: u64) -> Option<u64> {
    read()
        .filter(|budget| budget.reset_unix > now)
        .map(|budget| budget.remaining.unwrap_or(0))
}

/// A consumer that can wait should leave the rest of this window to one that
/// cannot.
pub fn reserved(now: u64) -> bool {
    spare(now).is_some_and(|left| left <= YIELD_BELOW)
}

/// A window that was spent to its end has closed after `since`: a check that
/// was turned away then has not answered yet.
pub fn spent_window_ended_since(since: u64, now: u64) -> bool {
    read().is_some_and(|budget| {
        budget.spent() && budget.reset_unix > since && budget.reset_unix <= now
    })
}

/// Copy what a direct `api.github.com` answer said about the anonymous
/// budget. An answer that sends no numbers says nothing. One that says the
/// budget is spent without naming the window gets the conservative one.
pub fn observe(headers: &HeaderMap, now: u64) {
    let Some(remaining) = header_u64(headers, "x-ratelimit-remaining") else {
        return;
    };
    match header_u64(headers, "x-ratelimit-reset").filter(|reset| *reset > now) {
        Some(reset_unix) => store(Budget {
            reset_unix,
            remaining: Some(remaining),
        }),
        None if remaining == 0 => record(now + UNSAID_WINDOW_SECS),
        None => {}
    }
}

fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue};

    /// Serializes env mutation and keeps `SKILLSTAR_DATA_DIR` pointed at a
    /// temp dir for the test's duration, restoring the previous value after.
    struct Sandbox {
        _temp: tempfile::TempDir,
        _guard: std::sync::MutexGuard<'static, ()>,
        previous: Option<std::ffi::OsString>,
    }

    impl Sandbox {
        fn new() -> Self {
            let guard = crate::config::test_env_lock()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let temp = tempfile::TempDir::new().unwrap();
            let previous = std::env::var_os("SKILLSTAR_DATA_DIR");
            // SAFETY: test code; the test env lock is held, so environment writes are serialised.
            unsafe {
                std::env::set_var("SKILLSTAR_DATA_DIR", temp.path());
            }
            Self {
                _temp: temp,
                _guard: guard,
                previous,
            }
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            match self.previous.take() {
                // SAFETY: test code; the test env lock is held, so environment writes are serialised.
                Some(value) => unsafe { std::env::set_var("SKILLSTAR_DATA_DIR", value) },
                // SAFETY: test code; the test env lock is held, so environment writes are serialised.
                None => unsafe { std::env::remove_var("SKILLSTAR_DATA_DIR") },
            }
        }
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(*name, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn record_then_wait_out_the_cooldown() {
        let _sandbox = Sandbox::new();
        record(1_000);
        assert!(active(999));
        assert_eq!(resets_at(999), Some(1_000));
        assert!(!active(1_000));
    }

    #[test]
    fn missing_file_is_not_active() {
        let _sandbox = Sandbox::new();
        assert!(!active(0));
        assert_eq!(spare(0), None);
        assert!(!reserved(0));
    }

    /// A file written before the budget was recorded only says "spent until".
    #[test]
    fn an_older_file_without_a_reading_still_cools_down() {
        let _sandbox = Sandbox::new();
        let path = github_api_cooldown_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"reset_unix":5000}"#).unwrap();
        assert!(active(4_999));
        assert_eq!(spare(4_999), Some(0));
        assert!(!active(5_000));
        assert!(spent_window_ended_since(1, 5_000));
    }

    /// GitHub's answer is copied as it came: the cooldown is exactly as long
    /// as the window GitHub named, not an hour from here.
    #[test]
    fn observe_keeps_what_the_answer_said() {
        let _sandbox = Sandbox::new();
        let now = 10_000;
        observe(
            &headers(&[
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", &(now + 120).to_string()),
            ]),
            now,
        );
        assert!(active(now));
        assert_eq!(resets_at(now), Some(now + 120));
        assert_eq!(spare(now), Some(0));

        observe(
            &headers(&[
                ("x-ratelimit-remaining", "31"),
                ("x-ratelimit-reset", &(now + 3600).to_string()),
            ]),
            now,
        );
        assert!(!active(now));
        assert_eq!(spare(now), Some(31));
        assert!(!reserved(now));
        assert!(!spent_window_ended_since(0, now + 3601));
    }

    /// Spent without a reset: the conservative hour. No numbers at all, or a
    /// reset that already passed: nothing is learned.
    #[test]
    fn observe_falls_back_or_stays_quiet() {
        let _sandbox = Sandbox::new();
        let now = 10_000;
        observe(&headers(&[("x-ratelimit-remaining", "0")]), now);
        assert_eq!(resets_at(now), Some(now + UNSAID_WINDOW_SECS));

        observe(&headers(&[("cache-control", "no-cache")]), now);
        assert_eq!(resets_at(now), Some(now + UNSAID_WINDOW_SECS));

        observe(
            &headers(&[
                ("x-ratelimit-remaining", "40"),
                ("x-ratelimit-reset", "9000"),
            ]),
            now,
        );
        assert_eq!(spare(now), Some(0));
    }

    /// The reserve is what separates "leave the rest to the release check"
    /// from "go ahead".
    #[test]
    fn the_last_requests_of_a_window_are_reserved() {
        let _sandbox = Sandbox::new();
        let now = 10_000;
        for (left, reserved_now) in [(11, false), (10, true), (1, true)] {
            observe(
                &headers(&[
                    ("x-ratelimit-remaining", &left.to_string()),
                    ("x-ratelimit-reset", &(now + 600).to_string()),
                ]),
                now,
            );
            assert_eq!(reserved(now), reserved_now, "{left} left");
            assert!(!active(now), "{left} left is not the cooldown");
        }
        // The window the reading described is over: nothing is reserved.
        assert!(!reserved(now + 601));
        assert_eq!(spare(now + 601), None);
    }

    /// A window spent to its end re-opens the check only once.
    #[test]
    fn a_spent_window_counts_only_after_it_ends() {
        let _sandbox = Sandbox::new();
        record(5_000);
        assert!(!spent_window_ended_since(1, 4_999), "still cooling down");
        assert!(!spent_window_ended_since(5_001, 9_000), "checked after it");
        assert!(spent_window_ended_since(1, 9_000));
    }
}
