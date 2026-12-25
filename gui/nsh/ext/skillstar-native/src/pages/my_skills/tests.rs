//! 技能页的测试：后台任务回来时页面状态的轮换（`flows`），和画出来的东西（`view`，
//! 随视图批进来）。
//!
//! 页面跑在无头引擎的线程上：流程测试经 [`crate::test_support::Steps`] 在页面上走一步、
//! 读页面里的字段，点击和打字照常走无头引擎；后台工作由假桥假扮（随视图批进来）。
//! 页面状态里带着要看 reactive 上下文才建得出的滚动记忆（[`BoardScroll`]），所以
//! 碰页面的用例都走引擎线程，不建纯线程的页面。

mod board;
mod channels;
mod drawer;
mod flows;
mod import_publish;
mod reader;
mod residual;
mod sidebar_github;
mod toolbar;
mod view;

use std::{rc::Rc, sync::Arc};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{
    MySkillsPage,
    filters,
    host::MySkillsHost,
    sidebar_github::SidebarGitHubBridge,
    view::PageCx,
};
pub(crate) use sidebar_github::{Recording, RecordingSidebarBridge};
use crate::{
    page::Cx,
    pages::my_skills::state::MySkillsState,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着技能页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<MySkillsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(MySkillsPage::default());
    steps.listen(&page);
    let host = MySkillsHost::with(page.clone());
    // 确认卡（dialog::Confirm）画在壳根挂的弹窗层里：夹具照壳同款挂上。
    let dialog_page = page.clone();
    // 壳的「任务卡栏」（corner_cards）照工作区同款挂进跟页面重画的区域
    // （`page::repaint`，壳的 `region` 同款）：停到后台的导入要在这里看得到。
    let band_page = page.clone();
    let cards = move || {
        crate::page::repaint(
            {
                let band_page = band_page.clone();
                move || {
                    band_page.dirty_signal().map(|signal| signal.get());
                }
            },
            {
                let band_page = band_page.clone();
                move || {
                    let band_host = MySkillsHost::with(band_page.clone());
                    view()
                        .test_id("job-band")
                        .absolute()
                        .right(px(12.0))
                        .top(px(crate::layout::TOOLBAR_H + 12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .w(px(320.0))
                        .children(band_host.corner_cards())
                }
            },
        )
    };
    test_support::window(move || {
        let locale_page = dialog_page.clone();
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .child(cards())
            .child(crate::dialog::layer(move || locale_page.read(|page| page.locale)))
            .into_element()
    })
}

fn open(steps: &Arc<Steps<MySkillsPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 同一款夹具；`state` 在开窗后的第一步换进去（换完 `notify`，下一帧就是新状态）。
pub(super) fn open_with_state(
    steps: &Arc<Steps<MySkillsPage>>,
    state: MySkillsState,
) -> Headless {
    let mut app = open(steps);
    steps.step(&mut app, |page, cx| {
        page.state = state;
        cx.notify();
    });
    app
}

/// 同一款夹具，换一个视口（Kit 的长详情滚动用例用 960×600 的矮窗）。
pub(super) fn open_with_state_in(
    steps: &Arc<Steps<MySkillsPage>>,
    state: MySkillsState,
    viewport: nsh_engine::Size<nsh_engine::Points>,
) -> Headless {
    let steps_for_root = steps.clone();
    let mut app = test_support::open(
        Root::new::<Harness>(move || WithSteps(steps_for_root.clone())),
        viewport,
        nsh_engine::Environment {
            os: nsh_core::platform::Os::MacOs,
            color_scheme: nsh_core::platform::ColorScheme::Dark,
            ..Default::default()
        },
    );
    steps.step(&mut app, |page, cx| {
        page.state = state;
        cx.notify();
    });
    app
}

/// 产品入口（`MySkillsHost::new`）装的跨页订阅，测试夹具同款装上。
fn install_shell_subscriptions(page: &PageCx) {
    super::host::subscribe_shell_events(page);
}

/// 壳的测试用（`shell/tests_pages.rs`）：这一页带着两张卡建出来、不装桥（没有后台读数
/// 来冲掉它），给壳带着真页面跑跨页的流程。在引擎线程上调；页面状态只能从界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    Rc::new(MySkillsHost::with(fake_page()))
}

/// 同上，另外挂上侧栏 GitHub 入口的假桥（壳里点入口的用例）。
pub(crate) fn fake_host_with_github(bridge: Rc<dyn SidebarGitHubBridge>) -> Rc<dyn PageHost> {
    let page = fake_page();
    page.update(|page| page.set_github_bridge(bridge));
    Rc::new(MySkillsHost::with(page))
}

fn fake_page() -> Cx<MySkillsPage> {
    let page = Cx::live(MySkillsPage::default());
    page.update(|page| {
        page.state = MySkillsState {
            loading: false,
            skills: ["alpha", "中文"]
                .into_iter()
                .map(|name| filters::SkillRecord {
                    name: name.into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
    });
    // 跨页订阅照产品入口（`MySkillsHost::new`）装上：壳里的用例要经事件走到这一页
    // （登录弹层的阶段改侧栏入口的文字、导入请求开导入弹窗）。
    super::host::subscribe_shell_events(&page);
    page
}
