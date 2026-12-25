//! 卡片看板的列数、轨道宽与行打包（迁自原 Kit 的 `card_shell.rs`）。
//!
//! 纯函数回答「这么宽的画布放几列卡、每列多宽、一行多高」；[`BoardWidth`] 持着
//! 容器量到的可用宽度（`Rc<Cell<f32>>`，不依赖具体页面类型），[`measured`] 挂在
//! 看板容器上把量到的宽度写回去——照 `toolbar::page_bar` 的写法，变了才 `notify`。
//!
//! 行的视图由调用方给：短列表直接 `.children(..)`，长列表用 nsh 的
//! `list(row_count, |at| row)`；一行排哪几张卡用 [`BoardWidth::row_range`]。

use std::{cell::Cell, ops::Range, rc::Rc};

use nsh_core::prelude::*;

use crate::{
    layout::{
        CARD_GAP, CARD_ROW_W, DETAIL_COLUMN_W, PAGE_PAD, SKILL_CARD_H, SKILL_CARD_W,
        SKILL_SCROLL_PB, SKILL_SCROLL_PT,
    },
    page::Cx,
};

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

/// 列表模式下卡片间的竖排间隙（Kit 的 `rows()` 里写死的 8.0）。
pub(crate) const LIST_GAP: f32 = 8.0;

/// 看板容器量到的宽度：含给 detail 列预留的轨道、不含两侧横向内边距。
///
/// 值由 [`measured`] 写进 `Rc<Cell<f32>>`，页面经 [`Self::available`] 等读它——
/// 打开或关闭 detail 列的那一帧就跟着重排。第一帧还没量到时按放得下一行卡的
/// 默认宽度排。
#[derive(Clone, Default)]
pub struct BoardWidth(Rc<Cell<f32>>);

impl BoardWidth {
    pub(crate) fn available(&self, detail: bool) -> f32 {
        let width = self.0.get();
        let width = if width > 0. { width } else { CARD_ROW_W };
        if detail {
            width - DETAIL_COLUMN_W
        } else {
            width
        }
    }

    pub(crate) fn columns(&self, detail: bool) -> usize {
        card_board_columns(self.available(detail), 0., CARD_ROW_W)
    }

    /// 响应式轨道宽：调用方 `.w(px(..))` 到卡片上。
    pub(crate) fn card(&self, detail: bool) -> f32 {
        card_board_track_width(self.available(detail), 0., CARD_ROW_W)
    }

    /// `count` 张卡在这个宽度下排几行。
    pub(crate) fn row_count(&self, count: usize, detail: bool) -> usize {
        count.div_ceil(self.columns(detail).max(1))
    }

    /// 第 `row` 行排第几到第几张卡（一行 = 一排卡片）。
    pub(crate) fn row_range(&self, row: usize, count: usize, detail: bool) -> Range<usize> {
        let columns = self.columns(detail).max(1);
        let start = row * columns;
        let end = (start + columns).min(count);
        start..end
    }

    /// 一行多高：网格一行卡加行距；列表把 columns 张卡竖排算一行。
    pub(crate) fn row_stride(&self, list_mode: bool, detail: bool) -> f32 {
        card_board_row_stride(
            list_mode,
            self.columns(detail),
            LIST_GAP,
            SKILL_CARD_H,
            CARD_GAP,
        )
    }
}

/// 把容器量到的宽度写进 `width`：挂在看板容器上（照 `toolbar::page_bar` 的写法）。
///
/// 每次布局都会来：减去两侧 `padding`，加上 detail 列预留的宽度（打开抽屉的同一
/// 帧就重排），只有真的变了才 `notify`，不然自己把自己再画一遍。
pub(crate) fn measured<P: 'static>(
    container: View,
    width: &BoardWidth,
    detail: bool,
    padding: f32,
    cx: &Cx<P>,
) -> View {
    let width = width.0.clone();
    container.on_layout(cx.listener(move |_page, cx, bounds: &Bounds<Points>| {
        let available = bounds.size.width.0 - 2.0 * padding;
        if available <= 0.0 {
            return;
        }
        let next = available + if detail { DETAIL_COLUMN_W } else { 0.0 };
        let previous = width.replace(next);
        if (next - previous).abs() >= 0.5 {
            cx.notify();
        }
    }))
}

/// 画廊演示件：一个小看板，容器量到多宽就按 [`BoardWidth`] 排几列卡——
/// 一行三张（`BOARD_W` 的 fallback 是放得下一行卡的宽度）、卡宽贴齐左右边缘。
/// 调用方在页面状态里持有 [`BoardWidth`]：
///
/// ```text
/// struct Gallery { board_width: BoardWidth, .. }
/// // 渲染：child(card_shell::gallery_demo(&page.board_width, cx, mode))
/// ```
pub(crate) fn gallery_demo<P: 'static>(
    width: &BoardWidth,
    cx: &Cx<P>,
    mode: crate::theme::ThemeMode,
) -> AnyElement {
    use crate::theme::Token;
    let card_w = width.card(false);
    let rows = width.row_count(5, false);
    let board = view()
        .test_id("gallery-card-board")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(CARD_GAP))
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB))
        .px(px(PAGE_PAD));
    let board = measured(board, width, false, PAGE_PAD, cx);
    let mut board = board.flex().flex_col().gap(px(CARD_GAP));
    for row in 0..rows {
        let range = width.row_range(row, 5, false);
        board = board.child(
            view()
                .key(format!("row-{row}"))
                .flex()
                .flex_row()
                .gap(px(CARD_GAP))
                .children(range.map(|index| {
                    view()
                        .test_id("gallery-card")
                        .key(index.to_string())
                        .w(px(card_w))
                        .h(px(64.0))
                        .flex_shrink_0()
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .p(px(10.0))
                        .child(
                            text(format!("card {index}"))
                                .text_size(px(11.0))
                                .text_color(Token::FgMuted.color(mode)),
                        )
                })),
        );
    }
    board.into_element()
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

    /// 行打包刻度跟着量到的宽度走：一行三张，最后一行装剩下的；开了 detail 列
    /// 变一行两张；列表模式一行等于 columns 张卡竖排。
    #[test]
    fn row_packing_follows_the_measured_width() {
        let width = BoardWidth::default();
        width.0.set(CARD_ROW_W);
        assert_eq!(width.available(false), CARD_ROW_W);
        assert_eq!(width.columns(false), 3);
        assert_eq!(width.card(false), SKILL_CARD_W);
        assert_eq!(width.row_count(7, false), 3);
        assert_eq!(width.row_range(0, 7, false), 0..3);
        assert_eq!(width.row_range(1, 7, false), 3..6);
        assert_eq!(width.row_range(2, 7, false), 6..7);
        assert_eq!(width.row_stride(false, false), SKILL_CARD_H + CARD_GAP);
        assert_eq!(width.row_stride(true, false), 3.0 * (SKILL_CARD_H + LIST_GAP));
        // detail 列预留一张卡加一个 gap，剩下的宽度放两张。
        assert_eq!(width.available(true), 688.0);
        assert_eq!(width.columns(true), 2);
        assert_eq!(width.row_count(7, true), 4);
    }
}

#[cfg(test)]
mod layout_tests {
    use nsh_core::prelude::*;

    use super::{BoardWidth, measured};
    use crate::{layout::{CARD_GAP, PAGE_PAD}, page::Cx, test_support::{self, desktop}};

    /// 容器量到的宽度写进了 [`BoardWidth`]：400 的 pane 减去两侧内边距得 360；
    /// 量的那次 `notify` 带着读数重画，之后再布局宽度没变，不再记、不再重画。
    #[test]
    fn the_measured_width_lands_in_the_board_width() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            let width = BoardWidth::default();
            test_support::window(move || {
                let width = width.clone();
                Cx::live(()).view(move |_page: &(), cx| {
                    // 读数牌的绑定再拿一份共享的宽度（渲染闭包是 Fn，不能消耗捕获）。
                    let readout = width.clone();
                    view()
                        .flex()
                        .flex_col()
                        .child(measured(
                            view()
                                .test_id("pane")
                                .w(px(400.0))
                                .h(px(120.0))
                                .flex_shrink_0()
                                .bg(transparent_black()),
                            &width,
                            false,
                            PAGE_PAD,
                            cx,
                        ))
                        .child(
                            text(move || format!("w:{}", readout.available(false)))
                                .test_id("width"),
                        )
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("text:w:360")?;
        let pane = app
            .screen()
            .layout("id:pane")
            .map_err(|error| error.to_string())?
            .unwrap_or_else(|| panic!("the pane is on screen"));
        assert_eq!(pane.bounds.size.width.0, 400.0);
        Ok(())
    }

    /// 演示件：5 张卡按量到的容器宽贴齐左右边缘排布——728 的容器减去两侧
    /// 内边距正好放两列，卡宽是均分后的轨道宽，第五张换行。
    #[test]
    fn the_gallery_demo_packs_cards_by_the_measured_width() -> Result<(), String> {
        use super::gallery_demo;
        use crate::theme::ThemeMode;

        #[component]
        fn Harness() -> impl IntoElement {
            let width = BoardWidth::default();
            test_support::window(move || {
                let width = width.clone();
                Cx::live(()).view(move |_page: &(), cx| {
                    view()
                        .flex()
                        .flex_col()
                        .w(px(728.0))
                        .child(gallery_demo(&width, cx, ThemeMode::Current))
                        .into_element()
                })
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-card-board")?;
        // 5 张卡都上屏了。
        let cards = app
            .screen()
            .count("id:gallery-card")
            .map_err(|error| error.to_string())?;
        assert_eq!(cards, 5);
        // 卡宽贴齐边缘：728 − 2×PAD = 688，两列均分 (688 − GAP) / 2 = 336。
        let first = app
            .screen()
            .layout("id:gallery-card >> nth=0")
            .map_err(|error| error.to_string())?
            .expect("the first card is on screen");
        let content_w = 728.0 - 2.0 * PAGE_PAD;
        let expected = ((content_w - CARD_GAP) / 2.0).floor();
        assert_eq!(first.bounds.size.width.0, expected);
        // 第五张换到下一行。
        let last = app
            .screen()
            .layout("id:gallery-card >> nth=4")
            .map_err(|error| error.to_string())?
            .expect("the last card is on screen");
        assert!(
            last.bounds.origin.y.0 > first.bounds.origin.y.0,
            "the fifth card wraps to the next row"
        );
        Ok(())
    }
}
