//! 技能页交给壳的那一面：壳只认 [`PageHost`]，经这里读写页面。
//!
//! Kit 的壳直接读写页面内部状态、并代管这一页的弹窗层（`dialogs_hosted` /
//! `github_hosted`）；nsh 的弹窗一律是页面自己的视图（`layer_view`），壳只问
//! [`PageHost::modal`] 排层。Kit 壳经事件总线回来补读库的几条订阅
//! （`SkillsChanged` / `GroupsChanged` / `RequestImportSource` /
//! `RequestChannelsScope`）在这里装——nsh 的壳只处理 `SelectPage`，页面自己订阅。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{
    MySkillsPage, dialog_view, view::PageCx,
};
use crate::{
    events, i18n::Locale, layout, page::Cx, shell::{Modal, PageHost},
};

/// 技能页在壳上的那一位。
pub(crate) struct MySkillsHost(PageCx);

impl MySkillsHost {
    /// 壳里的技能页，装齐真实的动作桥并在启动时读一次库快照（Kit 的
    /// `ShellView::new_bootstrapped`：`wire_real_actions` + `load_my_skills_state` +
    /// `maybe_check_updates`）。在壳的 `mount` 里建：页面的生命周期归建它时所在的那一方。
    pub(crate) fn new() -> Self {
        let page = Cx::live(MySkillsPage::default());
        page.update(|page| {
            super::actions::wire_real_actions(page);
            // Kit 在启动的那一拍同步读库（读盘一次；`wire_real_actions` 挂入口桥时读了
            // GitHub 的摘要）；后台更新检查经域任务走。
            page.state = super::real_data::load_my_skills_state();
        });
        page.with(|page, cx| page.maybe_check_updates(cx));
        subscribe_shell_events(&page);
        Self::with(page)
    }

    /// 已经建好的页面（单测装假桥）。
    pub(crate) fn with(page: PageCx) -> Self {
        Self(page)
    }
}

/// Kit 壳处理、nsh 壳不认识的跨页事件：页面自己订阅（常驻页面的订阅跟页面一样
/// 长命，不退订）。测试夹具与产品入口同款调用；页面级的用例要这条订阅的自己装
/// 一步（flows / channels / sidebar 的用例同款），不要在夹具里默认装——step 闭包
/// 在页面的更新轮里，再借不了页面做「装过没有」的检查。
pub(crate) fn subscribe_shell_events(page: &PageCx) {
    let subscriber = page.clone();
    events::subscribe_shell_event(Rc::new(move |event: &events::ShellEvent| {
        // 发布方往往正借着自己（监听器、任务回调里 `emit`）：这里不能当场借页面。
        // 先把页面放下，引擎轮到这只一次性任务时再处理——壳的「事件延后处理」
        // 在页面侧订阅上的同款。
        let subscriber = subscriber.clone();
        let event = event.clone();
        Owner::detached().run(|| {
            spawn(async move {
                subscriber.with(|page, cx| match &event {
                    // Kit 壳：`SkillsChanged` → `check_after_reload = true; reload_after_import`。
                    events::ShellEvent::SkillsChanged => {
                        page.check_after_reload = true;
                        page.reload_after_import(cx);
                    }
                    // Kit 壳：`GroupsChanged` → 技能页补读一次库。
                    events::ShellEvent::GroupsChanged => page.reload_after_import(cx),
                    // 市场页 / 卡组页请求技能页带着来源打开导入弹窗。
                    events::ShellEvent::RequestImportSource(request) => {
                        page.open_import(Some(request.input.trim()), request.auto_scan, cx);
                    }
                    // 侧栏 GitHub 入口 / 别的页面请求打开共享频道工作区。
                    events::ShellEvent::RequestChannelsScope => {
                        super::channels_wiring_actions::open_channels_scope(page, cx);
                    }
                    // 翻译配置变了：阅读器丢掉旧译文，按新配置重来（Kit 的壳盯的是
                    // `translation_revision`，调 `prepare_reader`）。
                    events::ShellEvent::TranslationPrefsChanged => page.prepare_reader(cx),
                    // Kit 壳的 `agents_changed`：注册表变了，技能页重读档案、清掉失效的
                    // 智能体筛选，再当一次「技能库变了」重读。
                    // 共享频道工作区的「重新授权 / 退出登录」和侧栏入口是同一条会话；频道报
                    // 令牌过期、登录弹层的阶段变了，入口的摘要跟着改（Kit 壳的四个分支）。
                    events::ShellEvent::GitHubRefresh => page.github_refresh_clicked(cx),
                    events::ShellEvent::GitHubLogout => page.github_logout_clicked(cx),
                    events::ShellEvent::GitHubExpired => page.github_auth_expired(),
                    events::ShellEvent::GitHubFlowChanged => page.github_auth_follows_sign_in(),
                    events::ShellEvent::AgentsChanged => {
                        page.state.profiles = super::real_data::load_profiles();
                        if page.state.agent_filter.as_ref().is_some_and(|id| {
                            !page
                                .state
                                .profiles
                                .iter()
                                .any(|profile| profile.id == *id && profile.enabled)
                        }) {
                            page.state.agent_filter = None;
                        }
                        page.check_after_reload = true;
                        page.reload_after_import(cx);
                    }
                    _ => {}
                });
                subscriber.notify();
            });
        });
    }));
}

impl PageHost for MySkillsHost {
    fn view(&self) -> AnyElement {
        self.0.view_mut(|page, cx| {
            // ⌘F 交下来的焦点只管这一轮：取走以后再重画就不抢焦点了。
            let focus_search = std::mem::take(&mut page.focus_search);
            MySkillsPage::root(page, cx, focus_search)
        })
    }

    fn changes(&self) -> Option<Signal<u32>> {
        self.0.dirty_signal()
    }

    fn sync_locale(&self, locale: Locale) {
        // 语言换了：阅读器也按新语言重来（Kit 的壳在换语言时同样调 `prepare_reader`）。
        self.0.with(|page, cx| {
            page.locale = locale;
            page.prepare_reader(cx);
        });
        self.0.notify();
    }

    fn set_active(&self, active: bool) {
        // 页面级的层（阅读器、发布、共享频道弹窗）只在这一页在前时才报 `Modal`；
        // Kit 里它们画在页面自己的 render 里，天然只在当前页出现。
        self.0.update(|page| page.page_active = active);
    }

    fn bar_height(&self) -> f32 {
        // 顶栏还没量过（第一帧之前）用刻度。
        match self.0.read(|page| page.bar_height) {
            measured if measured > 0.0 => measured,
            _ => layout::TOOLBAR_H,
        }
    }

    fn modal(&self) -> Modal {
        self.0.read(|page| {
            // GitHub 登录与导入是整窗层，别的页开着也照报（Kit 的壳在任意页面把它
            // 画成窗口层）；阅读器、发布和共享频道弹窗只在这一页在前时报。
            if page.github_sign_in_open {
                return Modal::Window;
            }
            if page.import_modal.is_some() && !page.import_flow.parked {
                return Modal::Window;
            }
            if !page.is_page_active() {
                return Modal::None;
            }
            if page.publish_open
                || page.reader_open.is_some()
                || page.channels.modal.is_some()
            {
                return Modal::Window;
            }
            Modal::None
        })
    }

    fn layer_view(&self) -> AnyElement {
        self.0.view_mut(dialog_view::layer_mut)
    }

    /// 侧栏底部的 GitHub 入口：照此刻的摘要现搭，壳每次重画都来取（连接、刷新、退出之后
    /// 页面一改壳就重画）。
    fn sidebar_entry(&self, collapsed: bool) -> Option<AnyElement> {
        let summary = self.0.read(|page| page.github_auth.clone());
        let locale = self.0.read(|page| page.locale);
        Some(super::sidebar_github_view::sidebar_github_entry(
            &summary, locale, collapsed, &self.0,
        ))
    }

    /// Esc 的次序照 Kit 壳：阅读器 → 导入弹窗 → 发布弹窗 → GitHub 登录 → 共享频道弹窗，
    /// 各自收自己开着的那一层；全都没开就放行。
    fn key(&self, key: &str, _shift: bool) -> bool {
        if key != "escape" {
            return false;
        }
        let open = self.0.read(|page| page.dialog_open());
        if open {
            self.0.with(|page, cx| page.dismiss_top_dialog(cx));
            return true;
        }
        false
    }

    fn focus_search(&self) {
        self.0.update(|page| page.focus_search = true);
        self.0.notify();
    }

    /// 还停在后台的导入（工作区右下角的任务卡）。它同时是一个桌面任务（[`Self::jobs`]）：
    /// 量不出进度，窗口进度画成不确定的那一种（[`Self::unmeasured_work`]）。
    fn corner_cards(&self) -> Vec<AnyElement> {
        let mut cards = Vec::new();
        // 停在后台的导入（Kit 的 parked 卡画在页面自己的浮层里；nsh 由壳收口）。
        if self.0.read(|page| page.import_flow.parked && page.import_modal.is_some()) {
            cards.push(self.0.view_mut(|page, cx| {
                super::import_modal_sections::parked(page, cx)
            }));
        }
        if self
            .0
            .read(|page| page.state.reinstalling_repo.is_some())
        {
            cards.push(self.0.view_mut(|page, _cx| {
                super::origin_panel_view::reinstall_job(page)
            }));
        }
        cards
    }

    /// 停到后台还在装载的导入（Kit 壳的 `cancellable_jobs` 读的就是页面的 `import_job`）：
    /// 退出 / 安装更新前的确认卡看它。
    fn jobs(&self) -> Vec<crate::desktop_shell::Job> {
        self.0.read(|page| page.import_job())
            .into_iter()
            .collect()
    }

    /// 确认卡上按了「中止」：收掉导入弹窗（Kit 的 `cancel_and_quit` / `cancel_and_update`）。
    fn cancel_jobs(&self) {
        if self.0.read(|page| page.import_job().is_some()) {
            self.0.with(|page, cx| page.close_import(cx));
        }
    }

    fn unmeasured_work(&self) -> bool {
        self.0.read(|page| page.import_flow.parked && page.import_modal.is_some())
    }
}
