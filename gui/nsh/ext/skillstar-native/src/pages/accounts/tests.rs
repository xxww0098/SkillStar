//! 账号页的测试：画出来的脸（[`view`]）、量出来的几何（[`layout`]）、弹窗与菜单里的
//! 交互（[`dialogs`]）、域流程的轮换（[`flows`]）和点出来的接线（[`wiring`]）。
//!
//! 页面跑在无头引擎的线程上：流程经 [`crate::test_support::Steps`] 在页面上走一步、
//! 读页面里的字段；点击、右键、悬停、拖动照常走无头引擎；域调用由
//! [`super::fake_bridge::FakeBridge`] 假扮（带 worker，和真桥同一条 `dispatch` 路）。
//!
//! 对账基线是原 Kit 账号页名下的 118 条用例（含 toolbar_keyboard 的账号
//! 5 条与 tooltip 的 3 条；桌面级的跨壳用例归壳接线阶段）。逐条去处见移植报告。

mod dialogs;
mod flows;
mod fixture;
mod layout;
mod rail;
mod view;
mod wiring;

use std::{rc::Rc, sync::Arc};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{fake_bridge::FakeBridge, host::AccountsHost, state::AccountsState, view::AccountsPage};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着账号页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<AccountsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(AccountsPage::default());
    steps.listen(&page);
    let host = AccountsHost::with(page.clone());
    // 确认卡（reset_card）画在壳根挂的弹窗层里：夹具照壳同款挂上。
    let dialog_page = page.clone();
    // 放到后台的批量刷新是壳画在右上角的角卡：照壳的任务卡栏摆，跟着页面重画。
    let cards_page = page.clone();
    // agent 侧栏（壳把它画在页面旁边；夹具照壳同款摆，侧栏的用例从这里点）。
    // 包在页面自己的视图里：页面一改就跟着重画（window 闭包只跑一次）。
    let rail_page = page.clone();
    test_support::window(move || {
        let locale_page = dialog_page.clone();
        let cards_page = cards_page.clone();
        let rail_page = rail_page.clone();
        view()
            .flex()
            .flex_row()
            .size_full()
            .child(rail_page.view(|page, cx| {
                // 照壳的侧栏：agent 栏的行容器放在 `sidebar-accounts-slot` 这一个滚动容器里。
                let agents = page.state.agents.clone();
                let selected = page.state.selected.clone();
                let counts = super::rail::account_counts(&page.state.accounts);
                crate::chrome::scroller()
                    .test_id("sidebar-accounts-slot")
                    .h_full()
                    .min_h(px(0.0))
                    .child(super::rail::rail(&agents, selected.as_deref(), &counts, false, cx))
                    .into_element()
            }))
            .child(
                view()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(host.view())
                    .child(host.layer_view())
                    .child(crate::dialog::layer(move || locale_page.read(|page| page.locale)))
                    .child(cards_page.view(move |_page, cx| {
                        view()
                            .absolute()
                            .right(px(12.0))
                            .top(px(crate::layout::TOOLBAR_H + 12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .w(px(320.0))
                            .children(AccountsHost::with(cx.clone()).corner_cards())
                    })),
            )
            .into_element()
    })
}

pub(super) type StepsRef = Arc<Steps<AccountsPage>>;

/// 等一样东西消失最多给这么久（批量刷新、加载骨架都有桥上的真实耗时）。
pub(super) const GONE: std::time::Duration = std::time::Duration::from_secs(5);

/// 空页面 + 一份假桥，还没注入任何账号。
pub(super) fn page_with(bridge: FakeBridge) -> (StepsRef, Headless, FakeBridge) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_page(steps.clone());
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| install(page, bridge)
    });
    (steps, app, bridge)
}

/// 空页面 + 一份默认假桥（快照注入用 [`fixture::seed`] / [`fixture::seed_state`]）。
pub(super) fn page() -> (StepsRef, Headless, FakeBridge) {
    page_with(FakeBridge::default())
}

/// 打开一个只装账号页的窗口（装桥另走 [`install`]）。
pub(super) fn open_page(steps: StepsRef) -> Headless {
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 打开一个手动时钟的窗口（调度器快进与 tooltip 延时用例用；`fast_forward` 与
/// `wait` 只在手动时钟上推时间）。
pub(super) fn open_manual_sized(steps: StepsRef, width: f32, height: f32) -> Headless {
    nsh_testing::Headless::start(nsh_engine::EngineConfig {
        viewport: nsh_core::geometry::Size::new(
            nsh_core::geometry::Points(width),
            nsh_core::geometry::Points(height),
        ),
        environment: nsh_engine::Environment {
            os: nsh_engine::Os::MacOs,
            idiom: nsh_core::platform::Idiom::Desktop,
            color_scheme: nsh_engine::ColorScheme::Dark,
            ..nsh_engine::Environment::default()
        },
        clock: nsh_core::time::Clock::manual(std::time::SystemTime::now()),
        ..nsh_engine::EngineConfig::new(Root::new::<Harness>(move || WithSteps(steps.clone())))
    })
    .unwrap_or_else(|error| panic!("the headless engine did not start: {error}"))
}

/// [`open_manual_sized`] 的主窗尺寸版。
pub(super) fn open_manual(steps: StepsRef) -> Headless {
    open_manual_sized(steps, 1286.0, 800.0)
}

/// 装上假桥并记下页面所在的线程（桥的 worker 上做的每一步都不许落回这个线程）。
pub(super) fn install(page: &mut AccountsPage, bridge: FakeBridge) {
    page.bridge = Some(Rc::new(bridge));
}

/// 注入状态后等两张卡画出来（默认的网格视图）。
pub(super) fn opened() -> Result<(StepsRef, Headless, FakeBridge), String> {
    let (steps, mut app, bridge) = page();
    fixture::seed(&steps, &mut app)?;
    app.wait_for("id:acct-card-a")?;
    app.wait_for("id:acct-card-b")?;
    Ok((steps, app, bridge))
}

/// [`opened`] 的手动时钟版：到点自己收的条（分享长截图的说明条、「已复制」）只按用例推的时间
/// 走。系统时钟下慢的运行器上真实时间比用例跑得快，条在读数之前就自己收了。
pub(super) fn opened_manual() -> Result<(StepsRef, Headless, FakeBridge), String> {
    let bridge = FakeBridge::default();
    let steps = Arc::new(Steps::new("step"));
    let mut app = open_manual(steps.clone());
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| install(page, bridge)
    });
    fixture::seed(&steps, &mut app)?;
    app.wait_for("id:acct-card-a")?;
    app.wait_for("id:acct-card-b")?;
    Ok((steps, app, bridge))
}

/// [`opened`] 的线程化桥版：批量刷新真的在阻塞线程上飞（默认假桥不带 worker，
/// 域调用在引擎线程上同步跑完，角卡根本没有「在飞」的窗口）。
pub(super) fn opened_threaded() -> Result<(StepsRef, Headless, FakeBridge), String> {
    let bridge = FakeBridge::threaded();
    let (steps, mut app, bridge) = page_with(bridge);
    fixture::seed(&steps, &mut app)?;
    app.wait_for("id:acct-card-a")?;
    app.wait_for("id:acct-card-b")?;
    Ok((steps, app, bridge))
}

/// 打开页面、装桥、注入状态、切到指定视图（`grid` / `list` / `compact`）。
pub(super) fn opened_in(mode: &str) -> Result<(StepsRef, Headless, FakeBridge), String> {
    let (steps, mut app, bridge) = page();
    fixture::seed(&steps, &mut app)?;
    fixture::switch_view(&mut app, mode)?;
    Ok((steps, app, bridge))
}

/// 等桥上出现这条调用（worker 在别的线程上，按完立刻查可能还没记进来）。
pub(super) fn wait_for_call(bridge: &FakeBridge, prefix: &str) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if bridge.calls().iter().any(|heard| heard.starts_with(prefix)) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the bridge never saw {prefix}; it saw {:?}",
            bridge.calls()
        );
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// 断言日志里没有这条调用。
pub(super) fn assert_not_called(bridge: &FakeBridge, prefix: &str) {
    assert!(
        !bridge.calls().iter().any(|heard| heard.starts_with(prefix)),
        "the bridge saw {prefix}: {:?}",
        bridge.calls()
    );
}

/// 页面里的读法（在页面的线程上跑）。
pub(super) fn read<T: Send + 'static>(
    steps: &StepsRef,
    app: &mut Headless,
    f: impl FnOnce(&AccountsPage) -> T + Send + 'static,
) -> T {
    steps.step(app, move |page, _cx| f(page))
}


/// 壳的测试用（`shell/tests_pages.rs`）：两账号（b 满配：两个窗口、积分、两张重置卡、
/// 订阅到期）、加载完，装着默认假桥（不装的话页面上的动作落不到任何地方，壳的用例
/// 只看画出来的脸）。在引擎线程上调；页面状态只能从界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    host_with(fixture::rich_state())
}

/// 同 [`fake_host`]，供应商换成 `count` 个 `example-<n>`（壳的侧栏那一栏要滚、要点别的
/// 供应商时用）。
pub(crate) fn fake_host_with_agents(count: usize) -> Rc<dyn PageHost> {
    let mut state = fixture::rich_state();
    state.agents = (0..count)
        .map(|n| super::types::AgentRow {
            id: format!("example-{n}"),
            display_name: format!("Example {n}"),
            ..Default::default()
        })
        .collect();
    if count > 0 {
        state.selected = Some("example-0".to_string());
    }
    host_with(state)
}

/// 照产品入口的 `AccountsHost::new` 那样把页面标记成挂在壳里（工具栏不给速览入口）；页面
/// 自己的用例建的是独立挂的页面（`AccountsPage::default()`）。
fn host_with(state: AccountsState) -> Rc<dyn PageHost> {
    let bridge = FakeBridge::default();
    let page = Cx::live(AccountsPage::in_shell());
    page.update(|page| install(page, bridge));
    let mut state = state;
    state.loading = false;
    let snapshot = state;
    page.with(|page, cx| {
        page.state = snapshot;
        page.sync_quota(cx);
    });
    Rc::new(AccountsHost::with(page))
}
