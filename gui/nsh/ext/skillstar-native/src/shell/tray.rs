//! 托盘：菜单栏（Windows 的通知区）里的应用图标和它的菜单（Kit `tray.rs` 与
//! `shell/tray_glue.rs`）。
//!
//! 图标和菜单走 nsh 的 `set_tray`，和应用菜单一样只在根组件的 owner 下设
//! （[`Shell::install_tray`]）：渲染开头只把「托盘该有的样子」写进信号（[`publish`]），根
//! owner 下的 `effect` 跟着它重设——在会重画的区域里设的菜单，回调跟着那一轮的 owner 一起没。
//!
//! 额度入口（「托盘额度下拉窗」开关）关着时图标还留不留（[`tray_icon_stays_without_quotas`]）：
//! Windows 一律留；macOS 此刻没有 Dock 图标时也留（开关关着，或主窗收在后台而图标摘掉了），
//! 否则桌面上找不到任何打开主窗或退出的入口。留着的话菜单只有「显示」「退出」两项。
//!
//! 额度入口开着的时候，点图标、按全局快捷键是开 / 收额度速览窗（[`super::quota`]）；入口
//! 关着图标只是个入口，点它把主窗带回来。

use std::cell::Cell;

use nsh_core::{
    element::ImageSrc,
    geometry::{Bounds, Points},
    element::desktop::{
        MenuItem, TrayClickEvent, register_global_shortcut, set_tray, tray,
        unregister_global_shortcut,
    },
    prelude::*,
};

use crate::{
    desktop_shell::GLOBAL_QUOTA_SHORTCUT,
    i18n::{self, Locale},
    nav::PageId,
    page::Cx,
    shell::Shell,
    tray_popover_state::tray_icon_stays_without_quotas,
};

/// 菜单栏里的图标：单色的模板图，系统按菜单栏的文字颜色画，深浅外观都跟着变。
const ICON: &str = include_str!("../../../../assets/brand/tray-icon.svg");

/// 托盘菜单此刻该有的样子：这几样里有一样变了，菜单才要重设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrayState {
    locale: Locale,
    /// 额度入口开着。
    quotas: bool,
    /// 账号页手上有账号：「刷新全部配额」才有事可做。
    has_rows: bool,
}

/// 托盘此刻的状态：撤掉了，还是带着这份菜单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Removed,
    Menu(TrayState),
}

impl TrayState {
    /// 此刻壳对应的那一个。
    pub(super) fn of(shell: &Shell) -> Shown {
        let quotas = shell.prefs.tray_quota_enabled;
        if !keep_without_quotas(quotas, std::env::consts::OS, shell.dock.shown()) {
            return Shown::Removed;
        }
        let has_rows = shell
            .pages
            .iter()
            .any(|page| page.host.quota_rows() > 0);
        Shown::Menu(TrayState {
            locale: shell.locale,
            quotas,
            has_rows: quotas && has_rows,
        })
    }

    /// 菜单的几项：显示 SkillStar；额度入口开着时另有「打开账号工作台」「刷新全部配额」（没有
    /// 账号时灰着）；隔一条线，退出。`MenuItem` 的字段读不出来，所以先列成纯数据。
    fn entries(self) -> Vec<Entry> {
        let mut entries = vec![Entry::action("quotaPopover.trayShowMain", true)];
        if self.quotas {
            entries.push(Entry::action("quotaPopover.trayOpenAccounts", true));
            entries.push(Entry::action("quotaPopover.trayRefreshAll", self.has_rows));
        }
        entries.push(Entry::separator());
        entries.push(Entry::action("quotaPopover.trayQuit", true));
        entries
    }

    /// 按上面的清单搭出菜单项；每一项选中时把对应的 [`Command`] 交给壳。
    pub(super) fn build(self, cx: &Cx<Shell>) -> Vec<MenuItem> {
        self.entries()
            .into_iter()
            .map(|entry| match entry.key {
                None => MenuItem::separator(),
                Some(key) => {
                    let handler = cx.callback(move |shell: &mut Shell, cx| {
                        entry.command().dispatch(shell, cx)
                    });
                    MenuItem::new(i18n::t(self.locale, key).to_owned())
                        .disabled(!entry.enabled)
                        .on_select(handler)
                }
            })
            .collect()
    }
}

/// 菜单里的一项：`key` 是词条（`None` 是那条分隔线），`enabled` 是灰没灰。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    key: Option<&'static str>,
    enabled: bool,
}

impl Entry {
    fn action(key: &'static str, enabled: bool) -> Self {
        Self {
            key: Some(key),
            enabled,
        }
    }

    fn separator() -> Self {
        Self {
            key: None,
            enabled: true,
        }
    }

    /// 选中这一项等于哪条命令。
    fn command(self) -> Command {
        match self.key {
            Some("quotaPopover.trayOpenAccounts") => Command::Accounts,
            Some("quotaPopover.trayRefreshAll") => Command::Refresh,
            Some("quotaPopover.trayQuit") => Command::Quit,
            _ => Command::Show,
        }
    }
}

/// 额度入口关着时图标留不留（见模块说明）。
fn keep_without_quotas(quotas: bool, os: &str, dock_icon_shown: bool) -> bool {
    quotas || tray_icon_stays_without_quotas(os, dock_icon_shown)
}

/// 托盘菜单和图标上来的命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// 点了一下图标（主键）：带着图标此刻在屏幕上的位置（系统说了才有）。
    Click(Option<Bounds<Points>>),
    /// 全局快捷键（`alt+shift+q`）。
    Shortcut,
    /// 菜单的「显示 SkillStar」。
    Show,
    /// 菜单的「打开账号工作台」。
    Accounts,
    /// 菜单的「刷新全部配额」。
    Refresh,
    /// 菜单的「退出 SkillStar」。
    Quit,
}

impl Command {
    /// 命令落到壳上。菜单项的回调、图标的点击、快捷键都走这里。
    pub(crate) fn dispatch(self, shell: &mut Shell, cx: &Cx<Shell>) {
        match self {
            Command::Click(bounds) => shell.tray_clicked(bounds, cx),
            Command::Shortcut => shell.quota_shortcut(cx),
            Command::Show => shell.show_from_tray(false, cx),
            Command::Accounts => shell.show_from_tray(true, cx),
            Command::Refresh => shell.refresh_from_tray(),
            Command::Quit => shell.quit_requested(cx),
        }
    }
}

/// 菜单该有的样子（全应用一个信号，每个引擎一份）。不在引擎线程上（纯逻辑单测）读不到。
fn requested() -> Option<Signal<Option<Shown>>> {
    try_global()
}

/// 渲染开头写：托盘该有的样子变了才跳。
pub(super) fn publish(shown: Shown) {
    let Some(signal) = requested() else {
        return;
    };
    if signal.get_untracked() != Some(shown) {
        signal.set(Some(shown));
    }
}

impl Shell {
    /// 渲染开头：把托盘该有的样子写进信号（见模块说明）。
    pub(super) fn sync_tray(&mut self) {
        publish(TrayState::of(self));
    }

    /// 根组件的 owner 下跑一次（[`super::Shell::wire`]）：跟上信号重设托盘的图标和菜单，
    /// 全局快捷键跟着额度入口注册、注销。
    pub(super) fn install_tray(&self, cx: &Cx<Self>) {
        publish(TrayState::of(self));
        // 和应用菜单同一个道理：回调记在调用方（根组件）的 owner 下，活到壳本身没了。
        let owner = Owner::current();
        let cx = cx.clone();
        let press = cx.callback(|shell: &mut Shell, cx| Command::Shortcut.dispatch(shell, cx));
        let registered = Cell::new(false);
        effect(move || {
            let Some(shown) = requested().and_then(|signal| signal.get()) else {
                return;
            };
            // 全局快捷键跟着额度入口走：开着你才按得动速览窗；组合键可能已由其他应用注册，
            // 那就只剩托盘和应用内快捷键。
            let quotas = matches!(shown, Shown::Menu(state) if state.quotas);
            if quotas != registered.get() {
                registered.set(quotas);
                if quotas {
                    let press = press.clone();
                    let answer =
                        owner.run(|| register_global_shortcut(GLOBAL_QUOTA_SHORTCUT, press));
                    // 「要不要得了」要等系统回话：挂个任务去听，别占着这一轮。
                    cx.spawn_with(move |_cx| async move {
                        if !answer.await {
                            eprintln!("Register quota shortcut {GLOBAL_QUOTA_SHORTCUT}: the system did not take it");
                        }
                    });
                } else {
                    owner.run(|| unregister_global_shortcut(GLOBAL_QUOTA_SHORTCUT));
                }
            }
            match shown {
                Shown::Removed => owner.run(|| set_tray(None)),
                Shown::Menu(state) => owner.run(|| {
                    set_tray(
                        tray()
                            .icon(ImageSrc::svg_markup(ICON))
                            .tooltip("SkillStar")
                            .menu(state.build(&cx))
                            // 带了点击：主键点图标报上来（开 / 收速览窗），副键、Control 点照常开菜单。
                            // 回调带着图标在屏幕上的位置；进壳走产品入口那一个句柄。
                            .on_click(move |event: &TrayClickEvent| {
                                if let Some(shell) = super::shell() {
                                    shell.with(|shell, cx| {
                                        Command::Click(event.bounds).dispatch(shell, cx)
                                    });
                                }
                            }),
                    )
                }),
            }
        });
    }

    /// 托盘菜单和图标把主窗带回来：先收各页的浮层；`accounts` 时换到账号页。换页、设置、
    /// 关于都要主窗在屏上，所以最后都过 [`super::show_main`]。
    pub(crate) fn show_from_tray(&mut self, accounts: bool, cx: &Cx<Self>) {
        self.close_quota_window(cx);
        for page in &self.pages {
            page.host.dismiss_popovers();
        }
        if accounts {
            self.state.set_current_page(PageId::Accounts);
            cx.notify();
        }
        self.reveal_main();
        super::show_main_window();
    }

    /// 托盘菜单的「刷新全部配额」：额度入口开着才做；账号页手上的额度全刷新。
    pub(crate) fn refresh_from_tray(&mut self) {
        if !self.prefs.tray_quota_enabled {
            return;
        }
        for page in &self.pages {
            page.host.refresh_quotas();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use nsh_core::prelude::*;

    use super::{Command, Shown, TrayState, keep_without_quotas};
    use crate::{
        i18n::Locale,
        nav::PageId,
        page::Cx,
        shell::{PageHost, PageSlot, Shell},
    };

    /// 一个手上有账号的页面：记下被叫过几次「刷新全部配额」。
    struct AccountsHost {
        refreshes: Rc<Cell<u32>>,
    }

    impl PageHost for AccountsHost {
        fn view(&self) -> AnyElement {
            view().into_element()
        }
        fn quota_rows(&self) -> usize {
            3
        }
        fn refresh_quotas(&self) {
            self.refreshes.set(self.refreshes.get() + 1);
        }
    }

    fn shell(quotas: bool, refreshes: &Rc<Cell<u32>>) -> Cx<Shell> {
        Cx::detached(Shell::new(
            crate::gui_prefs::GuiPrefs {
                tray_quota_enabled: quotas,
                ..crate::gui_prefs::GuiPrefs::default()
            },
            vec![PageSlot {
                id: PageId::Accounts,
                host: Rc::new(AccountsHost {
                    refreshes: refreshes.clone(),
                }),
            }],
            None,
            None,
        ))
    }

    fn describe(items: Vec<nsh_core::element::desktop::MenuItem>) -> String {
        format!("{items:?}")
    }

    fn entries(state: TrayState) -> Vec<(Option<&'static str>, bool)> {
        state
            .entries()
            .into_iter()
            .map(|entry| (entry.key, entry.enabled))
            .collect()
    }

    /// 额度入口开着：显示、账号工作台、刷新（没有账号时灰着）、分隔线、退出；词条读得出来。
    #[test]
    fn the_tray_menu_offers_show_accounts_refresh_and_quit() {
        let full = TrayState {
            locale: Locale::En,
            quotas: true,
            has_rows: true,
        };
        assert_eq!(
            entries(full),
            vec![
                (Some("quotaPopover.trayShowMain"), true),
                (Some("quotaPopover.trayOpenAccounts"), true),
                (Some("quotaPopover.trayRefreshAll"), true),
                (None, true),
                (Some("quotaPopover.trayQuit"), true),
            ]
        );
        let idle = TrayState { has_rows: false, ..full };
        assert_eq!(entries(idle)[2], (Some("quotaPopover.trayRefreshAll"), false));
        assert_eq!(full.build(&shell(true, &Rc::new(Cell::new(0)))).len(), 5);
    }

    /// 额度入口关着、图标还留着：只有「显示」「退出」。
    #[test]
    fn without_the_quota_entry_the_menu_shrinks_to_show_and_quit() {
        let refreshes = Rc::new(Cell::new(0));
        let cx = shell(false, &refreshes);
        let bare = TrayState {
            locale: Locale::ZhCn,
            quotas: false,
            has_rows: false,
        };
        assert_eq!(
            entries(bare),
            vec![
                (Some("quotaPopover.trayShowMain"), true),
                (None, true),
                (Some("quotaPopover.trayQuit"), true),
            ]
        );
        let menu = describe(bare.build(&cx));
        assert!(menu.contains(r#"label: "显示 SkillStar""#), "{menu}");
        assert!(menu.contains(r#"label: "退出 SkillStar""#), "{menu}");
        assert!(!menu.contains("工作台"), "{menu}");
        assert!(!menu.contains("刷新"), "{menu}");
    }

    /// Windows 一律留图标；macOS 没有 Dock 图标时才留。
    #[test]
    fn the_icon_stays_where_it_is_the_only_way_in() {
        assert!(keep_without_quotas(true, "macos", true));
        assert!(keep_without_quotas(false, "macos", false));
        assert!(!keep_without_quotas(false, "macos", true));
        assert!(keep_without_quotas(false, "windows", true));
    }

    /// 命令落到壳上：「显示」不换页，「账号」换到账号页，「刷新」叫每一页刷新额度。
    #[test]
    fn tray_commands_land_on_the_shell() {
        let refreshes = Rc::new(Cell::new(0));
        let cx = shell(true, &refreshes);
        cx.update(|shell| {
            Command::Show.dispatch(shell, &cx);
            assert_eq!(shell.state.current_page, PageId::MySkills);
            Command::Accounts.dispatch(shell, &cx);
            assert_eq!(shell.state.current_page, PageId::Accounts);
            Command::Refresh.dispatch(shell, &cx);
        });
        assert_eq!(refreshes.get(), 1);
    }

    /// 额度入口关着：点图标只是把主窗带回来，不换页、不开速览窗。开着的时候是开 / 收速览窗
    /// （`shell/quota.rs` 的用例管）。
    #[test]
    fn a_click_without_the_quota_entry_brings_the_main_window_back_without_switching() {
        let refreshes = Rc::new(Cell::new(0));
        let cx = shell(false, &refreshes);
        cx.update(|shell| {
            Command::Click(None).dispatch(shell, &cx);
            assert_eq!(shell.state.current_page, PageId::MySkills, "a click keeps the page");
            assert!(!shell.quota.open);
        });
    }

    /// 额度入口关着时「刷新」不做。
    #[test]
    fn refresh_does_nothing_while_the_quota_entry_is_off() {
        let refreshes = Rc::new(Cell::new(0));
        let cx = shell(false, &refreshes);
        cx.update(|shell| Command::Refresh.dispatch(shell, &cx));
        assert_eq!(refreshes.get(), 0);
    }

    /// 额度入口关着：有 Dock 的系统上图标跟着 Dock 图标走——Dock 里有图标就撤掉；主窗收在
    /// 后台、Dock 图标摘掉了，图标留下来当入口。Windows 没有 Dock 可跟，主窗收不收都留着。
    #[test]
    fn the_icon_follows_the_dock_icon_when_the_quota_entry_is_off() {
        let refreshes = Rc::new(Cell::new(0));
        let cx = shell(false, &refreshes);
        let kept = TrayState {
            locale: Locale::ZhCn,
            quotas: false,
            has_rows: false,
        };
        let dock_decides = std::env::consts::OS != "windows";
        assert_eq!(
            cx.read(TrayState::of),
            if dock_decides { Shown::Removed } else { Shown::Menu(kept) }
        );
        cx.update(|shell| {
            let _ = shell.dock.stow();
        });
        assert_eq!(cx.read(TrayState::of), Shown::Menu(kept));
    }
}
