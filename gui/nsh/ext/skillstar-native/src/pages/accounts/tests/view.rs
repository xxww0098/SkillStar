//! 画出来的脸：骨架、三视图、空态、用量窗口三要素、签到、菜单与面板的条目。
//! （对账基线：Kit 的 accounts_page / account_display_parity / accounts_empty_state /
//! quota_popover_view / account_context_menu_view / reset_card_picker 的查看类用例。）

use crate::i18n::Locale;
use crate::test_support::geom::{label, near, rect, settled_rect, visible};

use super::{fixture, wait_for_call, GONE};

/// 加载中的骨架脸：工具栏齐全，骨架卡三张（Kit 的 loading_skeleton_and_toolbar）。
#[test]
fn loading_skeleton_shows_the_toolbar_and_three_cards() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    app.wait_for("id:acct-page")?;
    app.wait_for("id:acct-top-drag")?;
    app.wait_for("id:accounts-toolbar-drag")?;
    app.wait_for("id:acct-toolbar")?;
    app.wait_for("id:acct-toolbar-add")?;
    app.wait_for("id:acct-view-switch")?;
    app.wait_for("id:acct-skeleton")?;
    app.wait_for("id:acct-skel-0-title")?;
    app.wait_for("id:acct-skel-0-act")?;
    app.wait_for("id:acct-skel-2-q1")?;
    assert!(super::read(&steps, &mut app, |page| page.state.loading));
    // 三张骨架卡：第三张在，第四张不存在。
    app.wait_for("id:acct-skel-2")?;
    assert!(
        app.screen().layout("id:acct-skel-3")?.is_none(),
        "a fourth skeleton card appeared"
    );
    Ok(())
}

/// 快照脸：网格两卡、每张卡带选择框与动作排（Kit 的 list_cards_and_state_toggles）。
#[test]
fn accounts_page_lists_cards_in_grid_with_selection_boxes() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:acct-grid-view")?;
    app.wait_for("id:acct-card-a")?;
    app.wait_for("id:acct-card-b")?;
    app.wait_for("id:acct-card-head-a")?;
    app.wait_for("id:acct-select-a")?;
    app.wait_for("id:acct-select-b")?;
    app.wait_for("id:acct-actions-a")?;
    app.wait_for("id:acct-refresh-a")?;
    app.wait_for("id:acct-delete-a")?;
    // b 在服务：切换钮还在（Kit 同款：icon 换 checkCircle、灰着、不接按压），
    // 覆盖提示层不在（那是「不能切」的脸）；签到与重置卡都在。
    app.wait_for("id:acct-switch-b")?;
    assert!(app.screen().layout("id:acct-switch-tip-b")?.is_none());
    assert!(
        !crate::test_support::geom::takes_presses(&app, "id:acct-switch-b"),
        "the serving account still takes the switch press"
    );
    app.wait_for("id:acct-checkin-b")?;
    // 重置卡的使用入口是额度区那枚「重置卡」胶囊（Kit 的 card_actions 没有这一枚钮）。
    app.wait_for("id:acct-reset-cards")?;
    Ok(())
}

/// 空态：没有账号换引导组；检索无命中换 no-match 组（Kit 的 empty_state_fills /
/// no_match_state_fills）。
#[test]
fn empty_state_fills_the_pane_and_centers_its_group() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut none = super::super::fake_bridge::base_state();
    none.accounts.clear();
    fixture::seed_state(&steps, &mut app, none)?;
    app.wait_for("id:acct-empty")?;
    app.wait_for("id:acct-empty-hint")?;
    assert!(visible(&app, "id:acct-empty"));

    // 检索无命中：no-match 组换上来，卡片消失。
    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    app.wait_for("id:acct-card-a")?;
    fixture::search(&mut app, "zzz")?;
    app.wait_for("id:acct-no-match")?;
    app.wait_for("id:acct-no-match-title")?;
    app.wait_for("id:acct-no-match-hint")?;
    app.wait_for_gone("id:acct-card-a", GONE)?;
    Ok(())
}

/// no-match 组的「清除筛选」钮：点掉检索词，行回来
/// （Kit 的 selection_bar_actions_and_clear_filters 的清除半边）。
#[test]
fn clear_filters_button_restores_the_rows() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    fixture::search(&mut app, "zzz")?;
    app.wait_for("id:acct-clear-filters")?;
    app.press("id:acct-clear-filters")?;
    app.wait_for("id:acct-card-a")?;
    Ok(())
}

/// 用量窗口的三要素（条、匀速线、倒计时牌）按窗口 key 齐全；禁用的窗口不再画条
/// （Kit 的 usage_window_meter_ids；三要素画法由 chrome/usage_meter 自己的用例钉住）。
#[test]
fn usage_windows_carry_the_meter_trio_on_cards() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    for key in ["5h", "week"] {
        app.wait_for(&format!("id:acct-meter-{key}"))?;
        app.wait_for(&format!("id:acct-meter-{key}-fill"))?;
        app.wait_for(&format!("id:acct-pace-{key}"))?;
        app.wait_for(&format!("id:acct-countdown-{key}"))?;
        app.wait_for(&format!("id:acct-pct-{key}"))?;
    }
    // 禁用的窗口整个压暗（opacity 0.45），胶囊与读数照在
    // （nsh 的 disabled 脸是整行压暗；Kit 是只读脸——形状差异记在报告里）。
    app.wait_for("id:acct-meter-bonus")?;
    app.wait_for("id:acct-window-bonus")?;
    app.wait_for("id:acct-pct-bonus")?;
    Ok(())
}

/// 富快照的旁路读数：credits、金额读数、重置卡、订阅到期都在卡上；额度拉不到的
/// 账号把上游动作链接接在错误条下（Kit 的 usage_extras_credits_readings_reset_subscription；
/// quota-action 只在错误 / 空数据的额度块里给）。
#[test]
fn extras_credits_readings_reset_cards_and_subscription_render() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:acct-credits")?;
    app.wait_for("id:acct-readings")?;
    app.wait_for("id:acct-reading-0")?;
    app.wait_for("id:acct-reset-cards")?;
    app.wait_for("id:acct-reset-row")?;
    app.wait_for("id:acct-subscription-b")?;
    // a 注入一扇带动作链接的错误快照：链接出现在额度块下。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].usage = Some(fixture::error_usage_with_action());
    });
    app.wait_for("id:acct-quota-action-a")?;
    Ok(())
}

/// 签到脸：已领的账号不再给领取钮，只写状态；没领过的给领取钮
/// （Kit 的 checkin_row_and_status_badges）。
#[test]
fn checkin_row_and_status_badges() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    // b 已领：只有状态文字，没有领取钮。
    app.wait_for("id:acct-checkin-text-b")?;
    assert!(
        app.screen().layout("id:acct-checkin-press-b")?.is_none(),
        "a claimed account still offers check-in"
    );
    // a 支持签到但没签过：给领取钮；自动开关的 pill 总在（未设是「关」的脸）。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].supports_check_in = Some(true);
    });
    app.wait_for("id:acct-checkin-press-a")?;
    app.wait_for("id:acct-checkin-auto-a")?;
    Ok(())
}

/// 筛选与排序面板：两个触发钮各挂各的面板，再按一次触发器收掉，排序面板带方向钮
/// （Kit 的 filter_and_sort_panels；夹具里没有壳的 Esc 路由，收起走触发器本体）。
#[test]
fn filter_and_sort_panels_open_with_direction_toggle() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-filter-trigger")?;
    app.wait_for("id:acct-filter-panel")?;
    // 再按一次触发器收掉。
    app.press("id:acct-filter-trigger")?;
    app.wait_for_gone("id:acct-filter-panel", GONE)?;

    app.press("id:acct-sort-trigger")?;
    app.wait_for("id:acct-sort-panel")?;
    app.wait_for("id:acct-sort-dir")?;
    // 方向钮在面板外：按下等于点外面，面板收掉，方向照翻。
    app.press("id:acct-sort-dir")?;
    app.wait_for_gone("id:acct-sort-panel", GONE)?;
    Ok(())
}

/// 列表表头的全选框跟随行：全不选、全选、半选三张脸，label 跟着换
/// （Kit 的 list_header_select_all_replaces_the_bar_toggle_and_tracks_the_rows）。
#[test]
fn list_header_select_all_tracks_the_rows() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened_in("list")?;
    app.wait_for("id:acct-list-view")?;
    app.wait_for("id:acct-select-all")?;
    // 没有选中：label 是「全选」。
    let select_everything = crate::i18n::t(Locale::default(), "accountsPage.selectAll");
    assert_eq!(label(&app, "id:acct-select-all"), select_everything);
    // 全选后：两行都进选中表，label 是「取消全选」。
    app.press("id:acct-select-all")?;
    app.wait_for("id:acct-select-a")?;
    let selected = app
        .screen()
        .accessibility(Some("id:acct-selected-count"))?
        .map(|node| node.name)
        .unwrap_or_default();
    assert!(selected.contains('2'), "two rows are selected: {selected:?}");
    assert_eq!(
        label(&app, "id:acct-select-all"),
        crate::i18n::t(Locale::default(), "common.deselectAll")
    );
    // 挑掉一行：半选的脸（label 回到「全选」）；选择框常在，勾脸由选中表说话。
    app.press("id:acct-select-a")?;
    assert_eq!(label(&app, "id:acct-select-all"), select_everything);
    Ok(())
}

/// 切换钮的门：没说不能切的给 play 钮；显式不能切 / 在服务的干脆没有
/// （Kit 的 switch_button_gates_on_supports_switch；`supports_switch` 未给按能切换算，
/// 与 Kit 的 `can_switch` 同一口径）。
#[test]
fn switch_button_gates_on_supports_switch() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    // a 不在线、没说不能切（supports_switch 未给）→ 切换钮可按。
    app.wait_for("id:acct-switch-a")?;
    assert!(app.screen().layout("id:acct-switch-tip-a")?.is_none());
    assert!(crate::test_support::geom::takes_presses(&app, "id:acct-switch-a"));
    // 显式不能切 → 钮还在，但盖上提示层、按不动（Kit 的 card_actions：disabled 只灰着）。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].supports_switch = Some(false);
    });
    app.wait_for("id:acct-switch-tip-a")?;
    assert!(!crate::test_support::geom::takes_presses(&app, "id:acct-switch-a"));
    // b 在线（serving）→ 同样灰着不接按压（icon 是 checkCircle 的「当前」脸）。
    assert!(!crate::test_support::geom::takes_presses(&app, "id:acct-switch-b"));
    // 把 b 划掉在服务（is_active 翻掉）→ 切换钮恢复可按。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[1].is_active = false;
    });
    app.wait_for("id:acct-switch-b")?;
    assert!(crate::test_support::geom::takes_presses(&app, "id:acct-switch-b"));
    Ok(())
}

/// 错误条与横幅条：state.error 一条（可关），banner 一条（重试 + 可关）
/// （Kit 的 error_and_banner_bars）。
#[test]
fn error_and_banner_bars() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.error = Some("index unavailable".to_string());
        page.state.banner = Some(super::super::state::BannerState {
            tone: "error".to_string(),
            text: "refresh failed".to_string(),
            retry_id: Some("a".to_string()),
        });
    });
    app.wait_for("id:acct-error")?;
    app.wait_for("id:acct-error-close")?;
    app.wait_for("id:acct-banner")?;
    app.wait_for("id:acct-banner-retry")?;
    app.wait_for("id:acct-banner-close")?;
    // 关掉横幅：条消失。
    app.press("id:acct-banner-close")?;
    app.wait_for_gone("id:acct-banner", GONE)?;
    Ok(())
}

/// 自动刷新菜单：触发钮挂面板，间隔选项可点；设了间隔之后预览行跟着来
/// （Kit 的 auto_refresh_menu；preview 只在 `interval.is_some()` 时画）。
#[test]
fn auto_refresh_menu_lists_intervals() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-auto-refresh-trigger")?;
    app.wait_for("id:acct-auto-refresh-panel")?;
    assert!(
        app.screen()
            .layout("id:acct-auto-refresh-opt-off")?
            .is_some(),
        "the interval menu has no options"
    );
    // 挑一个间隔：菜单收掉；再打开，预览行在。
    app.press("id:acct-auto-refresh-opt-30000")?;
    app.wait_for_gone("id:acct-auto-refresh-panel", GONE)?;
    app.press("id:acct-auto-refresh-trigger")?;
    app.wait_for("id:acct-auto-refresh-preview")?;
    Ok(())
}

/// 右键菜单条目齐全：激活 / 刷新 / 重登 / 复制身份 / 删除（没有「打开工作台」——
/// 那是托盘形态的）；再按一次同行菜单收掉（Kit 的 account_context_menu_view_lists_items
/// 与 account_menus_toggle_on_second_press）。
#[test]
fn context_menu_lists_actions_and_toggles_off() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    // 「重新登录」只给需要重登的账号（Kit 的 `requires_reauth && on_reauth`）。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].requires_reauth = true;
    });
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu")?;
    for slug in ["activate", "refresh", "reauth", "copy-identity", "delete"] {
        assert!(
            app.screen()
                .layout(&format!("id:account-context-menu-{slug}"))?
                .is_some(),
            "the card menu misses {slug}"
        );
    }
    assert!(
        app.screen()
            .layout("id:account-context-menu-open-agent")?
            .is_none(),
        "the page menu must not offer open-agent"
    );
    app.right_click("id:acct-card-a")?;
    app.wait_for_gone("id:account-context-menu", GONE)?;
    Ok(())
}

/// 右键菜单开在按下的那一点上：菜单的左上角就是那一下右键落的地方（行的中心）。Kit 的
/// 应用内菜单是 `anchored().position(按下点)`；macOS / Windows 上 Kit 先试系统菜单，也开在
/// 按下点。按在行上别的控件上（菜单外、行内）也收。
#[test]
fn the_context_menu_opens_where_the_row_was_right_clicked() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:acct-card-a")?;
    let row = rect(&app, "id:acct-card-a");
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu")?;
    let menu = settled_rect(&mut app, "id:account-context-menu");
    assert!(
        near(menu.x, row.x + row.w / 2.0) && near(menu.y, row.y + row.h / 2.0),
        "the menu's corner is not where the row was right-clicked: {menu:?} {row:?}"
    );
    // 按在行里的「刷新」钮上沿（菜单外、行内）：菜单收掉。这一下不该落到按钮上松手——
    // 它在菜单外的按下里收，按钮自己那一press 推后一帧之后才按完（见 chrome 的
    // `point_menu_at`）；这里只钉「收」。
    let refresh = rect(&app, "id:acct-refresh-a");
    app.press_at(
        "id:acct-refresh-a",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(refresh.w / 2.0),
            nsh_core::geometry::Points(2.0),
        ),
    )?;
    app.wait_for_gone("id:account-context-menu", GONE)?;
    Ok(())
}

/// 额度速览面板的脸：分组（组头 + 展开钮）收放自如
/// （Kit 的 quota_popover_view_groups_alerts_and_expand）。
#[test]
fn quota_popover_groups_alerts_and_expand() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-popover-header")?;
    app.wait_for("id:quota-group-head-codex")?;
    app.wait_for("id:quota-group-expand-codex")?;
    app.press("id:quota-group-expand-codex")?;
    app.press("id:quota-group-expand-codex")?;
    app.wait_for("id:quota-group-head-codex")?;
    Ok(())
}

/// 面板空态：一个账号都没有时给引导（Kit 的 quota_popover_view_empty_state）。
#[test]
fn quota_popover_empty_state() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut none = super::super::fake_bridge::base_state();
    none.accounts.clear();
    fixture::seed_state(&steps, &mut app, none)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-popover-empty")?;
    app.wait_for("id:quota-popover-empty-hint")?;
    app.wait_for("id:quota-popover-empty-cta")?;
    Ok(())
}

/// 面板错误条：横幅（重试条）转进面板，关闭收掉它
/// （Kit 的 quota_popover_view_error_strip_and_close）。
#[test]
fn quota_popover_error_strip_and_close() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.state.banner = Some(super::super::state::BannerState {
            tone: "error".to_string(),
            text: "quota endpoint refused".to_string(),
            retry_id: Some("b".to_string()),
        });
        page.sync_quota(cx);
    });
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-error")?;
    app.wait_for("id:quota-popover-error-text")?;
    app.press("id:quota-popover-error-close")?;
    app.wait_for_gone("id:quota-popover-error", GONE)?;
    Ok(())
}

/// 面板错误条的重试钮：refresh 小图标钮（`quota-popover-error-retry`），点了
/// 走桥刷新该账号并清掉横幅（Kit 的 quota-popover-error-retry 一节）。
#[test]
fn quota_popover_error_retry_refreshes_the_account() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.state.banner = Some(super::super::state::BannerState {
            tone: "error".to_string(),
            text: "quota endpoint refused".to_string(),
            retry_id: Some("b".to_string()),
        });
        page.sync_quota(cx);
    });
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-error")?;
    app.wait_for("id:quota-popover-error-retry")?;
    app.press("id:quota-popover-error-retry")?;
    wait_for_call(&bridge, "refresh:b");
    app.wait_for_gone("id:quota-popover-error", GONE)?;
    Ok(())
}

/// 面板的反馈条：行上右键「复制身份」后通知条（对勾 + Accent 三色）排在重启条后面，
/// 收掉重启条它还在；没有横幅时快照上的错误也走错误条、不带重试钮
/// （Kit 的 quota_popover_view_credits_notice_and_restart 与 feedback 一节）。
#[test]
fn quota_popover_notice_strip_follows_the_restart_strip() -> Result<(), String> {
    // 手动时钟：「已复制」那条到点（`COPIED_MS`）会自己收，而收掉重启条之后它还得在。
    let (steps, mut app, _bridge) = super::opened_manual()?;
    fixture::seed(&steps, &mut app)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-well-b")?;
    app.right_click("id:quota-well-b")?;
    app.wait_for("id:account-context-menu-copy-identity")?;
    app.press("id:account-context-menu-copy-identity")?;
    crate::test_support::wait_clipboard(
        &mut app,
        "dev@example.com",
        "the identity goes to the clipboard",
    )?;
    app.wait_for("id:quota-popover-notice")?;
    let copied = crate::i18n::t(Locale::default(), "accountsPage.copied");
    assert_eq!(label(&app, "id:quota-popover-notice-text"), copied);

    // 切换带回了重启提议：重启条在通知条上面；叉掉重启条，通知条不动。
    steps.step(&mut app, |page, _cx| {
        page.restart.tray = Some(("b".to_owned(), "Codex".to_owned()));
    });
    fixture::seed_state(&steps, &mut app, fixture::rich_state())?;
    app.wait_for("id:quota-popover-restart")?;
    app.wait_for("id:quota-popover-restart-text")?;
    app.wait_for("id:quota-popover-restart-button")?;
    let restart = rect(&app, "id:quota-popover-restart");
    let notice = rect(&app, "id:quota-popover-notice");
    // 条与条之间：上一条的下边距 2 + 自己的上边距 6。
    assert!(
        near(notice.y - restart.y - restart.h, 8.0),
        "notice {notice:?} does not sit 8 below the restart strip {restart:?}"
    );
    app.press("id:quota-popover-restart-close")?;
    app.wait_for_gone("id:quota-popover-restart", GONE)?;
    app.wait_for("id:quota-popover-notice")?;
    assert!(
        steps.step(&mut app, |page, _cx| page.quota_panel.as_ref().map(|panel| {
            panel.read(|panel| (panel.restart_client.is_none(), panel.notice.is_some()))
        })) == Some((true, true)),
        "closing the restart strip cleared the notice"
    );

    // 没有横幅：快照上的错误走同一条错误条，没有重试钮。
    steps.step(&mut app, |page, cx| {
        page.state.error = Some("index unreadable".to_owned());
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-popover-error")?;
    assert_eq!(label(&app, "id:quota-popover-error-text"), "index unreadable");
    assert_eq!(app.screen().count("id:quota-popover-error-retry")?, 0);
    Ok(())
}

/// 面板读数行：服务中的账号给额度井，备选账号收起、展开后备选行在
/// （Kit 的 quota_popover_view_reading_rows / window_readings）。
#[test]
fn quota_popover_reading_rows_and_windows() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    for key in ["5h", "week"] {
        app.wait_for(&format!("id:quota-window-{key}"))?;
    }
    app.wait_for("id:quota-serving-codex")?;
    // 备选区默认收起：展开后备选行才出现。
    app.press("id:quota-group-expand-codex")?;
    app.wait_for("id:quota-alt-a")?;
    Ok(())
}

/// 面板切换的门：备选的切换钮跟着 supports_switch 走，主账号不在服务给「待切换」章
/// （Kit 的 switch_gates_on_supports_switch）。
#[test]
fn quota_popover_switch_gates_on_supports_switch() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    // 全部不在服务：主账号是名册里的第一个（a），头上给「待切换」章。
    // 面板的状态是页面的快照：动过页面要经 sync_quota 推给挂载的面板。
    steps.step(&mut app, |page, cx| {
        for row in &mut page.state.accounts {
            row.is_active = false;
        }
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-standby-a")?;
    // 展开：备选 b 没说不能切（未给按能切）——钮在，提示覆盖层不在。
    app.press("id:quota-group-expand-codex")?;
    app.wait_for("id:quota-switch-b")?;
    assert!(app.screen().layout("id:quota-switch-tip-b")?.is_none());
    // 声明 b 不能切：钮被提示覆盖层盖住，按不动。
    steps.step(&mut app, |page, cx| {
        page.state.accounts[1].supports_switch = Some(false);
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-switch-tip-b")?;
    let takes = crate::test_support::geom::takes_presses(&app, "id:quota-switch-b");
    assert!(!takes, "an unsupported alternate still takes the switch press");
    // 「待切换」章点了就走 activate（主账号 a）。
    app.press("id:quota-standby-a")?;
    wait_for_call(&bridge, "activate:a");
    Ok(())
}

/// 菜单和触发器的距离照 Kit 的 `chrome::menu_at` 算：面板上沿在触发器上沿之下 38，再减
/// 触发器的高（`chrome::menu_gap`）。工具栏的三个触发器 32 高，菜单开在它们下方 6。
#[test]
fn toolbar_menus_open_six_below_their_triggers() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    for (trigger, panel) in [
        ("id:acct-filter-trigger", "id:acct-filter-panel"),
        ("id:acct-sort-trigger", "id:acct-sort-panel"),
        ("id:acct-auto-refresh-trigger", "id:acct-auto-refresh-panel"),
    ] {
        app.press(trigger)?;
        app.wait_for(panel)?;
        let (below, above) = (rect(&app, trigger), rect(&app, panel));
        assert!(
            near(above.y - below.bottom(), 6.0),
            "{panel} does not open 6 below {trigger}: {above:?} {below:?}"
        );
        app.press(trigger)?;
        app.wait_for_gone(panel, GONE)?;
    }
    Ok(())
}

/// 托盘速览窗底栏的自动刷新菜单往上开，菜单面离触发器 6：触发器 24 高，Kit 的面板离它
/// 10、菜单在面板里再往下垫 4。
#[test]
fn quota_popover_auto_refresh_menu_opens_six_above_its_trigger() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.press("id:quota-popover-auto-trigger")?;
    app.wait_for("id:quota-popover-auto-panel")?;
    let trigger = rect(&app, "id:quota-popover-auto-trigger");
    let panel = settled_rect(&mut app, "id:quota-popover-auto-panel");
    assert!(
        near(trigger.y - panel.bottom(), 6.0),
        "the menu does not open 6 above its trigger: {trigger:?} {panel:?}"
    );
    Ok(())
}

/// 面板的自动刷新菜单：预览行 + 间隔选项（Kit 的 quota_popover_view_auto_refresh_menu）。
#[test]
fn quota_popover_auto_refresh_menu() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.press("id:quota-popover-auto-trigger")?;
    app.wait_for("id:quota-popover-auto-panel")?;
    assert!(
        app.screen()
            .layout("id:quota-popover-auto-opt-off")?
            .is_some(),
        "the panel interval menu has no options"
    );
    Ok(())
}

/// 重置卡确认卡：选定那张卡的名字进了正文，取消收卡
/// （Kit 的 reset_card_kind_picker_lists_and_selects / reset_card_confirm_view_body_follows_chosen）。
#[test]
fn reset_confirm_card_follows_the_chosen_card() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.request_reset("b", cx);
    });
    app.wait_for("id:reset-card-confirm")?;
    app.wait_for("id:reset-card-confirm-title")?;
    app.wait_for("id:reset-card-option-weekly")?;
    // 两张卡的正文同文案（fixture 的两种卡都写「花掉 1 张…」），跟随选中由 flows 的
    // `reset_card_confirm_spends_through_the_bridge` 钉（按「使用」时桥收到选中的 key）。
    // 这里钉选择器的选中脸：切到 monthly 再切回 weekly，x{count} 的两枚都在。
    let body = crate::test_support::geom::label(&app, "id:reset-card-confirm-body");
    assert!(!body.is_empty(), "the card body renders: {body:?}");
    app.press("id:reset-card-option-monthly")?;
    app.wait_for("id:reset-card-option-weekly")?;
    app.press("id:reset-card-confirm-cancel")?;
    app.wait_for_gone("id:reset-card-confirm", GONE)?;
    Ok(())
}

/// 额度速览窗的列表经得起重画：页面随便重画一轮，面板不跟着重来（面板的内容直接画在
/// 挂它的渲染函数里，不套面板自己的视图区域——套在别的渲染函数里的子状态视图会跟着一轮
/// 一轮重来，滚动位置、展开着的组每轮都丢）。反馈条（错误横幅、重启条）插在分组列表前面，
/// 由页面的刷新回包带进来；它来去时列表也不能被重建——滚动位置要还在，屏上的行只让新来的
/// 那一条往下推一个身位、收走了再回原处。nsh 把无键的新元素配给「下一个同类旧兄弟」，
/// 直接做兄弟的话列表会被顶到别的节点上整块重来（见 [`crate::page::Cx::transient`]）。
#[test]
fn a_feedback_strip_pushes_the_popover_list_down_without_remaking_it() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened()?;
    steps.step(&mut app, |page, cx| {
        page.state.accounts = (0..14)
            .map(|n| fixture::rich_account(&format!("row{n}")))
            .collect();
        page.sync_quota(cx);
    });
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait(std::time::Duration::from_millis(64))?;
    app.wait_for("id:quota-popover-scroll")?;
    // 备选账号展开，列表才够长。
    if app.screen().layout("id:quota-alt-row1")?.is_none() {
        app.press("id:quota-group-expand-codex")?;
    }
    app.wait_for("id:quota-alt-row13")?;
    // 行区量出内容高度要一轮。
    let mut content = None;
    for _ in 0..50 {
        content = app
            .screen()
            .layout_nodes()
            .iter()
            .find(|node| node.test_id.as_deref() == Some("quota-popover-scroll"))
            .and_then(|node| node.scroll.as_ref())
            .and_then(|scroll| scroll.content_size)
            .map(|size| size.height.0);
        if content.is_some() {
            break;
        }
        app.wait(std::time::Duration::from_millis(16))?;
    }
    let content = content.ok_or("the popover list does not scroll")?;
    let scroller_box = rect(&app, "id:quota-popover-scroll");
    let viewport = scroller_box.h;
    assert!(content > viewport + 200.0, "too little to scroll: {content} in {viewport}");
    // 列表区按内容定高、到上限为止，夹在标题栏和底栏中间（Kit 的 `quota-popover-scroll`）：
    // 滚动容器带 `flex_1` 放进只有上限的面板里会塌成 0 高，面板只剩两头。
    assert!(
        near(viewport, super::super::quota_popover::QUOTA_POPOVER_BODY_MAX_H),
        "the list is not capped at the body's max height: {scroller_box:?}"
    );
    let panel_box = rect(&app, "id:quota-popover-panel");
    let header_box = rect(&app, "id:quota-popover-header");
    let footer_box = rect(&app, "id:quota-popover-footer");
    assert!(header_box.bottom() <= scroller_box.y && scroller_box.bottom() <= footer_box.y, "{header_box:?} {scroller_box:?} {footer_box:?}");
    assert!(
        panel_box.h <= super::super::quota_popover::QUOTA_POPOVER_MAX_H + 1.0
            && panel_box.bottom() <= scroller_box.bottom() + 60.0,
        "the panel does not wrap its list: {panel_box:?} {scroller_box:?}"
    );
    // 滚到中间（不在底上：贴底的滚动区在视口变矮时跟着底走，量不出「位置没动」）。
    app.wheel(
        "id:quota-popover-scroll",
        nsh_core::geometry::point(
            nsh_core::geometry::Points(0.0),
            nsh_core::geometry::Points((content - viewport) / 2.0),
        ),
    )?;
    app.wait(std::time::Duration::from_millis(64))?;
    let scroller = app.screen().id("id:quota-popover-scroll")?;
    // 盯着视口下半张里最上面的一行备选：它从头到尾都得在屏上，位置只随新来的条变。
    let watched = app
        .screen()
        .layout_nodes()
        .iter()
        .filter(|node| {
            node.test_id.as_deref().is_some_and(|t| t.starts_with("quota-alt-row"))
                && !node.hidden
                && node.bounds.origin.y.0 > 200.0
        })
        .min_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0))
        .map(|node| node.test_id.clone().unwrap_or_default().to_string())
        .ok_or("no row is on screen to watch")?;
    let start = rect(&app, &watched).y;

    // 页面随便重画一轮（分钟时钟、别的刷新都会）：面板不能跟着重来。
    steps.step(&mut app, |_page, cx| cx.notify());
    app.wait(std::time::Duration::from_millis(32))?;
    assert_eq!(
        app.screen().id("id:quota-popover-scroll")?,
        scroller,
        "a page repaint remade the popover panel"
    );
    assert!(near(rect(&app, &watched).y, start), "{watched} moved on a plain repaint");

    // 后台刷新失败：错误条从上面进来。
    steps.step(&mut app, |page, cx| {
        page.state.banner = Some(super::super::state::BannerState {
            tone: "error".to_string(),
            text: "quota endpoint refused".to_string(),
            retry_id: Some("row3".to_string()),
        });
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-popover-error")?;
    let strip = rect(&app, "id:quota-popover-error");
    let pushed = rect(&app, &watched);
    assert_eq!(
        app.screen().id("id:quota-popover-scroll")?,
        scroller,
        "the error strip remade the popover list"
    );
    assert!(
        near(pushed.y - start, strip.h + 8.0),
        "{watched} {start} → {pushed:?}, strip {strip:?}"
    );

    // 收走：行回到原来的地方。
    app.press("id:quota-popover-error-close")?;
    app.wait_for_gone("id:quota-popover-error", GONE)?;
    assert_eq!(
        app.screen().id("id:quota-popover-scroll")?,
        scroller,
        "dismissing the strip remade the popover list"
    );
    assert!(near(rect(&app, &watched).y, start), "{watched} did not come back");
    Ok(())
}

/// 反馈条（分享长截图的说明、错误横幅）进来时列表让位、底栏不挪窝：面板顶到高度上限以后，
/// 列表短一截，底栏一直在面板里（Kit 的 GPUI 默认 `flex-shrink: 1`；nsh 取 React Native 的
/// 默认值 0，不给滚动区写死不让——2026-12-22 真机上底栏被挤出窗口）。列表不满时面板跟着
/// 长高，底栏跟着下移。
#[test]
fn a_feedback_strip_shrinks_the_full_popover_list_and_keeps_the_footer_in() -> Result<(), String> {
    use super::super::quota_popover::{
        QUOTA_POPOVER_BODY_MAX_H, QUOTA_POPOVER_FOOTER_H, QUOTA_POPOVER_HEADER_H, QUOTA_POPOVER_MAX_H,
    };
    // 手动时钟：说明条到点（`NOTICE_MS`）会自己收，而下面量到最后都还要它在。
    let (steps, mut app, _bridge) = super::opened_manual()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.wait_for("id:quota-popover-footer")?;
    app.wait(std::time::Duration::from_millis(64))?;
    let footer = |app: &nsh_testing::Headless| {
        (
            rect(app, "id:quota-popover-panel"),
            rect(app, "id:quota-popover-scroll"),
            rect(app, "id:quota-popover-footer"),
        )
    };
    // 列表短：面板按内容定高，长出来的正是反馈条的那一截（浮层里面板居中，上下各长一半）。
    let (short_panel, short_scroll, short_footer) = footer(&app);
    assert!(short_scroll.h < QUOTA_POPOVER_BODY_MAX_H - 100.0, "{short_scroll:?}");
    app.press("id:quota-popover-share-shot")?;
    app.wait_for("id:quota-popover-notice")?;
    app.wait(std::time::Duration::from_millis(64))?;
    let strip = rect(&app, "id:quota-popover-notice");
    let (grown_panel, grown_scroll, grown_footer) = footer(&app);
    assert_eq!(
        label(&app, "id:quota-popover-notice-text"),
        crate::i18n::t(Locale::default(), "quotaPopover.shareUnsupported")
    );
    assert!(
        near(grown_footer.y - grown_panel.y - (short_footer.y - short_panel.y), strip.h + 8.0)
            && near(grown_panel.h - short_panel.h, strip.h + 8.0),
        "a short list does not grow with the strip: {short_panel:?} → {grown_panel:?}, {short_footer:?} → {grown_footer:?}, strip {strip:?}"
    );
    assert!(
        near(grown_scroll.h, short_scroll.h) && grown_footer.bottom() <= grown_panel.bottom() + 0.5,
        "{grown_scroll:?} {grown_footer:?} {grown_panel:?}"
    );

    // 列表满高（说明条还在）：面板到上限，反馈条占的是列表的地方，底栏贴着面板的下沿
    // （面板自带 1 pt 描边）。
    steps.step(&mut app, |page, cx| {
        page.state.accounts = (0..14)
            .map(|n| fixture::rich_account(&format!("row{n}")))
            .collect();
        page.sync_quota(cx);
    });
    app.wait(std::time::Duration::from_millis(64))?;
    if app.screen().layout("id:quota-alt-row1")?.is_none() {
        app.press("id:quota-group-expand-codex")?;
    }
    app.wait_for("id:quota-alt-row13")?;
    app.wait(std::time::Duration::from_millis(64))?;
    let (full_panel, full_scroll, full_footer) = footer(&app);
    assert!(
        near(full_panel.h, QUOTA_POPOVER_MAX_H) && near(full_footer.bottom(), full_panel.bottom() - 1.0),
        "the panel is capped with its footer on the bottom edge: {full_panel:?} {full_footer:?}"
    );
    // 标题栏（面板自带 1 pt 描边）下面就是说明条，列表从它下面开始。
    assert!(
        near(full_scroll.y, full_panel.y + 1.0 + QUOTA_POPOVER_HEADER_H + strip.h + 8.0),
        "{full_panel:?} {full_scroll:?} strip {strip:?}"
    );
    assert!(
        near(full_scroll.h, QUOTA_POPOVER_BODY_MAX_H - strip.h - 8.0) && near(full_footer.h, QUOTA_POPOVER_FOOTER_H),
        "the list gives the strip its room: {full_scroll:?}, strip {strip:?}"
    );
    assert!(
        near(full_scroll.bottom(), full_footer.y),
        "the list ends where the footer begins: {full_scroll:?} {full_footer:?}"
    );

    // 再来一条（错误横幅）：列表再让一截，底栏不动；收走横幅，列表回去。
    steps.step(&mut app, |page, cx| {
        page.state.banner = Some(super::super::state::BannerState {
            tone: "error".to_string(),
            text: "quota endpoint refused".to_string(),
            retry_id: Some("row3".to_string()),
        });
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-popover-error")?;
    app.wait(std::time::Duration::from_millis(64))?;
    let error = rect(&app, "id:quota-popover-error");
    let (_, both_scroll, both_footer) = footer(&app);
    assert!(
        near(both_scroll.h, full_scroll.h - error.h - 8.0) && near(both_scroll.bottom(), full_scroll.bottom()),
        "a second strip takes more of the list: {both_scroll:?} vs {full_scroll:?}, error {error:?}"
    );
    assert!(
        (both_footer.y - full_footer.y).abs() < 0.5 && (both_footer.h - full_footer.h).abs() < 0.5,
        "the footer moved: {full_footer:?} → {both_footer:?}"
    );
    app.press("id:quota-popover-error-close")?;
    app.wait_for_gone("id:quota-popover-error", GONE)?;
    let (_, back_scroll, back_footer) = footer(&app);
    assert!(
        near(back_scroll.h, full_scroll.h) && near(back_footer.y, full_footer.y),
        "{back_scroll:?} {back_footer:?}"
    );
    Ok(())
}
