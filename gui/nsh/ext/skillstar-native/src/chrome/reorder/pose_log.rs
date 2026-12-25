//! 测试用：渲染时问到的 pose 记在这里（无头用例量浮行、落位的数值）。记录是进程级的，
//! 按页面、列表、行挑。

use super::{Cx, List, Rect};
use nsh_core::geometry::{Point, Points};

/// 测试用：渲染时问到的每个 pose 画出来的中心（行框坐标系），按问的先后记。
#[cfg(test)]
pub(crate) static POSE_LOG: std::sync::Mutex<Vec<LoggedPose>> =
    std::sync::Mutex::new(Vec::new());

/// 测试用：一次 pose 查询——哪个页面的哪一行、哪一阶段、用的行框和画出来的中心。
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LoggedPose {
    pub owner: usize,
    pub list: List,
    pub id: String,
    /// 问 pose 时用的行框（行框坐标系）。
    pub area: Rect,
    /// 顺序刚提交、新布局还没量的那一帧。
    pub relayouting: bool,
    pub dragging: bool,
    pub center: Point<Points>,
    pub scale: f32,
    /// 这一行这一帧浮起（被拖的行：跟手到落位滑行走完）：带投影，画在兄弟之上。
    pub floating: bool,
}

/// 测试用：某个页面的标识（[`owner_of`]）——按它从 [`POSE_LOG`] 里挑出这个页面的记录。
#[cfg(test)]
pub(crate) fn page_owner<P>(cx: &Cx<P>) -> usize {
    super::owner_of(cx)
}
