//! Backend-owned user configuration for SkillStar.

pub mod github_health;
pub mod mcp_router;
pub mod github_mirror;
pub mod github_rewrite;
pub mod network_doctor;
pub mod proxy;
pub mod skill_updates;

/// The one environment lock of this crate's test binary. A test holds it for
/// as long as it changes the process environment, so environment writes never
/// overlap; tests that only read the environment do not take it.
#[cfg(test)]
pub(crate) fn test_env_lock() -> &'static std::sync::Mutex<()> {
    use std::sync::{Mutex, OnceLock};

    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}
