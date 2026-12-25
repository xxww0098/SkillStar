//! 壳和页面之间的接缝：页面交给壳的是一个 [`PageHost`]。
//!
//! Kit 的壳直接读写每个页面的内部状态（哪个弹窗开着、哪张任务卡停在角落、Esc 该交给
//! 谁），页面一多这条线就缠成一团，几页也没法同时搬。这里页面只向壳回答几件事，都有
//! 默认实现：视图、随壳同步的语言、可见性、弹窗、任务、按键，以及侧栏里归它的那两块。
//! 各页在自己的 `host.rs` 里实现 [`PageHost`]，到 [`crate::pages`] 登记；壳按 [`PageId`]
//! 的顺序通用调度，不认识具体页面。页面之间的事走 [`crate::events`]。

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::{desktop_shell::Job, i18n::Locale, layout, nav::PageId};

/// 页面的页内弹窗，壳据此排层、让通知带、铺不铺窗口拖动区。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Modal {
    /// 没有弹窗。
    #[default]
    None,
    /// 压住整窗的弹窗（阅读器、发布弹窗、添加账号、MCP 的弹窗）：通知带让位，窗口拖动区不铺。
    Window,
    /// 只盖工作区面板的弹窗（卡组页的「新建卡组」）：侧栏照常能拖、能点。
    Pane,
}

/// 托盘额度速览窗开在哪里（[`PageHost::quota_window_placement`]）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct QuotaPlacement {
    /// 窗的左上角，屏幕坐标。
    pub origin: Point<Points>,
    /// 托盘在窗的下面（Windows 的任务栏贴着底边）：窗往上长、底边钉在这个 y 上；`None` 是
    /// 顶边不动、往下长。
    pub bottom: Option<Points>,
}

/// 页面交给壳的几件事。默认实现都是「这一页没有这件事」。
pub(crate) trait PageHost {
    /// 页面的视图：壳把它挂在常驻容器里，非当前页时隐藏（状态留着）。
    fn view(&self) -> AnyElement;
    /// 页面的失效信号（每次 `notify` 跳一下）。壳读它：页面一改，壳跟着重画，才知道
    /// 弹窗开了没有、角落有没有任务卡。实现是 `self.0.dirty_signal()`。
    fn changes(&self) -> Option<Signal<u32>> {
        None
    }
    /// 壳的语言变了（主题走全局信号 [`crate::theme::mode`]，页面在自己的渲染函数里读）。
    fn sync_locale(&self, locale: Locale) {
        let _ = locale;
    }
    /// 界面偏好变了（语言、画布、后台运行、Dock 图标、托盘额度）：留着副本的页面跟着改。
    /// 页面之间同步偏好走 [`crate::events::ShellEvent::PrefsChanged`]，这里只是壳把自己
    /// 那一份给设置页和通知带。
    fn prefs_changed(&self, prefs: &crate::gui_prefs::GuiPrefs) {
        let _ = prefs;
    }
    /// 这一页成为当前页（设置弹窗关着时页面才算可见），或者不再是：页面据此停掉、恢复
    /// 它的定时器。壳只在变化时调。
    fn set_active(&self, active: bool) {
        let _ = active;
    }
    /// 顶栏量到的高度：通知带和窗口拖动区按它落位。
    fn bar_height(&self) -> f32 {
        layout::TOOLBAR_H
    }
    /// 此刻有没有页内弹窗开着。
    fn modal(&self) -> Modal {
        Modal::None
    }
    /// 页面挂到壳根上的那一层：页内弹窗，或不压住工作区的浮层（账号页的额度窗）。壳只在
    /// 建树时调一次，所以它必须是页面自己的视图（[`crate::page::Cx::view`]），渲染函数按
    /// 此刻的状态决定画不画（不画时返回 `None`）——放在壳每次重画的区域里的话，页面别处
    /// 一改，弹窗里的输入框和滚动位置就丢了。要只盖工作区面板的，用
    /// [`crate::shell::workspace::pane_layer`] 包一层，并在 [`Self::modal`] 里报 [`Modal::Pane`]。
    fn layer_view(&self) -> AnyElement {
        view().into_element()
    }
    /// 弹窗之上还要出通知带的场合（弹窗自己就让出顶栏，如技能页共享频道的成员弹窗）。设置
    /// 弹窗由壳自己管，不用页面报。
    fn notice_above_dialog(&self) -> bool {
        false
    }
    /// 同 [`Self::layer_view`]，但要把壳给的 `above` 画在弹窗**之上**：放进页面自己的
    /// dialog 里、排在卡片之后。只在 [`Self::notice_above_dialog`] 为真时壳才走这一个。nsh 的
    /// dialog 盖住一切，壳没法从外面把东西浮到页面弹窗的上面。
    fn layer_view_above(&self, above: AnyElement) -> AnyElement {
        let _ = above;
        self.layer_view()
    }
    /// 工作区右下角的任务卡（停在后台的导入、刷新、下载）。没有活时是空的。壳每次重画
    /// 都会把它造的东西重来，所以卡片是照此刻的状态现搭的元素树，别在这里放页面的视图、
    /// 里面也别放输入框。
    fn corner_cards(&self) -> Vec<AnyElement> {
        Vec::new()
    }
    /// 还在跑的桌面任务（窗口进度条、退出前的确认都看它）。
    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }
    /// 中断 [`Self::jobs`] 里能取消的任务：用户确认「中止并退出 / 重启」之后。
    fn cancel_jobs(&self) {}
    /// 应用要退出了（退出、安装更新后重启都走这里）。手里有要顺手收掉的东西的页面在这时
    /// 收：账号页收掉添加弹窗、取消还在进行的授权登录（Kit 壳的 `on_app_quit`）。
    fn will_exit(&self) {}
    /// 还在跑、量不出进度的活：窗口进度条画成不确定的那一种。
    fn unmeasured_work(&self) -> bool {
        false
    }
    /// 页面自己的快捷键和 Esc：`key` 是按键名。到得了这里的只有 Esc 和平台上带
    /// 「命令」修饰键的键（`1`–`6`、`,`、`b`、`l`、`u`、`f`）。页面处理了返回 `true`，
    /// 壳不再往下派发；页面只认自己开着的菜单、弹窗和搜索框，别的键原样放行。
    fn key(&self, key: &str, shift: bool) -> bool {
        let _ = (key, shift);
        false
    }
    /// 把键盘焦点放进这一页的搜索框（视图菜单之外的那一个快捷键：`f`、设置弹窗的 `/`）。
    fn focus_search(&self) {}
    /// 应用菜单的「关于」：打开设置弹窗并落到「关于」那一节。只有设置页有。
    fn show_about(&self) {}
    /// 侧栏归这一页的那一栏（账号页的供应商 rail）：Skills 导航之外的那一层。
    fn rail(&self, collapsed: bool) -> Option<AnyElement> {
        let _ = collapsed;
        None
    }
    /// 侧栏底部归这一页的入口条（技能页的 GitHub 登录入口）。
    fn sidebar_entry(&self, collapsed: bool) -> Option<AnyElement> {
        let _ = collapsed;
        None
    }
    /// 关窗、退出之前先收起来的浮层（账号页的额度下拉窗）。
    fn dismiss_popovers(&self) {}
    /// 这一页手上的账号条数（托盘菜单的「刷新全部配额」没有账号时灰着）。只有账号页有。
    fn quota_rows(&self) -> usize {
        0
    }
    /// 刷新这一页手上的全部额度（托盘菜单的「刷新全部配额」）。只有账号页有。
    fn refresh_quotas(&self) {}
    /// 托盘额度速览窗（点菜单栏 / 通知区图标弹出的那扇，[`crate::shell::quota`]）最大多大：
    /// 宽 × 最高。只有账号页有；`None` 是这一页没有速览窗。
    fn quota_window_size(&self) -> Option<Size<Points>> {
        None
    }
    /// 速览窗这回开在哪里：按托盘图标在屏幕上的位置算（系统说了才有：Linux 上不说，全局
    /// 快捷键也没有点击）。
    fn quota_window_placement(&self, tray: Option<Bounds<Points>>) -> QuotaPlacement {
        let _ = tray;
        QuotaPlacement::default()
    }
    /// 速览窗的内容（额度面板）：这一页自己的视图。
    fn quota_window(&self) -> AnyElement {
        view().into_element()
    }
    /// 把速览窗打开：面板按页面的快照建好（或刷新），这一回画在独立的窗里——页面不再画自己
    /// 那份浮层（Kit 的 `native_quota`）。
    fn open_quota_window(&self) {}
    /// 额度浮层开着没有：页内的、独立窗里的都算。
    fn quota_open(&self) -> bool {
        false
    }
    /// 正在分享额度长截图：这期间速览窗谁都不收。
    fn quota_share_active(&self) -> bool {
        false
    }
    /// 切页内的额度浮层（没有托盘那扇窗可走的时候：额度入口关着、或不支持托盘的平台）。
    fn toggle_quota_popover(&self) {}
    /// 关于页背后的更新通道：暂存安装包，等这个进程退出后换包重启。只有设置页有。
    fn update_installer(&self) -> Option<Box<dyn UpdateInstaller + Send>> {
        None
    }
}

/// 暂存一次更新：[`PageHost::update_installer`] 给出的那件事。
pub(crate) trait UpdateInstaller: Send {
    /// 校验并暂存更新、启动换包脚本；换包脚本等这个进程退了才换、才拉起新版本。
    fn prepare_restart(&self, current_version: &str) -> Result<(), String>;
}

/// 常驻页面在壳里的槽位。
pub(crate) struct PageSlot {
    pub id: PageId,
    pub host: Rc<dyn PageHost>,
}

/// 把任务折成窗口进度（[`crate::desktop_shell::compute_window_progress`]）：有量得出进度的
/// 取均值，只有量不出的画成不确定；没有活时 `None`。
pub(crate) fn window_progress(pages: &[PageSlot]) -> Option<crate::desktop_shell::WindowProgress> {
    let mut jobs: Vec<Job> = Vec::new();
    for page in pages {
        jobs.extend(page.host.jobs());
    }
    crate::desktop_shell::compute_window_progress(&jobs).or_else(|| {
        pages
            .iter()
            .any(|page| page.host.unmeasured_work())
            .then_some(crate::desktop_shell::WindowProgress::Indeterminate)
    })
}

/// 所有页面里还能取消的任务。
pub(crate) fn cancellable_jobs(pages: &[PageSlot]) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    for page in pages {
        jobs.extend(page.host.jobs());
    }
    crate::desktop_shell::active_cancellable_jobs(&jobs)
        .into_iter()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{Job, Modal, PageHost, PageSlot, cancellable_jobs, window_progress};
    use crate::{desktop_shell::WindowProgress, nav::PageId};
    use nsh_core::prelude::*;

    struct Fake {
        jobs: Vec<Job>,
        slow: bool,
    }

    impl PageHost for Fake {
        fn view(&self) -> AnyElement {
            view().into_element()
        }
        fn jobs(&self) -> Vec<Job> {
            self.jobs.clone()
        }
        fn unmeasured_work(&self) -> bool {
            self.slow
        }
    }

    fn slot(id: PageId, jobs: Vec<Job>, slow: bool) -> PageSlot {
        PageSlot {
            id,
            host: Rc::new(Fake { jobs, slow }),
        }
    }

    fn job(title: &str, fraction: Option<f64>, cancellable: bool) -> Job {
        Job {
            title: title.into(),
            fraction,
            cancellable,
            ..Job::default()
        }
    }

    /// 页面的默认回答都是「没有」：没登记弹窗、任务和侧栏内容的页面在壳里只是一个视图。
    #[test]
    fn a_page_without_anything_answers_nothing() {
        let page = slot(PageId::Projects, Vec::new(), false);
        assert_eq!(page.host.modal(), Modal::None);
        assert!(page.host.corner_cards().is_empty());
        assert!(!page.host.key("escape", false));
        assert!(page.host.rail(false).is_none());
        assert!(page.host.sidebar_entry(false).is_none());
        assert!(page.host.update_installer().is_none());
    }

    /// 窗口进度把各页的任务并在一起算：量得出进度的取均值，量不出的画成不确定。
    #[test]
    fn window_progress_merges_every_pages_jobs() {
        let pages = [
            slot(PageId::MySkills, vec![job("import", Some(0.5), true)], false),
            slot(PageId::Accounts, vec![job("refresh", Some(1.0), true)], false),
        ];
        assert_eq!(
            window_progress(&pages),
            Some(WindowProgress::Normal { value: 0.75 })
        );
        let slow = [slot(PageId::MySkills, Vec::new(), true)];
        assert_eq!(
            window_progress(&slow),
            Some(WindowProgress::Indeterminate)
        );
        let mixed = [
            slot(PageId::MySkills, vec![job("import", Some(0.25), true)], false),
            slot(PageId::Accounts, Vec::new(), true),
        ];
        // 量得出的进度不被量不出的活冲淡。
        assert_eq!(
            window_progress(&mixed),
            Some(WindowProgress::Normal { value: 0.25 })
        );
        assert_eq!(window_progress(&[]), None);
    }

    /// 退出前要问的只有还能取消的任务。
    #[test]
    fn only_cancellable_running_jobs_ask_before_quitting() {
        let pages = [slot(
            PageId::MySkills,
            vec![
                job("import", None, true),
                job("download", None, false),
                Job {
                    title: "done".into(),
                    done: true,
                    cancellable: true,
                    ..Job::default()
                },
            ],
            false,
        )];
        let jobs = cancellable_jobs(&pages);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "import");
    }
}
