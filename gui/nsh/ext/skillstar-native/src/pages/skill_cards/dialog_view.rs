//! 页面的弹窗层：开着哪一个就画哪一个。
//!
//! 导入弹窗压住整窗（[`crate::chrome::modal`]，nsh 的 `dialog` 带自己的 Esc 和遮罩）；
//! 分享码和新建卡组只盖工作区面板（壳经 [`crate::shell::workspace::pane_layer`] 裁进
//! 面板，侧栏照常能拖、能点），遮罩和卡片自己摆。后台导入的角卡归壳的
//! `corner_cards`（`deck_import_view::parked`）。

use nsh_core::prelude::*;

use super::{
    SkillCardsPage, create_group_view, deck_import_view, share_sheet_view,
    view::{PageCx, transfer},
};
use crate::{chrome, shell::workspace, theme::ThemeMode};

/// 弹窗层（host 的 `layer_view`）：`view_mut` 里取走只管一轮的输入框焦点旗。
pub(in crate::pages::skill_cards) fn layer_mut(page: &mut SkillCardsPage, cx: &PageCx) -> AnyElement {
    // 两个焦点旗都只喂这一轮：取走以后再重画就不抢焦点了。
    let focus_import = std::mem::take(&mut page.focus_import);
    let focus_editor = std::mem::take(&mut page.focus_editor);
    layer(page, cx, focus_import, focus_editor)
}

/// 弹窗层。压住整窗的导入弹窗直接挂；面板弹窗自己裁（页面在面板里的那块）。
pub(super) fn layer(
    page: &SkillCardsPage,
    cx: &PageCx,
    focus_import: bool,
    focus_editor: bool,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    // 整窗的导入弹窗（nsh 的 dialog 层，Esc / 点遮罩走 dismiss）。
    if transfer::import_visible(page) {
        return crate::chrome::modal(
            deck_import_view::deck_import_dialog(page, cx, focus_import),
            cx.callback(|page, cx| page.dismiss_dialog(cx)),
        );
    }
    // 只盖工作区面板的弹窗：分享码 / 新建卡组（Kit 的 workspace_dialog_open）。
    if page.workspace_dialog_open() {
        let card = if page.share.open.is_some() {
            share_sheet_view::share_sheet_dialog(page, cx)
        } else {
            create_group_view::create_group_dialog(page, cx, focus_editor)
        };
        let veil = workspace_pane_modal(card, cx, mode);
        // 只有卡片按工作区居中，背景在裁剪容器外，连同侧栏和窗边一起虚化。
        return view()
            .test_id("deck-modal-veil")
            .absolute()
            .inset_0()
            .child(crate::chrome::modal_backdrop())
            .child(workspace::pane_layer(veil))
            .into_element();
    }
    view().into_element()
}

/// 面板弹窗的遮罩和卡片：遮罩铺满面板（卡片的上限按它量到的大小算，`chrome::pane_fit`），
/// 点遮罩收弹窗，卡片自己接住按压。
fn workspace_pane_modal(card: AnyElement, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    chrome::pane_veil(mode, cx.callback(|page, cx| page.dismiss_dialog(cx)))
        .child(view().on_press(|_event: &PressEvent| {}).child(card))
        .into_element()
}
