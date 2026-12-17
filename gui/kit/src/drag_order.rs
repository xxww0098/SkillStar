//! 拖动排序的纯几何。
//! 落点、让位、行程都是纯计算，侧栏/卡片/列表/设置行共用。

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragSlot {
    pub top: f32,
    pub height: f32,
}

/// 把 from 的一项挪到 to（松开时的槽位，不是「插到它前面」）。
pub fn move_item<T: Clone>(items: &[T], from: i32, to: i32) -> Vec<T> {
    let len = items.len() as i32;
    if from == to || from < 0 || to < 0 || from >= len || to >= len {
        return items.to_vec();
    }
    let mut next = items.to_vec();
    let item = next.remove(from as usize);
    next.insert(to as usize, item);
    next
}

fn js_round(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}

/// 等高行：手指位移除以行距，四舍五入后夹在列表里。
pub fn target_index_by_stride(from: i32, dy: f32, stride: f32, count: i32) -> i32 {
    if count <= 1 || stride <= 0.0 {
        return from.max(0);
    }
    let next = js_round(from as f32 + dy / stride);
    next.clamp(0, count - 1)
}

/// 不等高卡片：拖动项的中心越过谁的中心，谁就让位。
pub fn target_index_by_centers(slots: &[DragSlot], from: i32, dy: f32) -> i32 {
    let Some(origin) = slots.get(from as usize) else {
        return from;
    };
    if slots.len() <= 1 {
        return from;
    }
    let center = origin.top + origin.height / 2.0 + dy;
    let mut target = 0i32;
    for (i, slot) in slots.iter().enumerate() {
        if i as i32 == from {
            continue;
        }
        let mid = slot.top + slot.height / 2.0;
        if mid < center {
            target += 1;
        }
    }
    target.clamp(0, slots.len() as i32 - 1)
}

/// from 落到 to 时布局顶边移动多少（经过别人的高度加间距，不含自己）。
pub fn slot_travel(heights: &[f32], from: i32, to: i32, gap: f32) -> f32 {
    let len = heights.len() as i32;
    if from == to || from < 0 || to < 0 || from >= len || to >= len {
        return 0.0;
    }
    let mut dy = 0.0;
    if from < to {
        let mut i = from + 1;
        while i <= to {
            dy += heights[i as usize] + gap;
            i += 1;
        }
    } else {
        let mut i = from - 1;
        while i >= to {
            dy -= heights[i as usize] + gap;
            i -= 1;
        }
    }
    dy
}

/// 被挤开的行让出的位移；拖着的那行自己跟手给 0。
pub fn neighbor_shift(index: i32, from: i32, target: i32, span: f32) -> f32 {
    if index == from || span == 0.0 || from == target {
        return 0.0;
    }
    if from < target && index > from && index <= target {
        return -span;
    }
    if from > target && index >= target && index < from {
        return span;
    }
    0.0
}

/// 压紧后的序号和插入缝隙都从零起算。返回带方向的位移和延迟秒数。
pub(crate) fn ripple(index: usize, gap: usize, amplitude: f32) -> (f32, f32) {
    let (direction, n) = if index < gap {
        (-1., gap - index - 1)
    } else {
        (1., index - gap)
    };
    (
        direction * amplitude * 0.7_f32.powi(n as i32),
        0.024 * n as f32,
    )
}

/// 按 ids 顺序把实测高度累加成槽位；没量到（或 <=0）按 fallback。
pub fn cumulative_slots(
    ids: &[&str],
    heights: &std::collections::HashMap<String, f32>,
    fallback_height: f32,
    gap: f32,
) -> Vec<DragSlot> {
    let mut slots = Vec::new();
    let mut top = 0.0;
    for id in ids {
        let height = heights
            .get(*id)
            .copied()
            .filter(|h| *h > 0.0)
            .unwrap_or(fallback_height);
        slots.push(DragSlot { top, height });
        top += height + gap;
    }
    slots
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridPoint {
    pub x: f32,
    pub y: f32,
}

/// 网格第 index 格的左上角偏移（相对第 0 格）。
pub fn grid_cell_origin(index: i32, columns: i32, col_stride: f32, row_stride: f32) -> GridPoint {
    let cols = columns.max(1);
    GridPoint {
        x: (index % cols) as f32 * col_stride,
        y: (index / cols) as f32 * row_stride,
    }
}

/// 二维网格松手落点：四舍五入到最近列与行，再夹紧 [0, count-1]。
pub fn grid_target_index(
    from: i32,
    dx: f32,
    dy: f32,
    columns: i32,
    count: i32,
    col_stride: f32,
    row_stride: f32,
) -> i32 {
    if count <= 1 || from < 0 || from >= count || col_stride <= 0.0 || row_stride <= 0.0 {
        return from.max(0).min(count - 1);
    }
    let cols = columns.max(1);
    let origin = grid_cell_origin(from, cols, col_stride, row_stride);
    let max_row = (count - 1) / cols;
    let col = (((origin.x + dx) / col_stride).round() as i32)
        .max(0)
        .min(cols - 1);
    let row = (((origin.y + dy) / row_stride).round() as i32)
        .max(0)
        .min(max_row);
    (row * cols + col).min(count - 1)
}

/// 被挤开卡片的让位位移；拖着的那张本身返回 (0,0)。
pub fn grid_neighbor_shift(
    index: i32,
    from: i32,
    target: i32,
    columns: i32,
    col_stride: f32,
    row_stride: f32,
) -> GridPoint {
    if index == from || from == target {
        return GridPoint::default();
    }
    let dest = if from < target && index > from && index <= target {
        index - 1
    } else if from > target && index >= target && index < from {
        index + 1
    } else {
        return GridPoint::default();
    };
    let cur = grid_cell_origin(index, columns, col_stride, row_stride);
    let next = grid_cell_origin(dest, columns, col_stride, row_stride);
    GridPoint {
        x: next.x - cur.x,
        y: next.y - cur.y,
    }
}

/// 拖动项从 from 格落到 to 格的二维布局位移。
pub fn grid_slot_travel(
    from: i32,
    to: i32,
    columns: i32,
    col_stride: f32,
    row_stride: f32,
) -> GridPoint {
    if from == to || from < 0 || to < 0 {
        return GridPoint::default();
    }
    let start = grid_cell_origin(from, columns, col_stride, row_stride);
    let end = grid_cell_origin(to, columns, col_stride, row_stride);
    GridPoint {
        x: end.x - start.x,
        y: end.y - start.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn move_item_drops_at_released_slot() {
        let ids = ["codex", "claude", "cursor", "grok"];
        assert_eq!(
            move_item(&ids, 0, 2),
            vec!["claude", "cursor", "codex", "grok"]
        );
        assert_eq!(
            move_item(&ids, 3, 0),
            vec!["grok", "codex", "claude", "cursor"]
        );
        assert_eq!(move_item(&ids, 1, 1), ids.to_vec());
        assert_eq!(move_item(&ids, 0, 9), ids.to_vec());
    }

    #[test]
    fn drop_index_and_neighbor_shift_follow_the_pointer() {
        assert_eq!(target_index_by_stride(0, 80.0, 36.0, 4), 2);
        assert_eq!(target_index_by_stride(3, -100.0, 36.0, 4), 0);
        assert_eq!(target_index_by_stride(1, 8.0, 36.0, 4), 1);
        let slots = [
            DragSlot {
                top: 0.0,
                height: 100.0,
            },
            DragSlot {
                top: 107.0,
                height: 100.0,
            },
            DragSlot {
                top: 214.0,
                height: 80.0,
            },
        ];
        assert_eq!(target_index_by_centers(&slots, 0, 120.0), 1);
        assert_eq!(target_index_by_centers(&slots, 0, 300.0), 2);
        assert_eq!(target_index_by_centers(&slots, 2, -200.0), 1);
        assert_eq!(neighbor_shift(1, 0, 2, 107.0), -107.0);
        assert_eq!(neighbor_shift(0, 0, 2, 107.0), 0.0);
        assert_eq!(neighbor_shift(1, 2, 0, 107.0), 107.0);
        assert_eq!(slot_travel(&[32.0, 32.0, 32.0, 32.0], 0, 2, 4.0), 72.0);
        assert_eq!(slot_travel(&[100.0, 200.0, 80.0], 0, 1, 7.0), 207.0);
        assert_eq!(slot_travel(&[100.0, 200.0, 80.0], 2, 0, 7.0), -314.0);
        assert_eq!(slot_travel(&[100.0, 200.0], 0, 0, 7.0), 0.0);
    }

    #[test]
    fn cumulative_slots_and_displaced_heights() {
        let heights = HashMap::from([("a1".to_string(), 72.0), ("a3".to_string(), 90.0)]);
        assert_eq!(
            cumulative_slots(&["a1", "a2", "a3"], &heights, 64.0, 4.0),
            vec![
                DragSlot {
                    top: 0.0,
                    height: 72.0
                },
                DragSlot {
                    top: 76.0,
                    height: 64.0
                },
                DragSlot {
                    top: 144.0,
                    height: 90.0
                },
            ]
        );
        let heights = HashMap::from([
            ("a".to_string(), 56.0),
            ("b".to_string(), 90.0),
            ("c".to_string(), 40.0),
        ]);
        let slots = cumulative_slots(&["a", "b", "c"], &heights, 48.0, 8.0);
        assert_eq!(target_index_by_centers(&slots, 0, 60.0), 0);
        assert_eq!(target_index_by_centers(&slots, 0, 90.0), 1);
        assert_eq!(target_index_by_centers(&slots, 0, 160.0), 2);
        assert_eq!(slot_travel(&[56.0, 90.0, 40.0], 0, 2, 8.0), 146.0);
        assert_eq!(neighbor_shift(1, 0, 2, 64.0), -64.0);
        assert_eq!(neighbor_shift(2, 0, 2, 64.0), -64.0);
        assert_eq!(slot_travel(&[56.0, 90.0, 40.0], 2, 0, 8.0), -162.0);
        assert_eq!(neighbor_shift(0, 2, 0, 48.0), 48.0);
    }
}
