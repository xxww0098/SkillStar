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

type HoverSignalMap = std::collections::HashMap<(usize, List, String), Signal<bool>>;

/// Per-runtime map of per-row hover signals keyed by `(owner, list, id)`.
/// Flipping a signal updates only that row's 6-dot grip opacity with zero
/// `cx.notify()`, zero full-page rebuilds, and zero cross-runtime signal leaks.
#[derive(Clone, Default)]
struct HoverSignals(Rc<RefCell<HoverSignalMap>>);

/// Per-row reactive hover signal (updates only the grip opacity on hover).
pub(super) fn hover_signal(item: &Item) -> Signal<bool> {
    let holder = global::<HoverSignals>().get_untracked();
    let mut map = holder.0.borrow_mut();
    let key = (item.owner, item.list.clone(), item.id.clone());
    if let Some(&sig) = map.get(&key)
        && untracked(|| sig.try_get()).is_some()
    {
        return sig;
    }
    let (_, sig) = nsh_core::element::create_root(|| signal(false));
    map.insert(key, sig);
    sig
}

/// Update the row's hover signal without rebuilding the page.
pub(super) fn set_hovered(item: &Item, shown: bool) -> bool {
    let sig = hover_signal(item);
    let prev = sig.get_untracked();
    if prev != shown {
        sig.set(shown);
        true
    } else {
        false
    }
}

/// 松手之后把悬停归位：拖动途中行在指针底下让来让去，进出的通知对不上最后的摆法
/// （真机上见过松手之后手柄亮在别的行上）。指针此刻就在被拖的那一行上：它亮，同一列表
/// 别的行灭。
pub(super) fn settle_hover(dropped: &Item) {
    let Some(holder_sig) = try_global::<HoverSignals>() else {
        return;
    };
    let holder = holder_sig.get_untracked();
    let mut hover = holder.0.borrow_mut();
    for ((owner, list, id), shown) in hover.iter() {
        if *owner == dropped.owner && *list == dropped.list && *id != dropped.id
            && untracked(|| shown.try_get()).is_some_and(|v| v)
        {
            shown.try_set(false);
        }
    }
    let key = (dropped.owner, dropped.list.clone(), dropped.id.clone());
    match hover.get(&key).copied() {
        Some(sig) if untracked(|| sig.try_get()).is_some() => {
            if !sig.get_untracked() {
                sig.set(true);
            }
        }
        _ => {
            let (_, sig) = nsh_core::element::create_root(|| signal(true));
            hover.insert(key, sig);
        }
    }
}

/// 取消后的松手：指针底下多半是别的行（被拖的行已经回自己那儿去了），进出的通知对不上
/// 这一回，同一列表的手柄先全灭；指针一挪，底下那一行自己亮。
pub(super) fn clear_hover(item: &Item) {
    let Some(holder_sig) = try_global::<HoverSignals>() else {
        return;
    };
    let holder = holder_sig.get_untracked();
    for ((owner, list, _), shown) in holder.0.borrow().iter() {
        if *owner == item.owner && *list == item.list && untracked(|| shown.try_get()).is_some_and(|v| v) {
            shown.try_set(false);
        }
    }
}
