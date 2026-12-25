//! 拖动的位移与落位（纯逻辑，迁自原 Kit 的 `chrome/reorder/motion.rs`）。
//!
//! 所有坐标都在一次布局的同一参照系里（各行框由 `on_layout` 记下的那个）：
//! 指针位移是平移不变的，驱动方用「按下锚点 + 手指位移」合成位置喂进来。
//! 只有松开在有效落点上才允许改变页面拥有的顺序。
use super::{Item, List};
use crate::drag_order;
use nsh_core::geometry::{point, px, size, Bounds, Point, Points};

type Offset = Point<Points>;
type Rect = Bounds<Points>;
const SETTLE: f32 = 0.25;

#[derive(PartialEq, Eq)]
pub(super) enum Phase {
    Pending,
    Rejected,
    Scroll(Option<Points>),
    Dragging,
    Landing,
}

#[derive(Clone, Copy, Default)]
struct Shift {
    start: Offset,
    end: Offset,
    delay: f32,
}

/// 0 → 1 的阻尼弹簧（与 Kit 同一组数值，见 docs/features/frontend 的落位约定）。
/// Kit 用 GPUI 的数值步进，这里用 nsh 的解析解；0.25 秒即认定落定。
fn spring(t: f32, stiffness: f32, damping: f32) -> f32 {
    if t >= SETTLE {
        return 1.;
    }
    nsh_core::element::Spring {
        stiffness,
        damping,
        mass: 1.,
        ..nsh_core::element::Spring::default()
    }
    .progress(t.max(0.) * 1000.)
}

impl Shift {
    fn at(self, elapsed: f32) -> Offset {
        self.start + (self.end - self.start) * spring(elapsed - self.delay, 900., 49.)
    }
}

#[derive(Default)]
struct Neighbor {
    close: Offset,
    ripple: Shift,
}

impl Neighbor {
    fn at(&self, lifted: f32, elapsed: f32) -> Offset {
        self.close * spring(lifted, 900., 49.) + self.ripple.at(elapsed)
    }
}

struct Hint {
    center: Shift,
    length: Points,
    appeared: std::time::Instant,
}

pub(super) struct Motion {
    pub source: Item,
    pub phase: Phase,
    pub press: Offset,
    pub floating: bool,
    slots: Vec<(String, Rect)>,
    viewport: Rect,
    window_width: Points,
    from: usize,
    to: Option<usize>,
    started: std::time::Instant,
    lifted: std::time::Instant,
    moved: std::time::Instant,
    pointer: Shift,
    neighbors: std::collections::HashMap<String, Neighbor>,
    hint: Option<Hint>,
    // 顺序改变前一刻的绝对位置。落位位移减去真实的新布局（含变高行与换行）。
    landing: std::collections::HashMap<String, Offset>,
    /// 顺序一提交、新布局还没量的那一帧用的行框：按新顺序把 [`Self::slots`] 重排一遍
    /// （[`relaid`]）。行容器量完新布局（[`super::rows_laid_out`]）就不用它了。
    relaid: Option<std::collections::HashMap<String, Rect>>,
    scale: f32,
}

/// 按下时记的行框按「`from` 落到 `to` 的槽位」重排：竖排的列表逐行往下叠（各留各的高，
/// 缝取头两行之间的）；会换行的网格按首行的张数排，行高取原来每一行里最高的那张——和真实
/// 布局差得出的只有「换行后各行最高的那张变了」这一种，也只差在落位的头一帧。
fn relaid(
    slots: &[(String, Rect)],
    from: usize,
    to: usize,
    horizontal: bool,
) -> std::collections::HashMap<String, Rect> {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    let moved = if from < order.len() { order.remove(from) } else { return Default::default() };
    order.insert(to.min(order.len()), moved);
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    let mut out = std::collections::HashMap::new();
    if horizontal {
        let Some((_, first)) = slots.first() else { return out };
        let per_line = slots
            .iter()
            .filter(|(_, b)| near(b.top().0, first.top().0))
            .count()
            .max(1);
        // 每一行的顶和它里面最高的那张（slots 先上后左，逐行走过来就是按行分的）。
        let mut lines: Vec<(f32, f32)> = Vec::new();
        for (_, b) in slots {
            match lines.last_mut() {
                Some(last) if near(last.0, b.top().0) => last.1 = last.1.max(b.size.height.0),
                _ => lines.push((b.top().0, b.size.height.0)),
            }
        }
        let gap_x = slots
            .windows(2)
            .find(|pair| near(pair[0].1.top().0, pair[1].1.top().0))
            .map_or(0., |pair| (pair[1].1.left().0 - pair[0].1.right().0).max(0.));
        let gap_y = lines
            .get(1)
            .map_or(0., |second| (second.0 - lines[0].0 - lines[0].1).max(0.));
        for (k, &i) in order.iter().enumerate() {
            let line = k / per_line;
            let mut x = first.left().0;
            for &j in &order[line * per_line..k] {
                x += slots[j].1.size.width.0 + gap_x;
            }
            let y = lines[0].0
                + lines
                    .iter()
                    .take(line)
                    .map(|(_, height)| height + gap_y)
                    .sum::<f32>();
            out.insert(
                slots[i].0.clone(),
                Bounds::new(point(px(x), px(y)), slots[i].1.size),
            );
        }
    } else {
        let Some((_, first)) = slots.first() else { return out };
        let gap = slots
            .get(1)
            .map_or(0., |(_, b)| (b.top().0 - first.bottom().0).max(0.));
        let mut y = first.top().0;
        for &i in &order {
            let b = slots[i].1;
            out.insert(
                slots[i].0.clone(),
                Bounds::new(point(b.left(), px(y)), b.size),
            );
            y += b.size.height.0 + gap;
        }
    }
    out
}

impl Motion {
    pub fn press(
        source: Item,
        press: Offset,
        mut slots: Vec<(String, Rect)>,
        clip: Rect,
    ) -> Option<Self> {
        // 先上后左（`Points` 没有 Ord，f32 用全序比较）。
        slots.sort_by(|(_, a), (_, b)| {
            a.top().0
                .total_cmp(&b.top().0)
                .then(a.left().0.total_cmp(&b.left().0))
        });
        let from = slots.iter().position(|(id, _)| id == &source.id)?;
        let area = slots[from].1;
        let viewport = slots
            .iter()
            .fold(area, |a, (_, b)| a.union(b))
            .intersect(&clip);
        let outside = source.list.header_only() && press.y - area.top() > px(34.);
        let phase = if !outside {
            Phase::Pending
        } else if source.list == List::Groups {
            Phase::Scroll(None)
        } else {
            Phase::Rejected
        };
        let now = std::time::Instant::now();
        Some(Self {
            source,
            press,
            slots,
            viewport,
            window_width: clip.right(),
            from,
            phase,
            started: now,
            lifted: now,
            moved: now,
            to: None,
            hint: None,
            floating: false,
            scale: 1.,
            neighbors: std::collections::HashMap::new(),
            landing: std::collections::HashMap::new(),
            relaid: None,
            pointer: Shift {
                start: press,
                end: press,
                delay: 0.,
            },
        })
    }

    pub fn matches(&self, item: &Item) -> bool {
        self.source.owner == item.owner && self.source.list == item.list
    }

    /// 按下时记下的某一行的框（行框坐标系）。
    pub(super) fn slot_of(&self, id: &str) -> Option<Rect> {
        self.slots
            .iter()
            .find(|(slot, _)| slot == id)
            .map(|(_, area)| *area)
    }

    /// 顺序刚提交、新布局还没量的那一帧，某一行将会在的框（行框坐标系，[`relaid`]）。
    pub(super) fn relaid_of(&self, id: &str) -> Option<Rect> {
        self.relaid.as_ref()?.get(id).copied()
    }

    /// 按下点的纵坐标（行框坐标系）：按住正文滚面板时，手指的位移从这里算。
    pub fn press_y(&self) -> Points {
        self.press.y
    }

    /// 按住组卡的额度正文（[`Phase::Scroll`]）拖过起拖的距离：接下手势去滚面板，
    /// 行本身不浮起、不挪位。
    pub fn can_scroll(&self, position: Offset) -> bool {
        matches!(self.phase, Phase::Scroll(_))
            && (position - self.press).y.abs() >= px(crate::chrome_tokens::LIST_PAN_ACTIVE_OFFSET_Y)
    }

    pub fn can_start(&mut self, position: Offset) -> bool {
        if self.phase != Phase::Pending {
            return false;
        }
        let delta = position - self.press;
        if delta.y.abs() >= px(crate::chrome_tokens::LIST_PAN_ACTIVE_OFFSET_Y) {
            return true;
        }
        if self.source.list.horizontal() {
            return delta.x.abs() >= px(crate::chrome_tokens::LIST_PAN_ACTIVE_OFFSET_Y);
        }
        if delta.x.abs() > px(crate::chrome_tokens::LIST_PAN_FAIL_OFFSET_X) {
            self.phase = Phase::Rejected;
        }
        false
    }

    fn target(&self, position: Offset) -> Option<usize> {
        if !self.viewport.contains(&position) {
            return None;
        }
        let delta = position - self.press;
        let count = self.slots.len() as i32;
        let from = self.from as i32;
        let first = self.slots[0].1;
        let at = match self.source.list {
            List::Grid(_, columns) if columns > 1 => {
                let dx = self
                    .slots
                    .get(1)
                    .map_or(first.size.width, |(_, b)| b.left() - first.left());
                let dy = self
                    .slots
                    .get(columns)
                    .map_or(first.size.height, |(_, b)| b.top() - first.top());
                drag_order::grid_target_index(
                    from,
                    delta.x.0,
                    delta.y.0,
                    columns as i32,
                    count,
                    dx.0,
                    dy.0,
                )
            }
            List::Agents if count > 1 => {
                let stride = self.slots[1].1.top() - first.top();
                drag_order::target_index_by_stride(from, delta.y.0, stride.0, count)
            }
            _ => {
                // 拖动的插入边与收拢后各槽中心比较，不随实时弹簧位移抖动。
                let slots = self
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(i, (_, b))| drag_order::DragSlot {
                        top: b.top().0 + self.close(i).y.0,
                        height: if i == self.from {
                            0.
                        } else {
                            b.size.height.0
                        },
                    })
                    .collect::<Vec<_>>();
                drag_order::target_index_by_centers(&slots, from, delta.y.0)
            }
        };
        Some(at as usize)
    }

    fn close(&self, i: usize) -> Offset {
        if i <= self.from {
            return Offset::default();
        }
        if self.source.list.horizontal() {
            return self.slots[i - 1].1.origin - self.slots[i].1.origin;
        }
        let stride = self.slots[self.from + 1].1.top() - self.slots[self.from].1.top();
        point(px(0.), -stride)
    }

    fn gap(&self, to: usize, reduced: bool) -> (Offset, Points) {
        let b = self.slots[to].1;
        let after = reduced && to > self.from;
        if self.source.list.horizontal() {
            let gutter = self.slots[1].1.left() - self.slots[0].1.right();
            let x = if after {
                b.right() + gutter * 0.5
            } else {
                b.left() - gutter * 0.5
            };
            (
                point(
                    x.max(self.viewport.left() + px(1.))
                        .min(self.viewport.right() - px(1.)),
                    b.center().y,
                ),
                b.size.height * 0.86,
            )
        } else {
            let gutter = self.slots[1].1.top() - self.slots[0].1.bottom();
            let y = if after {
                b.bottom() + gutter * 0.5
            } else if to > self.from {
                b.bottom() + self.close(to).y + gutter * 0.5
            } else {
                b.top() - gutter * 0.5
            };
            (
                point(
                    b.center().x,
                    y.max(self.viewport.top() + px(1.))
                        .min(self.viewport.bottom() - px(1.)),
                ),
                b.size.width * 0.96,
            )
        }
    }

    pub fn start(&mut self, position: Offset, reduced: bool, window_width: Points) {
        self.window_width = window_width;
        self.phase = Phase::Dragging;
        self.floating = !reduced;
        self.lifted = std::time::Instant::now();
        self.pointer.start = position;
        self.pointer.end = position;
        self.update_target(position, reduced);
    }

    fn hand(&self) -> Offset {
        let t = self.moved.elapsed().as_secs_f32();
        self.pointer.end + (self.pointer.start - self.pointer.end) * (-t / 0.018).exp()
    }

    pub fn update_target(&mut self, position: Offset, reduced: bool) {
        self.pointer.start = self.hand();
        self.pointer.end = position;
        self.moved = std::time::Instant::now();
        let target = self.target(position);
        if self.to == target && (!self.neighbors.is_empty() || reduced) {
            return;
        }
        self.to = target;
        let old = self.started.elapsed().as_secs_f32();
        self.started = std::time::Instant::now();
        let gap = target.filter(|&at| at != self.from);
        self.hint = gap.map(|to| {
            let (end, length) = self.gap(to, reduced);
            let previous = self.hint.as_ref().filter(|_| !reduced);
            Hint {
                center: Shift {
                    start: previous.map_or(end, |h| h.center.at(old)),
                    end,
                    delay: 0.,
                },
                appeared: previous.map_or(self.started, |h| h.appeared),
                length,
            }
        });
        if reduced {
            return;
        }
        for (i, (id, _)) in self.slots.iter().enumerate() {
            if i == self.from {
                continue;
            }
            let close = self.close(i);
            let compact = i - usize::from(i > self.from);
            let horizontal = self.source.list.horizontal();
            let amplitude = if self.source.list == List::Agents {
                10.
            } else {
                8.
            };
            let (distance, delay) =
                gap.map_or((0., 0.), |at| drag_order::ripple(compact, at, amplitude));
            let end = if horizontal {
                point(px(distance), px(0.))
            } else {
                point(px(0.), px(distance))
            };
            let neighbor = self.neighbors.entry(id.clone()).or_default();
            neighbor.close = close;
            neighbor.ripple = Shift {
                start: neighbor.ripple.at(old),
                end,
                delay,
            };
        }
    }

    pub fn line(&self, reduced: bool) -> Option<Rect> {
        let hint = self.hint.as_ref()?;
        let center = hint.center.at(self.started.elapsed().as_secs_f32());
        let grow = if reduced {
            1.
        } else {
            let t = (hint.appeared.elapsed().as_secs_f32() / 0.135).min(1.);
            1. - (1. - t).powi(3)
        };
        let length = hint.length * grow;
        let size = if self.source.list.horizontal() {
            size(px(1.5), length)
        } else {
            size(length, px(1.5))
        };
        Some(Rect::centered_at(center, size))
    }

    fn lifted(&self) -> (Offset, f32) {
        let b = self.slots[self.from].1;
        let pop = spring(self.lifted.elapsed().as_secs_f32(), 1050., 42.);
        let hand = self.hand();
        if matches!(self.source.list, List::Grid(..)) {
            // 围绕抓住的点缩放：首行上方没有空隙、卡片探出窗口边也照旧。
            let scale = 1. + 0.025 * pop;
            return (hand + (b.center() - self.press) * scale, scale);
        }

        let side = if self.press.x > b.center().x { -1. } else { 1. };
        let lift = point((b.size.width * 0.23).min(px(96.)) * side, px(0.));
        let mut center = b.center() + (hand - self.press) + lift * pop;
        let scale = 1. + (crate::chrome_tokens::LIST_LIFT - 1.) * pop;
        let inset = b.size.width * (scale * 0.5) + px(4.);
        center.x = center.x.min(self.window_width - inset).max(inset);
        (center, scale)
    }

    pub fn pose(&self, id: &str, area: Rect) -> (Offset, f32) {
        let t = self.started.elapsed().as_secs_f32();
        if self.phase == Phase::Landing {
            let remaining = 1. - spring(t, 900., 49.);
            let delta = self.landing.get(id).copied().unwrap_or(area.center()) - area.center();
            let scale = if self.source.id == id { self.scale } else { 1. };
            return (delta * remaining, 1. + (scale - 1.) * remaining);
        }
        if self.source.id == id {
            let (center, scale) = self.lifted();
            return (center - area.center(), scale);
        }
        (
            self.neighbors.get(id).map_or_else(Offset::default, |n| {
                n.at(self.lifted.elapsed().as_secs_f32(), t)
            }),
            1.,
        )
    }

    pub fn animating(&self) -> bool {
        let t = self.started.elapsed().as_secs_f32();
        if self.phase == Phase::Landing {
            return t < SETTLE;
        }
        self.moved.elapsed().as_secs_f32() < 0.16
            || t < SETTLE
            || self
                .neighbors
                .values()
                .any(|n| t < SETTLE + n.ripple.delay)
    }

    /// 键盘调序：`key` 是 "up" / "down" / "left" / "right"（由调用方从方向键映射）。
    pub fn keyboard(&mut self, key: &str) -> Option<(String, String)> {
        let columns = match self.source.list {
            List::Grid(_, n) => n.max(1),
            _ => 1,
        };
        let at = self.from;
        let to = match key {
            "up" => at.checked_sub(columns)?,
            "down" if at / columns < (self.slots.len() - 1) / columns => {
                (at + columns).min(self.slots.len() - 1)
            }
            "left" if columns > 1 => at.checked_sub(1)?,
            "right" if columns > 1 => at + 1,
            _ => return None,
        };
        self.slots.get(to)?;
        self.land(Some(to))
    }

    pub fn finish(&mut self, position: Option<Offset>) -> Option<(String, String)> {
        self.land(position.and_then(|p| self.target(p)))
    }

    fn land(&mut self, to: Option<usize>) -> Option<(String, String)> {
        for (id, b) in &self.slots {
            let offset = if self.phase == Phase::Dragging {
                let (delta, scale) = self.pose(id, *b);
                if id == &self.source.id {
                    self.scale = scale;
                }
                delta
            } else {
                Offset::default()
            };
            self.landing.insert(id.clone(), b.center() + offset);
        }
        self.phase = Phase::Landing;
        self.started = std::time::Instant::now();
        self.hint = None;
        self.relaid = to.map(|to| relaid(&self.slots, self.from, to, self.source.list.horizontal()));
        to.filter(|&i| i != self.from)
            .map(|i| (self.source.id.clone(), self.slots[i].0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Item, List, Motion, Offset, Rect, relaid};
    use nsh_core::geometry::{point, px, size};
    use std::time::Duration;

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn gesture(list: List, from: usize, slots: &[Rect]) -> Motion {
        let item = Item {
            owner: 1,
            list,
            id: from.to_string(),
        };
        Motion::press(
            item,
            slots[from].origin + point(px(10.), px(14.)),
            slots
                .iter()
                .enumerate()
                .map(|(i, b)| (i.to_string(), *b))
                .collect(),
            bounds(0., 0., 1000., 800.),
        )
        .unwrap()
    }

    #[test]
    fn ripple_starts_at_both_edges_and_settles_with_little_overshoot() {
        let rows = (0..7)
            .map(|i| bounds(0., 36. * i as f32, 180., 32.))
            .collect::<Vec<_>>();
        let mut m = gesture(List::Agents, 0, &rows);
        m.start(rows[3].center(), false, px(1000.));
        let shift = |i: &str| m.neighbors[i].ripple;
        assert_eq!(shift("3").end.y, px(-10.));
        assert_eq!(shift("4").end.y, px(10.));
        assert_eq!(shift("2").end.y, px(-7.));
        assert_eq!(shift("5").end.y, px(7.));
        assert_eq!(shift("6").delay, 0.048);
        assert_eq!(shift("2").at(0.023).y, px(0.));
        assert!(shift("3").at(0.023).y < px(0.));
        assert!(shift("2").at(0.028).y < px(0.));
        for i in 0..250 {
            assert!(shift("4").at(i as f32 / 1000.).y <= px(10.2));
        }
        assert_eq!(shift("4").at(0.25).y, px(10.));
        assert_eq!(m.neighbors["6"].close.y, px(-36.));
    }

    #[test]
    fn variable_heights_reverse_from_current_position_and_land_on_new_layout() {
        let rows = [
            bounds(0., 0., 300., 100.),
            bounds(0., 107., 300., 200.),
            bounds(0., 314., 300., 80.),
        ];
        let mut m = gesture(List::Groups, 0, &rows);
        let dragged = m.press + point(px(8.), px(162.));
        m.start(dragged, false, px(1000.));
        assert_eq!(m.neighbors["1"].close.y, px(-107.));
        assert_eq!(m.neighbors["1"].ripple.end.y, px(-8.));
        assert_eq!(m.neighbors["2"].ripple.end.y, px(8.));
        m.started -= Duration::from_millis(70);
        m.lifted -= Duration::from_millis(300);
        let old = m.pose("1", rows[1]).0.y;
        m.update_target(m.press, false);
        assert!(m.line(false).is_none());
        assert!((m.pose("1", rows[1]).0.y - old).abs() < px(1.));
        assert_eq!(m.lifted().1, 0.9);
        assert_eq!(m.finish(Some(dragged)), Some(("0".into(), "1".into())));
        // 高行在前之后，第一项立刻落在它后面。
        let new_area = bounds(0., 207., 300., 100.);
        let expected = m.landing["0"].y - new_area.center().y;
        assert!((m.pose("0", new_area).0.y - expected).abs() < px(1.));
        m.started -= Duration::from_millis(300);
        assert_eq!(m.pose("0", new_area), (Offset::default(), 1.));
        assert_eq!(
            m.pose("1", bounds(0., 0., 300., 200.)),
            (Offset::default(), 1.)
        );
    }

    #[test]
    fn grid_preview_keeps_the_grab_point_even_in_the_first_row() {
        let card = bounds(196., 84., 336., 174.);
        for columns in [1, 2] {
            for x in [6., 260.] {
                let mut m = gesture(List::Grid("test".into(), columns), 0, &[card]);
                m.press = card.origin + point(px(x), px(14.));
                let pointer = m.press + point(px(16.), px(8.));
                m.start(pointer, false, px(1000.));
                m.lifted -= Duration::from_millis(300);
                let (offset, scale) = m.pose("0", card);
                let grab = card.center() + offset + (m.press - card.center()) * scale;
                assert!((grab.x - pointer.x).abs() < px(0.01));
                assert!((grab.y - pointer.y).abs() < px(0.01));
                assert!((1.0..1.05).contains(&scale));
            }
        }
    }

    #[test]
    fn grid_line_glides_between_gaps_and_cancellation_does_not_commit() {
        let slots = (0..5)
            .map(|i| {
                bounds(
                    10. + (i % 3) as f32 * 310.,
                    84. + (i / 3) as f32 * 180.,
                    300.,
                    170.,
                )
            })
            .collect::<Vec<_>>();
        let list = List::Grid("test".into(), 3);
        let mut m = gesture(list.clone(), 0, &slots);
        let p = m.press + point(px(310.), px(0.));
        m.start(p, false, px(1000.));
        m.lifted -= Duration::from_millis(300);
        let hint = m.hint.as_mut().unwrap();
        hint.appeared -= Duration::from_millis(150);
        let first = m.line(false).unwrap();
        assert_eq!(first.size.width, px(1.5));
        assert_eq!(first.center().x, px(315.));
        assert_eq!(m.neighbors["3"].close, slots[2].origin - slots[3].origin);
        m.update_target(p + point(px(310.), px(0.)), false);
        let next = m.hint.as_ref().unwrap();
        assert_eq!(next.center.start, first.center());
        assert_eq!(next.center.end.x, px(625.));
        assert_eq!(m.finish(Some(point(px(15.), px(60.)))), None);
        assert!(m.line(false).is_none());
        assert!(m.animating());
        let mut keyboard = gesture(list, 2, &slots);
        assert_eq!(keyboard.keyboard("down"), Some(("2".into(), "4".into())));
    }

    /// 竖排、各留各的高、留缝：按「from 落到 to」重排出来的框和真实布局一样。
    #[test]
    fn relaid_columns_stack_each_row_at_its_own_height() {
        let slots: Vec<(String, Rect)> = [
            bounds(0., 10., 300., 40.),
            bounds(0., 56., 300., 62.),
            bounds(0., 124., 300., 30.),
            bounds(0., 160., 300., 48.),
        ]
        .into_iter()
        .enumerate()
            .map(|(i, area)| (((b'a' + i as u8) as char).to_string(), area))
        .collect();
        // 头两行之间的缝是 6。
        let out = relaid(&slots, 0, 3, false);
        let at = |frames: &std::collections::HashMap<String, Rect>, id: &str| {
            frames.get(id).copied()
        };
        assert_eq!(at(&out, "b"), Some(bounds(0., 10., 300., 62.)));
        assert_eq!(at(&out, "c"), Some(bounds(0., 78., 300., 30.)));
        assert_eq!(at(&out, "d"), Some(bounds(0., 114., 300., 48.)));
        assert_eq!(at(&out, "a"), Some(bounds(0., 168., 300., 40.)));
        // 反过来：最后一行落到最前面。
        let back = relaid(&slots, 3, 0, false);
        assert_eq!(at(&back, "d"), Some(bounds(0., 10., 300., 48.)));
        assert_eq!(at(&back, "a"), Some(bounds(0., 64., 300., 40.)));
        assert_eq!(at(&back, "b"), Some(bounds(0., 110., 300., 62.)));
        assert_eq!(at(&back, "c"), Some(bounds(0., 178., 300., 30.)));
    }

    /// 会换行的网格（三列、末排短）：按首行的张数重排，行高取原来每一行里最高的那张。
    #[test]
    fn relaid_grid_wraps_by_the_first_line() {
        let (w, h, gap) = (336., 174., 12.);
        let slots: Vec<(String, Rect)> = ["a", "b", "c", "d", "e"]
            .iter()
            .enumerate()
            .map(|(i, id)| {
                (
                    (*id).to_string(),
                    bounds(
                        (i % 3) as f32 * (w + gap),
                        (i / 3) as f32 * (h + gap),
                        w,
                        h,
                    ),
                )
            })
            .collect();
        let out = relaid(&slots, 0, 4, true);
        let at = |id: &str| out.get(id).copied();
        assert_eq!(at("b"), Some(bounds(0., 0., w, h)));
        assert_eq!(at("c"), Some(bounds(w + gap, 0., w, h)));
        assert_eq!(at("d"), Some(bounds(2. * (w + gap), 0., w, h)));
        assert_eq!(at("e"), Some(bounds(0., h + gap, w, h)));
        assert_eq!(at("a"), Some(bounds(w + gap, h + gap, w, h)));
        // 越界的落点按末尾算，不崩：c 落到最后（下一排的第二格）。
        let clamped = relaid(&slots, 2, 99, true);
        assert_eq!(clamped.len(), 5);
        assert_eq!(clamped.get("c").copied(), Some(bounds(w + gap, h + gap, w, h)));
    }
}
