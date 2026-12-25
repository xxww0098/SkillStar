//! MCP 页交给壳的那一面：壳只认 [`PageHost`]，经这里读写页面。


use nsh_core::prelude::*;

use super::view::{McpPage, PageCx};
use crate::{
    i18n::Locale,
    layout,
    page::Cx,
    shell::{Modal, PageHost},
};

/// MCP 页在壳上的那一位。
pub(crate) struct McpHost(PageCx);

impl McpHost {
    /// 壳里的 MCP 页，装上真实的域桥。在壳的 `mount` 里建：页面的生命周期归建它时
    /// 所在的那一方。快照等到第一次激活才读（[`McpPage::set_page_active`]）。
    pub(crate) fn new() -> Self {
        let page = Cx::live(McpPage::in_shell());
        page.update(|page| {
            super::real_bridge::install_mcp_bridge(page);
        });
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: PageCx) -> Self {
        Self(page)
    }
}

impl PageHost for McpHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            // ⌘F 交下来的焦点只管这一轮：取走以后再重画就不抢焦点了。
            let focus_search = std::mem::take(&mut page.focus_search);
            McpPage::root(page, cx, focus_search)
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        self.0.update(|page| page.locale = locale);
        self.0.notify();
    }

    fn set_active(&self, active: bool) {
        self.0.with(|page, cx| page.set_page_active(active, cx));
    }

    fn bar_height(&self) -> f32 {
        // 顶栏还没量过（第一帧之前）用刻度。
        match self.0.read(|page| page.bar_height) {
            measured if measured > 0.0 => measured,
            _ => layout::TOOLBAR_H,
        }
    }

    /// 弹窗压住整窗（编辑器 / 安装 / 冲突 / 备份都是）。
    fn modal(&self) -> Modal {
        self.0.read(|page| {
            if page.state.modal.is_some() && page.page_active {
                Modal::Window
            } else {
                Modal::None
            }
        })
    }

    fn layer_view(&self) -> AnyElement {
        self.0.view(super::dialog_view::layer)
    }

    /// Esc 的次序：开着的弹窗先收，再收「更多操作」菜单。
    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        let open = self
            .0
            .read(|page| page.page_active && (page.state.modal.is_some() || page.state.more_open));
        if open {
            self.0.with(|page, cx| {
                if page.state.modal.is_some() {
                    page.dismiss_modal();
                } else {
                    page.state.more_open = false;
                }
                cx.notify();
            });
            return true;
        }
        false
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }
}
