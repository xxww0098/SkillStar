//! Card 板列数/卡宽/行高纯函数。

use crate::layout::{CARD_GAP, SKILL_CARD_W};

/// 固定宽卡列数（grid.rs columns_for）。
pub fn columns_for(content_width: f32, card_w: f32, gap: f32) -> usize {
    if content_width < card_w {
        return 1;
    }
    ((content_width + gap) / (card_w + gap)).floor() as usize
}

/// 量到的 pane 宽的列数；第一帧未量到用 fallback。
pub fn grid_columns_for_pane(
    pane_width: f32,
    list_mode: bool,
    pad_x: f32,
    fallback_content_w: f32,
) -> usize {
    if list_mode {
        return 1;
    }
    let content_w = if pane_width > 0.0 {
        (pane_width - pad_x * 2.0).max(0.0)
    } else {
        fallback_content_w
    };
    columns_for(content_w, SKILL_CARD_W, CARD_GAP)
}

/// 响应式列宽：让左右边缘与 PageBar 齐平。
pub fn card_track_width(
    pane_width: f32,
    list_mode: bool,
    pad_x: f32,
    fallback_content_w: f32,
) -> f32 {
    let content_w = if pane_width > 0.0 {
        (pane_width - pad_x * 2.0).max(0.0)
    } else {
        fallback_content_w
    };
    if content_w <= 0.0 {
        return SKILL_CARD_W;
    }
    if list_mode {
        return content_w;
    }
    let cols = columns_for(content_w, SKILL_CARD_W, CARD_GAP);
    if cols <= 1 {
        return content_w;
    }
    ((content_w - CARD_GAP * (cols - 1) as f32) / cols as f32).floor()
}

pub fn card_board_columns(pane_width: f32, pad_x: f32, fallback_content_w: f32) -> usize {
    grid_columns_for_pane(pane_width, false, pad_x, fallback_content_w)
}

pub fn card_board_track_width(pane_width: f32, pad_x: f32, fallback_content_w: f32) -> f32 {
    card_track_width(pane_width, false, pad_x, fallback_content_w)
}

/// 一行多高：网格一行卡加行距；列表把 columns 张卡竖排算一行。
pub fn card_board_row_stride(
    list_mode: bool,
    columns: usize,
    list_gap: f32,
    card_h: f32,
    row_gap: f32,
) -> f32 {
    if list_mode {
        columns.max(1) as f32 * (card_h + list_gap)
    } else {
        card_h + row_gap
    }
}

pub fn pack_card_rows<T: Clone>(items: &[T], columns: usize) -> Vec<Vec<T>> {
    let cols = columns.max(1);
    items.chunks(cols).map(<[T]>::to_vec).collect()
}

/// The measured width includes the reserved detail track but excludes
/// horizontal padding. Opening or closing a drawer reflows on the same frame.
#[derive(Default)]
pub struct BoardWidth(std::rc::Rc<std::cell::Cell<f32>>);

impl BoardWidth {
    pub(crate) fn available(&self, detail: bool) -> f32 {
        let width = self.0.get();
        let width = if width > 0. {
            width
        } else {
            crate::layout::CARD_ROW_W
        };
        if detail {
            width - crate::layout::DETAIL_COLUMN_W
        } else {
            width
        }
    }

    pub(crate) fn columns(&self, detail: bool) -> usize {
        card_board_columns(self.available(detail), 0., crate::layout::CARD_ROW_W)
    }

    pub(crate) fn card(&self, detail: bool) -> gpui_kit::Pixels {
        gpui_kit::px(card_board_track_width(
            self.available(detail),
            0.,
            crate::layout::CARD_ROW_W,
        ))
    }
    /// 网格和列表用相同的分组与卡片 ID，切换时只改变方向和行高。
    pub(crate) fn rows<V: 'static>(
        &self,
        detail: bool,
        list_mode: bool,
        count: usize,
        cx: &gpui_kit::Context<V>,
        card: impl Fn(&V, usize, &mut gpui_kit::Context<V>) -> Option<gpui_kit::AnyElement> + 'static,
    ) -> gpui_kit::UniformList {
        use crate::layout::{PAGE_PAD, SKILL_CARD_H, SKILL_SCROLL_PB, SKILL_SCROLL_PT};
        use gpui_kit::{prelude::FluentBuilder as _, *};
        let columns = self.columns(detail);
        let stride = card_board_row_stride(list_mode, columns, 8., SKILL_CARD_H, CARD_GAP);
        uniform_list(
            "card-rows",
            count.div_ceil(columns),
            cx.processor(move |page, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|row| {
                        let start = row * columns;
                        let end = (start + columns).min(count);
                        div()
                            .flex()
                            .items_start()
                            .w_full()
                            .h(px(stride))
                            .px(px(PAGE_PAD))
                            .when(list_mode, |row| row.flex_col())
                            .gap(px(if list_mode { 8. } else { CARD_GAP }))
                            .children((start..end).filter_map(|index| card(page, index, cx)))
                    })
                    .collect()
            }),
        )
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB))
    }

    pub(crate) fn measure<V: 'static>(
        &self,
        detail: bool,
        padding: f32,
        cx: &gpui_kit::Context<V>,
    ) -> impl gpui_kit::IntoElement + use<V> {
        use gpui_kit::*;
        let width = self.0.clone();
        let view = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let available = f32::from(bounds.size.width) - 2. * padding;
                if available <= 0. {
                    return;
                }
                let next = available
                    + if detail {
                        crate::layout::DETAIL_COLUMN_W
                    } else {
                        0.
                    };
                let previous = width.replace(next);
                if (next - previous).abs() >= 0.5 {
                    window.on_next_frame(move |_, cx| {
                        if let Some(view) = view.upgrade() {
                            cx.notify(view.entity_id());
                        }
                    });
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CARD_ROW_W, SKILL_CARD_H};

    #[test]
    fn columns_and_track_width_match_card_grid() {
        assert_eq!(columns_for(CARD_ROW_W, SKILL_CARD_W, CARD_GAP), 3);
        assert_eq!(columns_for(688.0, SKILL_CARD_W, CARD_GAP), 2);
        assert_eq!(columns_for(335.0, SKILL_CARD_W, CARD_GAP), 1);
        assert_eq!(grid_columns_for_pane(0.0, false, 0.0, CARD_ROW_W), 3);
        assert_eq!(grid_columns_for_pane(800.0, false, 24.0, CARD_ROW_W), 2);
        assert_eq!(grid_columns_for_pane(800.0, true, 24.0, CARD_ROW_W), 1);
        assert_eq!(
            card_track_width(CARD_ROW_W, false, 0.0, CARD_ROW_W),
            SKILL_CARD_W
        );
        assert_eq!(card_track_width(800.0, false, 0.0, CARD_ROW_W), 392.0);
        assert_eq!(card_board_columns(CARD_ROW_W, 0.0, CARD_ROW_W), 3);
    }

    #[test]
    fn row_stride_and_pack_follow_list_mode_and_columns() {
        assert_eq!(
            card_board_row_stride(false, 3, 8.0, SKILL_CARD_H, CARD_GAP),
            SKILL_CARD_H + CARD_GAP
        );
        assert_eq!(
            card_board_row_stride(true, 3, 8.0, SKILL_CARD_H, CARD_GAP),
            3.0 * (SKILL_CARD_H + 8.0)
        );
        assert_eq!(
            pack_card_rows(&[1, 2, 3, 4, 5], 3),
            vec![vec![1, 2, 3], vec![4, 5]]
        );
        assert_eq!(pack_card_rows(&[1, 2], 0), vec![vec![1], vec![2]]);
        assert_eq!(
            card_board_track_width(CARD_ROW_W, 0.0, CARD_ROW_W),
            SKILL_CARD_W
        );
    }
}
