//! Local stdio MCP for project-skill recommendation and enablement.
//!
//! Owns the process that agents launch with `skillstar mcp serve --stdio`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

pub mod apply;
pub mod approval;
pub mod cli_approve;
mod gateway;
pub mod inspect;
pub mod plan;
pub mod protocol;
pub mod ranker;
pub mod recommend;
mod stdio;

pub use approval::{ApprovalRecord, ApprovalSource};
pub use cli_approve::run_approve;
pub use plan::{
    PendingPlanOperation, PendingProjectSkillPlan, approve_project_skill_plan,
    pending_project_skill_plan,
};
pub use stdio::{is_mcp_invocation, is_mcp_serve, serve, serve_with};

#[cfg(test)]
mod mcp_stdio_tests;
#[cfg(test)]
pub(crate) mod test_support;
