//! 卡组页交给壳的那一面：壳只认 [`PageHost`]，经这里读写页面。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{
    SkillCardsPage, deck_import_view, dialog_view, view::{PageCx, transfer},
};
use crate::{
    events, i18n::Locale, layout, page::Cx, shell::{Modal, PageHost},
};

/// 卡组页在壳上的那一位。
pub(crate) struct SkillCardsHost(PageCx);

impl SkillCardsHost {
    /// 壳里的卡组页，装齐四个真实的域桥。在壳的 `mount` 里建：页面的生命周期归建它时
    /// 所在的那一方。快照先挂起（`defer_snapshots`），第一次激活才读。
    pub(crate) fn new() -> Self {
        let page = Cx::live(SkillCardsPage::default());
        page.update(|page| {
            super::real_bridge::install_skill_cards_bridges(page);
            page.defer_snapshots();
        });
        subscribe_shell_events(&page);
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: PageCx) -> Self {
        Self(page)
    }
}

/// 壳处理、nsh 壳不认识的跨页事件：页面自己订阅（常驻页面的订阅跟页面一样长命，不退订）。
/// 测试夹具与产品入口同款调用。
pub(crate) fn subscribe_shell_events(page: &PageCx) {
    // 跨页请求「技能页带着已选技能来新建卡组」：壳不掺和页面之间的事。
    let subscriber = page.clone();
    events::subscribe_shell_event(Rc::new(move |event: &events::ShellEvent| {
        if let events::ShellEvent::RequestCreateGroup(request) = event {
            subscriber.with(|page, cx| {
                page.open_with_members(&request.initial_members, cx);
            });
            subscriber.notify();
        }
    }));
    // 技能库变了（别的页面装了 / 卸了技能），或设置里改了智能体注册表：卡上的「装在哪」
    // 跟着重读（Kit 的壳在 `SkillsChanged` 里调 `reload_snapshot`，注册表变了再发一次
    // `SkillsChanged`；这里两种都当一次）。
    let subscriber = page.clone();
    events::subscribe_shell_event(Rc::new(move |event: &events::ShellEvent| {
        if matches!(
            event,
            events::ShellEvent::SkillsChanged | events::ShellEvent::AgentsChanged
        ) {
            subscriber.with(|page, cx| page.reload_snapshot(cx));
            subscriber.notify();
        }
    }));
}

impl PageHost for SkillCardsHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            // ⌘F 交下来的焦点只管这一轮：取走以后再重画就不抢焦点了。
            let focus_search = std::mem::take(&mut page.focus_search);
            super::SkillCardsPage::root(page, cx, focus_search)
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
        self.0.with(|page, cx| page.set_active(active, cx));
    }

    fn bar_height(&self) -> f32 {
        // 顶栏还没量过（第一帧之前）用刻度。
        match self.0.read(|page| page.bar_height) {
            measured if measured > 0.0 => measured,
            _ => layout::TOOLBAR_H,
        }
    }

    /// 弹窗压着谁：新建卡组从别的页面也能开（面板层）；分享码和导入只在卡组页自己
    /// 开着（Kit 的 `dialog_open(on_decks)`）。
    fn modal(&self) -> Modal {
        self.0.read(|page| {
            if page.create_group.is_some() {
                return Modal::Pane;
            }
            if !page.is_active() {
                return Modal::None;
            }
            if transfer::import_visible(page) {
                Modal::Window
            } else if page.share.open.is_some() {
                Modal::Pane
            } else {
                Modal::None
            }
        })
    }

    fn layer_view(&self) -> AnyElement {
        self.0.view_mut(dialog_view::layer_mut)
    }

    /// 还停在后台的导入（角落的小卡）：壳的进度条画成不确定的那一种。
    fn unmeasured_work(&self) -> bool {
        self.0.read(SkillCardsPage::has_parked_imports)
    }

    fn corner_cards(&self) -> Vec<AnyElement> {
        let theme = crate::theme::mode().get();
        let locale = self.0.read(|page| page.locale);
        let tickets = self.0.read(SkillCardsPage::import_jobs);
        if tickets.is_empty() {
            return Vec::new();
        }
        tickets
            .iter()
            .enumerate()
            .map(|(index, ticket)| {
                deck_import_view::parked(locale, theme, *ticket, index, &self.0)
            })
            .collect()
    }

    /// Esc 的次序和 Kit 壳一致：开着的弹窗（分享 → 新建 → 导入）先收，
    /// 再收打开着的「更多操作」菜单。
    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        let open = self.0.read(|page| page.dialog_open(page.is_active()));
        if open {
            self.0.with(|page, cx| page.dismiss_dialog(cx));
            return true;
        }
        let menu_open = self
            .0
            .read(|page| page.is_active() && page.state.deck_menu_id.is_some());
        if menu_open {
            self.0.update(|page| page.state_mut().deck_menu_id = None);
            self.0.notify();
            return true;
        }
        false
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }
}
