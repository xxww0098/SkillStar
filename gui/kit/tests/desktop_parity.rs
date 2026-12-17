//! 从窗口发出输入和点击，防止只有控件标识、没有实际交互的回归。
#![allow(clippy::unwrap_used, reason = "integration test window assertions")]

mod common;
use gpui_kit::{AppContext, TestAppContext, px, size, test::TestWindowExt};
use ss_gui_kit::pages::{
    accounts::types::AgentRow,
    my_skills::{filters::SkillRecord, state::MySkillsState, view::MySkillsPage},
    skill_cards::{create_group_logic::DeckSkillRow, view::SkillCardsPage},
};
use ss_gui_kit::{i18n::Locale, shell::ShellView, theme::ThemeMode};

#[gpui_kit::test]
fn typing_filters_cards_and_clear_resets_the_editor(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: ["alpha", "中文"]
            .into_iter()
            .map(|name| SkillRecord {
                name: name.into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    for text in ["中文", "alpha"] {
        cx.update_window(win.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("my-skills-search", cx);
            window.render_frame(cx);
            window.input(text, cx);
        })
        .unwrap();
        cx.update(|cx| assert_eq!(page.read(cx).state.search_query, text));
        cx.update_window(win.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(page.read(cx).state.current_filtered().len(), 1);
            let search = window.find("my-skills-search").bounds();
            let clear = window.find("my-skills-search-clear").bounds();
            assert_eq!(clear.size, size(px(18.), px(18.)));
            assert!(clear.left() >= search.left() && clear.right() <= search.right());
            window.click("my-skills-search-clear", cx);
            window.render_frame(cx);
            assert_eq!(window.find("my-skills-search").bounds(), search);
            assert!(window.try_find("my-skills-search-clear").is_none());
        })
        .unwrap();
        cx.update(|cx| assert!(page.read(cx).state.search_query.is_empty()));
    }
}

#[gpui_kit::test]
fn settings_are_centered_and_propagate_to_mounted_pages(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-settings", cx);
        window.render_frame(cx);
        let rect = window.find("settings-dialog").bounds();
        assert_eq!(rect.size, size(px(912.), px(552.)));
        assert_eq!(rect.origin.x, px(24.));
        assert_eq!(rect.origin.y, px(24.));
        window.click("settings-general", cx);
        window.render_frame(cx);
        window.click("appearance-paper", cx);
        window.render_frame(cx);
        window.click("ui-lang-en", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let shell = shell.read(cx);
        let page = shell.accounts_page().unwrap().read(cx);
        assert_eq!(shell.mode(), ThemeMode::Paper);
        assert_eq!(page.mode, ThemeMode::Paper);
        assert_eq!(page.locale, Locale::En);
    });
}

#[gpui_kit::test]
fn provider_click_in_shell_resets_account_filters(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let page = cx.update(|cx| shell.read(cx).accounts_page().unwrap().clone());
    page.update(cx, |p, cx| {
        p.state.agents = vec![AgentRow {
            id: "claude".into(),
            display_name: "Claude".into(),
            ..Default::default()
        }];
        p.state.search_query = "old".into();
        p.state.selected_ids.push("old".into());
        cx.notify();
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mode-accounts", cx);
        window.render_frame(cx);
        window.click("rail-claude", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let state = &page.read(cx).state;
        assert_eq!(state.selected.as_deref(), Some("claude"));
        assert!(state.selected_ids.is_empty());
        assert!(state.search_query.is_empty());
    });
}

#[gpui_kit::test]
fn new_deck_accepts_a_name_and_members(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| SkillCardsPage::default())
    });
    page.update(cx, |p, cx| {
        p.open_create_group(cx);
        p.create_group_state_mut()
            .unwrap()
            .set_rows(vec![DeckSkillRow {
                name: "alpha".into(),
                description: "Demo".into(),
            }]);
        cx.notify();
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("pack-name", cx);
        window.render_frame(cx);
        window.input("我的卡组", cx);
        window.render_frame(cx);
        window.click("pack-row-alpha", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let group = page.read(cx).create_group_state().unwrap();
        assert_eq!(group.name, "我的卡组");
        assert_eq!(group.members, ["alpha"]);
        assert!(group.create_enabled());
    });
}

#[gpui_kit::test]
fn workspace_keys_route_pages_and_dismiss_overlays(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    use ss_gui_kit::nav::PageId;
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        for (key, page) in [
            ("secondary-6", PageId::Accounts),
            ("secondary-3", PageId::SkillCards),
            ("secondary-1", PageId::MySkills),
        ] {
            window.key_down(key, false, cx);
            window.render_frame(cx);
            assert_eq!(shell.read(cx).state().current_page, page);
        }
        window.key_down("secondary-b", false, cx);
        assert!(shell.read(cx).state().collapsed);
        window.key_down("secondary-,", false, cx);
        window.render_frame(cx);
        assert!(shell.read(cx).state().settings_open);
        window.key_down("escape", false, cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).state().settings_open);
        window.key_down("secondary-shift-u", false, cx);
        window.render_frame(cx);
        assert!(window.find("quota-popover-panel").visible());
        window.key_down("escape", false, cx);
        window.render_frame(cx);
        assert!(window.try_find("quota-popover-layer").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn timed_notice_expires_and_pinned_notice_can_be_closed(cx: &mut TestAppContext) {
    use ss_gui_kit::events::{ToastTone, toast};
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let band = cx.update(|cx| shell.read(cx).notice_band().unwrap().clone());
    toast("done", ToastTone::Success);
    cx.update_window(win.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(band.read(cx).board.entry_count(), 0));
    toast("failed", ToastTone::Error);
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("notice-close", cx);
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(band.read(cx).board.entry_count(), 0));
}

#[gpui_kit::test]
fn drag_moves_visible_account_and_keeps_filtered_accounts(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, test::TestEventExt};
    use ss_gui_kit::pages::accounts::{types::AccountView, view::AccountsPage};
    cx.update(gpui_kit::init);
    let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| AccountsPage::default())
    });
    page.update(cx, |page, cx| {
        page.state.loading = false;
        page.state.selected = Some("claude".into());
        page.state.search_query = "match".into();
        page.state.accounts = ["match-a", "hidden", "match-b"]
            .into_iter()
            .map(|id| AccountView {
                id: id.into(),
                display_name: id.into(),
                agent: "claude".into(),
                ..Default::default()
            })
            .collect();
        page.state.account_order.insert(
            "claude".into(),
            vec!["match-a".into(), "hidden".into(), "match-b".into()],
        );
        cx.notify();
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        let card = window.find("acct-card-match-a").bounds();
        let start = window.find("acct-grip-match-a").bounds().center();
        let end = window.find("acct-card-match-b").bounds().center();
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
        let delta = gpui_kit::point(px(15.), px(0.));
        window.pointer_move(start + delta, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        let preview = window.find("drag-preview").bounds();
        let expected = card.origin + delta;
        assert!((preview.left() - expected.x).abs() < px(2.));
        assert!((preview.top() - expected.y).abs() < px(2.));
        window.pointer_move(end, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        assert!(window.find("drag-preview").visible());
        window.pointer_up(end, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("drag-preview").is_none());
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            page.read(cx).state.account_order["claude"],
            ["hidden", "match-b", "match-a"]
        )
    });
}

#[gpui_kit::test]
fn long_grid_remains_inside_the_workspace(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: (0..24)
            .map(|n| SkillRecord {
                name: format!("sample-{n}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, Some(size(px(1082.), px(784.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        let body = window.find("skills-body").bounds();
        let scroll = window.find("skills-scroll").bounds();
        assert_eq!(scroll.size.width, px(1080.));
        let first = window.find("skill-card-sample-0").bounds();
        assert_eq!(first.left() - scroll.left(), px(20.));
        assert_eq!(first.top() - scroll.top(), px(12.));
        assert!(scroll.bottom() <= px(784.));
        assert_eq!(body.size, scroll.size);
        assert!(window.try_find("skill-card-sample-9").is_none());
        window.click("skill-card-check-sample-0", cx);
        window.render_frame(cx);
        assert!(window.find("selection-bar").visible());
        assert!(window.try_find("my-skills-detail-track").is_none());
        window.click("skill-card-sample-0", cx);
        window.render_frame(cx);
        let detail = window.find("my-skills-detail-track").bounds();
        assert!(detail.origin.x >= window.find("skills-scroll").bounds().right());
        assert_eq!(detail.size.width, px(352.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn grid_fills_resized_workspace_and_list_keeps_card_height(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let state = MySkillsState {
        loading: false,
        skills: (0..7)
            .map(|n| SkillRecord {
                name: format!("s{n}"),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let (win, _) = common::open_window(cx, Some(size(px(1202.), px(784.))), |_, cx| {
        cx.new(|_| MySkillsPage::new(state))
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let first = window.find("skill-card-s0").bounds();
        assert_eq!(first.size.width, px(376.));
        assert_eq!(
            window.find("skill-card-s6").bounds().size.width,
            first.size.width
        );
        window.click("skill-card-s0", cx);
        window.render_frame(cx);
        assert_eq!(window.find("skill-card-s0").bounds().size.width, px(396.));
        window.click("my-skills-view-list", cx);
        window.render_frame(cx);
        let list = window.find("skill-card-s0").bounds();
        assert_eq!(
            list.size.width,
            window.find("skills-scroll").bounds().size.width - px(40.)
        );
        assert_eq!(list.size.height, px(160.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn settings_slash_focus_enter_breadcrumb_and_section_navigation(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    cx.update(gpui_kit::init);
    let (win, _) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-settings", cx);
        window.render_frame(cx);
        window.key_down("/", false, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.input("proxy", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("settings-result-settings.networkProxy")
                .visible()
        );
        window.key_down("enter", false, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("proxy-host").visible());
        window.click("settings-breadcrumb-root", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-results").visible());
        assert!(window.try_find("settings-breadcrumb-current").is_none());
        window.input("/", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-search-clear").visible());
        window.click("settings-general", cx);
        window.render_frame(cx);
        assert!(window.find("appearance-paper").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn add_account_uses_agent_capabilities_and_covers_the_whole_window(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    use ss_gui_kit::pages::accounts::add_flow::AddStep;
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let page = cx.update(|cx| shell.read(cx).accounts_page().unwrap().clone());
    page.update(cx, |p, cx| {
        p.state.loading = false;
        p.state.selected = Some("opencode".into());
        p.state.agents = vec![AgentRow {
            id: "opencode".into(),
            display_name: "OpenCode".into(),
            supports_oauth: Some(false),
            supports_api_key: Some(true),
            local_source: Some("local/example.json".into()),
            ..Default::default()
        }];
        cx.notify();
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mode-accounts", cx);
        window.render_frame(cx);
        window.click("acct-toolbar-add", cx);
        window.render_frame(cx);
        assert_eq!(page.read(cx).add.step, AddStep::Local);
        assert!(window.find("acct-local-source").visible());
        assert_eq!(window.find("acct-add-card").bounds().origin.x, px(236.));
        let oauth = window.find("acct-tab-oauth").bounds();
        let local = window.find("acct-tab-local").bounds();
        assert_eq!(oauth.origin.y, local.origin.y);
        assert!(oauth.origin.x < local.origin.x);
        window.click("acct-tab-oauth", cx);
        window.render_frame(cx);
        assert!(window.find("acct-no-oauth").visible());
        window.click("acct-use-token", cx);
        window.render_frame(cx);
        assert!(window.find("acct-add-token-input").visible());
        window.key_down("escape", false, cx);
        window.render_frame(cx);
        assert!(window.try_find("acct-add-card").is_none());
        window.click("acct-add-opencode", cx);
        window.render_frame(cx);
        assert_eq!(page.read(cx).add.step, AddStep::Local);
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_path_dialog_covers_sidebar_and_esc_dismisses(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    cx.update(gpui_kit::init);
    let (win, _shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.key_down("secondary-4", false, cx);
        window.render_frame(cx);
        window.click("projects-register-btn", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("dialog-confirm-card").bounds().origin.x,
            px(270.)
        );
        window.key_down("escape", false, cx);
        window.render_frame(cx);
        assert!(window.try_find("projects-dialog-layer").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn mcp_editor_covers_sidebar_and_owns_navigation_until_escape(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    use ss_gui_kit::nav::PageId;
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    ss_gui_kit::events::toast("previous page", ss_gui_kit::events::ToastTone::Info);
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-mcp", cx);
        window.render_frame(cx);
        assert!(window.find("notice-band").visible());
        window.click("mcp-btn-new", cx);
        window.render_frame(cx);
        assert!(window.try_find("notice-band").is_none());
        let bounds = window.find("mcp-modal-card").bounds();
        assert_eq!(bounds.origin.x, px(200.));
        assert_eq!(
            window.find("mcp-modal-backdrop").bounds().size,
            size(px(960.), px(600.))
        );
        window.click("mcp-add-mode-manual", cx);
        window.render_frame(cx);
        assert!(window.find("mcp-editor-name").visible());
        window.key_down("secondary-1", false, cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).state().current_page, PageId::Mcp);
        window.key_down("escape", false, cx);
        window.render_frame(cx);
        assert!(window.try_find("mcp-modal-card").is_none());
        assert!(window.find("notice-band").visible());
        window.key_down("secondary-1", false, cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).state().current_page, PageId::MySkills);
    })
    .unwrap();
}

#[gpui_kit::test]
fn notice_tracks_the_bottom_of_a_wrapped_toolbar(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    use ss_gui_kit::events::{ToastTone, toast};
    cx.update(gpui_kit::init);
    let (win, _shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        window.key_down("secondary-6", false, cx);
        window.render_frame(cx);
    })
    .unwrap();
    toast("Account switched", ToastTone::Success);
    cx.update_window(win.into(), |_, window, cx| {
        window.render_frame(cx);
        let toolbar = window.find("acct-top-drag").bounds();
        let band = window.find("notice-band").bounds();
        assert!(toolbar.size.height > px(ss_gui_kit::layout::TOOLBAR_H));
        assert_eq!(band.top(), toolbar.bottom() + px(12.));
        assert_eq!(band.center().x, toolbar.center().x);
    })
    .unwrap();
}

#[gpui_kit::test]
fn marketplace_shortcut_focuses_search_and_reader_owns_the_whole_window(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::test::TestEventExt;
    use ss_gui_kit::events::ShellEvent;
    use ss_gui_kit::nav::PageId;
    cx.update(gpui_kit::init);
    let (win, shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let bus = cx.update(|cx| shell.read(cx).bus().unwrap().clone());
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.key_down("secondary-2", false, cx);
        w.render_frame(cx);
        w.key_down("secondary-f", false, cx);
        w.render_frame(cx);
        w.input("example/toolkit", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("mk-direct-source-banner").visible());
    })
    .unwrap();
    let open = |cx: &mut TestAppContext| {
        bus.update(cx, |_, cx| {
            cx.emit(ShellEvent::ReadMarketDocument {
                title: "Example".into(),
                markdown: "## Section\n\nBody\n\n".repeat(60),
            })
        });
    };
    open(cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(!w.has_focused_input(cx));
        let card = w.find("mk-skill-md-card").bounds();
        assert_eq!(card.left(), px(200.));
        assert!(card.size.height <= px(468.) && card.size.height >= px(450.));
        assert_eq!(
            w.find("mk-skill-md-veil").bounds().size,
            size(px(960.), px(600.))
        );
        w.key_down("secondary-1", false, cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).state().current_page, PageId::Marketplace);
        w.key_down("escape", false, cx);
        w.render_frame(cx);
        assert!(w.try_find("mk-skill-md-overlay").is_none());
        assert!(w.find("mk-direct-source-banner").visible());
    })
    .unwrap();
    open(cx);
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click_at("mk-skill-md-veil", gpui_kit::point(px(28.), px(100.)), cx);
        w.render_frame(cx);
        assert!(w.try_find("mk-skill-md-overlay").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn import_modal_keeps_native_edit_shortcuts(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    cx.update(gpui_kit::init);
    let (win, _shell) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("my-skills-import", cx);
        w.render_frame(cx);
        // 打开后直接使用系统粘贴快捷键，验证焦点落到来源输入框。
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
            "example/toolkit".to_owned(),
        ));
        w.key_down("secondary-v", false, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("empty".to_owned()));
        w.key_down("secondary-a", false, cx);
        w.key_down("secondary-c", false, cx);
        w.render_frame(cx);
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("example/toolkit")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn grid_drag_uses_translation_from_header_and_clamps_short_last_row(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton::Left, point, test::TestEventExt as _};
    use ss_gui_kit::pages::accounts::{
        filter::AccountViewMode, types::AccountView, view::AccountsPage,
    };
    cx.update(gpui_kit::init);
    for mode in [AccountViewMode::Grid, AccountViewMode::Compact] {
        let (win, page) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
            cx.new(|_| AccountsPage::default())
        });
        page.update(cx, |p, cx| {
            p.state.loading = false;
            p.state.view_mode = mode;
            p.state.selected = Some("codex".into());
            p.state.accounts = ["a", "b", "c", "d", "e"]
                .into_iter()
                .map(|id| AccountView {
                    id: id.into(),
                    agent: "codex".into(),
                    display_name: format!("{id}@example.org"),
                    ..Default::default()
                })
                .collect();
            cx.notify();
        });
        cx.update_window(win.into(), |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            let grip = w.find("acct-grip-a").bounds().center();
            let next = w.find("acct-grip-b").bounds().center();
            let across = w.find("acct-grip-c").bounds().center();
            let below = w.find("acct-grip-d").bounds().center();
            assert_eq!(grip.y, across.y);
            assert!(below.y > grip.y);
            let body = w.find("acct-quota-a").bounds().center();
            w.pointer_move(body, None, cx);
            w.pointer_down(body, Left, cx);
            w.pointer_move(body + (next - grip), Some(Left), cx);
            assert!(!cx.has_active_drag());
            w.pointer_up(body + (next - grip), Left, cx);
            w.render_frame(cx);
            let start = w.find("acct-card-head-a").bounds().center();
            w.pointer_move(start, None, cx);
            w.pointer_down(start, Left, cx);
            w.pointer_move(start + point(px(5.), px(5.)), Some(Left), cx);
            assert!(!cx.has_active_drag());
            w.pointer_move(start + point(px(6.), px(0.)), Some(Left), cx);
            assert!(cx.has_active_drag());
            let end = point(across.x, below.y);
            w.pointer_up(end, Left, cx);
            assert_eq!(
                page.read(cx).state.account_order["codex"],
                ["b", "c", "d", "e", "a"]
            );
        })
        .unwrap();
    }
}
