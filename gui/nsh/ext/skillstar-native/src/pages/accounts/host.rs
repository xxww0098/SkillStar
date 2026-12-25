//! 账号页交给壳的那一面（Kit 的 ShellView 直读页面状态；nsh 只经 PageHost）。


use nsh_core::{
    geometry::{Bounds, Point, Points, px, size},
    prelude::*,
};

use super::quota_popover::{self, DisplayRect, PopoverRect};
use super::quota_popover_view::QuotaPopoverPanel;
use super::rail;
use super::view::{AccountsPage, PageCx};
use crate::page::Cx;
use crate::shell::{Modal, PageHost, QuotaPlacement};

/// `Bounds` → 定位算法认的矩形。
fn rect(bounds: Bounds<Points>) -> PopoverRect {
    PopoverRect {
        x: bounds.origin.x.0,
        y: bounds.origin.y.0,
        width: bounds.size.width.0,
        height: bounds.size.height.0,
    }
}

/// 账号页在壳上的那一位。
pub(crate) struct AccountsHost(PageCx);

impl AccountsHost {
    /// 壳里的账号页，装上真实的账号域桥（Kit 的 bootstrapped 入口）：首帧先装载顺序偏好与
    /// 智能体名册（[`super::real_data::initial_state`]——快照里只有账号，名册只从这里来），再读
    /// 快照。`warmup`：托盘额度入口开着、或启动就落在这一页的时候为真，读回来 800 ms 之后
    /// 接着补刷一次陈旧的额度（Kit 壳的同一条判定）。
    pub(crate) fn new(warmup: bool) -> Self {
        let page = Cx::live(AccountsPage::in_shell());
        page.update(|page| {
            page.state = super::real_data::initial_state();
            super::real_bridge::install_accounts_bridge(page);
        });
        page.with(|page, cx| page.load_initial(warmup, cx));
        Self(page)
    }

    #[allow(dead_code, reason = "只有单测的夹具在用；产品入口走 AccountsHost::new")]
    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: PageCx) -> Self {
        Self(page)
    }
}

impl PageHost for AccountsHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            let _focus_search = std::mem::take(&mut page.focus_search);
            page.settle_reveal();
            super::view::page_root_view(page, cx)
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: crate::i18n::Locale) {
        self.0.update(|page| page.locale = locale);
        self.0.notify();
    }

    fn set_active(&self, active: bool) {
        self.0.with(|page, cx| {
            page.page_active = active;
            if active {
                page.resume_usage(cx);
            }
        });
        self.0.notify();
    }

    fn bar_height(&self) -> f32 {
        let measured = self.0.read(|page| page.bar_height);
        if measured > 0.0 {
            measured
        } else {
            crate::layout::TOOLBAR_H
        }
    }

    fn modal(&self) -> Modal {
        if self.0.read(|page| page.add.is_open() || page.reset_confirm_account.is_some()) {
            Modal::Window
        } else {
            Modal::None
        }
    }

    fn layer_view(&self) -> AnyElement {
        // 页内的额度浮层：账号页不在前（⌘⇧U 在别的页上切出来）、或入口关着没走托盘那扇窗的
        // 时候盖在整个工作区上。账号页自己在前时它画在页面自己的根里（`content` 的挂点），
        // 画在托盘那扇独立窗里时哪边都不画。
        self.0.view(|page, cx| {
            if page.quota_popover_open && !page.native_quota && !page.page_active {
                page.quota_popover_layer(cx)
            } else {
                view().into_element()
            }
        })
    }

    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        let had_menu = self.0.with(|page, _cx| page.dismiss_menu());
        if had_menu {
            self.0.notify();
            return true;
        }
        false
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }

    fn rail(&self, collapsed: bool) -> Option<AnyElement> {
        let (agents, selected, counts) = self.0.read(|page| {
            (
                page.state.agents.clone(),
                page.state.selected.clone(),
                rail::account_counts(&page.state.accounts),
            )
        });
        Some(rail::rail(
            &agents,
            selected.as_deref(),
            &counts,
            collapsed,
            &self.0,
        ))
    }

    fn dismiss_popovers(&self) {
        if self.0.read(|page| page.quota_popover_open) {
            self.0.with(|page, cx| page.close_quota_popover(cx));
        }
    }

    fn quota_rows(&self) -> usize {
        self.0.read(|page| page.state.accounts.len())
    }

    fn refresh_quotas(&self) {
        if self.0.read(|page| page.prefs_gate()) {
            self.0.with(|page, cx| page.refresh_all_quotas(cx));
        }
    }

    fn quota_window_size(&self) -> Option<nsh_core::geometry::Size<Points>> {
        Some(size(
            px(quota_popover::QUOTA_POPOVER_W),
            px(quota_popover::QUOTA_POPOVER_MAX_H),
        ))
    }

    fn quota_window_placement(&self, tray: Option<Bounds<Points>>) -> QuotaPlacement {
        let displays: Vec<DisplayRect> = nsh_core::element::desktop::displays()
            .into_iter()
            .map(|display| DisplayRect {
                bounds: rect(display.bounds),
                visible_bounds: rect(display.visible_bounds),
                primary: display.primary,
            })
            .collect();
        let placement = quota_popover::tray_window_placement(
            tray.map(rect),
            &displays,
            std::env::consts::OS,
        );
        QuotaPlacement {
            origin: Point::new(px(placement.origin.x), px(placement.origin.y)),
            bottom: placement.bottom.map(px),
        }
    }

    fn quota_window(&self) -> AnyElement {
        // 面板没建出来（还没开过）时是空的：壳先叫 `open_quota_window` 再开窗，不会走到这里。
        self.0
            .read(|page| page.quota_panel.clone())
            .map(|panel| panel.view(QuotaPopoverPanel::panel_root))
            .unwrap_or_else(|| view().into_element())
    }

    fn open_quota_window(&self) {
        self.0.with(|page, cx| {
            page.native_quota = true;
            page.open_quota_popover(cx);
        });
    }

    fn quota_open(&self) -> bool {
        self.0.read(|page| page.quota_popover_open)
    }

    fn quota_share_active(&self) -> bool {
        self.0.read(|page| page.quota_share_active())
    }

    fn toggle_quota_popover(&self) {
        self.0.with(|page, cx| page.toggle_quota_popover(cx));
    }

    fn corner_cards(&self) -> Vec<AnyElement> {
        let mode = crate::theme::mode().get();
        let job = self
            .0
            .read(|page| page.refresh_job().map(|job| (job, page.locale)));
        match job {
            Some((job, locale)) => {
                vec![super::corner_view::refresh_card(&job, locale, mode, &self.0)]
            }
            None => Vec::new(),
        }
    }

    fn jobs(&self) -> Vec<crate::desktop_shell::Job> {
        self.0.read(|page| page.refresh_job().into_iter().collect())
    }

    fn cancel_jobs(&self) {
        self.0.with(|page, cx| page.cancel_refresh(cx));
    }

    /// 要退出了：收掉添加弹窗——还在进行的授权登录跟着取消（Kit 壳的 `on_app_quit`）。
    fn will_exit(&self) {
        self.0.with(|page, cx| page.close_add_dialog(cx));
    }
}
