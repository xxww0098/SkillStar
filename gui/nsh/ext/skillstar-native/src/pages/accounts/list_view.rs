//! 列表视图的外壳（Kit 的 `view/list.rs` `table` + `select_all_box`）：圆角表格容器、
//! 固定表头和表头那枚全选框；行是 [`super::card::card`] 的列表分支（带下边线的一行），
//! 在 [`super::content`] 里放进 `acct-scroll` 滚动体。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::card::{self, ACTIONS, EXPIRES, SELECT, identity_column, quota_column};
use super::types::AccountView;
use super::view::{AccountsPage, PageCx};
use crate::chrome::reorder::scroll_body;
use crate::i18n::t;
use crate::theme::{ThemeMode, Token};

/// 圆角表格容器 + 固定表头 + 滚动体（`acct-scroll`）。行在滚动体里滚，表头不动。
pub(super) fn table(
    page: &AccountsPage,
    cx: &PageCx,
    visible: &[AccountView],
    theme: ThemeMode,
) -> AnyElement {
    let visible_ids: Vec<String> = visible.iter().map(|row| row.id.clone()).collect();
    let heading = view()
        .test_id("acct-list-header")
        .flex()
        .flex_shrink_0()
        .items_center()
        .px(px(14.0))
        .h(px(36.0))
        .gap(px(12.0))
        .bg(Token::Well.color(theme))
        .border_b_1()
        .border_color(Token::BorderSoft.color(theme))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::FgMuted.color(theme))
        .child(select_all_box(page, cx, &visible_ids, theme))
        .child(
            identity_column()
                .test_id("acct-list-account")
                .child(text(t(page.locale, "accountsPage.colAccount"))),
        )
        .child(
            quota_column()
                .test_id("acct-list-quota")
                .child(text(t(page.locale, "accountsPage.colQuota"))),
        )
        .child(
            view()
                .test_id("acct-list-subscription")
                .w(px(EXPIRES))
                .flex_shrink_0()
                .child(text(t(page.locale, "accountsPage.colSubscription"))),
        )
        .child(
            view()
                .test_id("acct-list-actions")
                .w(px(ACTIONS))
                .flex_shrink_0()
                .text_right()
                .child(text(t(page.locale, "accountsPage.colActions"))),
        );
    // 一行一张卡；多于一卡才给抓握（Kit 的 `(visible.len() > 1).then_some(columns)`）。
    let rows: Vec<AnyElement> = visible
        .iter()
        .map(|account| {
            card::card(page, cx, account, (visible.len() > 1).then_some(1), None)
        })
        .collect();
    // 行区多宽记进页面的看板宽度（网格 / 紧凑视图量的是各自的滚动体）：窄列表的 `crowded`
    // 变形按它判（Kit `list.rs` 的 `scroll.width.measure`）。表格两侧各一道 1 pt 的描边，
    // 量的是里面滚动体的宽度。
    crate::card_shell::measured(
        view()
            .test_id("acct-list-view")
            .flex()
            .flex_col()
            .w_full()
            .flex_1()
            .min_h(px(0.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(Token::BorderSoft.color(theme))
            .bg(Token::Card.color(theme))
            .overflow_hidden()
            .child(heading)
            .child(scroll_body(rows, super::content::LIST_ROWS)),
        &page.board_width,
        false,
        1.0,
        cx,
    )
    .into_element()
}

/// 表头选择框列的全选框（Kit 的 `select_all_box`）：只数当前可见账号，
/// 一个没选、选了一部分、全选三种脸。
fn select_all_box(
    page: &AccountsPage,
    cx: &PageCx,
    visible_ids: &[String],
    theme: ThemeMode,
) -> AnyElement {
    let count = visible_ids
        .iter()
        .filter(|id| page.state.selected_ids.contains(id))
        .count();
    let all = count > 0 && count == visible_ids.len();
    let icon = if count == 0 {
        "square"
    } else if all {
        "squareCheck"
    } else {
        "squareMinus"
    };
    let name = if all {
        "common.deselectAll"
    } else {
        "accountsPage.selectAll"
    };
    let label = t(page.locale, name);
    let ids = visible_ids.to_vec();
    view()
        .test_id("acct-select-all")
        .role(nsh_core::element::AccessibilityRole::Checkbox)
        .accessibility_state(AccessibilityState {
            selected: all,
            ..AccessibilityState::default()
        })
        .label(label.to_owned())
        .tooltip(crate::chrome::tip(label.to_owned()))
        .flex_shrink_0()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .size(px(SELECT))
        .rounded(px(5.0))
        .hover(move |s| s.bg(Token::PanelHover.color(theme)))
        .child(crate::icons::icon(
            icon,
            14.0,
            if count > 0 {
                Token::Accent.color(theme)
            } else {
                Token::FgMuted.color(theme)
            },
        ))
        .on_press(cx.listener(move |page, cx, _: &PressEvent| {
            page.state.toggle_select_all(&ids);
            cx.notify();
        }))
        .into_element()
}
