//! 登记册：每一行最近一次布局报来的框、每一行此刻悬停没悬停。都在引擎线程的 thread-local
//! 里（定义在 [`super`] 的 `AREAS` / `HOVER`），按（页面、列表、行）记。

use super::*;

/// 某一行布局完了：记下它的框（行框坐标系）。
pub(super) fn area_laid_out(item: &Item, area: Rect) {
    AREAS.with(|areas| {
        areas
            .borrow_mut()
            .insert((item.owner, item.list.clone(), item.id.clone()), area);
    });
}

/// 某一行最近一次布局的框。
pub(super) fn area_of(item: &Item) -> Option<Rect> {
    AREAS.with(|areas| {
        areas
            .borrow()
            .get(&(item.owner, item.list.clone(), item.id.clone()))
            .copied()
    })
}

/// 这一行此刻悬停着吗。
pub(super) fn hovered(item: &Item) -> bool {
    HOVER.with(|hover| {
        hover
            .borrow()
            .get(&(item.owner, item.list.clone(), item.id.clone()))
            .copied()
            .unwrap_or(false)
    })
}

/// 记下悬停变化；返回「变了」，让监听器只在真的变了时才重画。
pub(super) fn set_hovered(item: &Item, shown: bool) -> bool {
    HOVER.with(|hover| {
        hover
            .borrow_mut()
            .insert((item.owner, item.list.clone(), item.id.clone()), shown)
            != Some(shown)
    })
}

/// 松手之后把悬停归位：拖动途中行在指针底下让来让去，进出的通知对不上最后的摆法
/// （真机上见过松手之后手柄亮在别的行上）。指针此刻就在被拖的那一行上：它亮，同一列表
/// 别的行灭。
pub(super) fn settle_hover(dropped: &Item) {
    HOVER.with(|hover| {
        let mut hover = hover.borrow_mut();
        for ((owner, list, id), shown) in hover.iter_mut() {
            if *owner == dropped.owner && *list == dropped.list && *id != dropped.id {
                *shown = false;
            }
        }
        hover.insert(
            (dropped.owner, dropped.list.clone(), dropped.id.clone()),
            true,
        );
    });
}

/// 取消后的松手：指针底下多半是别的行（被拖的行已经回自己那儿去了），进出的通知对不上
/// 这一回，同一列表的手柄先全灭；指针一挪，底下那一行自己亮。
pub(super) fn clear_hover(item: &Item) {
    HOVER.with(|hover| {
        for ((owner, list, _), shown) in hover.borrow_mut().iter_mut() {
            if *owner == item.owner && *list == item.list {
                *shown = false;
            }
        }
    });
}
