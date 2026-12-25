//! 页面自己订阅的跨页事件：翻译配置变了（`TranslationPrefsChanged`）把译文、排队和缓存
//! 全丢；智能体注册表变了（`AgentsChanged`）当一次「技能库变了」重读。夹具（`tests.rs`
//! 的两个 Harness）照产品入口接同一份订阅（`host::subscribe_skills_changed` /
//! `host::subscribe_publisher_channel`）。

use std::sync::Arc;

use nsh_testing::Headless;

use super::{flows::{steps_and_market, steps_and_publisher}, install, install_publisher};
use crate::{
    events::ShellEvent,
    pages::marketplace::fake_bridge::FakeBridge,
    test_support::Steps,
};

/// 在这一步的更新轮之后发一条壳事件：订阅方要再进页面，当场发布会撞借用。
fn publish_later<P: 'static>(steps: &Arc<Steps<P>>, app: &mut Headless, event: ShellEvent) {
    steps.step(app, move |_page, cx| {
        let cx = cx.clone();
        cx.spawn_with(move |_| async move {
            crate::events::publish_shell_event(event);
        });
    });
}

fn market_on_air(steps: &Arc<Steps<crate::pages::marketplace::MarketplacePage>>, app: &mut Headless) -> FakeBridge {
    let bridge = FakeBridge::default();
    steps.step(app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().started = true;
            install(page, step_bridge);
            page.set_active(true, cx);
        }
    });
    bridge
}

/// 翻译配置变了（设置里换接口 / 模型 / 密钥、拨开关）：卡面的逐卡选译和译文缓存全丢，
/// 排队按新的一代重来（Kit 的壳盯着设置页的 `translation_revision` 调 `reset_translations`）。
#[test]
fn a_translation_change_drops_the_translated_cards() {
    let (steps, mut app) = steps_and_market();
    let _bridge = market_on_air(&steps, &mut app);
    let before = steps.step(&mut app, |page, cx| {
        page.cards.choices.insert("alpha".into(), false);
        page.cards.queue.cache.insert("alpha".into(), "阿尔法".into());
        cx.notify();
        page.cards.queue.prefs_epoch
    });
    publish_later(&steps, &mut app, ShellEvent::TranslationPrefsChanged);
    let after = steps.until(&mut app, "the translations were dropped", |page| {
        (page.cards.choices.is_empty() && page.cards.queue.cache.is_empty())
            .then_some(page.cards.queue.prefs_epoch)
    });
    assert_eq!(after, before + 1, "the queue moves on an epoch: old replies are dropped");
}

/// 智能体注册表变了（设置里增删 / 启停）：和「技能库变了」一样清缓存重读——卡面的
/// 「装在哪」跟着变（Kit 的壳处理完注册表变化再发一次 `SkillsChanged`）。
#[test]
fn an_agents_change_reloads_the_market_like_a_skills_change() {
    let (steps, mut app) = steps_and_market();
    let bridge = market_on_air(&steps, &mut app);
    let loaders = bridge.loader_calls.clone();
    assert!(loaders.lock().unwrap().is_empty());
    publish_later(&steps, &mut app, ShellEvent::AgentsChanged);
    steps.until(&mut app, "the market page reloaded", move |_| {
        (!loaders.lock().unwrap().is_empty()).then_some(())
    });
}

/// 发布者详情页同样：翻译配置变了，下钻板面的译文跟着丢。
#[test]
fn a_translation_change_drops_the_publisher_board_translations() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            install_publisher(page, step_bridge);
            cx.notify();
        }
    });
    steps.step(&mut app, |page, _cx| {
        page.board.update(|board| board.cards.choices.insert("alpha".into(), false));
    });
    publish_later(&steps, &mut app, ShellEvent::TranslationPrefsChanged);
    steps.until(&mut app, "the board dropped its translated cards", |page| {
        page.board
            .read(|board| board.cards.choices.is_empty())
            .then_some(())
    });
}
