//! Reusable Git operations for SkillStar.
//!
//! Provides clone, fetch, sparse-checkout, tree-hash, and shallow-fetch
//! helpers that are agnostic to the caller's application context.
//!
//! Owned by `ss-git`. `ss-skills::git::gh_manager` stays in
//! `ss-skills` because it is coupled to content/lockfile/shared_channels.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

pub mod ops;
pub mod repo_history;
pub mod transport;
mod tree;

#[cfg(test)]
mod transport_tests;

/// The one environment lock of this crate's test binary. A test holds it for
/// as long as it changes the process environment, so environment writes never
/// overlap; tests that only read the environment do not take it.
#[cfg(test)]
pub(crate) fn test_env_lock() -> &'static std::sync::Mutex<()> {
    use std::sync::{Mutex, OnceLock};
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[cfg(test)]
pub(crate) fn lock_test_env() -> std::sync::MutexGuard<'static, ()> {
    test_env_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
