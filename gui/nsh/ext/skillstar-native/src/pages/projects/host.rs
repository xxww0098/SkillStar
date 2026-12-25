//! 项目页交给壳的那一面：壳只认 [`PageHost`]，经这里读写页面。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{ProjectsPage, dialog_view, view, view::PageCx};
use crate::events;
use crate::{
    i18n::Locale,
    layout,
    page::Cx,
    shell::{Modal, PageHost},
};

/// 项目页在壳上的那一位。
pub(crate) struct ProjectsHost(PageCx);

impl ProjectsHost {
    /// 壳里的项目页，装着真实的项目域桥。在壳的 `mount` 里建：页面的生命周期归建它时
    /// 所在的那一方。
    pub(crate) fn new() -> Self {
        let page = Cx::live(ProjectsPage::in_shell());
        page.update(super::real_bridge::install_projects_bridge);
        subscribe_shell_events(&page);
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。顺带把项目列表的句柄建好：归建它时所在的这一方，
    /// 所以在这儿建，不在页面的 `Default` 里。
    pub(crate) fn with(page: PageCx) -> Self {
        page.in_page(|| page.with(|this, _cx| this.make_rail_handle()));
        Self(page)
    }
}

/// 技能库变了（别的页面装了 / 卸了技能，或设置里改了智能体注册表）：候选技能跟着重读
/// （Kit 的壳在 `SkillsChanged` 里调 `refresh_candidates`，注册表变了再发一次
/// `SkillsChanged`；nsh 归页面自己订阅，两种都当一次）。常驻页面的订阅跟页面一样长命。
pub(crate) fn subscribe_shell_events(page: &PageCx) {
    let subscriber = page.clone();
    events::subscribe_shell_event(Rc::new(move |event: &events::ShellEvent| {
        if matches!(
            event,
            events::ShellEvent::SkillsChanged | events::ShellEvent::AgentsChanged
        ) {
            subscriber.with(|page, cx| page.refresh_candidates(cx));
            subscriber.notify();
        }
    }));
}

impl PageHost for ProjectsHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            // ⌘F 交下来的焦点只管这一轮：取走以后再重画就不抢焦点了。
            let focus_search = std::mem::take(&mut page.focus_search);
            view::root(page, cx, focus_search)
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

    fn modal(&self) -> Modal {
        if self.0.read(ProjectsPage::dialog_open) {
            Modal::Window
        } else {
            Modal::None
        }
    }

    fn layer_view(&self) -> AnyElement {
        self.0.view(dialog_view::layer)
    }

    fn key(&self, key: &str, _shift: bool) -> bool {
        // 弹窗自带的 Esc 绑定更新，先轮到它；到得了这里说明弹窗还开着（比如正忙着收不起来）。
        if key == "escape" && self.0.read(ProjectsPage::dialog_open) {
            self.0.with(|page, cx| page.dismiss_dialog(cx));
            return true;
        }
        false
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }
}
