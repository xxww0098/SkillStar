//! Cross-cutting infrastructure for SkillStar.

pub mod error;
pub mod fs_ops;
pub mod github_api_cooldown;
pub mod github_http;
pub mod http_client;
pub mod logging;
pub mod migration;
pub mod path_env;
pub mod paths;
pub mod release_check;
pub mod release_update;
