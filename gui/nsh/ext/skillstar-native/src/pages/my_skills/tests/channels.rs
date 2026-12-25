//! 共享频道工作区与弹窗的无头用例（Kit 的 tests/channels_wiring.rs +
//! tests/channels_wiring/workflows.rs：真桥接线的点击回归、门控、错误呈现和滚动）。
//! 按流程拆四个文件，夹具在 [`fixtures`]。

mod fixtures;
mod flows;
mod gating;
mod members;
mod publish;
