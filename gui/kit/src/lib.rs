//! SkillStar 的 GPUI Kit 桌面界面（D-137）。

pub mod agent_icons;
#[cfg(target_os = "macos")]
mod app_icon;
#[cfg(target_os = "macos")]
mod background;
pub mod caption;
pub mod card_shell;
mod chrome;
pub mod chrome_tokens;
pub mod delayed_flag;
pub mod desktop_shell;
pub mod dialog;
mod domain_task;
pub mod drag_order;
pub mod events;
pub mod i18n;
mod i18n_data;
pub mod icons;
pub mod layout;
pub mod liquid_glass;
pub mod motion;
pub mod nav;
pub mod notice_band_view;
pub mod notice_board;
pub mod notifications;
pub mod page_signals;
pub mod pages;
pub mod quota_long_shot;
pub mod repo_avatar;
pub mod save_status;
pub mod scroll_top;
pub mod segmented;
pub mod shell;
pub mod sidebar_github;
pub mod single_instance;
pub mod slide_switch;
pub mod theme;
mod theme_data;
pub mod theme_wiring;
pub mod toolbar;
pub mod tooltip;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tray;
pub mod tray_quota_prefs;

use gpui_kit::*;

/// 主窗口的默认选项：默认 1286×800（`layout::WINDOW_W` / `WINDOW_H`），
/// 最小 960×600（`layout::WINDOW_MIN_W` / `WINDOW_MIN_H`）。
pub fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(layout::WINDOW_W), px(layout::WINDOW_H)),
            cx,
        ))),
        window_min_size: Some(size(px(layout::WINDOW_MIN_W), px(layout::WINDOW_MIN_H))),
        // 透明标题栏保留原生窗口按钮。
        // 红绿灯仍由系统画在左上角，卡片自行垫 36px 的 lane（见 sidebar）。
        titlebar: Some(TitlebarOptions {
            title: Some("SkillStar".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.0), px(12.0))),
        }),
        app_owns_titlebar_drag: true,
        ..WindowOptions::default()
    }
}

/// GPUI Kit 的进程入口。
pub fn run(product_version: &'static str) -> anyhow::Result<()> {
    let Some(instance) = single_instance::Instance::acquire()? else {
        return Ok(());
    };
    ss_core::infra::logging::init();
    ss_app::bootstrap::prepare_process();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("skillstar-domain")
        .enable_all()
        .build()?;
    let _domain = runtime.enter();
    ss_app::bootstrap::spawn_gui_background(runtime.handle(), product_version);
    #[cfg(not(target_os = "macos"))]
    let app = application().with_assets(assets::AllAssets);
    #[cfg(target_os = "macos")]
    let app = {
        let app = application().with_assets(assets::AllAssets);
        // 没有 Dock 图标时，激活策略要赶在主窗打开之前定下。
        if background::starts_without_dock_icon() {
            app.with_windowing(WindowingRequest::Headless)
        } else {
            app
        }
    };
    app.on_reopen(single_instance::focus_main);
    app.run(move |cx| {
        instance.listen(cx);
        cx.set_global(instance);
        init(cx);
        if cfg!(target_os = "windows") {
            caption::install_windows_controls(cx);
        }
        #[cfg(target_os = "macos")]
        app_icon::install();
        theme_wiring::apply(cx, theme::ThemeMode::Current);
        cx.on_window_closed(|cx, closed| {
            if cx.windows().is_empty()
                || cx
                    .try_global::<single_instance::MainWindow>()
                    .is_some_and(|main| main.0.window_id() == closed)
            {
                cx.quit();
            }
        })
        .detach();
        let opening = open_window(window_options(cx), cx, |window, cx| {
            cx.set_global(single_instance::MainWindow(window.window_handle()));
            let shell = cx.new(shell::ShellView::new_bootstrapped);
            #[cfg(all(debug_assertions, any(target_os = "macos", target_os = "windows")))]
            if std::env::var("SKILLSTAR_UI_PAGE").as_deref() == Ok("quota_popover") {
                let host = shell.clone();
                window.on_next_frame(move |_, cx| {
                    host.update(cx, |shell, cx| shell.tray_requested(false, cx))
                });
            }
            shell.update(cx, |_, cx| {
                cx.observe_window_activation(window, |shell, window, cx| {
                    if window.is_window_active() {
                        // 主窗被激活时还标着「收在后台」，是被系统的「显示全部」带回来的：
                        // 图标放回去。
                        #[cfg(target_os = "macos")]
                        shell.reveal_main(cx);
                        shell.resume_usage(cx);
                    }
                })
                .detach();
            });
            let weak = shell.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                weak.upgrade().is_none_or(|shell| {
                    shell.update(cx, |shell, cx| shell.should_close_main(window, cx))
                })
            });
            shell
        });
        cx.spawn(async move |cx| {
            opening.await?;
            cx.update(single_instance::focus_main);
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}
