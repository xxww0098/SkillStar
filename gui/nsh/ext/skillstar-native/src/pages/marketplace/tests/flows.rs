//! 页面流程：详情装载与重试、scope 同步、翻译补齐、卸载确认和装/卸接桥。
//!
//! 全部用同步假桥（[`super::super::bridge::dispatch`] 当场跑），回包落列用桥上的
//! 调用记录（`Arc`，测试线程直接读得到）轮询；画出来的东西走无头驱动。

use std::sync::{Arc, atomic::Ordering};

use nsh_core::prelude::*;
use nsh_testing::Headless;

use std::rc::Rc;

use super::{install, install_publisher, market_open, market_open_clocked, publisher_open};
use crate::{
    events::ShellEvent,
    nav::PageId,
    pages::marketplace::{
        MarketplacePage, PublisherPage,
        detail_state::{DetailPhase, SkillDetails},
        fake_bridge::{FakeBridge, detail_payload, skill_fixture, skill_state},
        publisher::read_side::{PublisherRepoRow, PublisherState},
        read_side::ReadSideState,
        types::{MarketSkill, MarketTabId, SnapshotErrorInfo, SnapshotStatusTag},
    },
    test_support::{Post, Steps},
};

pub(super) fn steps_and_market() -> (Arc<Steps<MarketplacePage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = market_open(&steps);
    (steps, app)
}

/// 手动时钟的窗口：防抖、回填这类 `run_for` 推进的计时器只在它上面走。
fn steps_and_market_clocked() -> (Arc<Steps<MarketplacePage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = market_open_clocked(&steps);
    (steps, app)
}

pub(super) fn steps_and_publisher() -> (Arc<Steps<PublisherPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = publisher_open(&steps);
    (steps, app)
}

/// 等到桥上的同步记录长成想要的样子（同步桥的回包落在引擎线程，记录在 `Arc` 里）。
fn until_sync(
    steps: &Arc<Steps<MarketplacePage>>,
    app: &mut Headless,
    log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    what: &str,
    expected: Vec<String>,
) {
    steps.until(app, what, move |page| {
        let _ = page;
        (*log.lock().unwrap() == expected).then_some(())
    });
}

fn is_ready_with(page: &MarketplacePage, summary: &str) -> bool {
    matches!(&page.detail().phase, DetailPhase::Ready(d) if d.summary.as_deref() == Some(summary))
}

/// 卡点开详情：详情读走的是详情装载器（不先同步 scope），回包直接落列。
#[test]
fn card_click_loads_detail_through_the_detail_loader() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    bridge
        .detail_queue
        .lock()
        .unwrap()
        .push_back(Ok(detail_payload("fresh", Some("full summary"))));
    let detail_calls = bridge.detail_calls.clone();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });

    app.press("id:mk-card-a").unwrap();
    steps.until(&mut app, "the detail landed", |page| {
        (matches!(page.detail().phase, DetailPhase::Ready(_))).then_some(())
    });
    assert_eq!(
        *detail_calls.lock().unwrap(),
        [("src".to_owned(), "a".to_owned())]
    );
    assert!(bridge.sync_calls.lock().unwrap().is_empty());
}

/// 详情载荷是 stale：先同步一次详情 scope，再按新鲜载荷重读；只同步一次。
#[test]
fn stale_detail_payload_syncs_the_detail_scope_once_then_rereads() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    {
        let mut queue = bridge.detail_queue.lock().unwrap();
        queue.push_back(Ok(detail_payload("stale", Some("stale summary"))));
        queue.push_back(Ok(detail_payload("fresh", Some("fresh summary"))));
    }
    let scopes = bridge.sync_calls.clone();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });

    app.press("id:mk-card-a").unwrap();
    steps.until(&mut app, "the fresh reread landed", |page| {
        is_ready_with(page, "fresh summary").then_some(())
    });
    assert_eq!(*scopes.lock().unwrap(), ["skill_detail:src/a"]);
    assert_eq!(
        bridge.detail_calls.lock().unwrap().len(),
        2,
        "the detail was read twice (stale then fresh)"
    );
}

/// 详情读失败：亮出失败态；点重试走同一装载器并同步一次，新鲜载荷落列。
#[test]
fn detail_failure_then_retry_rereads_through_the_loader_and_syncs() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    {
        let mut queue = bridge.detail_queue.lock().unwrap();
        queue.push_back(Err("boom".to_owned()));
        queue.push_back(Ok(detail_payload("fresh", Some("retried summary"))));
    }
    let scopes = bridge.sync_calls.clone();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });

    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-retry").unwrap();
    steps.step(&mut app, move |page, _cx| {
        assert!(
            matches!(&page.detail().phase, DetailPhase::Failed(error) if error == "boom"),
            "the failure message is recorded"
        );
    });

    app.press("id:mk-detail-retry").unwrap();
    steps.until(&mut app, "the retried detail landed", |page| {
        is_ready_with(page, "retried summary").then_some(())
    });
    assert_eq!(*scopes.lock().unwrap(), ["skill_detail:src/a"]);
    assert_eq!(bridge.detail_calls.lock().unwrap().len(), 2);
}

/// 刷新按当前层选 scope（leaderboard / search_seed），成功就地重读并亮出闪示。
#[test]
fn refresh_uses_the_current_scope_sync_then_reloads() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().started = true;
            install(page, step_bridge);
            page.set_active(true, cx);
        }
    });
    let scopes = bridge.sync_calls.clone();

    app.press("id:mk-refresh").unwrap();
    steps.until(&mut app, "the leaderboard sync finished", |page| {
        (page.state().synced_flash && !page.state().refreshing).then_some(())
    });
    assert_eq!(*scopes.lock().unwrap(), ["leaderboard_all"]);

    steps.step(&mut app, move |page, _cx| {
        page.state_mut().tab = MarketTabId::Hot;
        page.state_mut().query = "query".into();
    });
    app.press("id:mk-refresh").unwrap();
    steps.until(&mut app, "the search seed sync finished", |page| {
        (page.state().synced_flash && !page.state().refreshing).then_some(())
    });
    assert_eq!(
        *scopes.lock().unwrap(),
        ["leaderboard_all", "search_seed:query"]
    );
}

/// 空态的同步按钮和横幅重试都按当前层选 scope。
#[test]
fn empty_sync_and_banner_retry_use_the_current_scope_sync() {
    // 空态页的 mk-empty-sync。
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    let scopes = bridge.sync_calls.clone();
    steps.step(&mut app, move |page, cx| {
        page.state_mut().loading = false;
        page.state_mut().snapshot_status = SnapshotStatusTag::Miss;
        install(page, bridge.clone());
        page.set_active(true, cx);
    });
    app.press("id:mk-empty-sync").unwrap();
    until_sync(&steps, &mut app, scopes.clone(), "the empty sync finished", vec!["leaderboard_all".to_owned()]);
    drop(app);

    // 出错页的横幅重试。
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    let scopes = bridge.sync_calls.clone();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, _cx| {
            page.state_mut().snapshot_error = Some(SnapshotErrorInfo {
                kind: SnapshotStatusTag::RemoteError,
                scope: "s".into(),
                detail: "boom".into(),
            });
            install(page, step_bridge);
        }
    });
    app.press("id:mk-banner-retry").unwrap();
    steps.until(&mut app, "the banner retry finished", move |page| {
        (page.state().snapshot_error.is_none() && *scopes.lock().unwrap() == ["leaderboard_all"])
            .then_some(())
    });
}

/// 详情的翻译按钮：写选择、按显示文本排一次补译，回包落列后亮译文。
#[test]
fn translation_button_writes_choice_and_fills_description() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    bridge.needs.store(true, Ordering::SeqCst);
    *bridge.fill_done.lock().unwrap() = Some("你好".to_owned());
    bridge
        .detail_queue
        .lock()
        .unwrap()
        .push_back(Ok(detail_payload("fresh", None)));
    let fills = bridge.fill_calls.clone();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });

    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-translate").unwrap();
    app.press("id:mk-detail-translate").unwrap();
    steps.until(&mut app, "the fill landed", move |_| {
        (!fills.lock().unwrap().is_empty()).then_some(())
    });
    app.wait_for("id:mk-drawer-translation").unwrap();

    assert_eq!(
        *bridge.set_choice_calls.lock().unwrap(),
        [("a".to_owned(), true)]
    );
    assert_eq!(*bridge.fill_calls.lock().unwrap(), [vec!["hello".to_owned()]]);
}

/// 补译失败：亮重试入口；点它走同一条 fill 路径（选择已写、不重写）。
#[test]
fn translation_retry_after_failed_fill_uses_the_real_fill_path() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    bridge.needs.store(true, Ordering::SeqCst);
    bridge.fill_error.store(true, Ordering::SeqCst);
    *bridge.fill_done.lock().unwrap() = Some("你好".to_owned());
    bridge
        .detail_queue
        .lock()
        .unwrap()
        .push_back(Ok(detail_payload("fresh", None)));
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });

    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-translate").unwrap();
    app.press("id:mk-detail-translate").unwrap();
    app.wait_for("id:mk-translate-retry").unwrap();
    assert_eq!(bridge.fill_calls.lock().unwrap().len(), 1);

    bridge.fill_error.store(false, Ordering::SeqCst);
    app.press("id:mk-translate-retry").unwrap();
    app.wait_for("id:mk-drawer-translation").unwrap();
    assert_eq!(bridge.fill_calls.lock().unwrap().len(), 2);
    assert_eq!(
        bridge.set_choice_calls.lock().unwrap().last(),
        Some(&("a".to_owned(), true))
    );
}

/// 发布者页的同步按钮按当前层选 scope；未启动装载时成功后不真读域。
#[test]
fn publisher_sync_button_syncs_the_current_publisher_scope() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, _cx| {
            page.state_mut().publisher_name = Some("Me".into());
            page.state_mut().repos = vec![PublisherRepoRow {
                repo: "repo".into(),
                source: "src".into(),
                ..Default::default()
            }];
            install_publisher(page, step_bridge);
        }
    });
    let scopes = bridge.sync_calls.clone();

    app.press("id:pd-sync-btn").unwrap();
    steps.until(&mut app, "the publisher sync finished", |page| {
        (page.state().refreshed_flash && !page.state().refreshing).then_some(())
    });
    assert_eq!(*scopes.lock().unwrap(), ["publisher_repos:me"]);
    assert!(
        bridge.loader_calls.lock().unwrap().is_empty(),
        "an unstarted page does not reload from the domain"
    );
}

/// 发布者页同步失败：横幅展开详情，重试同一仓库 scope，成功后错误退场。
#[test]
fn publisher_failure_expands_details_and_retries_the_same_repo() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    bridge.set_sync_error(Some("offline"));
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, _cx| {
            page.state_mut().publisher_name = Some("Owner".into());
            page.state_mut().active_repo = Some("owner/repo".into());
            install_publisher(page, step_bridge);
        }
    });
    let scopes = bridge.sync_calls.clone();

    app.press("id:pd-sync-btn").unwrap();
    app.wait_for("id:pd-error").unwrap();
    assert!(
        app.screen().layout("id:pd-banner-detail").unwrap().is_none(),
        "the detail is collapsed until toggled"
    );
    app.press("id:pd-banner-detail-toggle").unwrap();
    app.wait_for("id:pd-banner-detail").unwrap();

    bridge.set_sync_error(None);
    app.press("id:pd-banner-retry").unwrap();
    steps.until(&mut app, "the error retired after a successful retry", |page| {
        page.state().snapshot_error.is_none().then_some(())
    });
    assert_eq!(
        *scopes.lock().unwrap(),
        ["repo_skills:owner/repo", "repo_skills:owner/repo"]
    );
}

/// 卸载确认卡：取消和 Esc 都不动技能，「确定」才卸；确认卡只开一次。
/// 壳层确认卡的「确定」走 `cx.in_page` 归页面生命周期（历史上曾丢任务），照常从无头驱动
/// 按 `id:confirm-ok` 测。
#[test]
fn uninstall_confirms_once_and_cancel_keeps_the_skill() {
    for action in ["escape", "confirm-cancel", "confirm-ok"] {
        let (steps, mut app) = steps_and_market();
        let bridge = FakeBridge::default();
        steps.step(&mut app, {
            let step_bridge = bridge.clone();
            move |page, _cx| {
                let skill = MarketSkill {
                    name: "report".into(),
                    source: Some("owner/tools".into()),
                    installed: true,
                    ..Default::default()
                };
                page.state_mut().skills = vec![skill.clone()];
                page.state_mut().loaded_skills = vec![skill];
                install(page, step_bridge);
            }
        });

        app.press("id:mk-act-report").unwrap();
        app.wait_for("id:confirm-ok").unwrap();
        // 确认卡的两枚按钮同尺寸（88×28，Kit 壳层同款）、间距 8、组合居中在窗口里。
        {
            let cancel = app.screen().layout("id:confirm-cancel").unwrap().expect("cancel on screen").bounds;
            let ok = app.screen().layout("id:confirm-ok").unwrap().expect("ok on screen").bounds;
            let width = crate::test_support::WINDOW.width.0;
            assert_eq!(cancel.size.width.0, 88.0, "cancel is 88 wide");
            assert_eq!(cancel.size.height.0, 28.0, "cancel is 28 tall");
            assert_eq!(ok.size.width.0, cancel.size.width.0, "ok matches cancel's size");
            assert_eq!(ok.size.height.0, cancel.size.height.0);
            assert_eq!(ok.origin.x.0 - (cancel.origin.x.0 + cancel.size.width.0), 8.0, "8px apart");
            let combo_center = (ok.origin.x.0 + ok.size.width.0 + cancel.origin.x.0) / 2.0;
            assert!(
                (combo_center - width / 2.0).abs() <= 1.0,
                "the button pair is centred: {combo_center} vs {width}"
            );
        }
        if action == "escape" {
            app.press_keys(&["escape"]).unwrap();
        } else {
            app.press(&format!("id:{action}")).unwrap();
        }
        app.wait_for_gone("id:confirm-ok", std::time::Duration::from_secs(5))
            .unwrap();
        let uninstalls = bridge.uninstall_calls.clone();
        steps.until(&mut app, "the uninstall outcome settled", move |page| {
            let installed = page.state().skills[0].installed;
            ((installed == (action != "confirm-ok")) && (installed == uninstalls.lock().unwrap().is_empty()))
                .then_some(())
        });
        drop(app);
        if action == "confirm-ok" {
            assert_eq!(
                *bridge.uninstall_calls.lock().unwrap(),
                [("owner/tools".to_owned(), "report".to_owned())]
            );
        } else {
            assert!(bridge.uninstall_calls.lock().unwrap().is_empty());
        }
        drop(bridge);
        drop(steps);
    }
}

/// 详情列的安装按钮接真桥：装的是 source；卡上的按钮优先 git_url 且不开详情。
#[test]
fn install_actions_call_the_bridge_and_mark_installed() {
    // 详情列的安装按钮。
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state(skill_fixture());
            install(page, step_bridge);
            cx.notify();
        }
    });
    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-install-a").unwrap();
    app.press("id:mk-detail-install-a").unwrap();
    let installs = bridge.install_calls.clone();
    steps.until(&mut app, "the drawer install landed", move |page| {
        (page.state().skills[0].installed && !installs.lock().unwrap().is_empty()).then_some(())
    });
    assert_eq!(
        *bridge.install_calls.lock().unwrap(),
        [("src".to_owned(), "a".to_owned())]
    );
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state().loaded_skills[0].installed);
        assert!(!page.state().busy.contains("a"));
    });
    drop(app);

    // 卡上的按钮：有 git_url 装 git_url，且不打开详情。
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            let skill = MarketSkill {
                name: "example".into(),
                source: Some("owner/repo".into()),
                git_url: "https://github.com/owner/repo.git".into(),
                ..Default::default()
            };
            *page.state_mut() = skill_state(skill);
            install(page, step_bridge);
        
        cx.notify();
    }
    });
    app.press("id:mk-act-example").unwrap();
    let installs = bridge.install_calls.clone();
    steps.until(&mut app, "the card install landed", move |page| {
        (page.state().skills[0].installed && page.state().selected.is_none()
            && !installs.lock().unwrap().is_empty())
        .then_some(())
    });
    assert_eq!(
        *bridge.install_calls.lock().unwrap(),
        [(
            "https://github.com/owner/repo.git".to_owned(),
            "example".to_owned()
        )]
    );
}

/// 官方发布者卡下钻：typed channel 一响，发布者页打开那位发布者并请壳切过去。
#[test]
fn select_publisher_channel_drills_into_the_publisher() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            install_publisher(page, step_bridge);
            cx.notify();
        }
    });

    static SELECTED: Post<PageId> = Post::new();
    let receiver = SELECTED.open();
    // 壳在壳事件里接 SelectPage（shell.rs 的 set_current_page）；测试照接。
    steps.step(&mut app, move |_page, _cx| {
        // 订阅守卫是 Copy：不用钉住，丢弃不会取消订阅。
        let _ = crate::events::subscribe_shell_event(Rc::new(
            move |event: &ShellEvent| {
                if let ShellEvent::SelectPage(page) = event {
                    SELECTED.send(*page);
                }
            },
        ));
    });
    // 发布排到这一步的更新轮之后：下钻的处理器要再进页面，当场发布会撞借用。
    steps.step(&mut app, move |_page, cx| {
        let cx = cx.clone();
        cx.spawn_with(move |_| async move {
            crate::events::publish_select_publisher(crate::events::PublisherRef {
                id: "owner".into(),
                name: "owner".into(),
            });
        });
    });
    steps.until(&mut app, "the publisher opened", |page| {
        (page.state().publisher_name.as_deref() == Some("owner")).then_some(())
    });
    assert_eq!(Post::next(&receiver, "the shell was asked to switch"), PageId::PublisherDetail);
}

/// 发布者详情页的首读和仓库下钻都走这一页的桥：桥给什么回包，清单 / 技能就是什么；桥没
/// 接线就写快照错误、清单空着。原先这两处读直接调 real_data（首读里要初始化市集快照），
/// 测试里下钻一位发布者就真去读盘、出网。
#[test]
fn a_publishers_reads_come_from_its_bridge() {
    let (steps, mut app) = steps_and_publisher();
    let bridge = FakeBridge::default();
    *bridge.publisher_state.lock().unwrap() = Some(PublisherState {
        repos: vec![PublisherRepoRow {
            repo: "owner/one".into(),
            source: "owner/one".into(),
            skill_count: 2.0,
            ..Default::default()
        }],
        ..Default::default()
    });
    *bridge.repo_state.lock().unwrap() = Some(PublisherState {
        skills: vec![MarketSkill {
            name: "s".into(),
            source: Some("owner/one".into()),
            ..Default::default()
        }],
        ..Default::default()
    });
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            install_publisher(page, step_bridge);
            page.open_publisher("owner", true, cx);
        }
    });
    steps.until(&mut app, "the repo list landed", |page| {
        (!page.state().repos.is_empty()).then_some(())
    });
    assert_eq!(*bridge.publisher_calls.lock().unwrap(), ["owner".to_owned()]);
    steps.step(&mut app, |page, cx| page.open_repo("owner/one", cx));
    steps.until(&mut app, "the repo's skills landed", |page| {
        (!page.state().skills.is_empty()).then_some(())
    });
    assert_eq!(*bridge.repo_calls.lock().unwrap(), ["owner/one".to_owned()]);

    // 桥没接线（默认的假桥）：写快照错误，清单空着，不去读真数据。
    let (steps, mut app) = steps_and_publisher();
    steps.step(&mut app, |page, cx| {
        install_publisher(page, FakeBridge::default());
        page.open_publisher("owner", true, cx);
    });
    steps.step(&mut app, |page, _cx| {
        assert!(page.state().repos.is_empty());
        assert_eq!(
            page.state().snapshot_error.as_deref(),
            Some("publisher bridge is not wired")
        );
    });
}

/// 技能装完（SkillsChanged）：市场页清缓存重读（假装载器接到调用）。
#[test]
fn skills_changed_reloads_market_through_the_loader() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().started = true;
            install(page, step_bridge);
            page.set_active(true, cx);
        }
    });
    let loaders = bridge.loader_calls.clone();
    assert!(loaders.lock().unwrap().is_empty());
    // 发布排到这一步的更新轮之后：订阅方要再进页面，当场发布会撞借用。
    steps.step(&mut app, move |_page, cx| {
        let cx = cx.clone();
        cx.spawn_with(move |_| async move {
            crate::events::publish_shell_event(ShellEvent::SkillsChanged);
        });
    });
    steps.until(&mut app, "the market page reloaded", move |_| {
        (!loaders.lock().unwrap().is_empty()).then_some(())
    });
}

/// 打字触发去抖重读：非空查询 200ms 后按 (tab, query) 装载一次。
#[test]
fn typing_searches_reload_after_the_debounce() {
    let (steps, mut app) = steps_and_market_clocked();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().started = true;
            install(page, step_bridge);
            page.set_active(true, cx);
        }
    });

    app.type_text("id:mk-search-editor", "beta").unwrap();
    steps.until(&mut app, "the query is in the state", |page| {
        (page.state().query == "beta").then_some(())
    });
    app.run_for(std::time::Duration::from_millis(260)).unwrap();
    let loaders = bridge.loader_calls.clone();
    steps.until(&mut app, "the debounced reload ran", move |_| {
        (!loaders.lock().unwrap().is_empty()).then_some(())
    });
    assert_eq!(
        *bridge.loader_calls.lock().unwrap(),
        [(MarketTabId::All, "beta".to_owned())]
    );
}

/// 搜索识别出安装命令：直连横幅亮出来，「前往导入安装」把原命令交给壳；
/// 换查询 / 换 tab 都收起直连横幅。
#[test]
fn direct_source_banner_forwards_the_original_command() {
    let (steps, mut app) = steps_and_market();
    let bridge = FakeBridge::default();
    let input = "npx skills add northwind-lab/toolbox --skill workflow-guide";
    static FORWARDED: Post<(String, bool)> = Post::new();
    let receiver = FORWARDED.open();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, _cx| {
            install(page, step_bridge);
            // 订阅守卫是 Copy：不用钉住，丢弃不会取消订阅。
            let _ = crate::events::subscribe_shell_event(Rc::new(
                move |event: &ShellEvent| {
                    if let ShellEvent::RequestImportSource(request) = event {
                        FORWARDED.send((request.input.clone(), request.auto_scan));
                    }
                },
            ));
            page.state_mut().started = true;
            page.state_mut().on_search_input(input);
        }
    });
    app.wait_for("id:mk-direct-source-banner").unwrap();
    app.press("id:mk-direct-source-import").unwrap();
    assert_eq!(
        Post::next(&receiver, "the command was forwarded"),
        (input.to_owned(), true)
    );
    steps.step(&mut app, move |page, _cx| {
        assert!(page.state().direct_source.is_some());
        page.state_mut().on_search_input("different");
        assert!(page.state().direct_source.is_none());
        page.state_mut().on_search_input(input);
        page.state_mut().select_tab(MarketTabId::Official);
        assert!(page.state().direct_source.is_none());
    });
}

/// 同步快照成功后 8 秒没有新活就补一次重读（后台补全只认原页面当时的查询）。
#[test]
fn after_a_sync_the_backfill_reloads_the_same_page_once() {
    let (steps, mut app) = steps_and_market_clocked();
    let bridge = FakeBridge::default();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            page.state_mut().started = true;
            install(page, step_bridge);
            page.set_active(true, cx);
        }
    });
    app.press("id:mk-refresh").unwrap();
    steps.until(&mut app, "the sync finished", |page| {
        (!page.state().refreshing).then_some(())
    });
    // 同步桥下刷新后的就地重读当场落地（异步桥上它晚一点到，但同样恰好一次）。
    let loaders = bridge.loader_calls.clone();
    let loaders_seen = loaders.clone();
    steps.until(&mut app, "the post-sync reload ran", move |_| {
        (!loaders_seen.lock().unwrap().is_empty()).then_some(())
    });
    assert_eq!(loaders.lock().unwrap().len(), 1);
    app.run_for(std::time::Duration::from_millis(8_200)).unwrap();
    let loaders2 = loaders.clone();
    steps.until(&mut app, "the backfill reload ran", move |_| {
        (loaders2.lock().unwrap().len() >= 2).then_some(())
    });
    assert_eq!(loaders.lock().unwrap().len(), 2, "the backfill reloaded once");
}

/// 看不见的卡不排队、看得见的卡 24ms 后批量补译：批次收在 2..=20，跳过已缓存与明确不要的。
#[test]
fn visible_cards_queue_uncached_descriptions_once_and_skip_hidden_rows() {
    let (steps, mut app) = steps_and_market_clocked();
    let bridge = FakeBridge::default();
    bridge
        .descriptions_enabled
        .store(true, Ordering::SeqCst);
    bridge.needs.store(true, Ordering::SeqCst);
    *bridge.fill_done.lock().unwrap() = Some("翻译".to_owned());
    bridge
        .lookups
        .lock()
        .unwrap()
        .insert("description 2".to_owned(), "已有译文".to_owned());
    bridge
        .description_choices
        .lock()
        .unwrap()
        .insert("item-3".to_owned(), false);
    let skills = (0..90)
        .map(|i| MarketSkill {
            name: format!("item-{i}"),
            description: format!("description {}", if i == 1 { 0 } else { i }),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    steps.step(&mut app, {
        let step_bridge = bridge.clone();
        move |page, cx| {
            *page.state_mut() = skill_state_vec(skills);
            install(page, step_bridge);
            cx.notify();
        }
    });

    // 落定窗口里可能连着几批（首帧测量逐轮稳定，最后几张卡会晚一批入队——nsh 的
    // 格子内容只建一次，看见才入队）；不变式是：每张可见卡恰好入队一次、批次收在
    // 2..=20、缓存 / 明确不要 / 屏外的卡一张都不进。
    app.run_for(std::time::Duration::from_millis(300)).unwrap();
    let calls = bridge.fill_calls.lock().unwrap().clone();
    assert!(!calls.is_empty(), "the visible cards queued a batch");
    for batch in &calls {
        // 落定的最后一轮可能只剩一张卡单独成批（上批收走后它才可见），下限给 1。
        assert!(
            (1..=20).contains(&batch.len()),
            "the batch holds the visible cards: {batch:?}"
        );
    }
    let queued: Vec<&String> = calls.iter().flatten().collect();
    let mut unique = queued.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        queued.len(),
        unique.len(),
        "each visible card is queued exactly once: {queued:?}"
    );
    assert!(
        unique.iter().any(|s| s.as_str() == "description 0"),
        "item-1's description is queued"
    );
    for skipped in [2, 3, 89] {
        assert!(
            !unique.iter().any(|s| s.as_str() == format!("description {skipped}")),
            "cached, declined and off-screen rows are skipped: {skipped}"
        );
    }

    // 滚下去：新可见的卡再排批，与滚之前的不相交。
    let before = unique.iter().cloned().collect::<std::collections::BTreeSet<_>>();
    let settled_batches = bridge.fill_calls.lock().unwrap().len();
    app.wheel("id:mk-scroll", point(Points(0.0), Points(900.0))).unwrap();
    app.catch_up();
    app.run_for(std::time::Duration::from_millis(300)).unwrap();
    let calls = bridge.fill_calls.lock().unwrap().clone();
    let later = &calls[settled_batches..];
    assert!(
        !later.is_empty(),
        "newly visible cards queue another batch"
    );
    assert!(
        later.iter().flatten().all(|s| !before.contains(s)),
        "the later batches hold only newly visible cards: {later:?}"
    );
}

/// 详情摘要就绪时给详情列一个 `SkillDetails`（几条用例共用）。
fn ready_details(summary: &str) -> SkillDetails {
    SkillDetails {
        summary: Some(summary.to_owned()),
        ..Default::default()
    }
}

/// 90 张卡的夹具状态。
fn skill_state_vec(skills: Vec<MarketSkill>) -> ReadSideState {
    ReadSideState {
        loading: false,
        skills: skills.clone(),
        loaded_skills: skills,
        ..Default::default()
    }
}

/// 没有桥时详情装不进来：phase 停在 Loading（几条视图用例的前置）。
#[test]
fn detail_without_a_bridge_stays_loading_until_the_payload_is_poured_in() {
    let (steps, mut app) = steps_and_market();
    steps.step(&mut app, move |page, cx| {
        *page.state_mut() = skill_state(skill_fixture());
    
    cx.notify();
    });
    app.press("id:mk-card-a").unwrap();
    app.wait_for("id:mk-detail-loading").unwrap();
    app.wait_for("id:mk-detail-pulse-1").unwrap();
    app.wait_for("id:mk-detail-pulse-3").unwrap();
    steps.step(&mut app, move |page, cx| {
        assert!(matches!(page.detail().phase, DetailPhase::Loading));
        assert_eq!(
            page.detail().current.as_ref().map(|c| c.name.as_str()),
            Some("a")
        );
        // 直接倒一份载荷进去（Kit 的测试同款做法），验证 Ready 后的渲染。
        page.detail_mut().phase = DetailPhase::Ready(ready_details("sum"));
        cx.notify();
    });
    app.wait_for("id:mk-detail-description").unwrap();
}

