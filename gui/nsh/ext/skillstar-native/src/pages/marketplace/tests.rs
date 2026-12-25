//! 市场页和发布者详情页的测试：流程（[`flows`]）和画出来的东西（[`view`]）。
//!
//! 页面跑在无头引擎的线程上：流程测试经 [`crate::test_support::Steps`] 在页面上走一步、
//! 读页面里的字段；点击、打字、滚动照常走无头驱动；域工作由 [`super::fake_bridge::FakeBridge`]
//! 假扮（同步桥当场跑，域数据一律不真读）。

mod events;
mod flows;
mod pairing;
mod view;

use std::rc::Rc;
use std::sync::Arc;

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{
    MarketplacePage, PublisherPage,
    detail_state::{SkillDetailPayload, SkillDetails},
    fake_bridge::FakeBridge,
    host::{self, MarketplaceHost, PublisherHost},
    publisher::read_side::{PublisherRepoRow, PublisherState},
    read_side::ReadSideState,
    types::{MarketSkill, PublisherRecord},
};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 壳的测试用（`shell/tests_pages.rs`）：市场页带着两张卡和一位官方发布者建出来，装同步
/// 假桥、不发起首次读取（`started` 关着，之后的重读也直接返回——没有后台读数来冲掉它）。
/// 点开一张卡，详情经假桥回来，带一份很长的 skill-md（壳里量阅读器占满整窗）。在引擎
/// 线程上调；页面状态只能从界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    let page = Cx::live(MarketplacePage {
        jobs: host::shared_jobs(),
        ..Default::default()
    });
    page.update(|page| {
        let skill = |name: &str| MarketSkill {
            name: name.into(),
            source: Some("src".into()),
            description: "desc".into(),
            git_url: "https://github.com/demo/toolbox".into(),
            ..Default::default()
        };
        let bridge = FakeBridge::default();
        bridge
            .detail_queue
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .extend((0..8).map(|_| long_md_detail()));
        install(page, bridge);
        *page.state_mut() = ReadSideState {
            loading: false,
            skills: vec![skill("a"), skill("b")],
            loaded_skills: vec![skill("a"), skill("b")],
            publishers: vec![PublisherRecord {
                name: "nvidia".into(),
                repo: "nvidia/skills".into(),
                repo_count: 3.0,
                skill_count: 12.0,
                url: "https://github.com/nvidia/skills".into(),
            }],
            ..Default::default()
        };
    });
    host::subscribe_skills_changed(&page);
    Rc::new(MarketplaceHost::with(page))
}

/// 一份带 60 段 skill-md 的详情载荷。
fn long_md_detail() -> Result<SkillDetailPayload, String> {
    Ok(SkillDetailPayload {
        data: SkillDetails {
            summary: Some("desc".into()),
            readme: Some("## Section\n\nBody\n\n".repeat(60)),
            ..Default::default()
        },
        snapshot_status: "fresh".into(),
        ..Default::default()
    })
}

/// 壳的测试用：发布者详情页装着假桥建出来，下钻时的首读回一份空的仓库清单（经假桥答，
/// 不读真数据）。在引擎线程上调。
pub(crate) fn fake_publisher_host() -> Rc<dyn PageHost> {
    fake_publisher_host_with(PublisherState::default())
}

/// 同上，下钻时的首读回 `first_read`。
pub(crate) fn fake_publisher_host_with(first_read: PublisherState) -> Rc<dyn PageHost> {
    let page = Cx::live(PublisherPage::default());
    PublisherPage::attach_board(&page);
    page.update(|page| {
        let bridge = FakeBridge::default();
        *bridge
            .publisher_state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(first_read);
        install_publisher(page, bridge);
    });
    host::subscribe_publisher_channel(&page);
    Rc::new(PublisherHost::with(page))
}

/// 壳的用例里给发布者页的首读：`nvidia` 名下一个仓库。
pub(crate) fn one_repo_state() -> PublisherState {
    PublisherState {
        repos: vec![PublisherRepoRow {
            repo: "nvidia/skills".into(),
            source: "nvidia/skills".into(),
            skill_count: 12.0,
            installs_label: "1.2k".into(),
            installs: 1200.0,
        }],
        ..Default::default()
    }
}

/// 一个只装着市场页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<MarketplacePage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(MarketplacePage::default());
    steps.listen(&page);
    // 壳挂页时接的跨页事件（SkillsChanged 重读），夹具里照接。
    host::subscribe_skills_changed(&page);
    let host = MarketplaceHost::with(page);
    test_support::window(move || {
        // 确认卡是壳自己挂的层（`dialog::layer`）；夹具里照挂一份。
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .child(crate::dialog::layer(move || crate::i18n::Locale::En))
            .into_element()
    })
}

/// 一个只装着发布者详情页的窗口：下钻板面在组件体里接成子状态。
#[component]
fn PublisherHarness(props: WithSteps<PublisherPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(PublisherPage::default());
    PublisherPage::attach_board(&page);
    steps.listen(&page);
    // 壳挂页时接的跨页事件（SELECT_PUBLISHER 下钻、SkillsChanged 刷安装态），夹具里照接。
    host::subscribe_publisher_channel(&page);
    let host = PublisherHost::with(page);
    test_support::window(move || {
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .into_element()
    })
}

fn market_open(steps: &Arc<Steps<MarketplacePage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 手动时钟的窗口：要 `run_for` 推进计时器（防抖、骨架延时、回填）的测试用。
fn market_open_clocked(steps: &Arc<Steps<MarketplacePage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop_manual(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

fn publisher_open(steps: &Arc<Steps<PublisherPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<PublisherHarness>(move || WithSteps(steps.clone())))
}

/// 手动时钟的发布者窗口：要 `run_for` 推进计时器的测试用。
fn publisher_open_clocked(steps: &Arc<Steps<PublisherPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop_manual(Root::new::<PublisherHarness>(move || WithSteps(steps.clone())))
}

/// 装上假桥，记下页面所在的线程（worker 路径的每一步都不许落回这个线程）。
fn install(page: &mut MarketplacePage, bridge: FakeBridge) {
    page.set_bridge(Rc::new(bridge));
}

/// 给发布者页和它挂着的下钻板面都装上假桥。
fn install_publisher(page: &mut PublisherPage, bridge: FakeBridge) {
    let bridge = Rc::new(bridge);
    page.set_bridge(bridge.clone());
    page.board.update(|board| board.set_bridge(bridge));
}
