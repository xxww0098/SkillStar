//! 通过实际键盘事件验证工具栏焦点、可用状态与弹窗隔离。
#![allow(clippy::unwrap_used, reason = "test window assertions")]
mod common;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Role, TestAppContext, px, size};
use ss_gui_kit::pages::accounts::{
    filter::AccountViewMode,
    state::{AccountsState, BatchBusy},
    types::AccountView,
    view::AccountsPage,
};
use ss_gui_kit::shell::ShellView;

#[gpui_kit::test]
fn account_view_tabs_activate_without_moving_the_toolbar(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| AccountsPage::default())
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("acct-search-editor", cx);
        w.render_frame(cx);
        let rect = w.find("acct-view-grid").bounds();
        for (tab, activate, mode) in [
            ("tab", "space", AccountViewMode::Compact),
            ("tab", "enter", AccountViewMode::List),
            ("shift-tab", "enter", AccountViewMode::Compact),
        ] {
            w.press(tab, cx);
            w.render_frame(cx);
            w.press(activate, cx);
            w.render_frame(cx);
            assert_eq!(page.read(cx).state.view_mode, mode);
            assert_eq!(w.find("acct-view-grid").bounds(), rect);
            assert_eq!(
                w.find(format!("acct-view-{}", mode.as_str())).selected(),
                Some(true)
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn refresh_all_uses_provider_count_and_skips_busy_states(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: AccountsState {
                loading: false,
                selected: Some("codex".into()),
                accounts: vec![AccountView {
                    agent: "claude".into(),
                    id: "demo".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        let id = "acct-toolbar-refresh-all";
        for stage in 0..5 {
            page.update(cx, |p, cx| {
                let state = &mut p.state;
                state.search_query = "no results".into();
                if stage > 0 {
                    state.selected = Some("claude".into());
                }
                state.busy_id = (stage == 1).then(|| "demo".to_string());
                state.batch_busy = (stage == 2).then_some(BatchBusy::Delete);
                state.batch_refreshing = stage == 3;
                cx.notify();
            });
            w.render_frame(cx);
            let refresh = w.find(id);
            assert_eq!(
                refresh.disabled() == Some(true),
                stage != 4,
                "stage {stage}"
            );
            assert_eq!(refresh.role(), Some(Role::Button));
            w.click(id, cx);
            assert_eq!(page.read(cx).state.batch_refreshing, stage >= 3);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn toolbar_batch_delete_needs_a_selection_and_leaves_the_tab_order_while_busy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage {
            state: AccountsState {
                loading: false,
                selected: Some("codex".into()),
                accounts: vec![AccountView {
                    agent: "codex".into(),
                    id: "demo".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        })
    });
    cx.update_window(win.into(), |_, w, cx| {
        let id = "acct-batch-delete";
        // 0 没勾选；1 可删；2 单个账号在操作；3 批量删除进行中。
        for stage in 0..4 {
            page.update(cx, |p, cx| {
                let state = &mut p.state;
                state.selected_ids = if stage == 0 {
                    Vec::new()
                } else {
                    vec!["demo".into()]
                };
                state.busy_id = (stage == 2).then(|| "demo".to_string());
                state.batch_busy = (stage == 3).then_some(BatchBusy::Delete);
                cx.notify();
            });
            w.render_frame(cx);
            if stage == 0 {
                assert!(w.try_find(id).is_none(), "no selection, no delete button");
                continue;
            }
            let blocked = stage >= 2;
            assert_eq!(w.find(id).disabled() == Some(true), blocked, "stage {stage}");
            assert_eq!(w.find(id).role(), Some(Role::Button));
            // 键盘：可用时排在刷新全部之后，空格打开确认框；按不动时和同样不可用的刷新
            // 一起被跳过，Tab 直接落到隐私开关上。工具栏按钮不跟踪焦点，只能看按下后的结果。
            w.click("acct-auto-refresh-trigger", cx);
            w.render_frame(cx);
            w.press("escape", cx);
            w.render_frame(cx);
            let privacy = page.read(cx).state.privacy_mode;
            if !blocked {
                w.press("tab", cx);
                w.render_frame(cx);
            }
            w.press("tab", cx);
            w.render_frame(cx);
            w.press("space", cx);
            w.render_frame(cx);
            if blocked {
                assert_ne!(page.read(cx).state.privacy_mode, privacy, "stage {stage}");
                assert!(w.try_find("confirm-ok").is_none(), "stage {stage}");
                w.click(id, cx);
                w.render_frame(cx);
                assert!(w.try_find("confirm-ok").is_none(), "stage {stage}");
                continue;
            }
            assert!(w.find("confirm-ok").visible(), "stage {stage}");
            w.click("confirm-cancel", cx);
            w.render_frame(cx);
            assert!(w.try_find("confirm-ok").is_none());
            assert_eq!(page.read(cx).state.privacy_mode, privacy);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_keeps_keyboard_focus_off_the_workspace(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("my-skills-view-grid", cx);
        w.render_frame(cx);
        let previous = w.focused(cx);
        assert!(previous.is_some());
        w.press("secondary-,", cx);
        w.render_frame(cx);
        assert!(w.find("settings-dialog").visible());
        for key in ["shift-tab", "tab"] {
            for _ in 0..14 {
                w.press(key, cx);
                w.render_frame(cx);
                assert!(gpui_kit::base::active_focus_trap(w, cx).is_some(), "{key}");
            }
        }
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("settings-dialog").is_none());
        assert!(gpui_kit::base::active_focus_trap(w, cx).is_none());
        assert_eq!(w.focused(cx), previous);
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_can_select_a_sort_option_and_return_to_its_trigger(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::accounts::filter::AccountSortBy;
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| AccountsPage::default())
    });
    cx.update_window(win.into(), |_, w, cx| {
        let trigger = "acct-sort-trigger";
        w.render_frame(cx);
        w.click("acct-view-grid", cx);
        for _ in 0..2 {
            w.press("tab", cx);
            w.render_frame(cx);
        }
        let previous = w.focused(cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(w.find(trigger).expanded(), Some(true));
        for _ in 0..2 {
            w.press("tab", cx);
            w.render_frame(cx);
        }
        w.press("space", cx);
        w.render_frame(cx);
        assert_eq!(page.read(cx).state.sort_by, AccountSortBy::Quota);
        assert_eq!(w.find(trigger).expanded(), Some(false));
        assert_eq!(w.focused(cx), previous);
    })
    .unwrap();
}

#[gpui_kit::test]
fn skill_update_action_uses_full_count_and_locks_while_busy(cx: &mut TestAppContext) {
    use ss_gui_kit::pages::my_skills::{
        filters::SkillRecord, state::MySkillsState, view::MySkillsPage,
    };
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        search_query: "alpha".into(),
        skills: ["alpha", "beta", "gamma"]
            .into_iter()
            .map(|name| SkillRecord {
                name: name.into(),
                update_available: name != "gamma",
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let id = "my-skills-update-all";
        assert_eq!(
            w.find(id).label(),
            Some("更新 2 个技能，不受当前筛选影响。")
        );
        page.update(cx, |p, cx| {
            p.state.busy = Some("remove".into());
            cx.notify()
        });
        w.render_frame(cx);
        assert_eq!(w.find(id).disabled(), Some(true));
        w.click(id, cx);
        assert_eq!(page.read(cx).state.busy.as_deref(), Some("remove"));
        page.update(cx, |p, cx| {
            p.state.busy = None;
            cx.notify()
        });
        w.render_frame(cx);
        w.click(id, cx);
        w.render_frame(cx);
        assert_eq!(w.find(id).label(), Some("更新中"));
        assert_eq!(w.find(id).disabled(), Some(true));
        assert!(w.find("skill-update-dots-toolbar").visible());
        assert_eq!(page.read(cx).state.updating_batch.len(), 2);
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_closes_only_the_open_keyboard_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        for (page, trigger, panel) in [
            (
                "secondary-1",
                "my-skills-sort-trigger",
                "my-skills-sort-panel",
            ),
            ("secondary-5", "mcp-btn-more", "mcp-more-menu"),
            (
                "secondary-6",
                "acct-auto-refresh-trigger",
                "acct-auto-refresh-panel",
            ),
            ("secondary-6", "acct-filter-trigger", "acct-filter-panel"),
        ] {
            w.press(page, cx);
            w.render_frame(cx);
            w.click(trigger, cx);
            w.render_frame(cx);
            assert!(w.find(panel).visible(), "{trigger}");
            w.press("tab", cx);
            w.render_frame(cx);
            assert!(gpui_kit::base::active_focus_trap(w, cx).is_some());
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(w.try_find(panel).is_none());
            w.press("enter", cx);
            w.render_frame(cx);
            assert!(w.find(panel).visible(), "{trigger}");
            w.press("escape", cx);
            w.render_frame(cx);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn selecting_a_settings_section_keeps_tab_navigation_in_the_dialog(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, _) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("sidebar-settings", cx);
        w.render_frame(cx);
        w.click("settings-general", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(gpui_kit::base::active_focus_trap(w, cx).is_some());
        assert_eq!(w.find("settings-general").focused(), Some(true));
        let network = w.find("settings-network").bounds();
        w.press("tab", cx);
        w.render_frame(cx);
        assert_eq!(w.find("settings-network").focused(), Some(true));
        assert_eq!(w.find("settings-network").bounds(), network);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(w.find("settings-network").selected(), Some(true));
        assert!(gpui_kit::base::active_focus_trap(w, cx).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn tab_skips_disabled_refresh_and_outside_click_keeps_its_new_target(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(|_| AccountsPage::default())
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("acct-toolbar-add").bounds().size,
            size(px(32.), px(32.))
        );
        assert_eq!(
            w.find("acct-toolbar-add-face").bounds().size,
            size(px(30.), px(30.))
        );
        w.click("acct-auto-refresh-trigger", cx);
        w.render_frame(cx);
        w.press("escape", cx);
        w.render_frame(cx);
        let before = page.read(cx).state.privacy_mode;
        w.press("tab", cx);
        w.render_frame(cx);
        w.press("space", cx);
        w.render_frame(cx);
        assert_ne!(page.read(cx).state.privacy_mode, before);
        w.click("acct-sort-trigger", cx);
        w.render_frame(cx);
        w.click("acct-search-editor", cx);
        w.render_frame(cx);
        assert!(w.try_find("acct-sort-panel").is_none());
        w.input("abc", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(page.read(cx).state.search_query, "abc"));
}
