//! 监控页签的接线补条（Kit monitor.rs）：回到页签复用读数与 20 秒循环的单实例、清空
//! 记录的确认卡、路由保存后的 4 秒复查（定时器驱动）、写库中的二次按压被忽略、快捷
//! 路由钮最多列 6 台。定时器用例跑在暂停的手动时钟上（[`super::timed_open`]），时间只
//! 随 `fast_forward` 走。

use std::time::Duration;
use std::sync::Arc;

use super::{
    flows::{calls, calls_page, page_with, timed_page_with, until_call, Gate},
    server,
};
use crate::{
    pages::mcp::{
        fake_bridge::FakeBridge,
        state_filters::McpTab,
        types::{McpActivity, McpRouterStatus, McpTransport},
    },
};

fn twenty_seconds() -> Duration {
    Duration::from_millis(20_000)
}

/// 元素在屏上：有布局、没被藏、没被裁。
fn on_screen(app: &nsh_testing::Headless, selector: &str) -> bool {
    app.screen()
        .layout(selector)
        .expect("layout query works")
        .is_some_and(|view| !view.hidden && !view.clipped)
}

/// 元素没在树上（过滤掉的视图根本不建；普通视图不回收，不会假阴性）。
fn absent(app: &nsh_testing::Headless, selector: &str) -> bool {
    app.screen()
        .layout(selector)
        .expect("layout query works")
        .is_none()
}

/// 回到监控页签：读数复用（缺什么补什么，不重读），20 秒循环只有一个在跑，离开停、
/// 回来重起也不叠加（Kit 的 returning_to_monitor_reuses_activity）。循环要页面在前台
/// 才起（壳激活时置位），时钟是暂停的手动钟，20 秒靠 `fast_forward` 走。
#[test]
fn returning_to_the_calls_tab_reuses_the_activity() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = timed_page_with(bridge, |page, cx| {
        page.set_page_active(true, cx);
    });
    // 激活先补一次路由状态（activity 只在监控页签且缺时才读）。
    until_call(&steps, &mut app, &probe, "activation read the router", |calls| {
        calls == vec!["router_status".to_owned()]
    });
    app.press("id:mcp-tab-calls")?;
    until_call(&steps, &mut app, &probe, "the first visit read the activity", |calls| {
        calls == vec![
            "router_status".to_owned(),
            "calls_activity:24h".to_owned(),
        ]
    });
    steps.until(&mut app, "the first read landed", |page| {
        (page.state.calls.activity.is_some() && page.state.calls.router_status.is_some())
            .then_some(())
    });

    // 切走再回来：activity 与路由状态都在，什么都不读。
    app.press("id:mcp-tab-managed")?;
    app.press("id:mcp-tab-calls")?;
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        let after = calls(&owned);
        assert_eq!(
            after,
            vec![
                "router_status".to_owned(),
                "calls_activity:24h".to_owned(),
            ],
            "回到页签不重读"
        );
        let _ = page;
    });

    // 20 秒循环恰好在读：只有第一次进入起的那个循环在跑。
    app.fast_forward(twenty_seconds())?;
    until_call(&steps, &mut app, &probe, "the loop read once more", |calls| {
        calls.iter().filter(|c| *c == "calls_activity:24h").count() == 2
            && calls.iter().filter(|c| *c == "router_status").count() == 2
    });

    // 离开停循环、回来重起一个：再走 20 秒还是各多一笔，不是两笔。
    app.press("id:mcp-tab-managed")?;
    app.press("id:mcp-tab-calls")?;
    app.fast_forward(twenty_seconds())?;
    until_call(&steps, &mut app, &probe, "the restarted loop reads alone", |calls| {
        calls.iter().filter(|c| *c == "calls_activity:24h").count() == 3
            && calls.iter().filter(|c| *c == "router_status").count() == 3
    });
    Ok(())
}

/// 清空调用记录要点确认卡：取消不调桥，确认才清并重读当前周期
/// （Kit 的 clear_requires_confirmation）。
#[test]
fn clearing_the_calls_requires_confirmation() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, |page, cx| {
        // 读数都铺上：进页签不补读，调用串从零数起。
        page.state.tab = McpTab::Calls;
        page.state.calls.activity = Some(McpActivity::default());
        page.state.calls.router_status = Some(Default::default());
        cx.notify();
    });
    app.press("id:mcp-calls-clear")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-cancel")?;
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        let after = calls(&owned);
        assert!(
            after.is_empty(),
            "取消不动桥：{:?}",
            after
        );
        let _ = page;
    });

    app.press("id:mcp-calls-clear")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    until_call(&steps, &mut app, &probe, "the clear ran and re-read", |calls| {
        calls == vec!["calls_clear".to_owned(), "calls_activity:24h".to_owned()]
    });
    Ok(())
}

/// 路由保存成功后 4 秒复查一次：3999ms 不读、到点恰好读一笔；再保存一次只有最新那次
/// 的复查在跑（Kit 的 rechecks_only_latest_save，定时器驱动的那条路）。
#[test]
fn the_router_settle_recheck_runs_four_seconds_after_the_save() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let probe = bridge.clone();
    let (steps, mut app) = timed_page_with(bridge, |page, cx| {
        page.state.tab = McpTab::Calls;
        page.state.calls.router_status = Some(Default::default());
        cx.notify();
    });
    app.press("id:mcp-calls-toggle")?;
    until_call(&steps, &mut app, &probe, "the save went through", |calls| {
        calls.starts_with(&[
            "set_router_config:true:None".to_owned(),
            "calls_activity:24h".to_owned(),
        ])
    });
    steps.until(&mut app, "the save landed and freed the busy gate", |page| {
        (page.state.calls.router_status.as_ref().is_some_and(|s| s.enabled)
            && !page.state.calls.router_busy)
            .then_some(())
    });

    // 3999ms：复查还没到点，桥上没有新调用。
    app.fast_forward(Duration::from_millis(3_999))?;
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(calls(&owned).len(), 2, "4 秒未到不复查");
        let _ = page;
    });
    // 第 4000ms：恰好补一笔 router_status。
    app.fast_forward(Duration::from_millis(1))?;
    until_call(&steps, &mut app, &probe, "the settle recheck ran", |calls| {
        calls == vec![
            "set_router_config:true:None".to_owned(),
            "calls_activity:24h".to_owned(),
            "router_status".to_owned(),
        ]
    });

    // 第二次保存（改端口）：只有它的复查在跑，第一轮的已经跑过。
    steps.step(&mut app, |page, cx| {
        page.state.calls_port_open = true;
        page.state.calls_port_text = "28100".into();
        cx.notify();
    });
    app.press("id:mcp-calls-port-apply")?;
    until_call(&steps, &mut app, &probe, "the port save went through", |calls| {
        calls
            == vec![
                "set_router_config:true:None".to_owned(),
                "calls_activity:24h".to_owned(),
                "router_status".to_owned(),
                "set_router_config:true:Some(28100)".to_owned(),
                "calls_activity:24h".to_owned(),
            ]
    });
    steps.until(&mut app, "the port save landed", |page| {
        (!page.state.calls.router_busy).then_some(())
    });
    app.fast_forward(Duration::from_millis(3_999))?;
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(calls(&owned).len(), 5, "第二轮复查未到点");
        let _ = page;
    });
    app.fast_forward(Duration::from_millis(1))?;
    until_call(&steps, &mut app, &probe, "only the latest save rechecks", |calls| {
        calls.last().map(String::as_str) == Some("router_status") && calls.len() == 6
    });
    Ok(())
}

/// 路由写库挂起时开关不接点击：第一次按压从界面点出去，写库中的第二次按压到不了桥，
/// 闸门放行后开关恢复（Kit 的 ignores_double_click）。
#[test]
fn a_second_press_while_the_router_write_is_busy_is_ignored() -> Result<(), String> {
    let mut bridge = FakeBridge::default();
    let gate = Gate::new();
    let hold = gate.clone();
    bridge.on_write = Some(Arc::new(move |_name| hold.wait()));
    let probe = bridge.clone();
    let (steps, mut app) = calls_page(bridge);
    app.press("id:mcp-calls-toggle")?;
    steps.until(&mut app, "the write is in flight", |page| {
        page.state.calls.router_busy.then_some(())
    });
    // busy 中开关不接点击（busy 时视图根本不挂按压），桥上也只有第一笔。
    assert!(
        !crate::test_support::geom::takes_presses(&app, "id:mcp-calls-toggle"),
        "写库中的开关不接点击"
    );
    let owned = probe.clone();
    steps.step(&mut app, move |page, _cx| {
        let snapshot = calls(&owned);
        assert_eq!(
            snapshot,
            vec!["set_router_config:true:None".to_owned()],
            "busy 中不会发出第二笔"
        );
        let _ = page;
    });
    gate.release();
    steps.until(&mut app, "the write landed and freed the switch", |page| {
        (page.state.calls.router_status.as_ref().is_some_and(|s| s.enabled)
            && !page.state.calls.router_busy)
            .then_some(())
    });
    // 解除后开关恢复可按：再按写关。
    assert!(
        crate::test_support::geom::takes_presses(&app, "id:mcp-calls-toggle"),
        "busy 解除后开关恢复"
    );
    app.press("id:mcp-calls-toggle")?;
    until_call(&steps, &mut app, &probe, "the second write went through", |calls| {
        calls
            == vec![
                "set_router_config:true:None".to_owned(),
                "calls_activity:24h".to_owned(),
                "set_router_config:false:None".to_owned(),
                "calls_activity:24h".to_owned(),
            ]
    });
    Ok(())
}

/// 空态的快捷路由钮最多列 6 台（暂停的、sse 的不列，第 7 台截掉），「全部路由」照旧把
/// 每台兼容的都写上（Kit 的 quick_buttons_are_bounded）。
#[test]
fn the_quick_route_chips_list_at_most_six_servers() -> Result<(), String> {
    let bridge = FakeBridge::default();
    let mut sse = server("sse", false);
    sse.transport = McpTransport::Sse;
    let probe = bridge.clone();
    let (steps, mut app) = page_with(bridge, move |page, cx| {
        page.state.tab = McpTab::Calls;
        let mut rows = vec![server("paused", true)];
        rows.push(server("srv-0", false));
        rows.push(sse);
        for index in 1..7 {
            rows.push(server(&format!("srv-{index}"), false));
        }
        page.state.servers = rows;
        page.state.calls.router_status = Some(McpRouterStatus {
            enabled: true,
            running: true,
            ..Default::default()
        });
        page.state.calls.activity = Some(McpActivity::default());
        cx.notify();
    });
    app.wait_for("id:mcp-calls-empty")?;
    assert!(on_screen(&app, "id:mcp-calls-quick-route-srv-5"), "第六台在列");
    assert!(absent(&app, "id:mcp-calls-quick-route-srv-6"), "第七台截掉");
    assert!(absent(&app, "id:mcp-calls-quick-route-paused"), "暂停的不列");
    assert!(absent(&app, "id:mcp-calls-quick-route-sse"), "sse 的不列");
    app.press("id:mcp-calls-route-all")?;
    until_call(
        &steps,
        &mut app,
        &probe,
        "every compatible server was routed",
        |calls| {
            calls
                == vec!["save_servers:srv-0,srv-1,srv-2,srv-3,srv-4,srv-5,srv-6:Replace".to_owned()]
        },
    );
    Ok(())
}
