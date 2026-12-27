//! 账号额度速览窗（托盘弹出的那扇窗 + 账号页工具栏的浮层共用同一个面板）。
//!
//! 面板的骨架（标题栏 / 反馈条 / 分组列表 / 底栏）在 [`panel`]，动作的转发意图在
//! [`intents`]；本文件放面板的状态结构与动作落地（托盘形态），和页面一侧的挂载
//! （Kit 的 `quota_popover_mount.rs` + `quota_popover_actions.rs`）。行的画法在
//! [`super::quota_popover_rows`]。
//!
//! 和 Kit 的两处差别：
//! - Kit 面板挂载在账号页里时用 `Intent` 事件总线把动作转回页面；nsh 面板直接持有页面的
//!   [`Cx`] 句柄（`page` 字段），动作转发是方法调用，语义与 Kit 的 Intent 一一对应。
//! - 长截图分享降级：`runQuotaLongShot` 在 nsh 还没有截屏管线，分享按钮照 Kit 的纯状态机
//!   走 [`crate::quota_long_shot::run_quota_long_shot`]（`supported: false`），弹「当前平台
//!   暂不支持」的说明条（[`NoticeTone::Info`]：不是出错，重试也没用），和 Kit 的通知条一样
//!   停一会儿自己收（[`QuotaPopoverPanel::show_notice`]）。

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use crate::page::Cx;

use super::state::AccountsState;
use super::view::{AccountsPage, PageCx};
use crate::i18n::{Locale, t, tf};

pub(crate) mod intents;
pub(crate) mod panel;

pub(crate) use intents::{QuotaIntent, forward_or_local};

/// 面板的句柄类型。
pub(crate) type PanelCx = Cx<QuotaPopoverPanel>;

/// 通知条的样子。Kit 只分出错 / 办成了（`notice_error`）；nsh 多一种「说明」——长截图在
/// 当前平台做不了，重试也没用，不该画成出错。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoticeTone {
    /// 出错：Danger 三色、警示三角。
    Error,
    /// 办成了：Accent 三色、对勾（Kit 的复制回话）。
    Success,
    /// 说明：Accent 三色、i。
    Info,
}

/// 额度速览窗面板：挂着一份自己的账号快照。挂在账号页里（`page` 有值）时动作转发回
/// 页面。nsh 的托盘速览窗画的也是账号页这一份面板（动作照样转回页面），所以 Kit 那种
/// 「托盘常驻窗里自带域桥、当场做」的独立形态（`page` 为 `None`）在 nsh 里走不到：下面的
/// 独立分支照 Kit 留着，`bridge` 一直是 `None`，只做界面状态、不碰域。
#[derive(Default)]
pub(crate) struct QuotaPopoverPanel {
    pub state: AccountsState,
    pub(crate) minute_clock: Option<Spawned<()>>,
    pub locale: Locale,
    pub expanded: BTreeSet<String>,
    pub(crate) last_expand: Option<std::time::Instant>,
    /// 通知条：文案和样子。经 [`Self::show_notice`] 来，停
    /// [`crate::quota_long_shot::NOTICE_MS`] 自己收。
    pub notice: Option<(String, NoticeTone)>,
    /// 通知条自己收的那盏计时；再来一条就顶掉上一盏。
    pub(crate) notice_clock: Option<Spawned<()>>,
    pub restart_client: Option<String>,
    /// 重启按钮要重启的那个账号 id。
    pub restart_account: Option<String>,
    pub auto_refresh_open: bool,
    pub context_menu_account: Option<String>,
    /// 右键菜单开在哪：那一下按下的位置，根视图坐标（页面的同名字段）。
    pub context_menu_at: Point<Points>,
    pub auto_refresh_slots: std::collections::HashMap<String, super::auto_refresh::AutoRefreshSlot>,
    /// 长截图降级后仍按 Kit 的状态机记 busy（分享按钮转一下再报「不支持」）。
    pub sharing: bool,
    /// 挂载时转发动作回账号页；独立形态下是 `None`（nsh 里走不到，见类型的说明）。
    pub page: Option<PageCx>,
    /// 独立形态自己的域桥：nsh 里没人装（速览窗复用账号页的面板），一直是 `None`。
    pub bridge: Option<std::rc::Rc<dyn super::bridge::AccountsBridge>>,
}

impl QuotaPopoverPanel {
    /// 长截图分享（nsh 降级）：按 Kit 的状态机走一遍，弹「当前平台暂不支持」的说明条。
    /// 文案取 `shareUnsupported`（Kit 在 macOS 上截得了，这条文案 Kit 用不上）。
    fn share_long_shot(&mut self, cx: &PanelCx) {
        let outcome = crate::quota_long_shot::run_quota_long_shot(
            crate::quota_long_shot::QuotaShotInputs::default(),
        );
        self.sharing = outcome.busy;
        let unsupported = outcome
            .notices
            .iter()
            .any(|notice| matches!(notice, crate::quota_long_shot::QuotaShotNoticeKind::Unsupported));
        if unsupported {
            self.show_notice("quotaPopover.shareUnsupported", NoticeTone::Info, cx);
        }
        cx.notify();
    }

    /// 通知条（Kit 的 `show_feedback`）：文案取 `key`，样子取 `tone`，停
    /// [`crate::quota_long_shot::NOTICE_MS`] 自己收。再来一条顶掉上一条，连同它的计时。
    pub(in crate::pages::accounts) fn show_notice(
        &mut self,
        key: &'static str,
        tone: NoticeTone,
        cx: &PanelCx,
    ) {
        use crate::quota_long_shot::NOTICE_MS;
        if let Some(previous) = self.notice_clock.take() {
            previous.cancel();
        }
        self.notice = Some((t(self.locale, key).to_owned(), tone));
        self.notice_clock = Some(cx.spawn_with(|cx| async move {
            timer(std::time::Duration::from_millis(NOTICE_MS)).await;
            // 浮层可能已经收了（条早不在了）：再收一次不碍事。
            cx.with(|panel, cx| {
                panel.notice = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 面板的分钟时钟跟着账号数据走（由 [`Self::sync_from`] 与动作收尾调，渲染不起任务）。
    pub(in crate::pages::accounts) fn update_minute_clock(&mut self, cx: &PanelCx) {
        use crate::chrome::usage_meter::minute_clock;
        let needs = self.state.accounts.iter().any(|account| {
            account
                .usage
                .as_ref()
                .is_some_and(|usage| {
                    usage
                        .windows
                        .iter()
                        // 停用的窗口也画牌与匀速线，一样要按分钟重画。
                        .any(|window| window.resets_at.is_some())
                })
        });
        match (needs, self.minute_clock.take()) {
            (true, Some(existing)) => self.minute_clock = Some(existing),
            (true, None) => self.minute_clock = Some(minute_clock(cx)),
            (false, Some(old)) => old.cancel(),
            (false, None) => {}
        }
    }

    pub(crate) fn commit_order(&mut self, cx: &PanelCx) {
        if let Some(page) = &self.page {
            let (agents, order) = (self.state.agents.clone(), self.state.account_order.clone());
            Self::forward_to_page(page, cx, move |page, _cx| {
                page.state.agents = agents;
                page.state.account_order = order;
                super::state::AccountsState::persist_order(&page.state, page.bridge.as_deref());
            });
            page.notify();
            return;
        }
        self.state.persist_order(self.bridge.as_deref());
        cx.notify();
    }
}

impl QuotaPopoverPanel {
    /// 挂载在页面上时把动作转给页面。面板的事件在页面的借用里分发，直接
    /// `page.with` 会撞重入（page.rs 的借用检查）——推迟到这一拍的任务里落。
    pub(crate) fn forward_to_page(
        page: &PageCx,
        cx: &PanelCx,
        run: impl FnOnce(&mut AccountsPage, &PageCx) + 'static,
    ) {
        let page = page.clone();
        cx.spawn_with(move |_cx| async move {
            page.with(run);
        });
    }

    /// `quota-refresh-{id}` / `quota-refresh-expanded-{id}`：挂载时转发，托盘里自己刷。
    pub fn quota_refresh(&mut self, id: &str, cx: &PanelCx) {
        if let Some(page) = &self.page {
            let id = id.to_owned();
            Self::forward_to_page(page, cx, move |page, cx| page.run_refresh(&id, cx));
            return;
        }
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        if self.state.refreshing_ids.iter().any(|entry| entry == id) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.refreshing_ids.push(id.to_string());
            cx.notify();
            return;
        };
        if self
            .state
            .banner
            .as_ref()
            .and_then(|banner| banner.retry_id.as_deref())
            == Some(id)
        {
            self.state.banner = None;
        }
        self.state.refreshing_ids.push(id.to_string());
        match bridge.refresh(id) {
            Ok(updated) => {
                self.state.accounts =
                    super::equality::upsert_account_row(&self.state.accounts, &updated);
                if updated.is_active {
                    self.state.live = super::equality::upsert_live_from_account(
                        &self.state.live,
                        &updated,
                        None,
                    );
                }
                crate::events::toast(
                    format!(
                        "{} {}",
                        t(self.locale, "common.refresh"),
                        t(self.locale, "common.done")
                    ),
                    crate::events::ToastTone::Success,
                );
            }
            Err(error) => {
                let message = format!("{}: {error}", t(self.locale, "common.refresh"));
                self.state.status = Some(message.clone());
                self.state.banner = Some(super::state::BannerState {
                    tone: "error".to_string(),
                    text: message.clone(),
                    retry_id: Some(id.to_string()),
                });
                crate::events::toast(message, crate::events::ToastTone::Error);
            }
        }
        self.state.refreshing_ids.retain(|entry| entry != id);
        cx.notify();
    }

    /// `quota-switch-{id}`：挂载时转发，托盘里自己切。
    pub fn quota_activate(&mut self, id: &str, cx: &PanelCx) {
        if let Some(page) = &self.page {
            let id = id.to_owned();
            Self::forward_to_page(page, cx, move |page, cx| page.run_activate(&id, cx));
            return;
        }
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        let Some(target) = self.state.accounts.iter().find(|row| row.id == id).cloned() else {
            return;
        };
        if !super::display::can_switch(&target) {
            return;
        }
        let Some(bridge) = self.bridge.clone() else {
            self.state.selected = Some(target.agent.clone());
            cx.notify();
            return;
        };
        self.state.busy_id = Some(id.to_string());
        match bridge.activate(id) {
            Ok(outcome) => {
                self.state.accounts = super::equality::upsert_account_row(
                    &self.state.accounts,
                    &outcome.account,
                );
                if outcome.account.is_active {
                    self.state.live = super::equality::upsert_live_from_account(
                        &self.state.live,
                        &outcome.account,
                        None,
                    );
                }
                crate::events::toast(
                    tf(
                        self.locale,
                        "accountsPage.switchedBanner",
                        &[(
                            "name",
                            &super::display::mask_account_text(
                                &super::display::login_line(&target),
                                self.state.privacy_mode,
                            ),
                        )],
                    ),
                    crate::events::ToastTone::Success,
                );
            }
            Err(error) => {
                let message = format!("{}: {error}", t(self.locale, "accountsPage.switch"));
                self.state.status = Some(message.clone());
                self.state.banner = Some(super::state::BannerState {
                    tone: "error".to_string(),
                    text: message.clone(),
                    retry_id: None,
                });
                crate::events::toast(message, crate::events::ToastTone::Error);
            }
        }
        self.state.busy_id = None;
        cx.notify();
    }

    /// 只有失败的单账号刷新可以直接重试。
    pub fn quota_retry_error(&mut self, cx: &PanelCx) {
        if let Some(id) = self.state.banner.as_ref().and_then(|b| b.retry_id.clone()) {
            self.quota_refresh(&id, cx);
        }
    }

    /// `quota-popover-restart-button`（托盘形态）：重启这个账号的桌面端（D-131）。
    /// 挂载时按钮走 [`intents::forward_or_local`] 转发回页面（Kit 的
    /// `Intent::Restart` → `restart_offered`），不经过这里。
    pub fn quota_restart_client(&mut self, cx: &PanelCx) {
        if self.state.busy_id.is_some() || self.state.batch_busy.is_some() {
            return;
        }
        let Some(id) = self.restart_account.clone() else {
            return;
        };
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let client = self.restart_client.clone().unwrap_or_default();
        self.state.busy_id = Some(id.clone());
        let result = bridge.restart_client(&id);
        super::actions::finish_restart(&mut self.state, self.locale, &client, result);
        self.restart_client = None;
        self.restart_account = None;
        cx.notify();
    }

    /// `quota-popover-auto-opt-{key}`：写 `state.auto_refresh_interval` 并落盘。
    pub fn set_auto_refresh_interval(&mut self, interval: Option<i64>, cx: &PanelCx) {
        let next = super::auto_refresh::normalize_auto_refresh_ms(interval);
        self.state.auto_refresh_interval = next;
        if let Some(page) = &self.page {
            Self::forward_to_page(page, cx, move |page, cx| {
                page.set_auto_refresh_interval(next, cx)
            });
        } else if let Some(bridge) = self.bridge.clone() {
            // 托盘窗口没有父调度器；写失败保留内存里的偏好。
            bridge.save_auto_refresh(next).ok();
        }
        self.auto_refresh_open = false;
        cx.notify();
    }

    /// 托盘窗口里没有工作台可跳时的收场（窗口随壳关闭）。
    fn close_request(&mut self, cx: &PanelCx) {
        cx.notify();
    }
}

/// ===== 页面一侧的挂载（Kit 的 `quota_popover_mount.rs` + `quota_popover_actions.rs`）=====
impl AccountsPage {
    /// 托盘菜单的「刷新全部配额」：全部账号逐个 refresh（串行批次）。
    pub(crate) fn refresh_all_quotas(&mut self, cx: &PageCx) {
        let ids: Vec<_> = self.state.accounts.iter().map(|row| row.id.clone()).collect();
        self.refresh_many(&ids, cx);
    }

    /// 长截图降级：分享态不存在，浮层永远可以直接收。
    pub(crate) fn quota_share_active(&self) -> bool {
        false
    }

    /// `acct-quota-popover-trigger`：打开 / 收起账号额度速览浮层。
    pub fn toggle_quota_popover(&mut self, cx: &PageCx) {
        if self.quota_popover_open {
            self.close_quota_popover(cx);
        } else {
            self.open_quota_popover(cx);
        }
    }

    /// 按当前账号页快照建（或刷新）面板并挂上页面句柄（Kit 的 open_quota_popover）。
    pub fn open_quota_popover(&mut self, cx: &PageCx) {
        let panel = match self.quota_panel.clone() {
            Some(panel) => {
                panel.with(|panel, _cx| {
                    panel.locale = self.locale;
                    panel.state = self.quota_popover_state();
                    panel.auto_refresh_open = false;
                });
                panel
            }
            None => {
                let panel = cx.child(QuotaPopoverPanel {
                    locale: self.locale,
                    state: self.quota_popover_state(),
                    page: Some(cx.clone()),
                    bridge: self.bridge.clone(),
                    ..QuotaPopoverPanel::default()
                });
                self.quota_panel = Some(panel.clone());
                panel
            }
        };
        panel.notify();
        self.quota_popover_open = true;
        self.sync_quota(cx);
        cx.notify();
    }

    /// 页面提交顺序（拖完组）：落盘并同步给开着的面板。
    pub(crate) fn commit_order(&mut self, cx: &PageCx) {
        self.state.persist_order(self.bridge.as_deref());
        if self.quota_popover_open
            && let Some(panel) = &self.quota_panel
        {
            let agents = self.state.agents.clone();
            let order = self.state.account_order.clone();
            panel.with(move |panel, _cx| {
                panel.state.agents = agents;
                panel.state.account_order = order;
            });
            panel.notify();
        }
        let _ = cx;
    }

    /// The page owns account data. Never replace a newer refresh with the
    /// snapshot from the moment the popup opened.
    pub(in crate::pages::accounts) fn sync_quota(&mut self, cx: &PageCx) {
        if self.quota_popover_open
            && let Some(panel) = &self.quota_panel
        {
            let state = self.quota_popover_state();
            let slots = self.auto_refresh_scheduler.slots.clone();
            let restart = self.restart.tray.clone();
            let panel = panel.clone();
            // 面板自己的动作会经 `forward_or_local` 回到页面：那条回调链上 panel 还被
            // listener 借着，同步回写会撞重入——推迟到这一拍的任务里落。
            cx.spawn_with(move |_cx| async move {
                panel.with(move |panel, _cx| {
                    panel.state.loading = state.loading;
                    panel.state.accounts.clone_from(&state.accounts);
                    panel.state.live.clone_from(&state.live);
                    panel.state.refreshing_ids.clone_from(&state.refreshing_ids);
                    panel.state.batch_refreshing = state.batch_refreshing;
                    panel.state.auto_refresh_interval = state.auto_refresh_interval;
                    panel.auto_refresh_slots = slots;
                    panel.restart_account = restart.as_ref().map(|(id, _)| id.clone());
                    panel.restart_client = restart.as_ref().map(|(_, client)| client.clone());
                    panel.state.busy_id.clone_from(&state.busy_id);
                    panel.state.batch_busy = state.batch_busy;
                    panel.state.error.clone_from(&state.error);
                    panel.state.banner.clone_from(&state.banner);
                });
                panel.notify();
                // 面板自己的分钟时钟跟着这份快照走（牌上的倒计时按墙钟分界重画）。
                panel.with(|panel, panel_cx| panel.update_minute_clock(panel_cx));
            });
        }
        self.update_minute_clock(cx);
        self.ensure_auto_refresh_scheduler(cx);
    }

    pub fn close_quota_popover(&mut self, cx: &PageCx) {
        self.native_quota = false;
        self.quota_popover_open = false;
        if let Some(panel) = &self.quota_panel {
            panel.with(|panel, _cx| {
                panel.auto_refresh_open = false;
                panel.context_menu_account = None;
                panel.last_expand = None;
                // 通知条连同它的计时一起收（Kit 的 `share_feedback = None` + `notice = None`）。
                if let Some(clock) = panel.notice_clock.take() {
                    clock.cancel();
                }
                if let Some(clock) = panel.minute_clock.take() {
                    clock.cancel();
                }
                panel.notice = None;
            });
            let masked = panel.read(|panel| panel.state.privacy_mode);
            self.state.privacy_mode = masked;
            panel.notify();
        }
        cx.notify();
    }

    fn quota_popover_state(&self) -> AccountsState {
        self.state.clone()
    }
}
