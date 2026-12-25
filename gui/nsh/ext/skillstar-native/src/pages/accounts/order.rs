//! 账号与智能体的排序、移动和网格布局。

use crate::pages::accounts::types::{AccountView, AgentRow};

pub(crate) fn move_agent(rows: &mut Vec<AgentRow>, from: &str, to: &str) {
    if let (Some(a), Some(b)) = (
        rows.iter().position(|r| r.id == from),
        rows.iter().position(|r| r.id == to),
    ) {
        let agent = rows.remove(a);
        rows.insert(b, agent);
    }
}

pub trait HasId {
    fn row_id(&self) -> &str;
}

impl HasId for AccountView {
    fn row_id(&self) -> &str {
        &self.id
    }
}

impl HasId for AgentRow {
    fn row_id(&self) -> &str {
        &self.id
    }
}


/// 把 `rows` 排成 `order` 里的先后；偏好里没有的 id 按 rows 原序接末尾。
pub fn apply_agent_order<T: HasId + Clone>(rows: &[T], order: &[String]) -> Vec<T> {
    if order.is_empty() || rows.len() < 2 {
        return rows.to_vec();
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut next = Vec::with_capacity(rows.len());
    for id in order {
        if let Some(row) = rows.iter().find(|row| row.row_id() == id)
            && seen.insert(id.clone())
        {
            next.push(row.clone());
        }
    }
    for row in rows {
        if !seen.contains(row.row_id()) {
            next.push(row.clone());
        }
    }
    next
}

/// 只重排 visibleIds 里能看见的几项，看不见的留在原邻居旁边。
pub fn apply_visible_move<T: HasId + Clone>(
    items: &[T],
    visible_ids: &[String],
    from: usize,
    to: usize,
) -> Vec<T> {
    if from == to || from >= visible_ids.len() || to >= visible_ids.len() {
        return items.to_vec();
    }
    let moving_id = &visible_ids[from];
    let target_id = &visible_ids[to];
    let Some(moving) = items.iter().find(|item| item.row_id() == moving_id) else {
        return items.to_vec();
    };
    let without: Vec<T> = items
        .iter()
        .filter(|item| item.row_id() != moving_id)
        .cloned()
        .collect();
    let Some(anchor) = without.iter().position(|item| item.row_id() == target_id) else {
        return items.to_vec();
    };
    let insert_at = if from < to { anchor + 1 } else { anchor };
    let mut next = without;
    next.insert(insert_at, moving.clone());
    next
}

pub fn has_active_account_order(rows: &[AccountView], order: Option<&[String]>) -> bool {
    let Some(order) = order else { return false };
    if order.is_empty() || rows.is_empty() {
        return false;
    }
    let saved: std::collections::BTreeSet<&str> = order.iter().map(String::as_str).collect();
    rows.iter().any(|row| saved.contains(row.id.as_str()))
}

pub fn apply_account_order(rows: &[AccountView], order: Option<&[String]>) -> Vec<AccountView> {
    apply_agent_order(rows, order.unwrap_or(&[]))
}

pub fn reorder_account_ids(
    full_ordered_rows: &[AccountView],
    visible_ids: &[String],
    from: usize,
    to: usize,
) -> Vec<String> {
    apply_visible_move(full_ordered_rows, visible_ids, from, to)
        .iter()
        .map(|row| row.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    // 网格几何的用例直接引用共享的拖动排序几何（lib 视图下这些 import 只在这里活着）。
    use crate::drag_order::{grid_cell_origin, grid_neighbor_shift, grid_slot_travel, grid_target_index, GridPoint};

    fn account(id: &str) -> AccountView {
        AccountView {
            id: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn apply_account_order_honours_saved_order_and_appends_new() {
        let rows = vec![account("a"), account("b"), account("c")];
        let ordered = apply_account_order(&rows, Some(&["c".into(), "a".into()]));
        assert_eq!(
            ordered.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["c", "a", "b"]
        );
        assert!(has_active_account_order(&rows, Some(&["c".into()])));
        assert!(!has_active_account_order(&rows, Some(&["z".into()])));
        assert!(!has_active_account_order(&rows, None));
    }

    #[test]
    fn reorder_account_ids_moves_visible_item() {
        let rows = vec![account("a"), account("b"), account("c")];
        let ids = reorder_account_ids(&rows, &["a".into(), "b".into(), "c".into()], 0, 2);
        assert_eq!(ids, ["b", "c", "a"]);
        let ids = reorder_account_ids(&rows, &["a".into(), "b".into(), "c".into()], 2, 0);
        assert_eq!(ids, ["c", "a", "b"]);
    }

    #[test]
    fn grid_geometry_rounds_and_clamps() {
        assert_eq!(
            grid_cell_origin(5, 3, 100.0, 50.0),
            GridPoint { x: 200.0, y: 50.0 }
        );
        assert_eq!(grid_target_index(0, 100.0, 0.0, 3, 5, 100.0, 50.0), 1);
        assert_eq!(grid_target_index(4, 0.0, 50.0, 3, 5, 100.0, 50.0), 4);
        let shift = grid_neighbor_shift(1, 0, 2, 3, 100.0, 50.0);
        assert_eq!(shift, GridPoint { x: -100.0, y: 0.0 });
        assert_eq!(
            grid_slot_travel(0, 4, 3, 100.0, 50.0),
            GridPoint { x: 100.0, y: 50.0 }
        );
    }
}
