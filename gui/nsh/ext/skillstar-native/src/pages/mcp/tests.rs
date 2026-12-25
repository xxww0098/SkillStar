//! MCP 页的测试：无头引擎里走流程、读页面字段（`flows`），和画出来的东西（`view`）。
//! 页面跑在无头引擎的线程上；后台工作由 [`super::fake_bridge::FakeBridge`] 假扮，可以由
//! 闸门卡住。Kit 的 `tests/mcp_page.rs`（骨架与样子）落在 `view`，`tests/mcp_wiring*` 的
//! 接线与流程落在 `flows`。

mod flows;
mod flows_library;
mod flows_monitor;
mod keyboard;
mod pairing;
mod view;

use std::{rc::Rc, sync::Arc};

use nsh_core::{
    platform::{ColorScheme, Os},
    prelude::*,
};
use nsh_engine::{Environment, Root};
use nsh_testing::Headless;

use super::{
    fake_bridge::FakeBridge,
    host::McpHost,
    types::{McpServerRecord, StoreItem},
    view::McpPage,
};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着 MCP 页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<McpPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(McpPage::default());
    steps.listen(&page);
    let host = McpHost::with(page.clone());
    // 确认卡（dialog::Confirm）画在壳根挂的弹窗层里：夹具照壳同款挂上。
    let dialog_page = page.clone();
    test_support::window(move || {
        let locale_page = dialog_page.clone();
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .child(crate::dialog::layer(move || locale_page.read(|page| page.locale)))
            .into_element()
    })
}

fn open(steps: &Arc<Steps<McpPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 带暂停的手动时钟的无头引擎：`timer(..)` 只随 `app.fast_forward(..)` 走，等后台回包
/// 用真实时间。钉 4 秒路由复查、20 秒监控循环不用等真实时间；时钟暂停着，屏上有循环
/// 动画（读取转圈）也不会把时间推走。页面级用 `Steps`，流程同 [`open`]。
fn timed_open(steps: &Arc<Steps<McpPage>>) -> Headless {
    let steps = steps.clone();
    let mut config = nsh_engine::EngineConfig::new(Root::new::<Harness>(move || {
        WithSteps(steps.clone())
    }));
    config.viewport = test_support::WINDOW;
    config.environment = Environment {
        os: Os::MacOs,
        color_scheme: ColorScheme::Dark,
        ..Environment::default()
    };
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config)
        .unwrap_or_else(|error| panic!("the headless engine did not start: {error}"));
    app.pause_clock()
        .expect("the manual clock pauses before the page runs");
    app
}

/// 装上假桥，记下页面所在的线程（假桥在 worker 上做的每一步都不许落回这个线程）。
/// 台账不自动读：测试自备初始状态（Kit 的 page_with_bridge 同款）。
fn install(page: &mut McpPage, mut bridge: FakeBridge) {
    bridge.window_thread = Some(std::thread::current().id());
    page.set_bridge(Rc::new(bridge));
}

/// 一台测试 server：stdio 本地服务，参数全默认。
pub(super) fn server(name: &str, paused: bool) -> McpServerRecord {
    FakeBridge::server(name, paused)
}

/// 壳的测试用（`shell/tests_pages.rs`）：这一页不装桥建出来（动作在本页本地落，和视图
/// 用例的裸页面同款），给壳带着真页面跑跨页的流程。在引擎线程上调；页面状态只能从
/// 界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    let page = Cx::live(McpPage::default());
    // 商店里摆一张卡：壳的用例要量它在带侧栏的窗口里有多宽。页签照旧停在第一个。
    page.update(|page| {
        let mut item = StoreItem {
            id: "local".into(),
            name: "local".into(),
            ..Default::default()
        };
        item.have = Some("local".into());
        page.state.store_items = vec![item];
    });
    Rc::new(McpHost::with(page))
}
