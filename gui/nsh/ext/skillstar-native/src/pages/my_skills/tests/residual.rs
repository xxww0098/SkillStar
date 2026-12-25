//! my_skills 余项接线的无头用例（Kit 的 tests/my_skills_residual_wiring.rs 与
//! tests/github_auth_wiring.rs 的页面级四条）：导入链 / 发布 / 阅读器 / 描述翻译
//! 走 `MySkillsResidualActions` 假桥，GitHub 登录走 `GitHubSignInBridge` 假桥。
//! 按流程拆四个文件，夹具在 [`fixtures`]。
//!
//! 假桥的动作同步完成（没有 worker）：按压之后桥的日志和页面状态都已落定。

pub(in crate::pages::my_skills::tests) mod fixtures;

mod github;
mod imports;
mod publish;
mod reading;

