//! 画廊的拖动调序演示件（只在调试构建里编译）。
//!
//! 接法：画廊页面在**组件体**里建一次子状态
//! `page.child(chrome::reorder::ReorderDemo::default())`，挂树时把
//! [`gallery_demo(&demo, mode)`](gallery_demo) **并排在页面入口那一层**
//! （和 `page.view(..)` 并列，别嵌进页面的渲染函数）。嵌套区域在页面每轮
//! 重画时行节点整个重来，拖到一半触摸应答器就没了——无头测试
//! `the_gallery_demo_paints_a_reorderable_list` 钉着这条。
use nsh_core::{
    geometry::px,
    prelude::*,
};

use crate::{
    drag_order,
    page::Cx,
    theme::{ThemeMode, Token},
};

use super::{DragRow, List, draggable, scroll_body};

/// 演示件的行名。
const DEMO_ROWS: [&str; 5] = ["Mercury", "Venus", "Earth", "Mars", "Jupiter"];
/// 演示件的行高。
const ROW_H: f32 = 36.0;

/// 演示件的顺序状态。别在渲染函数里建——整页一重画顺序就被重置。
pub(crate) struct ReorderDemo {
    order: Vec<&'static str>,
}

impl Default for ReorderDemo {
    fn default() -> Self {
        Self {
            order: DEMO_ROWS.to_vec(),
        }
    }
}

/// 画廊演示件：一列能拖着调序的行（六点手柄、落点线、让位、弹簧落位）。
/// 返回的区域要并排挂在页面入口那一层，见模块注释。主题在渲染里读，换主题它自己重画。
pub(crate) fn gallery_demo(demo: &Cx<ReorderDemo>) -> AnyElement {
    demo.view(move |demo, cx| demo_body(demo, cx, crate::theme::mode().get()))
}

fn demo_body(demo: &ReorderDemo, cx: &Cx<ReorderDemo>, mode: ThemeMode) -> AnyElement {
    let rows = demo
        .order
        .iter()
        .map(|&id| {
            let row = view()
                .key(id.to_string())
                .test_id(format!("demo-row-{id}").as_str())
                .flex()
                .items_center()
                .h(px(ROW_H))
                .px(px(14.))
                .bg(Token::Card.color(mode))
                .child(text(id));
            draggable(
                row,
                DragRow {
                    list: List::Mirrors,
                    rows: "demo-rows",
                    grip: &format!("demo-grip-{id}"),
                    id,
                    title: id.to_string(),
                },
                mode,
                cx,
                move |demo, from, to, cx| {
                    // 落位语义：from 落到 to 的槽位（不是对调）。
                    let position = |demo: &ReorderDemo, id: &str| {
                        demo.order.iter().position(|v| *v == id)
                    };
                    if let (Some(a), Some(b)) = (position(demo, from), position(demo, to)) {
                        demo.order = drag_order::move_item(&demo.order, a as i32, b as i32);
                    }
                    cx.notify();
                },
            )
        })
        .collect::<Vec<_>>();
    view()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w(px(240.))
        .p(px(8.))
        .child(text(format!("demo:{}", demo.order.join("-"))).test_id("demo-order"))
        // `scroll_body` 是 `flex_1().min_h(0)` 的滚动容器，要有一个确定的高度才撑得开：
        // 直接放在按内容定高的演示件里会塌成 0 高（行画到容器外面去）。这里按行数定高。
        .child(
            view()
                .flex()
                .flex_col()
                .h(px(ROW_H * DEMO_ROWS.len() as f32))
                .child(scroll_body(rows, "demo-rows")),
        )
        .into_element()
}
