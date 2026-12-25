//! 点出来的接线：每个动作都要从界面点出来、走到假桥上（不是从 Steps 直接调方法）。
//! （对账基线：Kit 的 accounts_wiring / accounts_residual_wiring / toolbar_keyboard 的
//! 账号 5 条 / desktop_parity 的拖动结果断言 / accounts_rail 的选择与折叠。）

use nsh_core::geometry::{Point, Points, point};
use nsh_core::prelude::*;
use nsh_testing::DragOptions;

use super::super::{
    fake_bridge::device_login,
    types::{AccountView, AgentLive, AgentRow, CredentialKind, UsageSnapshot},
};
use crate::{shell::PageHost, test_support::{geom::rect, wait_clipboard}};

use super::{fixture, wait_for_call};

/// 刷新钮：点到桥上，回来的行补进快照（Kit 的 accounts_refresh_click_calls_bridge）。
#[test]
fn refresh_click_calls_bridge_and_patches_the_row() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    bridge.set_refresh(Ok(AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        display_name: "Account a (refreshed)".to_string(),
        usage: Some(UsageSnapshot {
            fetched_at: 2,
            ..Default::default()
        }),
        ..Default::default()
    }));
    app.press("id:acct-refresh-a")?;
    app.wait_for("text:Account a (refreshed)")?;
    wait_for_call(&bridge, "refresh:a");
    Ok(())
}

/// 刷新失败：行还在，错误进横幅，重试钮把同一个账号再点一遍
/// （Kit 的 refresh_failure_keeps_the_row / banner_retry_click_retries）。
#[test]
fn refresh_failure_sets_the_banner_and_retry_retries() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    bridge.set_refresh(Err("endpoint refused".to_string()));
    app.press("id:acct-refresh-a")?;
    app.wait_for("id:acct-banner")?;
    app.wait_for("id:acct-banner-retry")?;
    assert!(app.screen().layout("id:acct-card-a")?.is_some(), "the row survived");
    wait_for_call(&bridge, "refresh:a");
    bridge.take_calls();
    app.press("id:acct-banner-retry")?;
    wait_for_call(&bridge, "refresh:a");
    Ok(())
}

/// 切换钮：点到桥上，回来的行变成在服务（Kit 的 accounts_switch_click_calls_activate）。
#[test]
fn switch_click_calls_activate() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].supports_switch = Some(true);
    });
    app.press("id:acct-switch-a")?;
    steps.until(&mut app, "a becomes the serving row", |page| {
        page.state.serving(&page.state.accounts[0]).then_some(())
    });
    wait_for_call(&bridge, "activate:a");
    Ok(())
}

/// 签到与自动签到：两个钮各走各的桥方法
/// （Kit 的 accounts_check_in_and_auto_toggle_clicks_call_the_bridge）。
#[test]
fn check_in_click_and_auto_toggle_call_the_bridge() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    // a 支持签到、还没有签到史（领取胶囊在）。桥上回来一条带签到史的行：
    // apply_refresh 是整行替换，行上的支持位要由返回值带回来（领成的后续
    // 重新拉取也回这一条，不然行又被光杆结果冲掉）。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].supports_check_in = Some(true);
    });
    let claimed_row = AccountView {
        id: "a".to_string(),
        agent: "codex".to_string(),
        display_name: "Account a".to_string(),
        supports_check_in: Some(true),
        auto_check_in: Some(true),
        check_in: Some(super::super::fake_bridge::claimed_check_in()),
        ..Default::default()
    };
    bridge.set_check_in(Ok(claimed_row.clone()));
    bridge.set_refresh(Ok(claimed_row));
    app.press("id:acct-checkin-press-a")?;
    wait_for_call(&bridge, "check_in:a");
    // 签过之后行带着签到史：「自动」开关在。
    app.wait_for("id:acct-checkin-auto-a")?;
    app.press("id:acct-checkin-auto-a")?;
    wait_for_call(&bridge, "set_auto_check_in:a:false");
    Ok(())
}

/// 删除走确认卡：菜单点删除 → 壳层确认卡 → 确认后桥收到 remove
/// （Kit 的 accounts_single_delete_click_calls_remove）。
#[test]
fn single_delete_click_calls_remove_through_the_confirm() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu-delete")?;
    app.press("id:account-context-menu-delete")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:acct-card-a", super::GONE)?;
    wait_for_call(&bridge, "remove:a");
    Ok(())
}

/// 批量删除：选中的行一起删（Kit 的 accounts_delete_and_batch_clicks_call_the_bridge）。
#[test]
fn batch_delete_selected_rows_calls_the_bridge() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-select-a")?;
    app.press("id:acct-select-b")?;
    app.wait_for("id:acct-selection-bar")?;
    app.press("id:acct-batch-delete")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:acct-card-a", super::GONE)?;
    app.wait_for_gone("id:acct-card-b", super::GONE)?;
    wait_for_call(&bridge, "remove:a");
    wait_for_call(&bridge, "remove:b");
    Ok(())
}

/// 工具栏「刷新全部」：把当前 agent 名下的账号都刷一遍
/// （Kit 的 accounts_toolbar_refresh_all_click_calls_bridge_for_selected_agent）。
#[test]
fn toolbar_refresh_all_calls_bridge_for_every_account() -> Result<(), String> {
    // 批量刷新要在后台真的飞，角卡才有「在飞」的窗口：线程化桥 + 让桥慢一拍。
    let (_steps, mut app, bridge) = super::opened_threaded()?;
    bridge.set_refresh_delay(std::time::Duration::from_millis(400));
    app.press("id:acct-toolbar-refresh-all")?;
    app.wait_for("id:acct-refresh-corner")?;
    app.wait_for_gone("id:acct-refresh-corner", super::GONE)?;
    wait_for_call(&bridge, "refresh:a");
    wait_for_call(&bridge, "refresh:b");
    Ok(())
}

/// 角卡上的「中止」：正在飞的那一条照常落地，排队的放掉
/// （Kit 的批次取消语义；域侧由 refresh.rs 的取消单测钉）。
#[test]
fn batch_cancel_releases_queued_rows_and_keeps_the_inflight_one() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened_threaded()?;
    bridge.set_refresh_delay(std::time::Duration::from_millis(400));
    app.press("id:acct-toolbar-refresh-all")?;
    app.wait_for("id:acct-refresh-corner")?;
    app.press("id:acct-refresh-corner-cancel")?;
    app.wait_for_gone("id:acct-refresh-corner", super::GONE)?;
    wait_for_call(&bridge, "refresh:a");
    super::assert_not_called(&bridge, "refresh:b");
    Ok(())
}

/// 被筛掉的行不进批量删除，刷新全部仍然覆盖整个 agent
/// （Kit 的 batch_delete_skips_filtered_out_rows_while_refresh_all_covers_the_agent）。
#[test]
fn batch_delete_skips_filtered_out_rows_while_refresh_all_covers_the_agent() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    steps.step(&mut app, |page, _cx| {
        page.state.accounts.push(AccountView {
            id: "c".to_string(),
            agent: "codex".to_string(),
            display_name: "Unrelated".to_string(),
            ..Default::default()
        });
    });
    app.wait_for("id:acct-card-c")?;
    // 筛出 a、b：c 被筛掉，但仍要能被「刷新全部」刷到。
    fixture::search(&mut app, "accou")?;
    app.wait_for_gone("id:acct-card-c", super::GONE)?;
    app.press("id:acct-select-a")?;
    app.press("id:acct-select-b")?;
    app.press("id:acct-batch-delete")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    wait_for_call(&bridge, "remove:a");
    wait_for_call(&bridge, "remove:b");
    assert!(app.screen().layout("id:confirm")?.is_none(), "the confirm is still up");
    super::assert_not_called(&bridge, "remove:c");
    bridge.take_calls();
    app.press("id:acct-toolbar-refresh-all")?;
    app.wait_for_gone("id:acct-refresh-corner", super::GONE)?;
    wait_for_call(&bridge, "refresh:c");
    Ok(())
}

/// OAuth 添加：开始登录 → 等待态 → 回调提交 → 登录完成进库
/// （Kit 的 accounts_add_dialog_oauth_and_callback_calls_the_bridge）。
#[test]
fn oauth_flow_starts_the_login_and_finishes_through_the_callback() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.wait_for("id:acct-tab-oauth")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    wait_for_call(&bridge, "start_login:codex");
    // 回调表单：粘贴回调地址再提交。
    app.wait_for("id:acct-callback-editor")?;
    app.type_text("id:acct-callback-editor", "http://127.0.0.1:1455/auth/callback?code=ok")?;
    app.press("id:acct-add-callback-submit")?;
    steps.until(&mut app, "the login finishes", |page| {
        page.add.login.is_none().then_some(())
    });
    wait_for_call(&bridge, "submit_callback:login-1");
    wait_for_call(&bridge, "finish_login:login-1");
    app.wait_for_gone("id:acct-add-card", super::GONE)?;
    Ok(())
}

/// Token 与本地账号两页各走各的桥方法
/// （Kit 的 accounts_add_dialog_token_and_local_calls_the_bridge）。
#[test]
fn token_and_local_tabs_call_the_bridge() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-token")?;
    app.type_text("id:token-editor", "sk-sample")?;
    app.press("id:acct-add-token-submit")?;
    app.wait_for_gone("id:acct-add-card", super::GONE)?;
    wait_for_call(&bridge, "add_from_token:codex:sk-sample");

    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-tab-local")?;
    app.press("id:acct-add-local")?;
    app.wait_for_gone("id:acct-add-card", super::GONE)?;
    wait_for_call(&bridge, "add_from_local:codex");
    Ok(())
}

/// 取消登录：等在等待态时取消，桥收到 cancel
/// （Kit 的 accounts_add_dialog_cancel_cancels_pending_login）。
#[test]
fn cancel_cancels_the_pending_login() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    app.press("id:acct-add-cancel")?;
    app.wait_for_gone("id:acct-add-card", super::GONE)?;
    wait_for_call(&bridge, "cancel_login:login-1");
    Ok(())
}

/// 应用退出（⌘Q、关窗、安装更新后重启）之前壳叫各页收尾：添加弹窗收掉，还在进行的授权
/// 登录取消（Kit 壳的 `on_app_quit` → `close_add_dialog`）。
#[test]
fn quitting_the_app_cancels_a_pending_login() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    // 步骤里页面正被独占着，宿主的方法借不到页面：等这一轮过去再调（产品里跨页订阅的
    // 同一手，`my_skills::host::subscribe_shell_events`）。
    steps.step(&mut app, |_page, cx| {
        let cx = cx.clone();
        Owner::detached().run(|| {
            spawn(async move {
                crate::pages::accounts::host::AccountsHost::with(cx).will_exit();
            })
        });
    });
    wait_for_call(&bridge, "cancel_login:login-1");
    app.wait_for_gone("id:acct-add-card", super::GONE)?;
    Ok(())
}

/// 远端轮询登录：用户码、授权链接与「去浏览器」按钮都在等待态里
/// （Kit 的 remote_poll_distinguishes_pairing_code_link_and_browser_destination）。
#[test]
fn remote_poll_shows_the_code_the_link_and_the_browser_button() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    bridge.set_start_login(Ok(device_login()));
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    app.wait_for("id:acct-add-user-code")?;
    app.wait_for("id:acct-add-url")?;
    app.wait_for("id:acct-add-open")?;
    app.wait_for("id:acct-add-copy-url")?;
    Ok(())
}

/// 等待态的两个复制钮都给反馈（copied 脸）
/// （Kit 的 add_dialog waiting / copy_identity 的界面反馈部分；剪贴板走无头引擎的
/// 替身，用例同时钉内容与「已复制」反馈）。
#[test]
fn waiting_state_copy_buttons_offer_feedback() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.press("id:acct-toolbar-add")?;
    app.wait_for("id:acct-add-card")?;
    app.press("id:acct-add-oauth")?;
    app.wait_for("id:acct-add-waiting")?;
    app.press("id:acct-add-copy-url")?;
    assert_eq!(
        app.screen().clipboard(),
        Some("https://example.test/login"),
        "the auth url goes to the clipboard"
    );
    app.wait_for("text:已复制")?;
    Ok(())
}

/// 右键菜单的动作落到桥上：刷新、激活（Kit 的 context_menu 动作接线）。
#[test]
fn context_menu_actions_reach_the_bridge() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu-refresh")?;
    app.press("id:account-context-menu-refresh")?;
    wait_for_call(&bridge, "refresh:a");
    // 激活（a 不在服务）。
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu-activate")?;
    app.press("id:account-context-menu-activate")?;
    wait_for_call(&bridge, "activate:a");
    Ok(())
}

/// 右键「重新登录」：OAuth agent 进 OAuth 页并开跑；只认 API key 的 agent 进 token 页
/// （Kit 的 context_menu_reauth_opens_the_add_dialog / context_menu_reauth_for_api_key）。
#[test]
fn context_menu_reauth_opens_the_right_step() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    // 「重新登录」只给需要重登的账号。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].requires_reauth = true;
    });
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu-reauth")?;
    app.press("id:account-context-menu-reauth")?;
    app.wait_for("id:acct-add-waiting")?;
    wait_for_call(&bridge, "start_login:codex");
    app.press("id:acct-add-cancel")?;
    app.wait_for_gone("id:acct-add-card", super::GONE)?;

    // API key 账号：进 token 步。
    steps.step(&mut app, |page, _cx| {
        page.state.accounts[0].credential_kind = Some(CredentialKind::ApiKey);
    });
    app.right_click("id:acct-card-a")?;
    app.wait_for("id:account-context-menu-reauth")?;
    app.press("id:account-context-menu-reauth")?;
    app.wait_for("id:acct-add-token")?;
    Ok(())
}

/// 自动刷新菜单点一个间隔：保存到桥上再收菜单
/// （Kit 的 auto_refresh_option_click_saves_the_interval_through_the_bridge）。
#[test]
fn auto_refresh_option_click_saves_the_interval() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-auto-refresh-trigger")?;
    app.wait_for("id:acct-auto-refresh-panel")?;
    app.press("id:acct-auto-refresh-opt-off")?;
    app.wait_for_gone("id:acct-auto-refresh-panel", super::GONE)?;
    wait_for_call(&bridge, "save_auto_refresh:off");
    Ok(())
}

/// 拖动调序只动看得见的账号，被筛掉的留在原处
/// （照 Kit desktop_parity::drag_moves_visible_account_and_keeps_filtered_accounts 的
/// 断言；在列表视图拖行手柄——网格是三列，行式的拖动几何才说得上「越过下一行」）。
#[test]
fn drag_moves_visible_account_and_keeps_filtered_accounts() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened_in("list")?;
    // 全部不在服务，且 a 的创建时间晚于 b：默认排序（在役优先，再创建时间倒序）
    // 退回 a 在上、b 在下，「拖过下一行」的几何才成立。
    steps.step(&mut app, |page, _cx| {
        for row in &mut page.state.accounts {
            row.is_active = false;
        }
        page.state.accounts[0].created_at = 1_000;
        page.state.accounts.push(AccountView {
            id: "c".to_string(),
            agent: "codex".to_string(),
            display_name: "Unrelated".to_string(),
            ..Default::default()
        });
    });
    app.wait_for("id:acct-card-c")?;
    fixture::search(&mut app, "accou")?;
    app.wait_for_gone("id:acct-card-c", super::GONE)?;
    // 拖 a 的手柄越过 b 的行（再压半行，落点稳在 b 的行中）：松手后可见顺序换位。
    let from = rect(&app, "id:acct-grip-a");
    let to = rect(&app, "id:acct-grip-b");
    app.drag(
        "id:acct-grip-a",
        point(Points(0.0), Points(to.y - from.y + 28.0)),
        DragOptions::default(),
    )?;
    let order = super::read(&steps, &mut app, |page| {
        page.state
            .account_order
            .get("codex")
            .cloned()
            .unwrap_or_default()
    });
    assert_eq!(
        order.first().map(String::as_str),
        Some("b"),
        "b took the first visible slot: {order:?}"
    );
    assert_eq!(
        order.iter().position(|id| id == "a"),
        Some(1),
        "a landed in the second slot: {order:?}"
    );
    // 被筛掉的 c 还在原处（序列的末尾）。
    assert_eq!(
        order.last().map(String::as_str),
        Some("c"),
        "the filtered-out account moved: {order:?}"
    );
    Ok(())
}

/// 网格 / 紧凑视图里的拖动（Kit `desktop_parity::grid_drag_uses_translation_from_header_and_clamps_short_last_row`）：
/// a、b、c 同一排，d 在下一排；把手柄拖到最后一排（只剩两个的那一排）的末尾松手，a 落到序列
/// 最后。两种视图里额度正文都在卡片头那条线（卡顶下 34）下面：从它起手、往上挪一点再横着
/// 拖过 b、c，序列不动——拖动只认卡片头，判定按的是按下点，挪动之后的位置不算。
#[test]
fn a_grid_drag_from_the_header_lands_at_the_end_of_a_short_last_row() -> Result<(), String> {
    fn center(app: &nsh_testing::Headless, id: &str) -> Point<Points> {
        let r = rect(app, &format!("id:{id}"));
        point(Points(r.x + r.w / 2.0), Points(r.y + r.h / 2.0))
    }
    fn order(steps: &super::StepsRef, app: &mut nsh_testing::Headless) -> Vec<String> {
        super::read(steps, app, |page| {
            page.state
                .account_order
                .get("codex")
                .cloned()
                .unwrap_or_default()
        })
    }
    for mode in ["grid", "compact"] {
        let (steps, mut app, _bridge) = super::opened_in(mode)?;
        steps.step(&mut app, |page, _cx| {
            page.state.accounts = ["a", "b", "c", "d", "e"]
                .into_iter()
                .map(|id| AccountView {
                    id: id.into(),
                    agent: "codex".into(),
                    display_name: format!("{id}@example.org"),
                    ..Default::default()
                })
                .collect();
        });
        app.wait_for("id:acct-card-e")?;
        app.wait(std::time::Duration::from_millis(120))?;
        let grip = center(&app, "acct-grip-a");
        let across = center(&app, "acct-grip-c");
        let below = center(&app, "acct-grip-d");
        assert_eq!(grip.y, across.y, "{mode}: a and c share a row");
        assert!(below.y > grip.y, "{mode}: d sits on the next row");
        let before = order(&steps, &mut app);
        // 额度正文中心在卡片头那条线（34）下面 `under`。鼠标先挪上去（行容器在页面上的位置
        // 由鼠标移动报上来，按下点才换算得准），从它起手往上挪 30 再横着拖到 c 的槽位：挪动
        // 之后的位置在卡片头里，落点本是 c 的槽位——判定认的是按下点，不该起拖。
        let row = rect(&app, &format!("id:acct-{mode}-row-0"));
        let body = center(&app, "acct-quota-a");
        let under = body.y.0 - row.y;
        assert!(
            under > 34.0,
            "{mode}: the quota body sits under the head line, got {under}"
        );
        app.hover("id:acct-quota-a")?;
        app.drag(
            "id:acct-quota-a",
            point(Points(across.x.0 - body.x.0), Points(43.0 - under)),
            DragOptions::default(),
        )?;
        assert_eq!(
            order(&steps, &mut app),
            before,
            "{mode}: the quota body is not a drag handle"
        );
        app.drag(
            "id:acct-grip-a",
            point(Points(across.x.0 - grip.x.0), Points(below.y.0 - grip.y.0)),
            DragOptions::default(),
        )?;
        assert_eq!(
            order(&steps, &mut app),
            ["b", "c", "d", "e", "a"],
            "{mode}: a lands at the end of the short last row"
        );
    }
    Ok(())
}

/// agent 侧栏：点一行选中 agent，行上带名称和账号数（Kit 的
/// accounts_rail_view_rows_click_select；折叠的脸归壳的侧栏接线，见 `shell/tests_pages.rs`）。
#[test]
fn rail_rows_click_select() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.wait_for("id:rail-codex")?;
    app.wait_for("id:rail-name-codex")?;
    app.wait_for("id:rail-count-codex")?;
    app.press("id:rail-codex")?;
    app.wait_for("id:acct-card-a")?;
    Ok(())
}

/// 刷新全部跳过忙着的行（Kit 的 refresh_all_uses_provider_count_and_skips_busy_states）。
#[test]
fn refresh_all_skips_busy_rows() -> Result<(), String> {
    let (steps, mut app, bridge) = super::opened()?;
    // b 正在单独刷新：批量刷新不再碰它。
    steps.step(&mut app, |page, _cx| {
        page.state.refreshing_ids = vec!["b".to_string()];
    });
    app.press("id:acct-toolbar-refresh-all")?;
    app.wait_for_gone("id:acct-refresh-corner", super::GONE)?;
    wait_for_call(&bridge, "refresh:a");
    super::assert_not_called(&bridge, "refresh:b");
    Ok(())
}

/// 批量删除没有选中时不可按；确认后选中的行都删掉
/// （Kit 的 toolbar_batch_delete_needs_a_selection_and_leaves_the_tab_order_while_busy；
/// Tab 序部分是 Kit 的键盘导航，nsh 还没有，见报告的「有意没搬」）。
#[test]
fn batch_delete_needs_a_selection() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    assert!(
        app.screen().layout("id:acct-batch-delete")?.is_none(),
        "batch delete shows up without a selection"
    );
    app.press("id:acct-select-a")?;
    app.wait_for("id:acct-batch-delete")?;
    app.press("id:acct-batch-delete")?;
    app.wait_for("id:confirm-ok")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:acct-card-a", super::GONE)?;
    wait_for_call(&bridge, "remove:a");
    Ok(())
}

/// 面板（页面内挂载）的动作走同一批桥方法：备选行的切换、抽屉里的刷新
/// （Kit 的 quota_popover_refresh_and_switch_and_retry 的页面形态部分。面板行的右键菜单
/// 锚在被右键的那一行上、只画一份，见 `quota_popover_context_menu_targets_its_row_…`）。
#[test]
fn quota_popover_actions_reach_the_bridge() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    // 备选区默认收起：展开组再找备选行。
    app.press("id:quota-group-expand-codex")?;
    app.wait_for("id:quota-alt-a")?;
    // 抽屉标题行里的刷新（主账号的）：refresh:b。
    app.press("id:quota-refresh-expanded-b")?;
    wait_for_call(&bridge, "refresh:b");
    // 备选行的切换钮：activate:a（切换之后名册的形状会变，刷新断言放前面）。
    app.press("id:quota-switch-a")?;
    wait_for_call(&bridge, "activate:a");
    Ok(())
}

/// 面板的自动刷新菜单选项：页面内挂载时点了也走页面的桥保存
/// （Kit 的 quota_popover_auto_refresh_option_updates_the_scheduler_before_close
/// 的走桥半边；调度器本体的启停在 flows 的两条 auto_refresh 用例里钉）。
#[test]
fn quota_popover_auto_option_saves_the_interval_through_the_bridge() -> Result<(), String> {
    let (_steps, mut app, bridge) = super::opened()?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    app.press("id:quota-popover-auto-trigger")?;
    app.press("id:quota-popover-auto-opt-30000")?;
    wait_for_call(&bridge, "save_auto_refresh:30000");
    Ok(())
}

/// 右键「复制身份」：把邮箱放上剪贴板（无头引擎自己的剪贴板替身，不碰系统剪贴板）
/// （Kit 的 context_menu_copy_identity_copies_the_email）。
#[test]
fn context_menu_copy_identity_copies_the_email() -> Result<(), String> {
    let (_steps, mut app, _bridge) = super::opened()?;
    app.right_click("id:acct-card-b")?;
    app.wait_for("id:account-context-menu-copy-identity")?;
    app.press("id:account-context-menu-copy-identity")?;
    wait_clipboard(&mut app, "dev@example.com", "the identity goes to the clipboard")?;
    Ok(())
}

/// 速览窗的「全部刷新」把每个账号都刷一遍，工作台当前选的是哪个智能体不管；当前智能体
/// 不动（Kit 的 quota_refresh_all_includes_agents_outside_the_workbench_selection）。
#[test]
fn quota_popover_refresh_all_reaches_every_account_whatever_the_workbench_shows() -> Result<(), String> {
    let (steps, mut app, bridge) = super::page();
    let mut other = fixture::rich_account("other");
    other.agent = "kiro".to_string();
    let mut state = super::super::fake_bridge::base_state();
    state.accounts.push(other);
    state.agents.push(AgentRow {
        id: "kiro".to_string(),
        display_name: "Kiro".to_string(),
        ..Default::default()
    });
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-refresh-all")?;
    app.press("id:quota-popover-refresh-all")?;
    wait_for_call(&bridge, "refresh:other");
    let refreshes: Vec<String> = bridge
        .calls()
        .into_iter()
        .filter(|heard| heard.starts_with("refresh:"))
        .collect();
    assert_eq!(
        refreshes,
        ["refresh:a", "refresh:b", "refresh:other"]
            .map(String::from)
            .to_vec(),
        "refresh-all went somewhere else"
    );
    assert_eq!(
        super::read(&steps, &mut app, |page| page.state.selected.clone()),
        Some("codex".to_string()),
        "refresh-all moved the workbench selection"
    );
    Ok(())
}

/// 面板里还没纳管的身份那一行（`quota-untracked-…`）：点一下切到那个智能体的工作台、
/// 收起面板，不走桥（Kit 的 quota_popover_untracked_import_opens_the_agent 一节）。
#[test]
fn quota_popover_untracked_identity_opens_that_agent_in_the_workbench() -> Result<(), String> {
    let (steps, mut app, bridge) = super::page();
    let mut state = super::super::fake_bridge::base_state();
    state.accounts.clear();
    state.live.push(AgentLive {
        agent: "codex".to_string(),
        identity: Some("local@example.org".to_string()),
        ..Default::default()
    });
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-untracked-codex")?;
    app.press("id:quota-untracked-codex")?;
    app.wait_for_gone("id:quota-popover-panel", super::GONE)?;
    assert_eq!(
        super::read(&steps, &mut app, |page| page.state.selected.clone()),
        Some("codex".to_string())
    );
    assert!(bridge.calls().is_empty(), "importing touched the bridge");
    Ok(())
}

/// 面板里组卡上的抓握手柄：拖着调智能体的顺序，落下后转回页面落盘
/// （Kit 的 quota_popover_view 一节里 `quota-grip-codex` 可抓；账号页侧栏的同一条见
/// `rail::rail_grips_drag_to_reorder_and_a_press_alone_selects`）。
#[test]
fn quota_popover_group_grips_drag_to_reorder_the_agents() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let mut other = fixture::rich_account("other");
    other.agent = "kiro".to_string();
    let mut state = super::super::fake_bridge::base_state();
    state.accounts = vec![fixture::rich_account("a"), other];
    state.agents.push(AgentRow {
        id: "kiro".to_string(),
        display_name: "Kiro".to_string(),
        ..Default::default()
    });
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-grip-codex")?;
    app.wait_for("id:quota-grip-kiro")?;
    let codex = rect(&app, "id:quota-grip-codex");
    let kiro = rect(&app, "id:quota-grip-kiro");
    app.drag(
        "id:quota-grip-codex",
        point(
            px(0.0),
            px(kiro.y + kiro.h / 2.0 - (codex.y + codex.h / 2.0)),
        ),
        DragOptions::default(),
    )?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let order = super::read(&steps, &mut app, |page| {
            page.state
                .agents
                .iter()
                .map(|agent| agent.id.clone())
                .collect::<Vec<String>>()
        });
        if order == ["kiro", "codex"].map(String::from) {
            break;
        }
        if std::time::Instant::now() > deadline {
            return Err(format!("the group drag never reached the page: {order:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    Ok(())
}

/// 面板里备选行的抓握手柄：在组内调备选的先后，主账号留在头一个、组本身的先后不动，
/// 工作台的排序设置也不动；面板开着不关。拖组卡的头（不是手柄）照旧调组的先后，展开态
/// 跟着走（Kit 的 `tray_reorder_is_visible_before_close_and_keeps_the_workbench_sort` 与
/// `dragging_alternates_keeps_primary_and_never_reorders_parent`）。
#[test]
fn quota_popover_alternates_drag_inside_their_group_and_the_primary_stays_first() -> Result<(), String> {
    use crate::pages::accounts::filter::{AccountSortBy, SortDirection};

    let (steps, mut app, _bridge) = super::page();
    let account = |id: &str, agent: &str, active: bool| AccountView {
        id: id.to_string(),
        agent: agent.to_string(),
        display_name: format!("{id}@example.org"),
        is_active: active,
        ..Default::default()
    };
    let mut state = super::super::fake_bridge::base_state();
    state.agents = ["codex", "claude"]
        .map(|id| AgentRow {
            id: id.to_string(),
            display_name: id.to_string(),
            ..Default::default()
        })
        .to_vec();
    state.accounts = vec![
        account("a", "codex", true),
        account("b", "codex", false),
        account("c", "codex", false),
        account("d", "claude", false),
    ];
    state.sort_by = AccountSortBy::Quota;
    state.sort_dir = SortDirection::Asc;
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-group-expand-codex")?;
    app.press("id:quota-group-expand-codex")?;
    app.wait_for("id:quota-alt-grip-b")?;
    app.wait_for("id:quota-alt-grip-c")?;
    // 不先让鼠标挪过去：指针没报过行容器的位置时（手指、无头的拖动），组卡照样把这一下
    // 让给备选行。
    let b = rect(&app, "id:quota-alt-grip-b");
    let c = rect(&app, "id:quota-alt-grip-c");
    let by = point(
        px(0.0),
        px(c.y + c.h / 2.0 - (b.y + b.h / 2.0) + 2.0),
    );
    app.drag("id:quota-alt-grip-b", by, DragOptions::default())?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let (order, agents) = super::read(&steps, &mut app, |page| {
            (
                page.state
                    .account_order
                    .get("codex")
                    .cloned()
                    .unwrap_or_default(),
                page.state
                    .agents
                    .iter()
                    .map(|agent| agent.id.clone())
                    .collect::<Vec<String>>(),
            )
        });
        if order == ["a", "c", "b"].map(String::from).to_vec() {
            assert_eq!(
                agents,
                ["codex", "claude"].map(String::from).to_vec(),
                "dragging an alternate moved its group"
            );
            break;
        }
        if std::time::Instant::now() > deadline {
            return Err(format!("the alternate drag never reached the page: {order:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    assert!(
        app.screen()
            .layout("id:quota-popover-panel")?
            .is_some(),
        "the panel closed on the drop"
    );
    // 拖组卡的头（不是手柄）过一个组的身位：组跟着挪，展开态还在。
    app.wait(std::time::Duration::from_millis(600))?;
    app.hover("id:quota-group-expand-codex")?;
    let codex = rect(&app, "id:quota-group-codex");
    let claude = rect(&app, "id:quota-group-claude");
    app.drag(
        "id:quota-group-expand-codex",
        point(
            px(0.0),
            px(claude.y + claude.h / 2.0 - (codex.y + codex.h / 2.0) + 3.0),
        ),
        DragOptions::default(),
    )?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let (agents, sort_by, sort_dir, expanded) = super::read(&steps, &mut app, |page| {
            (
                page.state
                    .agents
                    .iter()
                    .map(|agent| agent.id.clone())
                    .collect::<Vec<String>>(),
                page.state.sort_by,
                page.state.sort_dir,
                page.quota_panel.as_ref().is_some_and(|panel| {
                    panel.read(|panel| panel.expanded.contains("codex"))
                }),
            )
        });
        if agents == ["claude", "codex"].map(String::from).to_vec() {
            assert_eq!(sort_by, AccountSortBy::Quota, "a drag reset the sort");
            assert_eq!(sort_dir, SortDirection::Asc);
            assert!(expanded, "the header drag collapsed the group");
            break;
        }
        if std::time::Instant::now() > deadline {
            return Err(format!("the header drag never moved the group: {agents:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    Ok(())
}

/// 按住组卡的额度正文往上拖：面板跟着滚，组不挪位（Kit 的
/// `drag_on_quota_body_scrolls_without_moving_groups`）——组卡只认头那一条起拖。
#[test]
fn dragging_the_quota_body_scrolls_the_panel_without_moving_groups() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::page();
    let ids = [
        "codex",
        "grok",
        "claude",
        "kiro",
        "opencode",
        "workbuddy",
        "devin",
        "zcode",
    ];
    let mut state = super::super::fake_bridge::base_state();
    state.agents = ids
        .iter()
        .map(|id| AgentRow {
            id: (*id).to_string(),
            display_name: (*id).to_string(),
            ..Default::default()
        })
        .collect();
    state.accounts = ids
        .iter()
        .map(|id| AccountView {
            id: (*id).to_string(),
            agent: (*id).to_string(),
            display_name: format!("{id}@example.org"),
            ..Default::default()
        })
        .collect();
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-well-grok")?;
    let before = rect(&app, "id:quota-group-grok");
    // 按在额度正文上（离组卡顶 37 pt，过了只认头那一条的 34 pt）：按下点要靠鼠标报上来的
    // 位置才换算得准，先让鼠标挪过去。
    app.hover("id:quota-well-grok")?;
    app.drag(
        "id:quota-well-grok",
        point(px(0.0), px(-68.0)),
        DragOptions::default(),
    )?;
    // 面板跟着指针上去。钉的是「正文上的拖动滚的是面板、组不挪位」，不钉死恰好 68：引擎慢的
    // 时候（2026-12-22 在 linux/amd64 容器里，单跑必现）内容只走了 58.29 pt，少的 9.71 pt 恰好
    // 是 68 的七分之一——像是认出拖动的那一下之前先走掉的一步；macOS 上每回都是 68。
    app.wait_until(
        "the panel scrolled up by the drag",
        std::time::Duration::from_secs(3),
        |screen| {
            screen
                .layout("id:quota-group-grok")
                .ok()
                .flatten()
                .is_some_and(|now| {
                    let scrolled = before.y - now.bounds.origin.y.0;
                    (58.0..=69.0).contains(&scrolled)
                })
        },
    )?;
    let agents = super::read(&steps, &mut app, |page| {
        page.state
            .agents
            .iter()
            .map(|agent| agent.id.clone())
            .collect::<Vec<String>>()
    });
    assert_eq!(
        agents,
        ids.map(String::from).to_vec(),
        "dragging the quota body moved a group"
    );
    assert!(
        app.screen().count("id:drag-hint")? == 0,
        "dragging the quota body started a drag"
    );
    Ok(())
}

/// 速览窗里的右键菜单认被右键的那一行：在役行的菜单没有「删除」，刷新中那一下不落到桥上、
/// 菜单也不收，「切换」对着在役行按了同样；点在组卡的展开钮上（菜单外面）收菜单。备选行的
/// 菜单落在备选行上：刷新就是刷它；「打开智能体」只切工作台、收面板，不走桥
/// （Kit 的 `tray_context_menu_uses_target_row_and_navigates_without_activating`）。
#[test]
fn quota_popover_context_menu_targets_its_row_and_open_agent_only_navigates() -> Result<(), String> {
    let (steps, mut app, bridge) = super::page();
    let mut state = super::super::fake_bridge::base_state();
    state.selected = Some("claude".to_string());
    // 两个备选才有抓握手柄（照 Kit 的夹具：a 在役，b、c 备选）。
    state.accounts.push(AccountView {
        id: "c".to_string(),
        agent: "codex".to_string(),
        display_name: "Account c".to_string(),
        ..Default::default()
    });
    fixture::seed_state(&steps, &mut app, state)?;
    app.press("id:acct-quota-popover-trigger")?;
    app.wait_for("id:quota-popover-panel")?;
    // 面板的状态是页面的快照：a 刷新中要经 sync_quota 推给挂载的面板。
    steps.step(&mut app, |page, cx| {
        page.state.refreshing_ids.push("a".to_string());
        page.sync_quota(cx);
    });
    app.wait_for("id:quota-group-codex")?;
    app.right_click("id:quota-group-codex")?;
    app.wait_for("id:account-context-menu-refresh")?;
    assert_eq!(
        app.screen().count("id:account-context-menu-delete")?,
        0,
        "the tray menu offers a delete"
    );
    // 禁用的条目不接点击（刷新中那一行的「刷新」、在役行的「切换」）。
    assert!(
        !crate::test_support::geom::takes_presses(&app, "id:account-context-menu-refresh"),
        "refresh takes presses while the row refreshes"
    );
    assert!(
        !crate::test_support::geom::takes_presses(&app, "id:account-context-menu-activate"),
        "switch takes presses on the active row"
    );
    assert!(
        app.screen()
            .layout("id:account-context-menu")?
            .is_some(),
        "the menu went away on its own"
    );
    assert!(
        bridge.calls().is_empty(),
        "the menu reached the bridge: {:?}",
        bridge.calls()
    );
    app.press("id:quota-group-expand-codex")?;
    app.wait_for_gone("id:account-context-menu", super::GONE)?;
    app.wait_for("id:quota-alt-grip-b")?;
    app.right_click("id:quota-alt-b")?;
    app.wait_for("id:account-context-menu-refresh")?;
    app.press("id:account-context-menu-refresh")?;
    wait_for_call(&bridge, "refresh:b");
    app.wait_for_gone("id:account-context-menu", super::GONE)?;
    app.right_click("id:quota-alt-b")?;
    app.wait_for("id:account-context-menu-open-agent")?;
    app.press("id:account-context-menu-open-agent")?;
    app.wait_for_gone("id:quota-popover-panel", super::GONE)?;
    assert_eq!(
        super::read(&steps, &mut app, |page| page.state.selected.clone()),
        Some("codex".to_string()),
        "open-agent did not switch the workbench"
    );
    assert_eq!(
        bridge.calls(),
        ["refresh:b"].map(String::from).to_vec(),
        "open-agent touched the bridge"
    );
    Ok(())
}

/// 取走这个页面的 pose 记录（记录是进程级的，按页面标识挑）。
fn take_poses_of(owner: usize) -> Vec<crate::chrome::reorder::LoggedPose> {
    crate::chrome::reorder::POSE_LOG
        .lock()
        .map(|mut log| {
            let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *log)
                .into_iter()
                .partition(|pose| pose.owner == owner);
            *log = rest;
            mine
        })
        .unwrap_or_default()
}

/// 账号列表的行很宽：浮起的行只横移 Kit 的那一下（最多 96 pt）、竖向跟手，用的框是行真实的框。
/// 2026-12-22 真机上渲染时读到的行框是空的，行多平移了一个行框中心（半行宽），整行飞出窗口右边。
#[test]
fn a_wide_list_row_lifts_beside_the_hand_not_a_half_width_further() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened_in("list")?;
    let owner = steps.step(&mut app, |_page, cx| crate::chrome::reorder::page_owner(cx));
    take_poses_of(owner);
    app.drag_and_hold(
        "text:Account a",
        point(Points(0.0), Points(140.0)),
        DragOptions::default(),
    )?;
    app.wait(std::time::Duration::from_millis(400))?;
    let poses = take_poses_of(owner);
    if crate::test_support::reduce_motion() {
        // 减少动态效果：行不跟手，没有位移可量。
        assert!(poses.is_empty(), "under reduce motion rows stay put mid-drag: {poses:?}");
        app.drop_held()?;
        return Ok(());
    }
    let lifted = poses
        .iter()
        .rfind(|pose| pose.id == "a" && pose.dragging)
        .ok_or_else(|| format!("a never asked for its pose: {poses:?}"))?;
    let real = rect(&app, "id:acct-card-a");
    assert!(
        (lifted.area.size.width.0 - real.w).abs() < 0.5 && lifted.area.size.width.0 > 500.0,
        "the pose must be asked with the card's real frame: {:?} vs {:?}",
        lifted.area,
        real
    );
    let dx = lifted.center.x.0 - lifted.area.center().x.0;
    let dy = lifted.center.y.0 - lifted.area.center().y.0;
    assert!(
        (dx - 96.0).abs() < 3.0,
        "a row wider than 417 pt lifts the full 96 pt, no further: {dx:.1}"
    );
    assert!(
        (dy - 140.0).abs() < 3.0,
        "the lifted row follows the hand straight down: {dy:.1}"
    );
    assert!(
        (0.85..=0.95).contains(&lifted.scale),
        "the lifted row shrinks to 0.9: {}",
        lifted.scale
    );
    app.drop_held()?;
    Ok(())
}

/// 网格里落位（会换行）：顺序一提交、新布局还没量的那一帧，按新顺序重排出来的框要和量出来的
/// 一致——不然行会先跳一下再滑回来。a、b、c 同一排，d、e 在下一排；a 拖到末尾。
#[test]
fn a_grid_row_glide_starts_from_frames_that_match_the_measured_layout() -> Result<(), String> {
    let (steps, mut app, _bridge) = super::opened_in("grid")?;
    let owner = steps.step(&mut app, |_page, cx| crate::chrome::reorder::page_owner(cx));
    steps.step(&mut app, |page, _cx| {
        page.state.accounts = ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(|id| AccountView {
                id: id.into(),
                agent: "codex".into(),
                display_name: format!("{id}@example.org"),
                ..Default::default()
            })
            .collect();
    });
    app.wait_for("id:acct-card-e")?;
    app.wait(std::time::Duration::from_millis(120))?;
    take_poses_of(owner);
    // a 的手柄拖到下一排、c 的那一列之外（照上面那条网格用例的几何）：a 落到末尾。
    let grip = rect(&app, "id:acct-grip-a");
    let across = rect(&app, "id:acct-grip-c");
    let below = rect(&app, "id:acct-grip-d");
    app.drag(
        "id:acct-grip-a",
        point(
            Points(across.x + across.w / 2.0 - (grip.x + grip.w / 2.0)),
            Points(below.y + below.h / 2.0 - (grip.y + grip.h / 2.0)),
        ),
        DragOptions::default(),
    )?;
    app.wait(std::time::Duration::from_millis(600))?;
    let order = super::read(&steps, &mut app, |page| {
        page.state
            .account_order
            .get("codex")
            .cloned()
            .unwrap_or_default()
    });
    assert_eq!(order, ["b", "c", "d", "e", "a"], "a lands at the end");
    let poses = take_poses_of(owner);
    if crate::test_support::reduce_motion() {
        // 减少动态效果：松手直接就位，不滑。
        assert!(poses.is_empty(), "under reduce motion rows land in place: {poses:?}");
        return Ok(());
    }
    assert!(
        poses.iter().any(|pose| pose.relayouting),
        "the first landing frame comes before the new layout is measured: {poses:?}"
    );
    for id in ["a", "b", "c", "d", "e"] {
        let path: Vec<_> = poses.iter().filter(|pose| pose.id == id && !pose.dragging).collect();
        assert!(!path.is_empty(), "{id} never landed: {poses:?}");
        let first = path[0];
        let last = path[path.len() - 1];
        assert!(
            first.relayouting && !last.relayouting,
            "{id}: the glide starts before the layout and goes on after: {path:?}"
        );
        let (dx, dy) = (
            first.area.origin.x.0 - last.area.origin.x.0,
            first.area.origin.y.0 - last.area.origin.y.0,
        );
        assert!(
            dx.abs() < 0.5 && dy.abs() < 0.5,
            "{id}: the frame predicted for the unmeasured frame must match the measured one: {dx:.2}, {dy:.2}"
        );
        let real = rect(&app, &format!("id:acct-card-{id}"));
        assert!(
            (last.area.size.width.0 - real.w).abs() < 0.5
                && (last.area.size.height.0 - real.h).abs() < 0.5,
            "{id}: the glide ends on a frame the card's size: {:?} vs {:?}",
            last.area,
            real
        );
    }
    Ok(())
}
