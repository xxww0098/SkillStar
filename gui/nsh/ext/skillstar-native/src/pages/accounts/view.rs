//! 账号页的骨架：[`AccountsPage`] 的状态和整页视图。
//!
//! Kit 的 `view.rs` 把 render 拆在 `view/{toolbar,content,list,card,card_actions,title}`；
//! nsh 里这些拆分见同目录的对应文件。和 Kit 的差别：Kit 的页面存 `mode`（gpui 窗口主题），
//! nsh 的视图函数在渲染时读 [`crate::theme::mode`]，页面不存；右键菜单的坐标
//! （`context_menu_position`）也不存——nsh 的 [`crate::chrome::menu_at`] 把菜单锚在
//! 触发行上。托盘额度速览窗在 [`super::quota_popover_view`]（页面内浮层）和壳的
//! `shell/tray.rs`（托盘弹出的那扇窗）。

use std::{cell::Cell, rc::Rc};

use nsh_core::prelude::*;

use super::{
    actions::{RefreshBatch, RestartPrompt},
    add_flow::AddDialogState,
    auto_refresh_scheduler::AutoRefreshScheduler,
    bridge::AccountsBridge,
    filter::{AccountFilter, AccountSortBy, AccountViewMode, FilterSortOptions, filter_and_sort_accounts},
    quota_popover_view::QuotaPopoverPanel,
    state::AccountsState,
    types::AccountView,
};
use crate::{
    i18n::Locale,
    page::Cx,
    toolbar::page_root,
};

/// 账号页的句柄。
pub(super) type PageCx = Cx<AccountsPage>;

/// 账号页。
pub(crate) struct AccountsPage {
    pub state: AccountsState,
    /// 到点就整页重画的分钟时钟（牌上的倒计时按墙钟分界走）；没有要按分钟重画的
    /// 窗口时收掉。
    pub minute_clock: Option<Spawned<()>>,
    /// 账号列表的滚动容器：换 agent 或检索把它滚回顶上。第一次要它时才建——句柄归
    /// 建它那一刻所在的那一方，得在页面的生命周期下建（监听器里），不在 `Default` 里。
    pub account_scroll: Option<ElementRef>,
    /// 速览窗「需关注」带出来的那张卡的落位句柄（Kit `list.rs` 的「落位」）：卡挂着它，布局
    /// 一完 `reveal` 把卡滚到视口顶上。句柄归界面不归某一轮（[`crate::chrome::field`] 的焦点
    /// 句柄同一做法）：请求可能在页面建好之前就写在状态里，没有监听器可替它建，渲染到那张
    /// 卡时才建（[`Self::reveal_anchor`]）。挂过就留在那张卡上（[`Self::reveal_anchor_on`]）：
    /// `reveal` 的命令到下一次提交才换成滚动，那一刻卡还得带着句柄；换一张卡才挪走。
    pub reveal_anchor: Cell<Option<ElementRef>>,
    pub reveal_anchor_on: Cell<Option<String>>,
    pub locale: Locale,
    /// 行区量到的宽度：网格 / 紧凑视图一行排几张卡按它算（Kit 的 `scroll.width`）。
    pub board_width: crate::card_shell::BoardWidth,
    /// 顶栏量到的高度（[`page_bar`] 写）：壳给浮层让位的依据。
    pub bar_height: f32,
    /// ⌘F 交下来的那一次：下一轮重画把焦点放进搜索框，只管一轮。
    pub focus_search: bool,
    /// 这一页是不是当前页（壳的 [`crate::shell::PageHost::set_active`] 写，每回渲染开头校一遍）。
    /// 壳开口之前当作在前：页面自己的夹具不带壳，页内的额度浮层画在页面自己的根里
    /// （`content` 的挂点）；壳只在账号页不在前时替它画（[`crate::shell::PageHost::layer_view`]）。
    pub page_active: bool,
    pub filter_open: bool,
    pub sort_open: bool,
    pub auto_refresh_open: bool,
    pub add: AddDialogState,
    pub reset_confirm_account: Option<String>,
    pub reset_card_chosen: String,
    pub pending_reset: Option<super::reset_card_actions::ConfirmedReset>,
    pub restart: RestartPrompt,
    pub refresh_batch: Option<RefreshBatch>,
    pub context_menu_account: Option<String>,
    /// 右键菜单开在哪：那一下按下的位置，根视图坐标（Kit 的 `context_menu_position`）。
    pub context_menu_at: Point<Points>,
    /// 真动作桥（产品入口由 [`super::real_bridge::install_accounts_bridge`] 挂；测试装假桥）。
    pub bridge: Option<Rc<dyn AccountsBridge>>,
    /// 页内额度速览浮层开没开；入口是 toolbar 的 `acct-quota-popover-trigger`（只在没挂进壳的
    /// 独立视图里，见 [`Self::in_shell`]）。
    pub quota_popover_open: bool,
    /// 挂在壳里（Kit 的 `bus.is_some()`）：壳里有托盘图标和 ⌘⇧U 进速览窗，工具栏不再给入口。
    pub in_shell: bool,
    /// 这回的额度速览画在托盘那扇独立窗里（壳经 [`super::host`] 置位）；页内不再画浮层。
    pub native_quota: bool,
    /// 额度速览面板（和托盘窗口共用同一个视图；开过一次就一直留着）。
    pub quota_panel: Option<Cx<QuotaPopoverPanel>>,
    /// 错峰自动刷新调度器的运行时状态与任务句柄。
    pub auto_refresh_scheduler: AutoRefreshScheduler,
}

impl Default for AccountsPage {
    fn default() -> Self {
        Self {
            state: AccountsState::default(),
            minute_clock: None,
            account_scroll: None,
            reveal_anchor: Cell::new(None),
            reveal_anchor_on: Cell::new(None),
            locale: Locale::default(),
            board_width: Default::default(),
            bar_height: 0.0,
            focus_search: false,
            page_active: true,
            filter_open: false,
            sort_open: false,
            auto_refresh_open: false,
            add: AddDialogState::default(),
            reset_confirm_account: None,
            reset_card_chosen: String::new(),
            pending_reset: None,
            restart: RestartPrompt::default(),
            refresh_batch: None,
            context_menu_account: None,
            context_menu_at: Point::default(),
            bridge: None,
            quota_popover_open: false,
            in_shell: false,
            native_quota: false,
            quota_panel: None,
            auto_refresh_scheduler: AutoRefreshScheduler::default(),
        }
    }
}

impl AccountsPage {
    pub(crate) fn in_shell() -> Self {
        Self {
            in_shell: true,
            ..Self::default()
        }
    }

    /// 当前 agent 下的账号（没选 agent 是全部）。
    pub(super) fn agent_rows(&self) -> Vec<AccountView> {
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

    /// 多选里落在当前视图上的那些 id（批量删除只删看得见的）。
    pub(super) fn selected_visible_ids(&self) -> Vec<String> {
        let visible = self.visible_rows();
        self.state
            .selected_ids
            .iter()
            .filter(|id| visible.iter().any(|row| &row.id == *id))
            .cloned()
            .collect()
    }

    pub(super) fn visible_rows(&self) -> Vec<AccountView> {
        self.sorted_rows(&self.state.search_query, self.state.filter)
    }

    /// 开着的下拉 / 右键菜单收掉：壳派 Esc 时先问这一页。
    pub(crate) fn dismiss_menu(&mut self) -> bool {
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
        true
    }

    /// 按检索词、筛选与排序把当前 agent 的账号排出来（拖动落库用全量默认序，
    /// Kit 的拖动回调同样取 `sorted_rows("", AccountFilter::All)`）。
    pub(super) fn sorted_rows(&self, query: &str, filter: AccountFilter) -> Vec<AccountView> {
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

    /// 把账号列表滚回顶上（换 agent、检索词变了）。
    pub(super) fn scroll_rows_to_top(&mut self) {
        let rail = *self.account_scroll.get_or_insert_with(element_ref);
        rail.scroll_to(point(px(0.0), px(0.0)), false);
    }

    /// 这张卡要不要带落位句柄：速览窗带出来的那张卡，和上一次带过的那张（句柄留在它身上，
    /// 见 [`Self::reveal_anchor`]）。请求带出别的卡时把句柄挪过去。渲染里调，只碰 `Cell`。
    pub(super) fn carries_reveal_anchor(&self, id: &str) -> bool {
        let requested = self.state.reveal_account_id.as_deref();
        let carrying = self.reveal_anchor_on.take();
        let on = match requested {
            // 请求带出别的卡：句柄挪过去。
            Some(target) if carrying.as_deref() != Some(target) => Some(target.to_owned()),
            _ => carrying,
        };
        let carries = on.as_deref() == Some(id);
        self.reveal_anchor_on.set(on);
        carries
    }

    /// 落位句柄：没有就建一个归界面的。渲染里调（只碰 `Cell`）——句柄要活得比一轮渲染久，
    /// 所以不归那一轮的 owner，也不归页面（请求不用经过监听器）。
    pub(super) fn reveal_anchor(&self) -> ElementRef {
        if let Some(handle) = self.reveal_anchor.get() {
            return handle;
        }
        let handle = Owner::detached().run(element_ref);
        self.reveal_anchor.set(Some(handle));
        handle
    }

    /// 速览窗带出来的那张卡布局完了：请求取走，卡落到视口顶上。Kit 把它所在的行滚到视口顶
    /// （`ListOffset { item_ix: index / columns, offset_in_item: 0 }`），`reveal` 的 `Start`
    /// 同义；够不着顶的末行停在底上，整张卡也在视口里。不演动画（Kit 的 `scroll_to` 同）。
    /// Kit 落位后还按「列数或行高变没变」重落一次：那是虚拟列表按统一行高估算的账；nsh 的
    /// 行区是真布局，`reveal` 用的就是这一轮量完的几何，不用重落。
    ///
    /// 取走之后重画一轮，布局监听这才摘掉：下次再带出同一张卡，重新挂上才算新监听、才会
    /// 再报一次布局（节点框没变时引擎只给「原来没听」的监听报一次）。
    pub(super) fn land_reveal(&mut self, id: &str, handle: ElementRef, cx: &PageCx) {
        if self.state.reveal_account_id.as_deref() != Some(id) {
            return;
        }
        self.state.reveal_account_id = None;
        handle.reveal(RevealOptions::default().animated(false));
        cx.notify();
    }

    /// 落位请求对不上任何可见行就作废：Kit 在渲染里当场取走，不让它留到以后（等那张卡哪天
    /// 出现了再滚过去）。`select_agent` 清检索词、复位筛选，带出来的卡正常都在，查无此号
    /// 才走到这里。加载中行区还没画，请求留着。
    pub(super) fn settle_reveal(&mut self) {
        if self.state.loading {
            return;
        }
        let visible = self.visible_rows();
        if self
            .state
            .reveal_account_id
            .as_deref()
            .is_some_and(|id| !visible.iter().any(|row| row.id == id))
        {
            self.state.reveal_account_id = None;
        }
    }
}

/// 视图模式在工具栏菜单里的词条与图标（Kit 的 `view.rs` 底部助手）。
pub(super) fn account_view_mode_key(mode: AccountViewMode) -> &'static str {
    match mode {
        AccountViewMode::Compact => "accountsPage.viewCompact",
        AccountViewMode::List => "accountsPage.viewList",
        AccountViewMode::Grid => "accountsPage.viewGrid",
    }
}

pub(super) fn account_view_mode_icon(mode: AccountViewMode) -> &'static str {
    match mode {
        AccountViewMode::Compact => "rows3",
        AccountViewMode::List => "list",
        AccountViewMode::Grid => "layoutGrid",
    }
}

pub(super) fn account_sort_label(locale: Locale, sort_by: AccountSortBy) -> String {
    crate::i18n::t(
        locale,
        match sort_by {
            AccountSortBy::Default => "accountsPage.sortDefault",
            AccountSortBy::Quota => "accountsPage.sortQuota",
            AccountSortBy::LastUsed => "accountsPage.sortLastUsed",
            AccountSortBy::CreatedAt => "accountsPage.sortCreatedAt",
        },
    )
    .to_owned()
}

pub(super) fn account_filter_label(locale: Locale, filter: AccountFilter, total: usize) -> String {
    use crate::i18n::{t, tf};
    match filter {
        AccountFilter::All => tf(locale, "accountsPage.filterAll", &[("count", &total.to_string())]),
        AccountFilter::Reauth => t(locale, "accountsPage.filterReauth").to_owned(),
        AccountFilter::Error => t(locale, "accountsPage.filterQuotaError").to_owned(),
        other => other.as_str().to_uppercase(),
    }
}

/// 账号页的视图：顶栏（检索、视图切换、筛选、排序、添加…）+ 内容区。
///
/// 顶栏是窗口的拖动区（里面的输入框和按钮照常响应），上下留白和别的页的
/// [`crate::toolbar::page_bar`] 一样。工具栏窄了会折行，所以这条 band 不定高：量到多高写进
/// `bar_height`，壳的通知带和浮层照它让位（变了才重画）。
///
/// 分钟时钟与错峰调度器不在渲染里起（渲染只拿 `&P`）：页面状态每轮更新轮收尾
/// 都过 [`AccountsPage::sync_quota`]，时钟与调度跟着它走。
pub(super) fn root(page: &AccountsPage, cx: &PageCx) -> AnyElement {
    let theme = crate::theme::mode().get();
    page_root()
        .test_id("acct-page")
        .flex()
        .flex_col()
        .size_full()
        .child(
            view()
                .test_id("acct-top-drag")
                .window_drag(true)
                .on_layout(cx.listener(|page, cx, bounds: &Bounds<Points>| {
                    let height = bounds.size.height.0;
                    // 每次布局都会来：只有真的变了才记、才重画，不然自己把自己再画一遍。
                    let changed = height > 0.0 && page.bar_height != height;
                    if changed {
                        page.bar_height = height;
                    }
                    if changed {
                        cx.notify();
                    }
                }))
                .flex()
                .flex_row()
                .w_full()
                .flex_shrink_0()
                .pt(px(crate::toolbar::PAGE_BAR_BAND_PADDING_TOP))
                .pb(px(crate::toolbar::PAGE_BAR_BAND_PADDING_BOTTOM))
                // 右上角的窗口按钮（Windows）在这里让出来。
                .pr(px(crate::toolbar::page_bar_right_inset(
                    crate::caption::right(),
                )))
                .child(
                    view()
                        .test_id("accounts-toolbar-drag")
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(super::toolbar::toolbar(page, theme, cx)),
                ),
        )
        .child(super::content::content(page, cx, theme))
        .into_element()
}

/// 页面的根（给 `Cx::view` 用）与重置确认弹窗层（壳的 dialog 之外的页内弹窗由
/// [`super::dialog_views`] 画；确认卡走壳层 [`crate::dialog::Confirm`]）。
pub(crate) fn page_root_view(page: &AccountsPage, cx: &PageCx) -> AnyElement {
    let mut root = root(page, cx);
    if let Some(id) = page.reset_confirm_account.as_deref()
        && let Some(account) = page.state.accounts.iter().find(|row| row.id == id) {
            root = view()
                .child(root)
                .child(super::dialog_views::reset_confirm_dialog(page, cx, account))
                .into_element();
        }
    if page.add.is_open() {
        root = view()
            .child(root)
            .child(super::add_dialog_view::add_dialog(page, cx))
            .into_element();
    }
    root
}

impl AccountsPage {
    /// 托盘「刷新全部配额」的门：Kit 由壳按额度入口开关调用；nsh 的壳在
    /// `refresh_from_tray` 里已经判过开关，这里只看页面手上有活没有。
    pub(super) fn prefs_gate(&self) -> bool {
        !self.state.batch_refreshing
    }
}
