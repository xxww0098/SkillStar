//! 账号右键上下文菜单的 nsh 呈现。
//!
//! 和 Kit 的差别：Kit 在 macOS / Windows 上先试原生系统菜单（`native::popup`，开在按下点），
//! nsh 没有那条原生路，统一用应用内菜单——开在按下的那一点上，和 Kit 自己的应用内菜单
//! （Linux、无头测试里走的那条）同一个落点（[`crate::chrome::point_menu_at`]）。菜单项与
//! 可用性判定原样（Kit 的 `MenuHost`）。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::account_context_menu::{
    AccountContextAction, AccountContextMenuOptions, build_account_context_menu,
};
use super::state::AccountsState;
use super::view::{AccountsPage, PageCx};
use crate::i18n::Locale;
use crate::theme::{ThemeMode, Token};

pub fn action_slug(action: AccountContextAction) -> &'static str {
    match action {
        AccountContextAction::Activate => "activate",
        AccountContextAction::Refresh => "refresh",
        AccountContextAction::Reauth => "reauth",
        AccountContextAction::CopyIdentity => "copy-identity",
        AccountContextAction::OpenAgent => "open-agent",
        AccountContextAction::Delete => "delete",
    }
}

/// 菜单条目清单：与 Kit 的 `MenuHost::items` 同一套可用性判定
/// （`tray` 是托盘速览窗的面板：没有「删除」，多「打开工作台」）。
pub(super) fn items_of(state: &AccountsState, locale: Locale, id: &str, tray: bool) -> Vec<super::account_context_menu::AccountContextMenuItem> {
    let Some(account) = state.accounts.iter().find(|a| a.id == id) else {
        return vec![];
    };
    let refreshing = state.refreshing_ids.iter().any(|entry| entry == id);
    build_account_context_menu(
        locale,
        account,
        AccountContextMenuOptions {
            serving: state.serving(account),
            busy: state.row_busy(id) || tray && state.busy_id.is_some(),
            refreshing,
            on_activate: true,
            on_refresh: true,
            on_reauth: true,
            on_open_agent: tray,
            on_delete: !tray,
        },
    )
}

/// 页面行的右键接法：卡片上挂了 `on_context_menu` 直接记行和按下的位置（见
/// [`super::card::card`]）。托盘速览窗开着的时候页面在窗底下，右键归窗里的行（Kit 的托盘是
/// 独立的 MenuHost，底下的页面收不到），页面的行见到速览窗开着就让给窗。
/// 面板行的右键接法（托盘速览窗的组与备选账号）：记行和按下的位置。
pub(super) fn with_panel_context(
    el: View,
    id: &str,
    cx: &crate::pages::accounts::quota_popover_view::PanelCx,
) -> View {
    let id = id.to_owned();
    el.on_context_menu(cx.listener(move |panel, cx, event: &ContextMenuEvent| {
        panel.context_menu_at = event.page_position;
        panel.context_menu_account = Some(id.clone());
        cx.notify();
    }))
}

/// 菜单元素（页面形态）：条目可用性与 Kit 一致，点击直接落页面动作。
pub(super) fn page_menu(page: &AccountsPage, cx: &PageCx, id: &str) -> AnyElement {
    let mode = crate::theme::mode().get();
    let items = items_of(&page.state, page.locale, id, false);
    let mut rows: Vec<AnyElement> = Vec::new();
    for item in items {
        let Some(action) = item.action else {
            rows.push(view().h(px(1.0)).my(px(3.0)).bg(Token::BorderSoft.color(mode)).into_element());
            continue;
        };
        let slug = action_slug(action);
        let disabled = item.disabled;
        let label = item.label.clone();
        rows.push(
                view()
                    .test_id(format!("account-context-menu-{slug}").as_str())
                    .label(label.clone())
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .rounded(px(5.0))
                    .px(px(6.0))
                    .text_size(px(11.0))
                    .child(
                        view().size(px(12.0)).when(item.checked, |el| {
                            el.child(crate::icons::icon("check", 12.0, Token::Fg.color(mode)))
                        }),
                    )
                    .child(item.label)
                    .when(disabled, |el| el.opacity(0.45))
                    .when(!disabled, |el| {
                        let id = id.to_owned();
                        el.cursor_pointer()
                            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                            .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                                page.context_menu_account = None;
                                perform_page_action(page, action, &id, cx);
                                cx.notify();
                            }))
                    })
        .into_element(),
        );
    }
    view()
        .test_id("account-context-menu")
        .flex()
        .flex_col()
        .w(px(180.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .map(|el| crate::material::Surface::Floating.style(el, mode))
        .text_color(Token::Fg.color(mode))
        .children(rows)
        .into_element()
}

/// 页面动作落地（Kit 的 `MenuHost::perform` for AccountsPage）。
pub(super) fn perform_page_action(
    page: &mut AccountsPage,
    action: AccountContextAction,
    id: &str,
    cx: &PageCx,
) {
    use AccountContextAction::*;
    match action {
        Activate => page.run_activate(id, cx),
        Refresh => page.run_refresh(id, cx),
        Reauth => page.run_reauth(id, cx),
        Delete => page.request_remove(id, cx),
        CopyIdentity => page.copy_identity(id, cx),
        OpenAgent => {}
    }
}

/// 页面上开着的菜单：挂在被右键的那一行上，开在按下的那一点，点外面就收。
pub(super) fn page_row_menu(
    row: AnyElement,
    page: &AccountsPage,
    cx: &PageCx,
    id: &str,
) -> AnyElement {
    if page.context_menu_account.as_deref() != Some(id) {
        return row;
    }
    let menu = page_menu(page, cx, id);
    crate::chrome::point_menu_at(row, menu, page.context_menu_at, cx, |page: &mut AccountsPage| {
        page.context_menu_account = None;
    })
}

/// 面板上开着的菜单（托盘速览窗；Kit 的 `overlay::<QuotaPopoverView>`）。
pub(super) fn panel_overlay(
    panel: &crate::pages::accounts::quota_popover_view::QuotaPopoverPanel,
    id: &str,
    cx: &crate::pages::accounts::quota_popover_view::PanelCx,
    mode: ThemeMode,
) -> AnyElement {
    let items = items_of(&panel.state, panel.locale, id, true);
    let mut rows: Vec<AnyElement> = Vec::new();
    for item in items {
        let Some(action) = item.action else {
            rows.push(view().h(px(1.0)).my(px(3.0)).bg(Token::BorderSoft.color(mode)).into_element());
            continue;
        };
        let slug = action_slug(action);
        let disabled = item.disabled;
        let label = item.label.clone();
        rows.push(
                view()
                    .test_id(format!("account-context-menu-{slug}").as_str())
                    .label(label.clone())
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .rounded(px(5.0))
                    .px(px(6.0))
                    .text_size(px(11.0))
                    .child(
                        view().size(px(12.0)).when(item.checked, |el| {
                            el.child(crate::icons::icon("check", 12.0, Token::Fg.color(mode)))
                        }),
                    )
                    .child(item.label)
                    .when(disabled, |el| el.opacity(0.45))
                    .when(!disabled, |el| {
                        let id = id.to_owned();
                        el.cursor_pointer()
                            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                            .on_press(cx.listener(move |panel, cx, _: &PressEvent| {
                                panel.context_menu_account = None;
                                perform_panel_action(panel, action, &id, cx);
                                cx.notify();
                            }))
                    })
        .into_element(),
        );
    }
    view()
        .test_id("account-context-menu")
        .flex()
        .flex_col()
        .w(px(180.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .map(|el| crate::material::Surface::Floating.style(el, mode))
        .text_color(Token::Fg.color(mode))
        .children(rows)
        .into_element()
}

/// 面板上开着的菜单挂在触发行上（页面的 [`page_row_menu`] 同一款：菜单开着才包、开在
/// 按下的那一点，点外面就收）。Kit 的托盘速览窗给组卡与备选行都挂了这套菜单。
pub(super) fn panel_row_menu(
    row: AnyElement,
    panel: &crate::pages::accounts::quota_popover_view::QuotaPopoverPanel,
    cx: &crate::pages::accounts::quota_popover_view::PanelCx,
    id: &str,
) -> AnyElement {
    if panel.context_menu_account.as_deref() != Some(id) {
        return row;
    }
    let mode = crate::theme::mode().get();
    let menu = panel_overlay(panel, id, cx, mode);
    let at = panel.context_menu_at;
    crate::chrome::point_menu_at(
        row,
        menu,
        at,
        cx,
        |panel: &mut crate::pages::accounts::quota_popover_view::QuotaPopoverPanel| {
            panel.context_menu_account = None;
        },
    )
}

/// 面板动作落地（Kit 的 `MenuHost::perform` for QuotaPopoverView）。
pub(super) fn perform_panel_action(
    panel: &mut crate::pages::accounts::quota_popover_view::QuotaPopoverPanel,
    action: AccountContextAction,
    id: &str,
    cx: &crate::pages::accounts::quota_popover_view::PanelCx,
) {
    use super::quota_popover_view::{QuotaIntent, forward_or_local};
    use AccountContextAction::*;
    match action {
        Activate => panel.quota_activate(id, cx),
        Refresh => panel.quota_refresh(id, cx),
        Reauth => {
            if let Some(page) = &panel.page {
                let id = id.to_owned();
                super::quota_popover_view::QuotaPopoverPanel::forward_to_page(
                    page,
                    cx,
                    move |page, cx| page.run_reauth(&id, cx),
                );
            }
        }
        OpenAgent => {
            let agent = panel
                .state
                .accounts
                .iter()
                .find(|a| a.id == id)
                .map(|row| row.agent.clone());
            if let (Some(agent), Some(page)) = (agent, &panel.page) {
                super::quota_popover_view::QuotaPopoverPanel::forward_to_page(
                    page,
                    cx,
                    move |page, _cx| page.state.select_agent(&agent, None),
                );
                forward_or_local(panel, cx, QuotaIntent::Workbench);
            }
        }
        CopyIdentity => {
            if let Some(row) = panel.state.accounts.iter().find(|a| a.id == id) {
                let identity = super::account_context_menu::identity(row);
                if !identity.is_empty() {
                    let answer = set_clipboard_text(identity);
                    cx.spawn_with(|_cx| async move {
                        answer.await;
                    });
                    // Kit 的 `show_feedback("accountsPage.copied")`：停一会儿自己收。
                    panel.show_notice(
                        "accountsPage.copied",
                        super::quota_popover_view::NoticeTone::Success,
                        cx,
                    );
                }
            }
        }
        Delete => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::account_context_menu::AccountContextAction;
    use super::super::types::AccountView;
    use super::super::view::AccountsPage;
    use super::items_of;

    /// 刷新中的行只禁自己的变更项，复制照常；别的行不受影响（Kit 的同名用例）。
    #[test]
    fn refreshing_disables_mutations_but_not_copy_for_only_that_row() {
        use AccountContextAction::*;
        let mut page = AccountsPage::default();
        for id in ["a", "b"] {
            page.state.accounts.push(AccountView {
                id: id.into(),
                email: Some(format!("{id}@example.org")),
                requires_reauth: true,
                ..Default::default()
            });
        }
        page.state.refreshing_ids.push("a".into());
        let enabled = |page: &AccountsPage, id: &str| {
            items_of(&page.state, page.locale, id, false)
                .into_iter()
                .filter(|i| !i.disabled)
                .filter_map(|i| i.action)
                .collect::<Vec<_>>()
        };
        assert_eq!(enabled(&page, "a"), [CopyIdentity]);
        let normal = [Activate, Refresh, Reauth, CopyIdentity, Delete];
        assert_eq!(enabled(&page, "b"), normal);
        page.state.refreshing_ids.clear();
        assert_eq!(enabled(&page, "a"), normal);
    }
}
