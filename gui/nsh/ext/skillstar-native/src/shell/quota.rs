//! 托盘额度速览窗（Kit 的 `tray.rs` + `tray/resident.rs`）：贴着菜单栏 / 通知区里的图标开的
//! 一扇弹出窗，里面画账号页的额度面板。
//!
//! Kit 养着一扇常驻的原生窗（先建好藏着，用的时候搬到位再显示）。nsh 的窗口是声明出来的
//! （[`window`]）：挂在根组件的树里（[`super::quota_window`]），[`signals::quota_open`] 为真时
//! 才开，内容每回开的时候现建。平台按弹出窗的规矩收它（失焦），收了告诉壳
//! （[`Shell::quota_window_closed`]），壳把自己那份「开着」落回去——不落的话下一次点图标
//! 只是把这个信号翻成 `false`，窗开不出来。
//!
//! 位置每回开的时候现算：壳把它知道的（图标在屏幕上的位置）交给账号页
//! （[`PageHost::quota_window_placement`]），记在 [`PLACEMENT`] 里，窗的内容开建时读到它、把
//! 自己摆过去。图标的位置来自点击事件（`TrayClickEvent::bounds`；Linux 上系统不说、全局
//! 快捷键也没有点击），那就沿用上回记住的，再没有就落在主屏的右上角。
//!
//! 开着的时候键盘在这扇窗里。Esc 却先到应用层（壳在根上登记的 Esc 处理器会吃掉它，弹出窗
//! 自己的「Esc 即收」轮不到），所以 [`Shell::menu_key`] 见速览窗开着就把 Esc 收下、关窗。
//! 关窗键（⌘W、Alt+F4）倒过来：`close_on_press(false)` 让平台先问壳
//! （[`Shell::quota_window_close_requested`]）。
//!
//! 失焦收起的几条规矩（失焦后一小会儿不认托盘点击、固定着的时候谁都动不了它）在
//! [`crate::tray_popover_state`]，和 Kit 同一份。

use std::{cell::RefCell, rc::Rc};

use nsh_core::{
    desktop::{SizeToContent, WindowAttributes, WindowCloseCause, WindowFrame, WindowKind},
    element::desktop::{Window, WindowRef, current_window, window as declare},
    geometry::{Bounds, Points, Size},
    prelude::{next_frame, spawn},
};

use super::{PageHost, QuotaPlacement, Shell, signals::{self, QuotaOpen}};
use crate::{page::Cx, tray_popover_state::TrayToggleOutcome};

/// 这扇窗的 id（`app.window(id)`；无头测试的 `window_state(id)`）。
pub(crate) const QUOTA_WINDOW_ID: &str = "quota-popover";

thread_local! {
    /// 速览窗这回开在哪里：开之前写，窗的内容开建时读。
    static PLACEMENT: RefCell<Option<QuotaPlacement>> = const { RefCell::new(None) };
}

/// 毫秒时间戳（失焦冷却的比较用）。测试换成记数。
pub(super) fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |passed| u64::try_from(passed.as_millis()).unwrap_or(0))
}

/// 声明这扇窗。`host` 是有速览窗的那一页（账号页），`size` 是它的上限（宽 × 最高）。
pub(super) fn window(host: Rc<dyn PageHost>, size: Size<Points>) -> Window {
    // 这些结构体在 nsh 里是 `non_exhaustive`：从默认值起逐字段赋。
    let mut attributes = WindowAttributes::default();
    attributes.movable = Some(false);
    attributes.transparent = Some(true);
    // 窗高跟着面板走（Kit 的 `fit_window`）：面板短，窗就短。
    attributes.size_to_content = Some(SizeToContent::Height);
    // 关窗键先问壳（分享长截图的时候不收）；失焦照弹出窗的规矩由平台收。
    attributes.close_on_press = Some(false);
    declare()
        .id(QUOTA_WINDOW_ID)
        .kind(WindowKind::Popup)
        .default_size(size)
        .attributes(attributes)
        .open(move || signals::quota_open().get().0)
        .on_open_change(move |change| {
            if !change.open
                && let Some(shell) = super::shell()
            {
                shell.with(|shell, cx| shell.quota_window_closed(change.reason, cx));
            }
        })
        .on_close_press(move |_reason| {
            if let Some(shell) = super::shell() {
                shell.with(|shell, cx| shell.quota_window_close_requested(cx));
            }
        })
        .content(move || {
            let handle = current_window();
            if let Some(placement) = PLACEMENT.with(|slot| *slot.borrow()) {
                place(&handle, placement, size);
            }
            host.quota_window()
        })
}

/// 把窗摆到位。钉底边的（托盘在窗的下面）先按上限的高度反推顶边，之后面板量出真实高度、
/// 窗跟着变了，再把顶边挪回去——底边一直钉着。
fn place(handle: &WindowRef, placement: QuotaPlacement, size: Size<Points>) {
    handle.set_bounds(WindowFrame {
        x: Some(placement.origin.x),
        y: Some(top_edge(placement, size.height)),
        ..Default::default()
    });
    if placement.bottom.is_some() {
        let watcher = WindowRef::clone(handle);
        handle.on_bounds_change(move |bounds| {
            let wanted = top_edge(placement, bounds.size.height);
            if (bounds.origin.y - wanted).0.abs() >= 1.0 {
                watcher.set_bounds(WindowFrame {
                    y: Some(wanted),
                    ..Default::default()
                });
            }
        });
    }
}

/// 窗的顶边：钉底边时由高度反推，否则就是算好的那一个。
fn top_edge(placement: QuotaPlacement, height: Points) -> Points {
    match placement.bottom {
        Some(bottom) => Points(bottom.0 - height.0),
        None => placement.origin.y,
    }
}

/// 调试 / 截屏专用（Kit 壳的 `SKILLSTAR_UI_PAGE=quota_popover`，只在调试构建里）：建好壳之后
/// 主窗画过第一帧，像按了一下全局快捷键那样把速览窗开出来——额度入口关着时什么都不做
/// （Kit 里没有托盘图标时 `tray_requested` 同样不动）。真机上托盘图标电脑操作够不着，没有
/// 这个口，速览窗的落位、失焦和关窗键验不了（手册 §5）。根组件里调，任务随根活着。
#[cfg(debug_assertions)]
pub(crate) fn open_quota_window_at_start(shell: &Cx<Shell>) {
    let opener = shell.clone();
    spawn(async move {
        let _frame = next_frame().await;
        opener.with(Shell::quota_shortcut);
    });
}

impl Shell {
    /// 有速览窗的那一页（账号页）连同它的上限：它报得出速览窗的大小。
    pub(crate) fn quota_page_with_size(&self) -> Option<(Rc<dyn PageHost>, Size<Points>)> {
        self.pages.iter().find_map(|page| {
            page.host
                .quota_window_size()
                .map(|size| (page.host.clone(), size))
        })
    }

    /// 托盘图标被主键点了一下：`bounds` 是图标此刻在屏幕上的位置（系统说了才有）。额度入口
    /// 开着：开 / 收速览窗；关着：图标只是个入口，把主窗带回来、不换页。
    pub(crate) fn tray_clicked(&mut self, bounds: Option<Bounds<Points>>, cx: &Cx<Self>) {
        if bounds.is_some() {
            self.tray_bounds = bounds;
        }
        if !self.prefs.tray_quota_enabled {
            self.show_from_tray(false, cx);
            return;
        }
        self.toggle_quota_window(true, cx);
    }

    /// 全局快捷键（额度入口开着才注册得上）：开 / 收速览窗。入口关着就不动（注销可能晚一拍）。
    pub(crate) fn quota_shortcut(&mut self, cx: &Cx<Self>) {
        if !self.prefs.tray_quota_enabled {
            return;
        }
        self.toggle_quota_window(false, cx);
    }

    /// 视图菜单的「额度速览」（⌘⇧U）。额度入口开着、页内的浮层没开着：走托盘那扇窗；否则
    /// 切页内的浮层（入口关着的时候 Kit 也是这样）。
    pub(crate) fn toggle_quota(&mut self, cx: &Cx<Self>) {
        let Some(page) = self.quota_page_with_size().map(|(page, _)| page) else {
            return;
        };
        let in_page_open = page.quota_open() && !self.quota.open;
        if self.prefs.tray_quota_enabled && !in_page_open {
            self.toggle_quota_window(false, cx);
        } else {
            // 页内的浮层盖在主窗的工作区上：主窗收在后台时先带回来。
            self.reveal_main();
            super::show_main_window();
            page.toggle_quota_popover();
            cx.notify();
        }
    }

    fn toggle_quota_window(&mut self, click: bool, cx: &Cx<Self>) {
        let Some(page) = self.quota_page_with_size().map(|(page, _)| page) else {
            return;
        };
        // 分享长截图的时候谁都不动它。
        if page.quota_share_active() {
            return;
        }
        match self.quota.toggle(click, (self.clock)()) {
            TrayToggleOutcome::Ignored => return,
            TrayToggleOutcome::Closed => {
                self.close_quota_window(cx);
            }
            TrayToggleOutcome::Opened => self.present_quota_window(&page),
        }
        cx.notify();
    }

    fn present_quota_window(&mut self, page: &Rc<dyn PageHost>) {
        PLACEMENT.with(|slot| {
            *slot.borrow_mut() = Some(page.quota_window_placement(self.tray_bounds));
        });
        page.open_quota_window();
        signals::publish(QuotaOpen(true));
    }

    /// 平台收了这扇窗（失焦；Esc 经 [`Self::menu_key`] 也走到这里）。壳把自己那份「开着」
    /// 落回去，页面那份一起收。
    pub(crate) fn quota_window_closed(&mut self, cause: WindowCloseCause, cx: &Cx<Self>) {
        self.quota
            .close(cause == WindowCloseCause::Blur, (self.clock)());
        self.stow_quota_window();
        cx.notify();
    }

    /// 用户按了关窗键：分享长截图的时候不收，窗留着。
    pub(crate) fn quota_window_close_requested(&mut self, cx: &Cx<Self>) {
        if self
            .quota_page_with_size()
            .is_some_and(|(page, _)| page.quota_share_active())
        {
            return;
        }
        self.close_quota_window(cx);
    }

    /// 收窗（再点一下图标、⌘⇧U、托盘菜单把主窗带回、额度入口关掉）：连页面那份「开着」一起。
    pub(crate) fn close_quota_window(&mut self, cx: &Cx<Self>) {
        self.quota.close(false, (self.clock)());
        self.stow_quota_window();
        cx.notify();
    }

    pub(super) fn stow_quota_window(&mut self) {
        signals::publish(QuotaOpen(false));
        for page in &self.pages {
            page.host.dismiss_popovers();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use nsh_core::{
        desktop::WindowCloseCause,
        geometry::{Bounds, Points, Size, px},
        prelude::*,
    };

    use super::Shell;
    use crate::{
        gui_prefs::GuiPrefs,
        nav::PageId,
        page::Cx,
        shell::{PageHost, PageSlot, QuotaPlacement},
    };

    /// 有速览窗的那一页：记下被叫过几次「开」「收」「切页内浮层」。
    struct QuotaHost {
        opens: Rc<Cell<u32>>,
        closes: Rc<Cell<u32>>,
        toggles: Rc<Cell<u32>>,
        open: Cell<bool>,
        sharing: Cell<bool>,
    }

    impl PageHost for QuotaHost {
        fn view(&self) -> AnyElement {
            view().into_element()
        }
        fn quota_window_size(&self) -> Option<Size<Points>> {
            Some(size(px(340.0), px(468.0)))
        }
        fn quota_window_placement(&self, tray: Option<Bounds<Points>>) -> QuotaPlacement {
            QuotaPlacement {
                origin: point(px(tray.map_or(1_570.0, |bounds| bounds.origin.x.0)), px(30.0)),
                bottom: None,
            }
        }
        fn open_quota_window(&self) {
            self.opens.set(self.opens.get() + 1);
            self.open.set(true);
        }
        fn dismiss_popovers(&self) {
            if self.open.replace(false) {
                self.closes.set(self.closes.get() + 1);
            }
        }
        fn quota_open(&self) -> bool {
            self.open.get()
        }
        fn quota_share_active(&self) -> bool {
            self.sharing.get()
        }
        fn toggle_quota_popover(&self) {
            self.toggles.set(self.toggles.get() + 1);
            self.open.set(!self.open.get());
        }
    }

    /// 技能页在前的壳，账号页（有速览窗的那一页）排在它后面。
    struct SkillsHost;

    impl PageHost for SkillsHost {
        fn view(&self) -> AnyElement {
            view().into_element()
        }
    }

    fn shell(quotas: bool, host: Rc<QuotaHost>, now: Rc<Cell<u64>>) -> Cx<Shell> {
        let cx = Cx::detached(Shell::new(
            GuiPrefs {
                tray_quota_enabled: quotas,
                ..GuiPrefs::default()
            },
            vec![
                PageSlot {
                    id: PageId::MySkills,
                    host: Rc::new(SkillsHost),
                },
                PageSlot {
                    id: PageId::Accounts,
                    host,
                },
            ],
            None,
            None,
        ));
        cx.update(|shell| shell.on_clock(Rc::new(move || now.get())));
        cx
    }

    /// 点图标开速览窗、再点一下收；不换页。系统没说图标在哪也照开（沿用上回的位置）。
    #[test]
    fn a_tray_click_opens_the_quota_window_and_the_next_one_closes_it() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(true, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.tray_clicked(None, &cx);
            assert!(shell.quota.open && shell.quota.warm);
            // 系统说了图标在哪：记下来，往后全局快捷键（没有点击）也按它落位。
            shell.tray_clicked(
                Some(Bounds::new(point(px(1_800.0), px(0.0)), size(px(24.0), px(24.0)))),
                &cx,
            );
            assert!(!shell.quota.open, "the next click closes it");
            assert_eq!(shell.tray_bounds.map(|bounds| bounds.origin.x.0), Some(1_800.0));
            assert_eq!(shell.state.current_page, PageId::MySkills, "a click does not switch pages");
            // 收了以后再点：沿用记住的位置，照常开。
            shell.tray_clicked(None, &cx);
            assert!(shell.quota.open && shell.tray_bounds.is_some());
            assert_eq!(shell.state.current_page, PageId::MySkills);
        });
        assert_eq!((host.opens.get(), host.closes.get(), host.toggles.get()), (2, 1, 0));
    }

    /// 失焦收起之后一小会儿内的托盘点击不认（刚收起又被同一下点击拉起）；过了再点才开。
    #[test]
    fn a_click_right_after_a_blur_dismiss_is_ignored() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let now = Rc::new(Cell::new(1_000));
        let cx = shell(true, host.clone(), now.clone());
        cx.update(|shell| {
            shell.tray_clicked(None, &cx);
            shell.quota_window_closed(WindowCloseCause::Blur, &cx);
            assert!(!shell.quota.open);
            now.set(1_100);
            shell.tray_clicked(None, &cx);
            assert!(!shell.quota.open, "100 ms after the blur dismiss the click is ignored");
            now.set(1_300);
            shell.tray_clicked(None, &cx);
            assert!(shell.quota.open, "past the guard the click opens it again");
        });
        assert_eq!(host.opens.get(), 2);
        assert_eq!(host.closes.get(), 1);
    }

    /// 额度入口关着：点图标只是把主窗带回来，不开速览窗，也不切页内的浮层。
    #[test]
    fn without_the_quota_entry_a_click_only_brings_the_main_window_back() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(false, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.tray_clicked(None, &cx);
            assert!(!shell.quota.open);
            assert_eq!(shell.state.current_page, PageId::MySkills);
            shell.quota_shortcut(&cx);
            assert!(!shell.quota.open, "the global shortcut does nothing while the entry is off");
        });
        assert_eq!((host.opens.get(), host.toggles.get()), (0, 0));
    }

    /// 分享长截图的时候：点图标、按快捷键、按关窗键都不收它。
    #[test]
    fn sharing_keeps_the_quota_window_where_it_is() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(true, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.tray_clicked(None, &cx);
            host.sharing.set(true);
            shell.tray_clicked(None, &cx);
            shell.quota_shortcut(&cx);
            shell.quota_window_close_requested(&cx);
            assert!(shell.quota.open, "nothing closes it while a long shot is being shared");
            host.sharing.set(false);
            shell.quota_window_close_requested(&cx);
            assert!(!shell.quota.open, "the close key closes it otherwise");
        });
        assert_eq!(host.closes.get(), 1);
    }

    /// ⌘⇧U：额度入口开着走托盘那扇窗；关着就切页内的浮层。页内的浮层开着时再按是把它收起，
    /// 不去开那扇窗。
    #[test]
    fn the_menu_shortcut_toggles_the_window_or_the_in_page_popover() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(true, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.toggle_quota(&cx);
            assert!(shell.quota.open);
            shell.toggle_quota(&cx);
            assert!(!shell.quota.open);
            // 页内的浮层（工具栏上那个入口切出来的）开着：⌘⇧U 收它，不去开窗。
            host.open.set(true);
            shell.toggle_quota(&cx);
            assert!(!host.open.get() && !shell.quota.open);
        });
        assert_eq!((host.opens.get(), host.toggles.get()), (1, 1));

        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(false, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.toggle_quota(&cx);
            assert!(host.open.get() && !shell.quota.open);
        });
        assert_eq!((host.opens.get(), host.toggles.get()), (0, 1));
    }

    /// 平台收了窗（失焦）：壳和页面两份「开着」都落回去；钉底边时顶边由高度反推。
    #[test]
    fn a_platform_close_clears_both_sides_and_the_bottom_edge_drives_the_top() {
        let host = Rc::new(QuotaHost {
            opens: Rc::new(Cell::new(0)),
            closes: Rc::new(Cell::new(0)),
            toggles: Rc::new(Cell::new(0)),
            open: Cell::new(false),
            sharing: Cell::new(false),
        });
        let cx = shell(true, host.clone(), Rc::new(Cell::new(1_000)));
        cx.update(|shell| {
            shell.tray_clicked(None, &cx);
            shell.quota_window_closed(WindowCloseCause::Blur, &cx);
            assert!(!shell.quota.open && !host.open.get());
        });
        assert_eq!(host.closes.get(), 1);
        let anchored = QuotaPlacement {
            origin: point(px(100.0), px(660.0)),
            bottom: Some(px(1_050.0)),
        };
        assert_eq!(super::top_edge(anchored, px(420.0)), px(630.0));
        assert_eq!(super::top_edge(anchored, px(200.0)), px(850.0));
        assert_eq!(
            super::top_edge(QuotaPlacement { bottom: None, ..anchored }, px(200.0)),
            px(660.0)
        );
    }
}
