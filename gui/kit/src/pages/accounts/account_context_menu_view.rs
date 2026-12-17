//! 账号右键上下文菜单的 GPUI 呈现。

use gpui_kit::TestSupportExt as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::accounts::account_context_menu::{
    AccountContextAction, AccountContextMenuOptions, build_account_context_menu,
};
use crate::pages::accounts::types::AccountView;

#[derive(Clone)]
pub struct AccountContextMenuView {
    pub account: AccountView,
    pub opts: AccountContextMenuOptions,
}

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

impl Render for AccountContextMenuView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = build_account_context_menu(Locale::ZhCn, &self.account, self.opts);
        let mut menu = div().id("account-context-menu").flex().flex_col();
        for item in &items {
            if item.separator {
                continue;
            }
            if let Some(action) = item.action {
                menu = menu.child(
                    div()
                        .id(format!("account-context-menu-{}", action_slug(action)))
                        .child(item.label.clone())
                        .test_support(),
                );
            }
        }
        menu.test_support()
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) mod native;

use super::{
    account_context_menu::AccountContextMenuItem,
    quota_popover_view::{Intent, QuotaPopoverView},
    state::AccountsState,
    view::AccountsPage,
};
use crate::theme::{ThemeMode, Token};
use gpui_kit::prelude::FluentBuilder as _;

pub(super) trait MenuHost: Sized + 'static {
    const TRAY: bool;
    fn data(&self) -> (&AccountsState, Locale, ThemeMode);
    fn set_menu(&mut self, account: Option<String>, point: Point<Pixels>);
    fn perform(
        &mut self,
        action: AccountContextAction,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    fn items(&self, id: &str) -> Vec<AccountContextMenuItem> {
        let (state, locale, _) = self.data();
        let Some(account) = state.accounts.iter().find(|a| a.id == id) else {
            return vec![];
        };
        let refreshing = state.refreshing_ids.iter().any(|entry| entry == id);
        build_account_context_menu(
            locale,
            account,
            AccountContextMenuOptions {
                serving: state.serving(account),
                busy: state.row_busy(id) || Self::TRAY && state.busy_id.is_some(),
                refreshing,
                on_activate: true,
                on_refresh: true,
                on_reauth: true,
                on_open_agent: Self::TRAY,
                on_delete: !Self::TRAY,
            },
        )
    }

    fn choose(
        &mut self,
        action: AccountContextAction,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_menu(None, Point::default());
        // 系统菜单打开期间，后台对账可能已经移除账号或改变在役状态。
        if self
            .items(id)
            .iter()
            .any(|item| item.action == Some(action) && !item.disabled)
        {
            self.perform(action, id, window, cx);
        }
        cx.notify();
    }
}

impl MenuHost for AccountsPage {
    const TRAY: bool = false;
    fn data(&self) -> (&AccountsState, Locale, ThemeMode) {
        (&self.state, self.locale, self.mode)
    }
    fn set_menu(&mut self, account: Option<String>, point: Point<Pixels>) {
        self.context_menu_account = account;
        self.context_menu_position = point;
    }
    fn perform(
        &mut self,
        action: AccountContextAction,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use AccountContextAction::*;
        match action {
            Activate => self.run_activate(id, cx),
            Refresh => self.run_refresh(id, cx),
            Reauth => self.run_reauth(id, cx),
            Delete => self.request_remove(id, window, cx),
            CopyIdentity => self.copy_identity(id, cx),
            OpenAgent => {}
        }
    }
}

impl MenuHost for QuotaPopoverView {
    const TRAY: bool = true;
    fn data(&self) -> (&AccountsState, Locale, ThemeMode) {
        (&self.state, self.locale, self.mode)
    }
    fn set_menu(&mut self, account: Option<String>, point: Point<Pixels>) {
        self.context_menu_account = account;
        self.context_menu_position = point;
    }
    fn perform(
        &mut self,
        action: AccountContextAction,
        id: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use AccountContextAction::*;
        let Some(row) = self.state.accounts.iter().find(|a| a.id == id) else {
            return;
        };
        match action {
            Activate => self.quota_activate(id, cx),
            Refresh => self.quota_refresh(id, cx),
            Reauth => cx.emit(Intent::Reauth(id.to_owned())),
            OpenAgent => cx.emit(Intent::OpenAgent(row.agent.clone())),
            CopyIdentity => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    super::account_context_menu::identity(row),
                ));
                self.show_feedback("accountsPage.copied", false, false, cx);
            }
            Delete => {}
        }
    }
}

pub(super) fn with_context(
    el: Stateful<Div>,
    id: &str,
    cx: &Context<QuotaPopoverView>,
) -> Stateful<Div> {
    let id = id.to_owned();
    el.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |view, event: &MouseDownEvent, window, cx| {
            open(view, &id, event.position, window, cx);
        }),
    )
}

pub(super) fn open<V: MenuHost>(
    host: &mut V,
    id: &str,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut Context<V>,
) {
    cx.stop_propagation();
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if native::popup(host.items(id), id, position, _window, cx) {
        return;
    }
    host.set_menu(Some(id.to_owned()), position);
    cx.notify();
}

pub(super) fn overlay<V: MenuHost>(
    host: &V,
    id: &str,
    position: Point<Pixels>,
    cx: &Context<V>,
) -> Option<AnyElement> {
    let items = host.items(id);
    if items.is_empty() {
        return None;
    }
    let mode = host.data().2;
    let mut menu = div()
        .id("account-context-menu")
        .flex()
        .flex_col()
        .w(px(180.))
        .p(px(4.))
        .rounded(px(8.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .text_color(Token::Fg.color(mode))
        .bg(Token::Card.color(mode))
        .shadow_lg()
        .occlude()
        .on_mouse_down_out(cx.listener(|host, _, _, cx| {
            host.set_menu(None, Point::default());
            cx.notify();
        }));
    for item in items {
        let Some(action) = item.action else {
            menu = menu.child(div().h(px(1.)).my(px(3.)).bg(Token::BorderSoft.color(mode)));
            continue;
        };
        let id = id.to_owned();
        menu = menu.child(
            div()
                .id(format!("account-context-menu-{}", action_slug(action)))
                .h(px(26.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(5.))
                .px(px(6.))
                .text_size(px(11.))
                .aria_label(item.label.clone())
                .child(div().size(px(12.)).when(item.checked, |el| {
                    el.child(crate::icons::icon("check", 12., Token::Fg.color(mode)))
                }))
                .child(item.label)
                .when(item.disabled, |el| el.opacity(0.45))
                .when(!item.disabled, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                        .on_click(cx.listener(move |host, _, window, cx| {
                            cx.stop_propagation();
                            host.choose(action, &id, window, cx);
                        }))
                })
                .test_support(),
        );
    }
    Some(
        deferred(
            anchored()
                .position(position)
                .snap_to_window_with_margin(px(4.))
                .child(menu.test_support()),
        )
        .with_priority(3)
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{AccountContextAction, AccountView, AccountsPage, MenuHost};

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
        let enabled = |page: &AccountsPage, id| {
            page.items(id)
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
