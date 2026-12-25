//! 应用菜单（macOS 的菜单栏、Windows 的窗口菜单栏）：关于、设置、视图菜单的六个页面
//! 快捷键、额度速览、侧栏、外观和窗口项。菜单项的回调都落到壳的 [`Shell::menu_key`]，
//! 和按键走同一条路。
//!
//! 菜单只在 [`Shell::install_menu`] 里设，不在渲染里设：菜单项的回调跟着「设菜单那一刻的
//! owner」活，而壳的渲染跑在每次重画都会销毁的区域里，在那儿设的菜单下一次重画就全成了
//! 死的。渲染开头只把「菜单该有的样子」写进一个信号（[`publish`]），根组件 owner 下的
//! `effect` 跟着信号重设菜单：第一次立即，之后合并 [`MENU_REFRESH_DELAY_MS`] 内的连续改动。

use std::{cell::Cell, rc::Rc, time::Duration};

use nsh_core::{
    desktop::MenuRole,
    element::desktop::{MenuItem, set_application_menu},
    keymap::When,
    prelude::*,
};

use crate::{
    desktop_shell::{MENU_REFRESH_DELAY_MS, VIEW_MENU_SHORTCUTS, view_menu_checked},
    i18n::{self, Locale},
    nav::PageId,
    page::Cx,
    shell::Shell,
};

/// 菜单该有的样子：这几样里有一样变了，菜单才要重设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuState {
    pub(super) locale: Locale,
    pub(super) page: PageId,
    pub(super) collapsed: bool,
    pub(super) light: bool,
}

impl MenuState {
    /// 此刻壳对应的那个样子。
    pub(super) fn of(shell: &Shell) -> Self {
        Self {
            locale: shell.locale,
            page: shell.state.current_page,
            collapsed: shell.state.collapsed,
            light: shell.mode().is_light(),
        }
    }

    /// 四个顶层菜单：SkillStar、编辑、视图、窗口。编辑菜单的项是平台角色（撤消、重做
    /// 作用于聚焦的输入框）；视图菜单里六个页面的项带页快捷键，当前页打勾。
    pub(super) fn build(self, cx: &Cx<Shell>) -> Vec<MenuItem> {
        let text = |zh: &'static str, en: &'static str| if self.locale == Locale::En { en } else { zh };
        let label = |key: &'static str| i18n::t(self.locale, key).to_owned();
        // 选了菜单项：主窗若是收在后台先带回来（换页、设置、关于都要主窗），再走按键那条路。
        // 回调借着壳，带回主窗走不碰壳的那一半（[`super::show_main`] 会再借一次）。「额度速览」
        // 开 / 收托盘那扇窗的时候不把主窗拽到前台：主窗一拿到键盘，那扇窗就失焦收了；页内
        // 浮层那条路由 [`Shell::toggle_quota`] 自己把主窗带回来。
        let command = |key: &'static str, shift: bool| {
            let handler = cx.callback(move |shell: &mut Shell, cx| {
                if (key, shift) != ("u", true) {
                    shell.reveal_main();
                    super::show_main_window();
                }
                shell.menu_key(key, shift, cx);
            });
            move || handler()
        };
        let role = |role: MenuRole, zh: &'static str, en: &'static str| {
            MenuItem::role(role).label(text(zh, en))
        };
        let about = cx.callback(|shell: &mut Shell, cx| {
            shell.reveal_main();
            super::show_main_window();
            shell.menu_key(",", false, cx);
            if let Some(settings) = &shell.settings {
                settings.show_about();
            }
        });
        let current = |page: PageId| view_menu_checked(self.page, page);

        let mut app = vec![
            MenuItem::new(text("关于 SkillStar", "About SkillStar")).on_select(about),
            MenuItem::separator(),
            MenuItem::new(format!("{}…", label("sidebar.settings")))
                .shortcut("mod+,")
                .on_select(command(",", false)),
            MenuItem::separator(),
            MenuItem::role(MenuRole::Hide).label(text("隐藏 SkillStar", "Hide SkillStar")),
        ];
        // 只有 macOS 有「隐藏其他」「显示全部」：别的平台上这两个角色会被丢掉并记一条告警。
        #[cfg(target_os = "macos")]
        app.extend([
            MenuItem::role(MenuRole::HideOthers).label(text("隐藏其他应用", "Hide Others")),
            MenuItem::role(MenuRole::ShowAll).label(text("显示全部", "Show All")),
        ]);
        app.extend([
            MenuItem::separator(),
            MenuItem::role(MenuRole::Quit).label(text("退出 SkillStar", "Quit SkillStar")),
        ]);

        let edit = [
            role(MenuRole::Undo, "撤销", "Undo"),
            role(MenuRole::Redo, "重做", "Redo"),
            MenuItem::separator(),
            role(MenuRole::Cut, "剪切", "Cut"),
            role(MenuRole::Copy, "复制", "Copy"),
            role(MenuRole::Paste, "粘贴", "Paste"),
            role(MenuRole::SelectAll, "全选", "Select All"),
        ];

        let mut view: Vec<MenuItem> = VIEW_MENU_SHORTCUTS
            .iter()
            .map(|(page, shortcut)| {
                let key = shortcut.strip_prefix("mod+").unwrap_or(shortcut);
                MenuItem::new(label(label_key(*page)))
                    .shortcut(shortcut)
                    .checked(current(*page))
                    .on_select(command(key, false))
            })
            .collect();
        view.push(MenuItem::separator());
        view.push(
            MenuItem::new(label("quotaPopover.triggerTip"))
                .shortcut("mod+shift+u")
                .on_select(command("u", true)),
        );
        // 侧栏的 ⌘B 在输入框里让给输入框（Kit 里绑在 `!Input` 上）。
        view.push(
            MenuItem::new(label(if self.collapsed {
                "sidebar.expand"
            } else {
                "sidebar.collapse"
            }))
            .shortcut("mod+b")
            .shortcut_when(When::NotEditing)
            .on_select(command("b", false)),
        );
        view.push(
            MenuItem::new(label("settings.backgroundStyle"))
                .shortcut("mod+shift+l")
                .checked(self.light)
                .on_select(command("l", true)),
        );

        // 「关闭窗口」（⌘W）不走平台的 `Close` 角色：那是 `performClose:`，在托盘的额度速览窗
        // （弹出窗、没有关闭钮）上只响一声不关（2026-12-22 真机）。Kit 的 `Close` 动作是自己
        // 分的：主窗走关窗那套，别的窗直接收——照它分（[`Shell::close_window`]）。不先把主窗
        // 带回来：速览窗开着的时候收的是它。
        let close = cx.callback(|shell: &mut Shell, cx| shell.close_window(cx));
        let window = [
            role(MenuRole::Minimize, "最小化", "Minimize"),
            role(MenuRole::Zoom, "缩放", "Zoom"),
            role(MenuRole::ToggleFullScreen, "切换全屏", "Toggle Full Screen"),
            MenuItem::separator(),
            MenuItem::new(text("关闭窗口", "Close Window"))
                .shortcut("mod+w")
                .on_select(close),
        ];

        vec![
            MenuItem::submenu("SkillStar", app),
            MenuItem::submenu(text("编辑", "Edit"), edit),
            MenuItem::submenu(text("视图", "View"), view),
            MenuItem::submenu(text("窗口", "Window"), window),
        ]
    }
}

/// 视图菜单里这一页项的词条。
fn label_key(page: PageId) -> &'static str {
    crate::nav::SKILLS_NAV
        .iter()
        .find(|item| item.id == page)
        .map(|item| item.label_key)
        .unwrap_or("sidebar.accounts")
}

/// 菜单该有的样子（全应用一个信号，每个引擎一份）。不在引擎线程上（纯逻辑单测）读不到。
fn requested() -> Option<Signal<Option<MenuState>>> {
    try_global()
}

/// 渲染开头写：菜单该有的样子变了才跳。
pub(super) fn publish(state: MenuState) {
    let Some(signal) = requested() else {
        return;
    };
    if signal.get_untracked() != Some(state) {
        signal.set(Some(state));
    }
}

/// 一次请求的裁定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// 第一次：立即设。
    Apply,
    /// 之后：等合并延迟，到点时得还是最新那一次（[`due`]）才设。
    Defer { ticket: u32 },
}

/// 第 `ticket` 次请求到点了：之后没有更新的请求才算数。
pub(crate) fn due(latest: &Cell<u32>, ticket: u32) -> bool {
    latest.get() == ticket
}

/// 记一次请求，返回它的裁定。
pub(crate) fn request(latest: &Cell<u32>) -> Request {
    let ticket = latest.get().wrapping_add(1);
    latest.set(ticket);
    if ticket == 1 {
        Request::Apply
    } else {
        Request::Defer { ticket }
    }
}

impl Shell {
    /// 渲染开头：把菜单该有的样子写进信号（见模块说明）。
    pub(super) fn sync_menu(&mut self) {
        publish(MenuState::of(self));
    }

    /// 根组件的 owner 下跑一次（[`super::Shell::wire`]）：跟上信号重设应用菜单。
    pub(super) fn install_menu(&self, cx: &Cx<Self>) {
        publish(MenuState::of(self));
        // 菜单项的回调记在「设菜单那一刻的 owner」名下，那个 owner 一没它们就没用。不能
        // 用 effect 那一轮的 owner：effect 每次重跑前先清它名下的东西，菜单就有 180ms 是
        // 死的。记在调用方（根组件）的 owner 下，活到壳本身没了。
        let owner = Owner::current();
        let cx = cx.clone();
        let latest = Rc::new(Cell::new(0u32));
        effect(move || {
            let Some(state) = requested().and_then(|signal| signal.get()) else {
                return;
            };
            let cx = cx.clone();
            let latest = latest.clone();
            match request(&latest) {
                Request::Apply => owner.run(|| set_application_menu(state.build(&cx))),
                Request::Defer { ticket } => {
                    set_timeout(Duration::from_millis(MENU_REFRESH_DELAY_MS), move || {
                        if due(&latest, ticket) {
                            owner.run(|| set_application_menu(state.build(&cx)));
                        }
                    });
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{MenuState, Shell, due, request, Request};
    use crate::{
        i18n::Locale,
        nav::PageId,
        page::Cx,
        shell::PageSlot,
    };

    fn state(locale: Locale, page: PageId, light: bool, collapsed: bool) -> MenuState {
        MenuState {
            locale,
            page,
            collapsed,
            light,
        }
    }

    fn shell() -> Cx<Shell> {
        Cx::detached(Shell::new(
            crate::gui_prefs::GuiPrefs::default(),
            Vec::<PageSlot>::new(),
            None,
            None,
        ))
    }

    fn describe(items: Vec<nsh_core::element::desktop::MenuItem>) -> String {
        format!("{items:?}")
    }

    /// 英文界面：四个顶层菜单，视图菜单里六个页面各带页快捷键。
    #[test]
    fn the_menus_follow_the_locale_and_carry_the_page_shortcuts() {
        let cx = shell();
        let en = describe(state(Locale::En, PageId::MySkills, false, false).build(&cx));
        assert!(en.contains(r#"Submenu { label: "SkillStar""#), "{en}");
        assert!(en.contains(r#"label: "About SkillStar""#), "{en}");
        assert!(en.contains(r#"label: "Settings…", role: None, shortcut: Some("mod+,")"#), "{en}");
        assert!(en.contains(r#"label: "View""#), "{en}");
        for (label, key) in [
            ("Cards", "mod+1"),
            ("Marketplace", "mod+2"),
            ("Decks", "mod+3"),
            ("Projects", "mod+4"),
            ("MCP", "mod+5"),
            ("Accounts", "mod+6"),
        ] {
            assert!(
                en.contains(&format!(r#"label: "{label}", role: None, shortcut: Some("{key}")"#)),
                "{label} ({key}) is missing from {en}"
            );
        }
        assert!(en.contains(r#"shortcut: Some("mod+shift+u")"#), "{en}");
        assert!(en.contains(r#"shortcut: Some("mod+b")"#), "{en}");
        assert!(en.contains(r#"shortcut: Some("mod+shift+l")"#), "{en}");
        assert!(en.contains(r#"label: "Collapse""#), "{en}");
        // 编辑菜单是平台角色，只换字。
        assert!(en.contains(r#"label: "Undo", role: Some(Undo)"#), "{en}");
        assert!(en.contains(r#"label: "Select All", role: Some(SelectAll)"#), "{en}");
        assert!(en.contains(r#"label: "Quit SkillStar", role: Some(Quit)"#), "{en}");
    }

    /// 中文界面；侧栏收起时菜单项写「展开」。
    #[test]
    fn the_menus_read_chinese_and_follow_the_sidebar() {
        let cx = shell();
        let zh = describe(state(Locale::ZhCn, PageId::Accounts, true, true).build(&cx));
        assert!(zh.contains(r#"label: "视图""#), "{zh}");
        assert!(zh.contains(r#"label: "账号", role: None, shortcut: Some("mod+6")"#), "{zh}");
        assert!(zh.contains(r#"label: "展开""#), "{zh}");
        assert!(zh.contains(r#"label: "撤销", role: Some(Undo)"#), "{zh}");
        // 自己处理的项：带 ⌘W、不是平台角色（平台的「关闭」在速览窗上关不了）。
        assert!(
            zh.contains(r#"label: "关闭窗口", role: None, shortcut: Some("mod+w")"#),
            "{zh}"
        );
    }

    /// 第一次立即设；之后合并，到点时得还是最新那一次才算。
    #[test]
    fn only_the_latest_request_within_the_delay_is_applied() {
        let latest = Cell::new(0u32);
        assert_eq!(request(&latest), Request::Apply);
        assert_eq!(request(&latest), Request::Defer { ticket: 2 });
        assert_eq!(request(&latest), Request::Defer { ticket: 3 });
        assert!(!due(&latest, 2), "the second request was superseded");
        assert!(due(&latest, 3));
    }
}
