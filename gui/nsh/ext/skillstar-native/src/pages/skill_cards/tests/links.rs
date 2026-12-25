//! 点出来的接线：卡面上的 agent 槽位、抽屉里的开关和「全部链接」、挂着的链接没收回来时
//! 抽屉关不掉。迁自原 Kit 的集成测试 `skill_cards_wiring.rs` 和
//! `skill_cards_page.rs` 里点卡片 / 抽屉的那几条搬来——点击必须真的打给桥，不是只改本地状态。

use std::{
    sync::{
        Arc, Mutex,
        atomic::Ordering,
    },
    time::Duration,
};

use super::{GONE, calls, counting_hook, deck_links, gate_first, opened, reinstall};
use crate::{
    pages::skill_cards::fake_bridge::{FakeBridge, Gate},
    test_support::geom::{rect, takes_presses, visible},
};

/// 装上记调用日志的桥：之后桥收到的每笔写入都记在 `log` 里。
fn logged(bridge: &FakeBridge, log: &Arc<Mutex<Vec<String>>>) -> FakeBridge {
    let mut handle = bridge.clone();
    handle.on_write = Some(counting_hook(log));
    handle
}

/// 卡面上的槽位点了：桥收到这一笔，回包成功后链接留下（alpha 本来链着 codex，翻成没链）。
#[test]
fn a_rail_slot_click_reaches_the_bridge_and_the_link_flips() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let handle = logged(&bridge, &log);
    steps.step(&mut app, move |page, _cx| reinstall(page, handle));
    steps.step(&mut app, |page, _cx| {
        assert_eq!(deck_links(page, "alpha"), ["codex".to_string()]);
    });

    app.press("id:deck-rail-alpha-codex")?;
    steps.until(&mut app, "the rail toggle settles", |page| {
        page.state().link_pending.is_empty().then_some(())
    });
    steps.step(&mut app, move |page, _cx| {
        assert_eq!(calls(&log, "toggle"), 1, "the bridge was asked once");
        assert!(
            deck_links(page, "alpha").is_empty(),
            "the successful toggle leaves the agent unlinked"
        );
    });
    Ok(())
}

/// 桥回包出错：乐观翻过去的链接滚回原样。
#[test]
fn a_failed_rail_toggle_rolls_back() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let handle = bridge.clone();
    *handle.toggle_error.lock().expect("the fake errors lock") = Some("link failed".into());
    steps.step(&mut app, |page, _cx| reinstall(page, handle));

    app.press("id:deck-rail-alpha-codex")?;
    steps.until(&mut app, "the failed toggle settles", |page| {
        (!page.state().link_pending.contains("alpha:codex")).then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            deck_links(page, "alpha"),
            ["codex".to_string()],
            "a failed bridge call rolls the flip back"
        );
        assert!(page.state().link_pending.is_empty());
    });
    Ok(())
}

/// 链接还在飞：抽屉的关闭按钮和页脚的「分享」不接点击；回包落地之后才关得了。
#[test]
fn the_drawer_stays_open_while_a_link_is_in_flight() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let (gate, release) = Gate::new();
    let (on_write, toggle_asked) = gate_first("toggle", gate);
    let mut handle = bridge.clone();
    handle.on_write = Some(on_write);
    steps.step(&mut app, |page, _cx| reinstall(page, handle));

    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-drawer-toggle-alpha-codex")?;
    app.press("id:deck-drawer-toggle-alpha-codex")?;
    let asked = toggle_asked.clone();
    steps.until(&mut app, "the toggle is asked for", move |_| {
        asked.load(Ordering::SeqCst).then_some(())
    });
    steps.until(&mut app, "the toggle is in flight", |page| {
        page.state()
            .link_pending
            .contains("alpha:codex")
            .then_some(())
    });
    assert!(
        !takes_presses(&app, "id:close-deck-detail-drawer"),
        "the close button takes no presses while a link is pending"
    );
    assert!(
        !takes_presses(&app, "id:deck-drawer-share"),
        "the drawer's share button takes no presses while a link is pending"
    );
    assert!(visible(&app, "id:deck-detail-drawer"));

    release.send(()).expect("the toggle gate was still waiting");
    steps.until(&mut app, "the toggle settles", |page| {
        page.state().link_pending.is_empty().then_some(())
    });
    app.wait(Duration::from_millis(100))?;
    assert!(takes_presses(&app, "id:deck-drawer-share"));
    app.wait(Duration::from_millis(100))?;
    assert!(takes_presses(&app, "id:close-deck-detail-drawer"));
    app.press("id:close-deck-detail-drawer")?;
    app.wait_for_gone("id:deck-detail-drawer", GONE)?;
    Ok(())
}

/// 抽屉里的「全部链接」打给桥，补读后整组链上；抽屉里「更多操作」的菜单朝上开；删除
/// 先确认，取消什么也不动、抽屉还开着。
#[test]
fn link_all_reaches_the_bridge_and_a_cancelled_delete_keeps_the_drawer() -> Result<(), String> {
    let (steps, mut app, bridge) = opened()?;
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let deletes = bridge.deletes.clone();
    let handle = logged(&bridge, &log);
    steps.step(&mut app, move |page, _cx| reinstall(page, handle));

    app.press("id:deck-card-alpha")?;
    app.wait_for("id:deck-drawer-link-all")?;
    app.press("id:deck-drawer-link-all")?;
    steps.until(&mut app, "link-all settles", |page| {
        page.state().row_busy.is_none().then_some(())
    });
    steps.step(&mut app, {
        let log = log.clone();
        move |page, _cx| {
            assert_eq!(calls(&log, "link-all"), 1);
            assert_eq!(deck_links(page, "alpha"), ["codex".to_string()]);
        }
    });

    app.press("id:deck-drawer-more")?;
    app.wait_for("id:deck-menu-delete-alpha")?;
    let menu = rect(&app, "id:deck-menu-delete-alpha");
    let more = rect(&app, "id:deck-drawer-more");
    assert!(
        menu.bottom() <= more.y + 0.6,
        "the drawer's menu opens upward: {menu:?} {more:?}"
    );
    app.press("id:deck-menu-delete-alpha")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-cancel")?;
    app.wait_for_gone("id:confirm", GONE)?;
    steps.step(&mut app, move |_page, _cx| {
        assert!(deletes.lock().expect("the fake deletes lock").is_empty());
    });
    assert!(visible(&app, "id:deck-detail-drawer"));
    Ok(())
}
