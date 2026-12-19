#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

pub mod bootstrap;
mod install_audit;
mod channel_facade;
pub mod channel_ops;
mod mcp_router;
mod channel_wake;
mod checkin_wake;
mod token_keeper_wake;
pub mod cli;
pub mod project_skill_approval;
mod release_check_wake;
mod skill_wake;
pub mod storage_maintenance;
#[cfg(test)]
pub(crate) mod test_support;
