//! 项目页的测试：流程函数同步回包时的状态落账（`flow`），后台任务回来时页面状态的
//! 轮换（`flows`），页面和桥的接线（`wiring`），画出来的东西（`view`：读回来的列表、
//! 检索、弹窗；`layout`：量出来的位置和大小；`actions`：详情里的按钮和它们打给桥的调用）。
//!
//! 后五类跑在无头引擎的线程上：经 [`crate::test_support::Steps`] 在页面上走一步、读
//! 页面里的字段，点击和打字走无头驱动；后台工作由 [`super::fake_bridge::FakeBridge`]
//! 假扮，可以由闸门卡住，每一次调用都记着。

mod actions;
mod flow;
mod flows;
mod layout;
mod view;
mod wiring;

use std::{rc::Rc, sync::Arc};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{ProjectsPage, fake_bridge::FakeBridge, host::ProjectsHost};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着项目页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<ProjectsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(ProjectsPage::default());
    steps.listen(&page);
    let host = ProjectsHost::with(page);
    test_support::window(move || {
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .into_element()
    })
}

fn open(steps: &Arc<Steps<ProjectsPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 壳的测试用（`shell/tests_pages.rs`）：这一页装着假桥建出来，给壳带着真页面跑跨页的流程。
/// 在引擎线程上调（壳的夹具在组件体里建页）；页面状态只能从界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    let page = Cx::live(ProjectsPage::default());
    page.update(|page| install(page, FakeBridge::default()));
    Rc::new(ProjectsHost::with(page))
}

/// 装上假桥，记下页面所在的线程（假桥在 worker 上做的每一步都不许落回这个线程）。
fn install(page: &mut ProjectsPage, mut bridge: FakeBridge) {
    bridge.window_thread = Some(std::thread::current().id());
    page.set_bridge(Rc::new(bridge));
}

/// 一个没激活的页面，状态由测试直接写（[`seed`]）。不装桥：点卡片只是选中，不去读。
fn bare() -> (Arc<Steps<ProjectsPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let app = open(&steps);
    (steps, app)
}

/// [`bare`]，装上 `bridge`。
fn bridged(bridge: FakeBridge) -> (Arc<Steps<ProjectsPage>>, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    (steps, app)
}

/// 把页面状态直接写成 `seed` 给的样子，然后重画：[`Steps::step`] 经 `Cx::update` 改状态，
/// 不自动重画，所以写完像页面代码一样 `notify`。
fn seed(
    steps: &Steps<ProjectsPage>,
    app: &mut Headless,
    seed: impl FnOnce(&mut ProjectsPage) + Send + 'static,
) {
    steps.step(app, move |page, cx| {
        seed(page);
        cx.notify();
    });
}

fn heard(calls: &Arc<std::sync::Mutex<Vec<String>>>, expected: &str) -> bool {
    calls.lock().unwrap().iter().any(|call| call == expected)
}

fn count_calls(calls: &Arc<std::sync::Mutex<Vec<String>>>, prefix: &str) -> usize {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|call| call.starts_with(prefix))
        .count()
}
