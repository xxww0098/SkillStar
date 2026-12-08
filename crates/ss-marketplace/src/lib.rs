#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

mod db;
pub mod remote;
pub mod snapshot;

pub use remote::{
    MarketplaceResult, MarketplaceSkillDetails, PublisherRepo, PublisherRepoSkill, SecurityAudit,
    SkillSecurityAudit, fetch_public_github_skill_audits, may_query_install_audits,
};
pub use snapshot::{LocalFirstResult, SnapshotRuntimeConfig, SnapshotStatus, SyncStateEntry};
pub use ss_core::types::skill::{
    OfficialPublisher, Skill, SkillCategory, SkillType, extract_github_source_from_url,
};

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
mod contract_tests {
    use super::Skill;

    #[test]
    fn marketplace_skill_is_the_core_contract() {
        fn accepts_marketplace_skill(_: Skill) {}
        let _: fn(ss_core::types::Skill) = accepts_marketplace_skill;
    }
}
