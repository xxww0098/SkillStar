//! 账号页的布局与交互。

use std::rc::Rc;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::{Locale, t, tf};
use crate::pages::accounts::add_dialog_view;
use crate::pages::accounts::add_flow::AddDialogState;
use crate::pages::accounts::auto_refresh::{
    AUTO_REFRESH_OPTIONS, auto_refresh_preview_text, auto_refresh_trigger_label,
    format_auto_refresh_option,
};
use crate::pages::accounts::auto_refresh_scheduler::AutoRefreshScheduler;
use crate::pages::accounts::bridge::AccountsBridge;
use crate::pages::accounts::check_in::{CheckInFace, check_in_face, check_in_line};
use crate::pages::accounts::dialog_views;
use crate::pages::accounts::display::{account_name, can_switch, switch_unsupported_tip};
use crate::pages::accounts::equality::is_api_key;
use crate::pages::accounts::filter::{
    AccountFilter, AccountSortBy, AccountViewMode, FilterSortOptions, SortDirection,
    filter_and_sort_accounts,
};
use crate::pages::accounts::quota_popover_view::QuotaPopoverView;
use crate::pages::accounts::state::AccountsState;
use crate::pages::accounts::types::AccountView;
use crate::pages::accounts::usage_backdrop;
use crate::pages::accounts::usage_section_view;
use crate::theme::{ThemeMode, Token};

#[derive(Default)]
pub struct AccountsPage {
    pub state: AccountsState,
    pub minute_clock: Option<Task<()>>,
    pub account_scroll: list::AccountRows,
    pub locale: Locale,
    pub mode: ThemeMode,
    pub filter_open: bool,
    pub sort_open: bool,
    pub auto_refresh_open: bool,
    pub add: AddDialogState,
    pub reset_confirm_account: Option<String>,
    pub reset_card_chosen: String,
    pub pending_reset: Option<super::reset_card_actions::ConfirmedReset>,
    pub restart: super::actions::RestartPrompt,
    pub refresh_batch: Option<super::actions::RefreshBatch>,
    pub context_menu_account: Option<String>,
    pub context_menu_position: Point<Pixels>,
    /// 真动作桥（`ShellView::new_bootstrapped` 经 `bridge::attach_accounts_bridge` 注入）。
    pub bridge: Option<Rc<dyn AccountsBridge>>,
    /// 全局账号额度速览浮层（`QuotaPopoverView`）是否打开；入口是 toolbar 的
    /// `acct-quota-popover-trigger`。
    pub quota_popover_open: bool,
    pub native_quota: bool,
    pub quota_subscription: Option<Subscription>,
    pub bus: Option<Entity<crate::events::ShellEventBus>>,
    /// 按需创建的额度速览视图（和账号页共用同一枚 bridge）。
    pub quota_popover: Option<Entity<QuotaPopoverView>>,
    /// 错峰自动刷新调度器的运行时状态与任务句柄。
    pub auto_refresh_scheduler: AutoRefreshScheduler,
}

mod card;
mod card_actions;
mod content;
mod list;
mod title;
mod toolbar;
pub(super) use toolbar::refresh_menu;

impl AccountsPage {
    pub(crate) fn reset_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.reset_confirm_account.as_deref()?;
        let account = self.state.accounts.iter().find(|row| row.id == id)?;
        Some(dialog_views::reset_confirm_dialog(self, account, cx).into_any_element())
    }

    fn agent_rows(&self) -> Vec<AccountView> {
        match self.state.selected.as_deref() {
            Some(agent) => self
                .state
                .accounts
                .iter()
                .filter(|row| row.agent == agent)
                .cloned()
                .collect(),
            None => self.state.accounts.clone(),
        }
    }

    pub(super) fn selected_visible_ids(&self) -> Vec<String> {
        let visible = self.visible_rows();
        self.state
            .selected_ids
            .iter()
            .filter(|id| visible.iter().any(|row| &row.id == *id))
            .cloned()
            .collect()
    }

    fn visible_rows(&self) -> Vec<AccountView> {
        self.sorted_rows(&self.state.search_query, self.state.filter)
    }

    pub(crate) fn dismiss_menu(&mut self, cx: &mut Context<Self>) -> bool {
        if !(self.filter_open
            || self.sort_open
            || self.auto_refresh_open
            || self.context_menu_account.is_some())
        {
            return false;
        }
        self.filter_open = false;
        self.sort_open = false;
        self.auto_refresh_open = false;
        self.context_menu_account = None;
        cx.notify();
        true
    }

    fn sorted_rows(&self, query: &str, filter: AccountFilter) -> Vec<AccountView> {
        let rows = self.agent_rows();
        let serving_id = rows
            .iter()
            .find(|row| self.state.serving(row))
            .map(|row| row.id.as_str());
        let custom_order = self
            .state
            .selected
            .as_ref()
            .and_then(|agent| self.state.account_order.get(agent))
            .map(Vec::as_slice);
        filter_and_sort_accounts(
            &rows,
            &FilterSortOptions {
                query,
                filter,
                sort_by: self.state.sort_by,
                sort_dir: self.state.sort_dir,
                serving_id,
                custom_order,
            },
        )
    }
}

impl gpui_kit::EventEmitter<crate::toolbar::BarHeight> for AccountsPage {}

impl Render for AccountsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = crate::caption::right(window, cx);
        let now = chrono::Utc::now().timestamp();
        if self.state.accounts.iter().any(|account| {
            account
                .check_in
                .as_ref()
                .is_some_and(|check| check.ask_again_at > now)
                || account.usage.as_ref().is_some_and(|usage| {
                    usage.subscription_expires_at.is_some_and(|at| at > now)
                        || usage
                            .windows
                            .iter()
                            // 停用的窗口也画牌与匀速线，一样要按分钟重画。
                            .any(|window| window.resets_at.is_some())
                })
        }) {
            self.minute_clock
                .get_or_insert_with(|| super::usage_section_view::minute_clock(cx));
        } else {
            self.minute_clock = None;
        }
        self.ensure_auto_refresh_scheduler(cx);
        let mut page = crate::toolbar::page_root(cx)
            .id("acct-page")
            .flex()
            .flex_col()
            .size_full()
            .relative()
            .child(
                div()
                    .id("acct-top-drag")
                    .pr(px(crate::caption::band_pad_right(caption)))
                    .flex()
                    .flex_row()
                    .w_full()
                    .flex_shrink_0()
                    .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
                    .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
                    .child(
                        div()
                            .id("accounts-toolbar-drag")
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(self.toolbar(window, cx))
                            .test_support(),
                    )
                    .test_support(),
            )
            .child(self.content(cx));
        if self.bus.is_none() {
            page = page.children(self.reset_layer(cx));
        }
        if let Some(id) = self.context_menu_account.as_deref() {
            page = page.children(super::account_context_menu_view::overlay(
                self,
                id,
                self.context_menu_position,
                cx,
            ));
        }
        if self.bus.is_none() && self.add.is_open() {
            page = page.child(add_dialog_view::add_dialog(self, cx));
        }
        if self.quota_popover_open && !self.native_quota {
            page = page.child(self.quota_popover_layer(cx));
        }
        page.test_support()
    }
}
fn account_view_mode_key(mode: AccountViewMode) -> &'static str {
    match mode {
        AccountViewMode::Compact => "accountsPage.viewCompact",
        AccountViewMode::List => "accountsPage.viewList",
        AccountViewMode::Grid => "accountsPage.viewGrid",
    }
}

fn account_view_mode_icon(mode: AccountViewMode) -> &'static str {
    match mode {
        AccountViewMode::Compact => "rows3",
        AccountViewMode::List => "list",
        AccountViewMode::Grid => "layoutGrid",
    }
}

fn account_sort_label(locale: Locale, sort_by: AccountSortBy) -> String {
    t(
        locale,
        match sort_by {
            AccountSortBy::Default => "accountsPage.sortDefault",
            AccountSortBy::Quota => "accountsPage.sortQuota",
            AccountSortBy::LastUsed => "accountsPage.sortLastUsed",
            AccountSortBy::CreatedAt => "accountsPage.sortCreatedAt",
        },
    )
    .to_string()
}

fn account_filter_label(locale: Locale, filter: AccountFilter, total: usize) -> String {
    match filter {
        AccountFilter::All => tf(
            locale,
            "accountsPage.filterAll",
            &[("count", &total.to_string())],
        ),
        AccountFilter::Reauth => t(locale, "accountsPage.filterReauth").to_string(),
        AccountFilter::Error => t(locale, "accountsPage.filterQuotaError").to_string(),
        other => other.as_str().to_uppercase(),
    }
}
