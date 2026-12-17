//! ShellView 的无头 UI 冒烟测试：先渲染一帧，点一下导航行，看状态变没变。
#![allow(
    clippy::unwrap_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::events::{PublisherRef, ShellEvent};
use ss_gui_kit::nav::{PageId, RailMode};
use ss_gui_kit::pages::accounts::types::AgentRow;
use ss_gui_kit::shell::ShellView;
use ss_gui_kit::theme::ThemeMode;

#[gpui_kit::test]
fn shell_view_renders_the_skills_nav(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let nav = window.find("nav-skills");
        assert!(nav.visible());
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(view.read(cx).state().current_page, PageId::MySkills);
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("nav-projects", cx);
    })
    .unwrap();

    cx.update(|cx| {
        assert_eq!(view.read(cx).state().current_page, PageId::Projects);
        assert_eq!(view.read(cx).state().nav_slot, 3);
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("projects-rail-skeleton").visible());
        window.click("nav-decks", cx);
    })
    .unwrap();

    cx.update(|cx| assert_eq!(view.read(cx).state().current_page, PageId::SkillCards));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("deck-skeleton").visible());
        window.click("nav-market", cx);
    })
    .unwrap();

    cx.update(|cx| assert_eq!(view.read(cx).state().current_page, PageId::Marketplace));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("mk-tabs").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_bus_select_page_updates_the_current_page(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_, view) = common::open_window(cx, None, |_, cx| cx.new(ShellView::new));

    let bus = cx.update(|cx| view.read(cx).bus().unwrap().clone());
    cx.update(|cx| {
        bus.update(cx, |_, cx| cx.emit(ShellEvent::SelectPage(PageId::Mcp)));
    });
    cx.update(|cx| assert_eq!(view.read(cx).state().current_page, PageId::Mcp));
}

#[gpui_kit::test]
fn shell_bus_select_publisher_opens_publisher_detail(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_, view) = common::open_window(cx, None, |_, cx| cx.new(ShellView::new));

    let bus = cx.update(|cx| view.read(cx).bus().unwrap().clone());
    cx.update(|cx| {
        bus.update(cx, |_, cx| {
            cx.emit(ShellEvent::SelectPublisher(PublisherRef {
                id: "skills".into(),
                name: "nvidia".into(),
            }));
        });
    });
    cx.update(|cx| {
        assert_eq!(view.read(cx).state().current_page, PageId::PublisherDetail);
    });
}

#[gpui_kit::test]
fn sidebar_controls_change_the_shell_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-collapse", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state().collapsed));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("mode-accounts", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).state().rail_mode, RailMode::Accounts);
        assert_eq!(view.read(cx).state().current_page, PageId::Accounts);
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-theme", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).mode(), ThemeMode::Paper));

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sidebar-settings", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(view.read(cx).state().settings_open));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("settings-dialog").visible());
        assert!(window.find("settings-close").visible());
        window.click("settings-close", cx);
    })
    .unwrap();
    cx.update(|cx| assert!(!view.read(cx).state().settings_open));
}

#[gpui_kit::test]
fn shell_keeps_inactive_page_containers_mounted_but_hidden(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("page-container-my_skills").visible());
        assert!(
            !window
                .try_find("page-container-projects")
                .unwrap()
                .visible()
        );
        window.click("nav-projects", cx);
    })
    .unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).state().current_page, PageId::Projects));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("page-container-projects").visible());
        assert!(
            !window
                .try_find("page-container-my_skills")
                .unwrap()
                .visible()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_accounts_mode_shows_the_accounts_provider_menu(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let accounts = cx.update(|cx| view.read(cx).accounts_page().unwrap().clone());
    cx.update(|cx| {
        accounts.update(cx, |page, _| {
            page.state.agents = vec![AgentRow {
                id: "claude".into(),
                display_name: "Claude".into(),
                ..Default::default()
            }];
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("nav-skills").visible());
        assert!(window.try_find("accounts-rail").is_none());
        window.click("mode-accounts", cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).state().current_page, PageId::Accounts);
        assert!(window.find("sidebar-accounts-slot").visible());
        assert!(window.find("accounts-rail").visible());
        assert!(window.find("rail-icon-claude").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_root_mounts_the_notice_band(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let band = cx.update(|cx| view.read(cx).notice_band().unwrap().clone());
    cx.update(|cx| {
        band.update(cx, |band, _| {
            band.push(
                &ss_gui_kit::events::ToastRequest {
                    tone: ss_gui_kit::events::ToastTone::Info,
                    message: "hello".into(),
                    replace_key: None,
                    pinned: false,
                    action: None,
                    ttl_ms: None,
                    kind: None,
                    pending: None,
                    undo: false,
                },
                0,
            );
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("notice-band").visible());
        assert!(window.find("notice-row-1").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_receives_a_toast_from_the_notify_channel(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    ss_gui_kit::events::publish_toast_request(ss_gui_kit::events::ToastRequest {
        tone: ss_gui_kit::events::ToastTone::Info,
        message: "from channel".into(),
        replace_key: None,
        pinned: false,
        action: None,
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: false,
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("notice-band").visible());
        assert!(window.find("notice-row-1").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_brand_opens_the_repository_and_collapsed_controls_stay_centered(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let (win, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(ShellView::new)
    });
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("skills-nav-box").bounds(),
            w.find("nav-skills").bounds()
        );
        assert_eq!(
            w.find("mode-switch-motion").bounds(),
            w.find("mode-skills").bounds()
        );
        assert_eq!(
            w.find("shell-top-drag").bounds().size,
            size(px(1286.), px(8.))
        );
        assert_eq!(w.find("shell-rail-drag").bounds().origin.x, px(188.));
        w.click("sidebar-brand-mark", cx);
        w.click("sidebar-collapse", cx);
        w.render_frame(cx);
        let gutter = w.find("shell-rail-drag").bounds();
        assert_eq!(gutter.origin.x, px(64.));
        assert_eq!(gutter.right(), px(72.));
        let mark = w.find("sidebar-brand-mark").bounds();
        assert_eq!(mark.size.width, px(32.));
        assert_eq!(mark.center().x, w.find("nav-decks").bounds().center().x);
        assert_eq!(mark.center().x, w.find("mode-skills").bounds().center().x);
    })
    .unwrap();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/xxww0098/SkillStar")
    );
    cx.update(|cx| assert_eq!(view.read(cx).state().current_page, PageId::MySkills));
}

#[gpui_kit::test]
fn minimum_window_scrolls_providers_without_moving_the_brand_or_footer(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (win, view) = common::open_window(cx, Some(size(px(960.), px(600.))), |_, cx| {
        cx.new(ShellView::new)
    });
    let accounts = cx.update(|cx| view.read(cx).accounts_page().unwrap().clone());
    cx.update_window(win.into(), |_, w, cx| {
        w.render_frame(cx);
        let controls = [
            "sidebar-brand-mark",
            "mode-accounts",
            "sidebar-github-entry",
            "sidebar-settings",
        ];
        let fixed = controls.map(|id| w.find(id).bounds());
        w.click("mode-accounts", cx);
        accounts.update(cx, |page, cx| {
            page.state.agents = (0..30)
                .map(|n| AgentRow {
                    id: format!("example-{n}"),
                    display_name: format!("Example {n}"),
                    ..Default::default()
                })
                .collect();
            cx.notify();
        });
        view.update(cx, |_, cx| cx.notify());
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(controls.map(|id| w.find(id).bounds()), fixed);
        let lane = w.find("sidebar-accounts-slot").bounds();
        assert!(lane.bottom() <= fixed[2].top());
        assert!(w.find("rail-example-0").visible());
        assert!(!w.find("rail-example-29").visible());
        w.scroll(
            "sidebar-accounts-slot",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1500.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find("rail-example-29").visible());
        assert_eq!(controls.map(|id| w.find(id).bounds()), fixed);
    })
    .unwrap();
}
