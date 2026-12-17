//! 账号页浮层和系统托盘窗口共用同一份额度视图。
use gpui_kit::TestSupportExt as _;
use gpui_kit::*;

use crate::pages::accounts::quota_popover_view::QuotaPopoverView;
use crate::pages::accounts::state::AccountsState;
use crate::pages::accounts::view::AccountsPage;

impl AccountsPage {
    pub(crate) fn refresh_all_quotas(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<_> = self
            .state
            .accounts
            .iter()
            .map(|row| row.id.clone())
            .collect();
        self.refresh_many(&ids, cx);
    }

    pub(crate) fn quota_share_active(&self, cx: &App) -> bool {
        self.quota_popover_open
            && self.quota_popover.as_ref().is_some_and(|panel| {
                let view = panel.read(cx);
                view.sharing || view.share_picker_open
            })
    }

    /// `acct-quota-popover-trigger`：打开 / 收起账号额度速览浮层。
    pub fn toggle_quota_popover(&mut self, cx: &mut Context<Self>) {
        if self.quota_share_active(cx) {
            return;
        }
        if self.quota_popover_open {
            self.close_quota_popover(cx);
        } else {
            self.open_quota_popover(cx);
        }
    }

    /// 按当前账号页快照建（或刷新）`QuotaPopoverView` 并挂上账号页的 bridge。
    pub fn open_quota_popover(&mut self, cx: &mut Context<Self>) {
        let state = self.quota_popover_state();
        match self.quota_popover.clone() {
            Some(view) => view.update(cx, |view, cx| {
                view.fit_window = self.native_quota;
                view.mode = self.mode;
                view.locale = self.locale;
                view.state = state;
                view.auto_refresh_open = false;
                cx.notify();
            }),
            None => {
                let view = cx.new(|_| QuotaPopoverView {
                    state,
                    mounted: true,
                    fit_window: self.native_quota,
                    mode: self.mode,
                    locale: self.locale,
                    ..Default::default()
                });
                if let Some(bridge) = self.bridge.clone() {
                    view.update(cx, |view, _| view.set_bridge(bridge));
                }
                self.quota_subscription = Some(cx.subscribe(
                    &view,
                    |page, panel, intent: &super::quota_popover_view::Intent, cx| {
                        use super::quota_popover_view::Intent;
                        match intent {
                            Intent::OrderChanged => {
                                let source = &panel.read(cx).state;
                                page.state.agents.clone_from(&source.agents);
                                page.state.account_order.clone_from(&source.account_order);
                                page.state.persist_order(page.bridge.as_deref());
                                cx.notify();
                                return;
                            }
                            Intent::Privacy(value) => {
                                page.state.privacy_mode = *value;
                                cx.notify();
                                return;
                            }
                            #[cfg(target_os = "macos")]
                            Intent::ShareDismissed => return page.close_quota_popover(cx),
                            Intent::AutoRefresh(interval) => {
                                return page.set_auto_refresh_interval(*interval, cx);
                            }
                            Intent::Refresh(id) => return page.run_refresh(id, cx),
                            Intent::RefreshAll => return page.refresh_all_quotas(cx),
                            Intent::Activate(id) => return page.run_activate(id, cx),
                            Intent::Restart(id) => return page.restart_offered(id, cx),
                            Intent::DismissError => {
                                page.state.dismiss_error();
                                page.sync_quota(cx);
                                cx.notify();
                                return;
                            }
                            Intent::DismissRestart => return page.dismiss_restart(cx),
                            _ => page.close_quota_popover(cx),
                        }
                        if let Intent::OpenAgent(agent) = intent {
                            page.state.select_agent(agent, None);
                        }
                        if let Intent::Reveal(id) | Intent::Reauth(id) | Intent::Reset(id) = intent
                        {
                            let Some(row) = page
                                .state
                                .accounts
                                .iter()
                                .find(|row| row.id == *id)
                                .cloned()
                            else {
                                return;
                            };
                            page.state.select_agent(&row.agent, Some(id));
                            match intent {
                                Intent::Reauth(_) => page.run_reauth(id, cx),
                                Intent::Reset(_) => page.request_reset(id, cx),
                                _ => {}
                            }
                        }
                        if let Some(bus) = &page.bus {
                            bus.update(cx, |_, cx| {
                                cx.emit(crate::events::ShellEvent::SelectPage(
                                    crate::nav::PageId::Accounts,
                                ))
                            });
                        }
                        if matches!(intent, Intent::Add) {
                            let target = page
                                .state
                                .selected
                                .as_deref()
                                .or_else(|| page.state.agents.first().map(|r| r.id.as_str()));
                            let agent = target.map(str::to_owned);
                            page.open_add(agent.as_deref());
                        }
                        cx.defer(crate::single_instance::focus_main);
                    },
                ));
                self.quota_popover = Some(view);
            }
        }
        self.quota_popover_open = true;
        self.sync_quota(cx);
        cx.notify();
    }

    pub(crate) fn commit_order(&self, cx: &mut Context<Self>) {
        self.state.persist_order(self.bridge.as_deref());
        if self.quota_popover_open
            && let Some(panel) = &self.quota_popover
        {
            panel.update(cx, |panel, cx| {
                panel.state.agents.clone_from(&self.state.agents);
                panel
                    .state
                    .account_order
                    .clone_from(&self.state.account_order);
                cx.notify();
            });
        }
    }

    /// The page owns account data. Never replace a newer refresh with the
    /// snapshot from the moment the popup opened.
    pub(super) fn sync_quota(&self, cx: &mut Context<Self>) {
        if self.quota_popover_open
            && let Some(panel) = &self.quota_popover
        {
            panel.update(cx, |panel, cx| {
                panel.state.loading = self.state.loading;
                panel.state.accounts.clone_from(&self.state.accounts);
                panel.state.live.clone_from(&self.state.live);
                panel
                    .state
                    .refreshing_ids
                    .clone_from(&self.state.refreshing_ids);
                panel.state.batch_refreshing = self.state.batch_refreshing;
                panel.state.auto_refresh_interval = self.state.auto_refresh_interval;
                panel
                    .auto_refresh_slots
                    .clone_from(&self.auto_refresh_scheduler.slots);
                panel.restart_account = self.restart.tray.as_ref().map(|(id, _)| id.clone());
                panel.restart_client = self.restart.tray.as_ref().map(|(_, client)| client.clone());
                panel.state.busy_id.clone_from(&self.state.busy_id);
                panel.state.batch_busy = self.state.batch_busy;
                panel.state.error.clone_from(&self.state.error);
                panel.state.banner.clone_from(&self.state.banner);
                cx.notify();
            });
        }
    }

    pub fn close_quota_popover(&mut self, cx: &mut Context<Self>) {
        self.native_quota = false;
        self.quota_popover_open = false;
        let Some(view) = &self.quota_popover else {
            cx.notify();
            return;
        };
        view.update(cx, |panel, _| {
            panel.auto_refresh_open = false;
            panel.context_menu_account = None;
            panel.last_expand = None;
            panel.minute_clock = None;
            panel.share_feedback = None;
            panel.share_request = None;
            panel.share_picker_open = false;
            panel.sharing = false;
            panel.share_copied = false;
            panel.notice = None;
        });
        let panel = view.read(cx);
        self.state.privacy_mode = panel.state.privacy_mode;
        cx.notify();
    }

    fn quota_popover_state(&self) -> AccountsState {
        self.state.clone()
    }

    /// `quota-popover-layer`：浮层 + 遮罩（再点 `acct-quota-popover-trigger` 收起）。
    pub fn quota_popover_layer(&self, cx: &Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let content = self
            .quota_popover
            .clone()
            .map(|view| view.into_any_element());
        div()
            .id("quota-popover-layer")
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("quota-popover-scrim")
                    .occlude()
                    .on_click(cx.listener(|page, _, _, cx| {
                        if !page.quota_share_active(cx) {
                            page.close_quota_popover(cx);
                        }
                    }))
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                    .bg(mode.veil())
                    .test_support(),
            )
            .child(
                div()
                    .id("quota-popover-anchor")
                    .max_h(relative(0.94))
                    .occlude()
                    .relative()
                    .child(match content {
                        Some(element) => element,
                        None => div().into_any_element(),
                    })
                    .test_support(),
            )
            .test_support()
    }
}
