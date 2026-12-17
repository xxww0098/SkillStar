//! 账号右键上下文菜单的纯构造切片。

use crate::i18n::{Locale, t};
use crate::pages::accounts::display::{account_name, can_switch};
use crate::pages::accounts::equality::reauth_copy_keys;
use crate::pages::accounts::types::AccountView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountContextAction {
    Activate,
    Refresh,
    Reauth,
    CopyIdentity,
    OpenAgent,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountContextMenuItem {
    pub label: String,
    pub checked: bool,
    pub disabled: bool,
    pub separator: bool,
    pub action: Option<AccountContextAction>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AccountContextMenuOptions {
    pub serving: bool,
    pub busy: bool,
    pub refreshing: bool,
    pub on_activate: bool,
    pub on_refresh: bool,
    pub on_reauth: bool,
    pub on_open_agent: bool,
    pub on_delete: bool,
}

fn item(label: String, action: AccountContextAction) -> AccountContextMenuItem {
    AccountContextMenuItem {
        label,
        checked: false,
        disabled: false,
        separator: false,
        action: Some(action),
    }
}

fn separator() -> AccountContextMenuItem {
    AccountContextMenuItem {
        label: String::new(),
        checked: false,
        disabled: false,
        separator: true,
        action: None,
    }
}

pub(super) fn identity(account: &AccountView) -> String {
    account
        .email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| account_name(account).trim().to_string())
}

pub fn build_account_context_menu(
    locale: Locale,
    account: &AccountView,
    opts: AccountContextMenuOptions,
) -> Vec<AccountContextMenuItem> {
    let mut items = Vec::new();
    if opts.on_activate && (opts.serving || can_switch(account)) {
        let mut entry = item(
            t(
                locale,
                if opts.serving {
                    "accountsPage.current"
                } else {
                    "accountsPage.switch"
                },
            )
            .to_string(),
            AccountContextAction::Activate,
        );
        entry.checked = opts.serving;
        entry.disabled = opts.serving || opts.busy;
        items.push(entry);
    }
    if opts.on_refresh {
        let mut entry = item(
            t(locale, "common.refresh").to_string(),
            AccountContextAction::Refresh,
        );
        entry.disabled = opts.busy || opts.refreshing;
        items.push(entry);
    }
    if account.requires_reauth && opts.on_reauth {
        let mut entry = item(
            t(locale, reauth_copy_keys(account).action).to_string(),
            AccountContextAction::Reauth,
        );
        entry.disabled = opts.busy;
        items.push(entry);
    }
    if !identity(account).is_empty() {
        if !items.is_empty() {
            items.push(separator());
        }
        items.push(item(
            t(locale, "quotaPopover.copyIdentity").to_string(),
            AccountContextAction::CopyIdentity,
        ));
    }
    if opts.on_open_agent {
        items.push(item(
            t(locale, "quotaPopover.openWorkbench").to_string(),
            AccountContextAction::OpenAgent,
        ));
    }
    if opts.on_delete {
        if !items.is_empty() {
            items.push(separator());
        }
        let mut entry = item(
            t(locale, "common.delete").to_string(),
            AccountContextAction::Delete,
        );
        entry.disabled = opts.busy || opts.refreshing;
        items.push(entry);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> AccountView {
        AccountView {
            id: "a".into(),
            agent: "codex".into(),
            display_name: "Alice".into(),
            requires_reauth: true,
            ..Default::default()
        }
    }

    #[test]
    fn build_menu_orders_separators_and_disables_busy() {
        let opts = AccountContextMenuOptions {
            busy: true,
            on_activate: true,
            on_refresh: true,
            on_reauth: true,
            on_open_agent: true,
            on_delete: true,
            ..Default::default()
        };
        let items = build_account_context_menu(Locale::En, &account(), opts);
        let actions: Vec<_> = items.iter().filter_map(|item| item.action).collect();
        assert_eq!(
            actions,
            vec![
                AccountContextAction::Activate,
                AccountContextAction::Refresh,
                AccountContextAction::Reauth,
                AccountContextAction::CopyIdentity,
                AccountContextAction::OpenAgent,
                AccountContextAction::Delete,
            ]
        );
        assert!(items.iter().any(|item| item.separator));
        assert!(items[0].disabled);
        assert!(
            items
                .iter()
                .filter(|item| !item.separator)
                .all(|item| !item.label.is_empty())
        );
    }

    #[test]
    fn serving_marks_current_checked_and_no_switch_when_disallowed() {
        let mut row = account();
        row.supports_switch = Some(false);
        let opts = AccountContextMenuOptions {
            serving: true,
            on_activate: true,
            ..Default::default()
        };
        let items = build_account_context_menu(Locale::En, &row, opts);
        assert_eq!(items[0].action, Some(AccountContextAction::Activate));
        assert!(items[0].checked);
        assert_eq!(items[0].label, t(Locale::En, "accountsPage.current"));
        row.supports_switch = Some(false);
        let no_activate = build_account_context_menu(
            Locale::En,
            &row,
            AccountContextMenuOptions {
                on_activate: true,
                ..Default::default()
            },
        );
        assert!(
            !no_activate
                .iter()
                .any(|item| item.action == Some(AccountContextAction::Activate))
        );
    }
}
