//! 设置「关于」升级卡：安装包在后台下载时卡片跟着走，下载完给「安装并重启」。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-unwrap-in-tests does not reach it"
)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::events::{ShellEvent, ShellEventBus};
use ss_gui_kit::pages::settings::about_state::{
    AboutSnapshot, ReleaseOutcome, ReleaseRecord, UpdateState,
};
use ss_gui_kit::pages::settings::sections::SettingsSectionId;
use ss_gui_kit::pages::settings::view::{SettingsPage, SettingsPageState};

fn available(asset_url: &str) -> ReleaseOutcome {
    ReleaseOutcome::Available {
        tag: "v0.3.1".into(),
        url: "https://github.com/xxww0098/SkillStar/releases/tag/v0.3.1".into(),
        name: "SkillStar v0.3.1".into(),
        notes: "Notes.".into(),
        published_at: "2026-12-18T01:02:03Z".into(),
        asset_name: "SkillStar-0.3.1-macos-arm64.dmg".into(),
        asset_url: asset_url.into(),
        asset_size: 26_798_609,
        asset_sha256: "sha256:d85467527d99ba50c1a1ec540a29d18cd4878e568eb2574485726c1a151ea345".into(),
    }
}

fn state(update: UpdateState, in_app: bool) -> SettingsPageState {
    SettingsPageState {
        active_section: SettingsSectionId::About,
        about: AboutSnapshot {
            version: "0.3.0".into(),
            update_supported: in_app,
            release_check: Some(ReleaseRecord {
                last_checked_unix: 1,
                current_version: "0.3.0".into(),
                outcome: available("https://github.com/xxww0098/SkillStar/releases/download/v0.3.1/SkillStar-0.3.1-macos-arm64.dmg"),
            }),
            update,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn set_update(view: &gpui_kit::Entity<SettingsPage>, cx: &mut impl AppContext, update: UpdateState) {
    view.update(cx, |page, cx| {
        page.state.about.update = update;
        cx.notify();
    });
}

#[gpui_kit::test]
fn about_update_card_follows_the_background_download(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(
        cx,
        Some(size(px(1286.), px(800.))),
        |_, cx| cx.new(|_| SettingsPage::new(state(UpdateState::Idle, true))),
    );
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        // 还没开始：主按钮是「后台下载」，不再跳浏览器。
        assert_eq!(w.find("about-update-download").label(), Some("后台下载"));
        assert!(w.try_find("about-update-progress").is_none());
        assert!(w.try_find("about-download").is_none());
        assert_eq!(w.find("about-view-release").label(), Some("查看发布说明"));

        // 下载中：进度条、百分比和字节，没有按钮。
        set_update(
            &view,
            cx,
            UpdateState::Downloading {
                tag: "v0.3.1".into(),
                received: 11_000_000,
                total: Some(26_798_609),
            },
        );
        w.render_frame(cx);
        assert!(w.find("about-update-progress").visible());
        assert_eq!(w.find("about-update-status").label(), Some("正在后台下载 41%"));
        // 填充的宽度就是已下载的比例。
        let track = w.find("about-update-progress").bounds().size.width;
        let fill = w.find("about-update-bar").bounds().size.width;
        let ratio = f32::from(fill) / f32::from(track);
        assert!((0.40..=0.42).contains(&ratio), "{ratio}");
        assert_eq!(w.find("about-update-size").label(), Some("10.5 MB / 25.6 MB"));
        for id in ["about-update-download", "about-update-install", "about-update-retry"] {
            assert!(w.try_find(id).is_none(), "{id}");
        }
        // 总长未知：没有进度条，只有一句。
        set_update(
            &view,
            cx,
            UpdateState::Downloading {
                tag: "v0.3.1".into(),
                received: 2_048,
                total: None,
            },
        );
        w.render_frame(cx);
        assert!(w.try_find("about-update-bar").is_none());
        assert_eq!(w.find("about-update-status").label(), Some("正在后台下载…"));
        assert_eq!(w.find("about-update-size").label(), Some("2 KB"));

        // 下完了：「安装并重启」。
        set_update(
            &view,
            cx,
            UpdateState::Ready {
                tag: "v0.3.1".into(),
                version: "0.3.1".into(),
                asset_name: "SkillStar-0.3.1-macos-arm64.dmg".into(),
            },
        );
        w.render_frame(cx);
        assert!(w.find("about-update-ready").visible());
        assert!(w.try_find("about-update-progress").is_none());
        assert_eq!(w.find("about-update-install").label(), Some("安装并重启"));
        assert!(w.try_find("about-update-download").is_none());
        assert!(w.find("about-view-release").visible());

        // 失败：原因和「重试下载」。
        set_update(
            &view,
            cx,
            UpdateState::Failed {
                tag: "v0.3.1".into(),
                reason: "the download stopped: connection reset".into(),
            },
        );
        w.render_frame(cx);
        assert_eq!(
            w.find("about-update-failed").label(),
            Some("下载失败：the download stopped: connection reset")
        );
        assert_eq!(w.find("about-update-retry").label(), Some("重试下载"));
        assert!(w.try_find("about-update-install").is_none());
    })
    .unwrap();
}

/// 不能自己替换自己的那份（裸可执行文件、Linux）：照旧给链接。
#[gpui_kit::test]
fn about_update_card_without_in_app_update_keeps_the_browser_link(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let ready = UpdateState::Ready {
        tag: "v0.3.1".into(),
        version: "0.3.1".into(),
        asset_name: "SkillStar-0.3.1-macos-arm64.dmg".into(),
    };
    let (handle, _view) = common::open_window(
        cx,
        Some(size(px(1286.), px(800.))),
        |_, cx| cx.new(|_| SettingsPage::new(state(ready, false))),
    );
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("about-download").visible());
        assert!(w.try_find("about-update-install").is_none());
        assert!(w.try_find("about-update-ready").is_none());
        assert!(w.find("about-view-release").visible());
    })
    .unwrap();
}

/// 「安装并重启」交给壳：壳负责先问、再暂存、再退出。别的状态不交。
#[gpui_kit::test]
fn about_install_button_hands_off_to_the_shell(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let received = Rc::new(RefCell::new(Vec::new()));
    let output = received.clone();
    let ready = UpdateState::Ready {
        tag: "v0.3.1".into(),
        version: "0.3.1".into(),
        asset_name: "SkillStar-0.3.1-macos-arm64.dmg".into(),
    };
    let (handle, view) = common::open_window(
        cx,
        Some(size(px(1286.), px(800.))),
        |_, cx| {
            let bus = cx.new(|_| ShellEventBus);
            cx.new(|cx| {
                cx.subscribe(&bus, move |_, _, event: &ShellEvent, _| {
                    if let ShellEvent::RestartForUpdate = event {
                        output.borrow_mut().push("restart");
                    }
                })
                .detach();
                let mut page = SettingsPage::new(state(ready, true));
                page.set_bus(bus);
                page
            })
        },
    );
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("about-update-install", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(&*received.borrow(), &["restart"]);

    // 还没下完时没有这个按钮；点了「后台下载」也不会交出去。
    set_update(
        &view,
        cx,
        UpdateState::Downloading {
            tag: "v0.3.1".into(),
            received: 1,
            total: Some(2),
        },
    );
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("about-update-install").is_none());
    })
    .unwrap();
    set_update(&view, cx, UpdateState::Idle);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("about-update-download", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(&*received.borrow(), &["restart"]);
}
