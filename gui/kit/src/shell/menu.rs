//! GPUI routes the Edit menu to the focused editor. The other commands
//! operate on SkillStar's main window even when a popover has focus.
use super::*;
use crate::desktop_shell::view_menu_checked;
use crate::pages::settings::sections::SettingsSectionId;

gpui_kit::actions!(
    skillstar,
    [
        ShowAbout,
        Preferences,
        Hide,
        HideOthers,
        ShowAll,
        Quit,
        Skills,
        Market,
        Groups,
        Projects,
        Mcp,
        Accounts,
        Quotas,
        Sidebar,
        Appearance,
        Minimize,
        Zoom,
        FullScreen,
        Close
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct MenuState {
    locale: Locale,
    page: PageId,
    collapsed: bool,
    light: bool,
}

#[derive(Default)]
pub(super) struct ApplicationMenu {
    requested: Option<MenuState>,
    timer: Option<Task<()>>,
}

impl ShellView {
    pub(super) fn sync_menu(&mut self, cx: &mut Context<Self>) {
        let state = MenuState {
            locale: self.locale,
            page: self.state.current_page,
            collapsed: self.state.collapsed,
            light: self.mode.is_light(),
        };
        let previous = self.menu.requested.replace(state);
        if previous == Some(state) {
            return;
        }
        if previous.is_none() {
            cx.set_menus(state.build(cx));
            return;
        }
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(180));
        self.menu.timer = Some(cx.spawn(async move |shell, cx| {
            delay.await;
            if shell.upgrade().is_some() {
                cx.update(|cx| cx.set_menus(state.build(cx)));
            }
        }));
    }
}

impl MenuState {
    fn build(self, cx: &App) -> [Menu; 4] {
        use MenuItem::Separator;
        let text =
            |zh: &'static str, en: &'static str| if self.locale == Locale::En { en } else { zh };
        let label = |key: &'static str| i18n::t(self.locale, key);
        let mut edit = Vec::new();
        // gpui-base keeps editor action types private but registers their
        // names for the keymap. Preserve the original input and IME handlers.
        for (name, title, os) in [
            ("Undo", text("撤销", "Undo"), OsAction::Undo),
            ("Redo", text("重做", "Redo"), OsAction::Redo),
            ("Cut", text("剪切", "Cut"), OsAction::Cut),
            ("Copy", text("复制", "Copy"), OsAction::Copy),
            ("Paste", text("粘贴", "Paste"), OsAction::Paste),
            ("SelectAll", text("全选", "Select All"), OsAction::SelectAll),
        ] {
            if name == "Cut" {
                edit.push(Separator);
            }
            match cx.build_action(&format!("input::{name}"), None) {
                Ok(action) => edit.push(MenuItem::Action {
                    name: title.into(),
                    action,
                    os_action: Some(os),
                    checked: false,
                    disabled: false,
                }),
                Err(error) => eprintln!("Input menu {name}: {error}"),
            }
        }
        let current = |page| view_menu_checked(self.page, page);
        [
            Menu::new("SkillStar").items([
                MenuItem::action(text("关于 SkillStar", "About SkillStar"), ShowAbout),
                Separator,
                MenuItem::action(format!("{}…", label("sidebar.settings")), Preferences),
                Separator,
                MenuItem::action(text("隐藏 SkillStar", "Hide SkillStar"), Hide),
                MenuItem::action(text("隐藏其他应用", "Hide Others"), HideOthers),
                MenuItem::action(text("显示全部", "Show All"), ShowAll),
                Separator,
                MenuItem::action(text("退出 SkillStar", "Quit SkillStar"), Quit),
            ]),
            Menu::new(text("编辑", "Edit")).items(edit),
            Menu::new(text("视图", "View")).items([
                MenuItem::action(label("sidebar.skills"), Skills)
                    .checked(current(PageId::MySkills)),
                MenuItem::action(label("sidebar.market"), Market)
                    .checked(current(PageId::Marketplace)),
                MenuItem::action(label("sidebar.groups"), Groups)
                    .checked(current(PageId::SkillCards)),
                MenuItem::action(label("sidebar.projects"), Projects)
                    .checked(current(PageId::Projects)),
                MenuItem::action(label("sidebar.mcp"), Mcp).checked(current(PageId::Mcp)),
                MenuItem::action(label("sidebar.accounts"), Accounts)
                    .checked(current(PageId::Accounts)),
                Separator,
                MenuItem::action(label("quotaPopover.triggerTip"), Quotas),
                MenuItem::action(
                    label(if self.collapsed {
                        "sidebar.expand"
                    } else {
                        "sidebar.collapse"
                    }),
                    Sidebar,
                ),
                MenuItem::action(label("settings.backgroundStyle"), Appearance).checked(self.light),
            ]),
            Menu::new(text("窗口", "Window")).items([
                MenuItem::action(text("最小化", "Minimize"), Minimize),
                MenuItem::action(text("缩放", "Zoom"), Zoom),
                MenuItem::action(text("切换全屏", "Toggle Full Screen"), FullScreen),
                Separator,
                MenuItem::action(text("关闭窗口", "Close Window"), Close),
            ]),
        ]
    }
}

pub(super) fn install(cx: &mut Context<ShellView>) {
    let shell = cx.weak_entity();
    let about = shell.clone();
    let quit = shell.clone();
    let cx: &mut App = cx;
    macro_rules! route {
        ($action:ident,$key:literal,$shift:literal) => {{
            let shell = shell.clone();
            cx.on_action(move |_: &$action, cx| {
                if let Some(host) = shell.upgrade() {
                    if matches!($key, "1" | "2" | "3" | "4" | "5" | "6" | ",") {
                        cx.defer(crate::single_instance::focus_main);
                    }
                    host.update(cx, |this, cx| this.menu_key($key, $shift, cx));
                }
            });
        }};
    }
    route!(Skills, "1", false);
    route!(Market, "2", false);
    route!(Groups, "3", false);
    route!(Projects, "4", false);
    route!(Mcp, "5", false);
    route!(Accounts, "6", false);
    route!(Preferences, ",", false);
    route!(Sidebar, "b", false);
    route!(Appearance, "l", true);
    route!(Quotas, "u", true);
    cx.on_action(move |_: &ShowAbout, cx| {
        if let Some(host) = about.upgrade() {
            cx.defer(crate::single_instance::focus_main);
            host.update(cx, |this, cx| {
                this.menu_key(",", false, cx);
                if let Some(settings) = &this.settings_page {
                    settings.update(cx, |page, cx| {
                        page.state.query.clear();
                        page.state.active_section = SettingsSectionId::About;
                        cx.notify();
                    });
                }
            });
        }
    });
    cx.on_action(|_: &Hide, cx| cx.hide())
        .on_action(|_: &HideOthers, cx| cx.hide_other_apps())
        .on_action(|_: &ShowAll, cx| cx.unhide_other_apps())
        .on_action(move |_: &Quit, cx| {
            if let Some(shell) = quit.upgrade() {
                shell.update(cx, ShellView::request_quit);
            }
        })
        .on_action(|_: &Minimize, cx| active(cx, |window, _| window.minimize_window()))
        .on_action(|_: &Zoom, cx| active(cx, |window, _| window.zoom_window()))
        .on_action(|_: &FullScreen, cx| active(cx, |window, _| window.toggle_fullscreen()));
    cx.on_action(move |_: &Close, cx| {
        let shell = shell.clone();
        active(cx, move |window, cx| {
            if cx
                .try_global::<crate::single_instance::MainWindow>()
                .is_some_and(|main| main.0 == window.window_handle())
                && let Some(shell) = shell.upgrade()
                && !shell.update(cx, |shell, cx| shell.should_close_main(window, cx))
            {
                return;
            }
            window.remove_window();
        });
    });
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-,", Preferences, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-1", Skills, None),
        KeyBinding::new("cmd-2", Market, None),
        KeyBinding::new("cmd-3", Groups, None),
        KeyBinding::new("cmd-4", Projects, None),
        KeyBinding::new("cmd-5", Mcp, None),
        KeyBinding::new("cmd-6", Accounts, None),
        KeyBinding::new("cmd-shift-u", Quotas, None),
        KeyBinding::new("cmd-b", Sidebar, Some("!Input")),
        KeyBinding::new("cmd-shift-l", Appearance, None),
        KeyBinding::new("cmd-w", Close, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-ctrl-f", FullScreen, None),
    ]);
}

fn active(cx: &mut App, act: impl FnOnce(&mut Window, &mut App) + 'static) {
    if let Some(window) = cx.active_window() {
        cx.defer(move |cx| {
            // The target may have been closed by a focus change.
            window.update(cx, |_, window, cx| act(window, cx)).ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Locale, Market, MenuState, PageId, Quotas, SettingsSectionId, ShellView, ShowAbout, install,
    };
    use gpui_kit::{AppContext, TestAppContext};

    #[gpui_kit::test]
    fn initial_menu_is_immediate_then_only_the_latest_change_is_applied(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let shell = cx.new(ShellView::new);
        let view_title = |cx: &mut TestAppContext| {
            cx.update(|cx| cx.get_menus().expect("app menu")[2].name.to_string())
        };
        let advance = |cx: &mut TestAppContext, ms| {
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(ms));
            cx.run_until_parked();
        };
        shell.update(cx, |s, cx| {
            s.locale = Locale::ZhCn;
            s.sync_menu(cx);
        });
        assert_eq!(view_title(cx), "视图");
        shell.update(cx, |s, cx| {
            s.locale = Locale::En;
            s.sync_menu(cx);
        });
        advance(cx, 120);
        shell.update(cx, |s, cx| {
            s.state.collapsed = !s.state.collapsed;
            s.sync_menu(cx);
        });
        advance(cx, 120);
        assert_eq!(view_title(cx), "视图");
        shell.update(cx, ShellView::sync_menu);
        advance(cx, 65);
        assert_eq!(view_title(cx), "View");
    }

    #[gpui_kit::test]
    fn menus_dispatch_to_workspace_and_keep_editor_actions(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let window = cx.add_window(|_, cx| {
            let shell = ShellView::new(cx);
            install(cx);
            shell
        });
        let shell = window.root(cx).expect("window root");
        cx.dispatch_action(window.into(), Market);
        cx.update(|cx| {
            assert_eq!(shell.read(cx).state.current_page, PageId::Marketplace);
            let state = MenuState {
                locale: Locale::En,
                page: PageId::PublisherDetail,
                light: true,
                collapsed: false,
            };
            let [_, edit, view, _] = state.build(cx);
            assert_eq!(edit.items.len(), 7);
            assert_eq!(view.name.as_ref(), "View");
            assert!(view.items[1].is_checked());
            assert!(!view.items[0].is_checked());
            assert!(view.items[9].is_checked());
        });
        cx.dispatch_action(window.into(), Quotas);
        cx.update(|cx| {
            assert!(
                shell
                    .read(cx)
                    .accounts_page
                    .as_ref()
                    .expect("accounts")
                    .read(cx)
                    .quota_popover_open
            )
        });
        cx.dispatch_action(window.into(), ShowAbout);
        cx.update(|cx| {
            let shell = shell.read(cx);
            assert!(shell.state.settings_open);
            assert!(
                !shell
                    .accounts_page
                    .as_ref()
                    .expect("accounts")
                    .read(cx)
                    .quota_popover_open
            );
            assert_eq!(
                shell
                    .settings_page
                    .as_ref()
                    .expect("settings")
                    .read(cx)
                    .state
                    .active_section,
                SettingsSectionId::About
            );
        });
    }
}
