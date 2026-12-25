//! 市场页和发布者详情页交给壳的那一面：壳只认 [`PageHost`]，经这里读写页面。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{MarketplacePage, PublisherPage, bridge, progress::SharedJobs, publisher, view};
use crate::{
    i18n::Locale,
    layout,
    nav::PageId,
    page::Cx,
    shell::{Modal, PageHost},
    theme::Token,
};

/// 产品壳里共享的任务簿记：`hosts()` 建一份，两页共用（Kit 的壳同理）。
pub(crate) fn shared_jobs() -> SharedJobs {
    Rc::new(std::cell::RefCell::new(super::progress::Jobs::default()))
}

/// 市场页在壳上的那一位。
pub(crate) struct MarketplaceHost(Cx<MarketplacePage>);

impl MarketplaceHost {
    /// 壳里的市场页，装着真实的市集域桥并完成首次读取。在壳的 `mount` 里建。
    /// 技能装完/卸掉（`SkillsChanged`）时清页缓存重读——Kit 的壳在壳事件里做的，
    /// nsh 归页面自己订阅（Kit 的接线在壳里、这里在 host，见报告）。
    pub(crate) fn new(jobs: SharedJobs) -> Self {
        let page = Cx::live(MarketplacePage {
            jobs,
            ..Default::default()
        });
        page.with(|page, cx| {
            page.set_bridge(bridge::real_bridge());
            page.load_initial(cx);
        });
        subscribe_skills_changed(&page);
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: Cx<MarketplacePage>) -> Self {
        Self(page)
    }
}

/// 技能装完/卸掉（`SkillsChanged`）：清页缓存重读。壳挂市场页时（[`MarketplaceHost::new`]）
/// 和单测夹具都接它。设置里改了智能体注册表（`AgentsChanged`）同样重读——卡面的「装在哪」
/// 跟着变；翻译配置变了（`TranslationPrefsChanged`）把译文、排队和缓存全丢（Kit 的壳盯的
/// 是 `translation_revision`，这里归页面自己订阅）。
pub(crate) fn subscribe_skills_changed(page: &Cx<MarketplacePage>) {
    let skills_cx = page.clone();
    let _skills = crate::events::subscribe_shell_event(Rc::new(
        move |event: &crate::events::ShellEvent| {
            match event {
                crate::events::ShellEvent::SkillsChanged
                | crate::events::ShellEvent::AgentsChanged => skills_cx.with(|page, cx| {
                    page.state_mut().page_cache.clear();
                    page.reload_from_local(cx);
                }),
                crate::events::ShellEvent::TranslationPrefsChanged => {
                    skills_cx.with(|page, cx| page.reset_translations(cx))
                }
                _ => {}
            }
        },
    ));
}

impl PageHost for MarketplaceHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            // ⌘F 交下来的焦点只管这一轮：取走以后再重画就不抢焦点了。
            let focus_search = std::mem::take(&mut page.focus_search);
            page.root(cx, focus_search)
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        // 语言换了：译文跟着作废（Kit 的壳在换语言时同样重置）。
        self.0.with(|page, cx| {
            page.locale = locale;
            page.reset_translations(cx);
        });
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

    fn modal(&self) -> Modal {
        if self.0.read(|page| page.skill_md.is_some()) {
            Modal::Window
        } else {
            Modal::None
        }
    }

    fn layer_view(&self) -> AnyElement {
        self.0.view(view::skill_md_layer)
    }

    /// 慢任务卡：跑过了 7s 还没完的市场任务（卸载除外）。
    fn corner_cards(&self) -> Vec<AnyElement> {
        let (jobs, locale) = self.0.read(|page| (page.jobs.clone(), page.locale));
        let jobs = jobs.borrow();
        if !jobs.has_slow_job() {
            return Vec::new();
        }
        let theme = crate::theme::mode().get();
        let mut card = view()
            .test_id("market-jobs")
            .flex()
            .flex_col()
            .rounded(px(16.))
            .p(px(12.))
            .gap(px(8.))
            .max_h(px(162.))
            .overflow_hidden()
            .map(|el| crate::material::Surface::Floating.style(el, theme))
            .text_color(Token::Fg.color(theme))
            .text_size(px(12.));
        let mut rows = view().flex().flex_col().gap(px(8.)).min_h(px(0.));
        for (epoch, title) in jobs.slow_rows(locale) {
            rows = rows.child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(crate::icons::spin(
                        format!("market-slow-{epoch}"),
                        "loader",
                        15.,
                        Token::Accent.color(theme),
                    ))
                    .child(text(title).flex_1().min_w(px(0.)).truncate()),
            );
        }
        card = card.child(rows);
        vec![card.into_element()]
    }

    fn jobs(&self) -> Vec<crate::desktop_shell::Job> {
        self.0.read(|page| page.jobs.borrow().desktop_jobs(page.locale))
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }

    /// Esc 收阅读器。壳里先轮到的是壳的 Esc 绑定（`Shell::menu_key` 把它交给开着弹窗的
    /// 页面），页面得自己收——`chrome::modal` 里 nsh dialog 的 `on_cancel` 只在页面单独挂
    /// 的夹具里轮得到（`shell/tests_pages.rs` 的阅读器那条用例是这么红出来的）。
    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        let open = self.0.read(|page| page.skill_md.is_some());
        if open {
            self.0.update(|page| page.skill_md = None);
            self.0.notify();
        }
        open
    }
}

/// 发布者详情页在壳上的那一位：静态骨架 + 板面区域，订阅
/// [`crate::events::SELECT_PUBLISHER`] 下钻。
pub(crate) struct PublisherHost(Cx<PublisherPage>);

impl PublisherHost {
    /// 壳里的发布者详情页，装着真实的市集域桥（下钻时打开发布者）。在壳的 `mount` 里建。
    pub(crate) fn new(jobs: SharedJobs) -> Self {
        let page = Cx::live(PublisherPage::with_jobs(jobs));
        PublisherPage::attach_board(&page);
        page.update(|page| page.set_bridge(bridge::real_bridge()));
        subscribe_publisher_channel(&page);
        // 调试 / 截屏专用（Kit 壳的 `new_bootstrapped`）：启动就落在发布者详情页时给一个真实
        // 发布者，`SKILLSTAR_UI_PUBLISHER` 指定，默认 nvidia。
        if crate::nav::ShellState::default().current_page == crate::nav::PageId::PublisherDetail {
            let name = std::env::var("SKILLSTAR_UI_PUBLISHER")
                .unwrap_or_else(|_| "nvidia".to_string());
            page.with(|page, cx| page.open_publisher(&name, true, cx));
        }
        Self::with(page)
    }

    /// 已经建好的页面（单测）。
    pub(crate) fn with(page: Cx<PublisherPage>) -> Self {
        Self(page)
    }
}

/// 官方发布者卡下钻（typed channel）：打开发布者并请壳切页；技能装完/卸掉后，
/// 正在看仓库技能清单的安装态跟着刷新（Kit 的壳在壳事件里调，这里归 host/夹具）。
pub(crate) fn subscribe_publisher_channel(page: &Cx<PublisherPage>) {
    let sub_cx = page.clone();
    let _subscription = crate::events::subscribe_select_publisher(Rc::new(
        move |publisher: &crate::events::PublisherRef| {
            sub_cx.with(|page, cx| {
                page.open_publisher(&publisher.name, true, cx);
                cx.emit(crate::events::ShellEvent::SelectPage(PageId::PublisherDetail));
            });
        },
    ));
    let skills_cx = page.clone();
    let _skills = crate::events::subscribe_shell_event(Rc::new(
        move |event: &crate::events::ShellEvent| {
            match event {
                crate::events::ShellEvent::SkillsChanged
                | crate::events::ShellEvent::AgentsChanged => {
                    skills_cx.with(|page, cx| page.refresh_installed(cx))
                }
                crate::events::ShellEvent::TranslationPrefsChanged => {
                    skills_cx.with(|page, cx| page.reset_translations(cx))
                }
                _ => {}
            }
        },
    ));
}

impl PageHost for PublisherHost {
    /// 静态骨架：顶栏区域 + 工作区面板（主题样式走绑定）里的三块并排区域——
    /// 横幅、发布者内容、下钻板面。区域建一次就不动，状态跟着各自的失效信号重画。
    fn view(&self) -> AnyElement {
        let pub_cx = self.0.clone();
        let board = self.0.read(|page| page.board.clone());
        let mode = crate::theme::mode();
        let pane = view()
            .test_id("publisher-content")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .mt(px(layout::WORKSPACE_PANE_GAP))
            .rounded(px(layout::PANEL_RADIUS))
            .overflow_hidden()
            .bg(move || Token::Panel.color(mode.get()))
            .border_1()
            .border_color(move || Token::BorderSoft.color(mode.get()))
            .child(pub_cx.view(publisher::view::PublisherPage::banner))
            .child(pub_cx.view(publisher::view::PublisherPage::body))
            .child(board.view(MarketplacePage::embedded));
        crate::toolbar::page_root()
            .relative()
            .child(pub_cx.view(publisher::view::PublisherPage::page_bar))
            .child(pane)
            .into_element()
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        self.0.with(|page, cx| {
            page.locale = locale;
            let board = page.board.clone();
            board.with(|board, cx| {
                board.locale = locale;
                board.reset_translations(cx);
            });
            cx.notify();
        });
    }

    fn set_active(&self, active: bool) {
        self.0.with(|page, cx| page.set_active(active, cx));
    }

    fn bar_height(&self) -> f32 {
        match self.0.read(|page| page.bar_height) {
            measured if measured > 0.0 => measured,
            _ => layout::TOOLBAR_H,
        }
    }
}
