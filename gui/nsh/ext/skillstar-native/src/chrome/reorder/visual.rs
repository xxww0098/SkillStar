//! 被拖的行浮起跟手、越过的行让位、松手后的弹簧落位。
//!
//! Kit 里这是自绘 `Element`（预绘制阶段平移、截图当浮影）。nsh 的布局引擎
//! 不做逐帧预绘制改写，这里用样式表达同一套位移：每行在渲染时问
//! [`super::motion::Motion`] 要 pose，落在 `.translate_x / .translate_y / .scale`
//! 上；浮起的行用 [`crate::material::Surface::Floating`] 的投影。落点线挂在
//! [`super::scroll_body`] 的行容器里，绝对定位在行框坐标系上。
//!
//! 减少动态效果时只显示静态落点线：行不位移、松手直接就位。
use nsh_core::prelude::*;

use crate::{material, motion::motion_enabled, theme::{ThemeMode, Token}};

use super::motion::Phase;

/// 一行这一帧的位移。`floating` 是被拖的行浮起（跟手、带投影、画在兄弟之上），从起拖
/// 到落位滑行走完都带着。
#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pub offset: nsh_core::geometry::Point<nsh_core::geometry::Points>,
    pub scale: f32,
    pub floating: bool,
}

impl Pose {
    fn idle() -> Self {
        Self {
            offset: Default::default(),
            scale: 1.,
            floating: false,
        }
    }
}

/// 渲染时问 [Motion] 这一行的 pose；落位动画走完时顺手清掉拖动状态。
///
/// 行此刻的框取自 [`super::area_of`]（最近一次布局报来的）。顺序刚提交、新布局还没量的
/// 那一帧例外：册子里的框还是按旧顺序排的，拿它算就是「新位置 + 旧位移」，行会先跳一下
/// 再滑回来——那一帧用 [`Motion::relaid_of`] 按新顺序重排出来的框。
pub(super) fn pose(item_id: &str, owner: usize, list: &super::List) -> Pose {
    super::with_motion_mut(|drag| {
        let Some(m) = drag else {
            return Pose::idle();
        };
        let item = super::Item {
            owner,
            list: list.clone(),
            id: item_id.to_owned(),
        };
        if !m.motion.matches(&item) {
            return Pose::idle();
        }
        let reduced = !motion_enabled();
        let dragging = m.motion.phase == Phase::Dragging;
        if !dragging && m.motion.phase != Phase::Landing {
            return Pose::idle();
        }
        if !dragging && (reduced || !m.motion.animating()) {
            // 落位走完（或减少动态效果下直接就位）：收掉拖动状态。
            *drag = None;
            return Pose::idle();
        }
        let relayouting = !dragging && m.relayout;
        let area = if relayouting {
            m.motion.relaid_of(item_id).or_else(|| super::area_of(&item))
        } else {
            super::area_of(&item).or_else(|| m.motion.slot_of(item_id))
        };
        let source = m.motion.source.id == item_id;
        if reduced {
            // 减少动态效果：行不跟手，落点线照画，松手直接就位。
            return Pose::idle();
        }
        let floating = source && m.motion.floating;
        let Some(area) = area else {
            // 这一行按下时还没挂上（拖动中途才出现的行）：没有框就谈不上位移。
            return Pose {
                floating,
                ..Pose::idle()
            };
        };
        let (offset, scale) = m.motion.pose(item_id, area);
        #[cfg(test)]
        {
            if let Ok(mut log) = super::POSE_LOG.lock() {
                log.push(super::LoggedPose {
                    owner,
                    list: list.clone(),
                    id: item_id.to_owned(),
                    area,
                    relayouting,
                    dragging,
                    center: area.center() + offset,
                    scale,
                    floating,
                });
            }
        }
        Pose {
            offset,
            scale,
            floating,
        }
    })
}

/// 落点线：拖动中在目标缝隙画一道文字色 15% 的细线，从中间展开并滑向新间隙。
/// 挂在行容器里、绝对定位在行框坐标系上。
pub(super) fn hint(mode: ThemeMode) -> Option<AnyElement> {
    let line = super::with_motion_mut(|drag| {
        let drag = drag.as_ref()?;
        if drag.motion.phase != Phase::Dragging {
            return None;
        }
        let reduced = !motion_enabled();
        drag.motion.line(reduced)
    })?;
    Some(
        view()
            .test_id("drag-hint")
            .absolute()
            .left(px(line.origin.x.0))
            .top(px(line.origin.y.0))
            .w(px(line.size.width.0))
            .h(px(line.size.height.0))
            .rounded_full()
            .bg(Token::Fg.color(mode).opacity(0.15))
            .into_element(),
    )
}

/// 被拖的行浮起的投影：压在内容之上，由 [material::Surface::Floating] 唯一定义。
pub(super) fn lift_shadow<S: Styled>(el: S, mode: ThemeMode) -> S {
    el.shadow(material::Surface::Floating.shadow(mode))
}
