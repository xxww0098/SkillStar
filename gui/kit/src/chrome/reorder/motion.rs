//! All coordinates are in the window's untransformed layout. Only releasing
//! over a valid destination may change the order owned by the page.
use super::*;
use crate::{chrome_tokens::*, drag_order};

type Offset = Point<Pixels>;
type Rect = Bounds<Pixels>;
const SETTLE: f32 = 0.25;

#[derive(PartialEq, Eq)]
pub(super) enum Phase {
    Pending,
    Rejected,
    Scroll(Option<Pixels>),
    Dragging,
    Landing,
}

#[derive(Clone, Copy, Default)]
struct Shift {
    start: Offset,
    end: Offset,
    delay: f32,
}

fn spring(t: f32, stiffness: f32, damping: f32) -> f32 {
    if t >= SETTLE {
        return 1.;
    }
    SpringConfig::new(stiffness, damping, 1.)
        .step(
            SpringState {
                position: 0.,
                velocity: 0.,
            },
            1.,
            t.max(0.),
        )
        .position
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
    length: Pixels,
    appeared: Instant,
}

pub(super) struct Motion {
    pub source: Item,
    pub phase: Phase,
    pub press: Offset,
    pub floating: bool,
    pub image: Option<std::sync::Arc<RenderImage>>,
    slots: Vec<(String, Rect)>,
    viewport: Rect,
    window_width: Pixels,
    from: usize,
    to: Option<usize>,
    started: Instant,
    lifted: Instant,
    moved: Instant,
    pointer: Shift,
    neighbors: HashMap<String, Neighbor>,
    hint: Option<Hint>,
    // Absolute positions just before the order changes. Subtract the real
    // new layout in prepaint, including variable heights and wrapped rows.
    landing: HashMap<String, Offset>,
    scale: f32,
}

impl Global for Motion {}

impl Motion {
    pub fn press(
        source: Item,
        press: Offset,
        mut slots: Vec<(String, Rect)>,
        clip: Rect,
    ) -> Option<Self> {
        slots.sort_by_key(|(_, b)| (b.top(), b.left()));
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
        let now = Instant::now();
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
            image: None,
            floating: false,
            scale: 1.,
            neighbors: HashMap::new(),
            landing: HashMap::new(),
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

    pub fn can_start(&mut self, position: Offset) -> bool {
        if self.phase != Phase::Pending {
            return false;
        }
        let delta = position - self.press;
        if delta.y.abs() >= px(LIST_PAN_ACTIVE_OFFSET_Y) {
            return true;
        }
        if self.source.list.horizontal() {
            return delta.x.abs() >= px(LIST_PAN_ACTIVE_OFFSET_Y);
        }
        if delta.x.abs() > px(LIST_PAN_FAIL_OFFSET_X) {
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
                    delta.x.into(),
                    delta.y.into(),
                    columns as i32,
                    count,
                    dx.into(),
                    dy.into(),
                )
            }
            List::Agents if count > 1 => {
                let stride = self.slots[1].1.top() - first.top();
                drag_order::target_index_by_stride(from, delta.y.into(), stride.into(), count)
            }
            _ => {
                // Compare the moving insertion edge to centers after closing
                // the source slot, independent of live spring displacements.
                let slots = self
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(i, (_, b))| drag_order::DragSlot {
                        top: (b.top() + self.close(i).y).into(),
                        height: if i == self.from {
                            0.
                        } else {
                            b.size.height.into()
                        },
                    })
                    .collect::<Vec<_>>();
                drag_order::target_index_by_centers(&slots, from, delta.y.into())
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

    fn gap(&self, to: usize, reduced: bool) -> (Offset, Pixels) {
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

    pub fn start(&mut self, position: Offset, reduced: bool, window_width: Pixels) {
        self.window_width = window_width;
        self.phase = Phase::Dragging;
        self.floating = !reduced;
        self.lifted = Instant::now();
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
        self.moved = Instant::now();
        let target = self.target(position);
        if self.to == target && (!self.neighbors.is_empty() || reduced) {
            return;
        }
        self.to = target;
        let old = self.started.elapsed().as_secs_f32();
        self.started = Instant::now();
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
        Some(Bounds::centered_at(center, size))
    }

    fn lifted(&self) -> (Offset, f32) {
        let b = self.slots[self.from].1;
        let pop = spring(self.lifted.elapsed().as_secs_f32(), 1050., 42.);
        let hand = self.hand();
        if matches!(self.source.list, List::Grid(..)) {
            // Scale around the grabbed point, even when the first row has
            // no space above it or the card extends past a window edge.
            let scale = 1. + 0.025 * pop;
            return (hand + (b.center() - self.press) * scale, scale);
        }

        let side = if self.press.x > b.center().x { -1. } else { 1. };
        let lift = point((b.size.width * 0.23).min(px(96.)) * side, px(0.));
        let mut center = b.center() + (hand - self.press) + lift * pop;
        let scale = 1. + (LIST_LIFT - 1.) * pop;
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
            || self.neighbors.values().any(|n| t < SETTLE + n.ripple.delay)
    }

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
        self.started = Instant::now();
        self.hint = None;
        to.filter(|&i| i != self.from)
            .map(|i| (self.source.id.clone(), self.slots[i].0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::{EntityId, Item, List, Motion, Offset, Rect, point, px, size};
    use std::time::Duration;

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn gesture(list: List, from: usize, slots: &[Rect]) -> Motion {
        let item = Item {
            owner: EntityId::from(1),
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
        // The first item ends immediately after the now-leading tall row.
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
}
