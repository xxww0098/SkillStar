//! 域流程的轮换：自动刷新调度器、忙碌门、重置卡与重启条（页面在无头环境里跑真实
//! 时间）。多数调度口径（错峰、冷却、reset 等待中）已有域单测钉住；这里钉的是
//! 「界面设完间隔之后真的会刷、关掉之后真的会停」。
//! （对账基线：Kit 的 accounts_auto_refresh_scheduler / accounts_residual_wiring 的
//! 流程类用例。）

use std::time::Duration;

use super::{fixture, wait_for_call};

/// 长截图在 nsh 里做不了：分享按钮弹的是「当前平台暂不支持」的说明条——不是出错的重试提示
/// （2026-12-22 真机上弹的是「失败，请重试」的红条）；照 Kit 的通知条停一会儿自己收，再来一条
/// 顶掉上一条连同它的计时（Kit 的 copy_check_and_notice_expire_independently…）。
#[test]
fn popover_notices_explain_and_clear_themselves() -> Result<(), String> {
    use super::super::quota_popover_view::NoticeTone;
    use crate::i18n::Locale;
    use crate::quota_long_shot::NOTICE_MS;
    use crate::test_support::geom::label;

    let (steps, mut app, _bridge) = manual_page();
    install_and_seed(&steps, &mut app)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-well-b")?;
    app.press("id:quota-popover-share-shot")?;
    app.wait_for("id:quota-popover-notice")?;
    let unsupported = crate::i18n::t(Locale::default(), "quotaPopover.shareUnsupported");
    assert_eq!(label(&app, "id:quota-popover-notice-text"), unsupported);
    let shown = |steps: &super::StepsRef, app: &mut nsh_testing::Headless| {
        steps.step(app, |page, _cx| {
            page.quota_panel
                .as_ref()
                .and_then(|panel| panel.read(|panel| panel.notice.clone()))
        })
    };
    assert_eq!(
        shown(&steps, &mut app),
        Some((unsupported.to_owned(), NoticeTone::Info)),
        "the unsupported share is an explanation, not an error"
    );
    app.run_for(Duration::from_millis(NOTICE_MS - 300))?;
    assert!(
        app.screen().layout("id:quota-popover-notice")?.is_some(),
        "the notice left before NOTICE_MS"
    );

    // 再来一条（复制身份）：顶掉上一条和它的计时——上一条到点了，这一条还在。
    app.right_click("id:quota-well-b")?;
    app.wait_for("id:account-context-menu-copy-identity")?;
    app.press("id:account-context-menu-copy-identity")?;
    crate::test_support::wait_clipboard(&mut app, "dev@example.com", "the identity goes to the clipboard")?;
    let copied = crate::i18n::t(Locale::default(), "accountsPage.copied");
    app.wait_for("id:quota-popover-notice")?;
    assert_eq!(label(&app, "id:quota-popover-notice-text"), copied);
    assert_eq!(
        shown(&steps, &mut app),
        Some((copied.to_owned(), NoticeTone::Success))
    );
    app.run_for(Duration::from_millis(500))?;
    assert!(
        app.screen().layout("id:quota-popover-notice")?.is_some(),
        "the superseded notice's timer cleared the new one"
    );
    app.run_for(Duration::from_millis(NOTICE_MS))?;
    app.wait_for_gone("id:quota-popover-notice", super::GONE)?;
    assert_eq!(shown(&steps, &mut app), None, "the notice state outlived its strip");
    Ok(())
}

/// 设了间隔，调度器到点把每个账号刷一遍（Kit 的
/// auto_refresh_scheduler_fires_after_the_interval_and_reads_the_new_view；
/// 白名单里的最小周期是 30s，错峰一拍一个账号，用无头引擎的手动时钟快进两拍）。
#[test]
fn auto_refresh_fires_after_the_interval() -> Result<(), String> {
    let (steps, mut app, bridge) = manual_page();
    install_and_seed(&steps, &mut app)?;
    steps.step(&mut app, |page, cx| {
        page.set_auto_refresh_interval(Some(30_000), cx);
    });
    // 30s 周期、错峰一拍一个：两拍覆盖两个账号。
    app.fast_forward(Duration::from_millis(35_000))?;
    wait_for_call(&bridge, "refresh:b");
    app.fast_forward(Duration::from_millis(30_000))?;
    wait_for_call(&bridge, "refresh:a");
    Ok(())
}

/// 关掉间隔，调度器停下（Kit 的 set_auto_refresh_interval_starts_and_stops）。
#[test]
fn turning_the_interval_off_stops_the_scheduler() -> Result<(), String> {
    let (steps, mut app, bridge) = manual_page();
    install_and_seed(&steps, &mut app)?;
    steps.step(&mut app, |page, cx| {
        page.set_auto_refresh_interval(Some(30_000), cx);
    });
    app.fast_forward(Duration::from_millis(35_000))?;
    wait_for_call(&bridge, "refresh:b");
    // 关掉：再快进两拍，不再有新的刷新。
    steps.step(&mut app, |page, cx| {
        page.set_auto_refresh_interval(None, cx);
    });
    bridge.take_calls();
    app.fast_forward(Duration::from_millis(70_000))?;
    assert!(
        bridge.calls().iter().all(|heard| !heard.starts_with("refresh:")),
        "the scheduler kept running: {:?}",
        bridge.calls()
    );
    Ok(())
}

/// 手动时钟的空页面 + 假桥（调度器用例的夹具）。
fn manual_page() -> (super::StepsRef, nsh_testing::Headless, super::super::fake_bridge::FakeBridge) {
    let bridge = super::super::fake_bridge::FakeBridge::default();
    let steps = std::sync::Arc::new(crate::test_support::Steps::new("step"));
    let mut app = super::open_manual(steps.clone());
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| super::install(page, bridge)
    });
    (steps, app, bridge)
}

/// 手动时钟的页面注入快照。
fn install_and_seed(steps: &super::StepsRef, app: &mut nsh_testing::Headless) -> Result<(), String> {
    fixture::seed(steps, app)
}

/// 设间隔走桥落偏好：白名单外的值按关闭处理
/// （nsh 的 `normalize_auto_refresh_ms` 只认菜单里的六个值）。
#[test]
fn interval_options_normalize_through_the_menu_values() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.set_auto_refresh_interval(Some(7_000), cx);
    });
    let stored = super::read(&steps, &mut app, |page| page.state.auto_refresh_interval);
    assert_eq!(stored, None, "an off-menu interval must normalize to off");
    steps.step(&mut app, |page, cx| {
        page.set_auto_refresh_interval(Some(30_000), cx);
    });
    let stored = super::read(&steps, &mut app, |page| page.state.auto_refresh_interval);
    assert_eq!(stored, Some(30_000));
    wait_for_call(&bridge, "save_auto_refresh:30000");
    Ok(())
}

/// 单独刷新进行中的行：切换钮不接按压（Kit 的
/// refreshing_blocks_switch_and_reauth_in_all_three_views 的界面门）。
#[test]
fn busy_rows_block_the_switch_button() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].supports_switch = Some(true);
        page.state.refreshing_ids = vec!["a".to_string()];
    });
    app.wait_for("id:acct-switch-a")?;
    let takes = crate::test_support::geom::takes_presses(&app, "id:acct-switch-a");
    assert!(!takes, "a busy row still takes the switch press");
    Ok(())
}

/// 快照对进面板：sync_quota 把分钟时钟拉起（新接的线：页面侧快照喂挂载的面板）。
#[test]
fn sync_quota_feeds_the_panel_clock() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    // 面板先开（有重置窗口的 b 在快照里）。
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    // 再喂一轮快照：面板的分钟时钟跟着拉起。
    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    let clocked = super::read(&steps, &mut app, |page| {
        page.quota_panel
            .as_ref()
            .map(|panel| panel.read(|panel| panel.minute_clock.is_some()))
    });
    assert_eq!(clocked, Some(true), "the panel clock never started");
    Ok(())
}

/// 重置卡确认：按下确认花掉选中的那张，走桥（Kit 的
/// reset_card_confirm_click_spends_the_chosen_card_through_the_bridge）。
#[test]
fn reset_card_confirm_spends_through_the_bridge() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.request_reset("b", cx);
    });
    app.wait_for("id:reset-card-confirm")?;
    app.press("id:reset-card-option-weekly")?;
    app.press("id:reset-card-confirm-ok")?;
    app.wait_for_gone("id:reset-card-confirm", std::time::Duration::from_secs(5))?;
    wait_for_call(&bridge, "use_reset_card:b:weekly");
    Ok(())
}

/// 切换回来的结果带重启提议：重启条出现，按钮走桥
/// （Kit 的 restart_offer_is_shared_one_shot 的页面形态；提议经 sync_quota 转进面板）。
#[test]
fn restart_offer_shows_the_bar_and_restarts() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    // 激活带回了重启提议（announce_switch 写 tray；这里直接摆上提议——给在服务的 b）。
    steps.step(&mut app, |page, _cx| {
        page.restart.tray = Some(("b".to_string(), "Codex".to_string()));
    });
    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    app.wait_for("id:quota-popover-restart")?;
    app.wait_for("id:quota-popover-restart-text")?;
    app.press("id:quota-popover-restart-button")?;
    wait_for_call(&bridge, "restart_client:b");
    Ok(())
}
